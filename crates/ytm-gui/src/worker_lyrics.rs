//! Account-free lyrics sources (user files, LRCLIB) and per-track settings (`lyrics_meta`).
//!
//! Neither source needs a session, so these commands run before the "not authenticated" gate.
//! One `reqwest::Client` serves the whole process (CLAUDE.md 2.7).

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};

use eframe::egui;
use ytm_core::lyrics::http::ReqwestLyricsTransport;
use ytm_core::lyrics::local::{LOCAL_EXTENSIONS, is_safe_video_id, parse_local_lyrics};
use ytm_core::lyrics::lrclib::{LRCLIB_USER_AGENT, TrackQuery, fetch_lrclib};
use ytm_core::lyrics::selection::payload_quality;
use ytm_core::{LyricsPayload, LyricsProvider};
use ytm_store::SqliteStore;

use crate::worker::BackendState;
use crate::worker_msgs::WorkerEvent;

/// A cached payload at or above this quality is line-synced: no network lookup is needed.
const SYNCED_QUALITY: u8 = 2;
/// Largest user lyrics file read from disk.
const MAX_LOCAL_LYRICS_BYTES: u64 = 1024 * 1024;
/// Folder under the data dir holding `<video_id>.lrc` / `<video_id>.ttml` overrides.
pub(crate) const LOCAL_LYRICS_DIR: &str = "lyrics";

fn transport() -> Option<Arc<ReqwestLyricsTransport>> {
    static CLIENT: OnceLock<Option<Arc<ReqwestLyricsTransport>>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            ReqwestLyricsTransport::new(LRCLIB_USER_AGENT)
                .map(Arc::new)
                .ok()
        })
        .clone()
}

/// Provider a payload came from; untagged (legacy cache / native) payloads are YouTube Music.
pub(crate) fn provider_of(payload: &LyricsPayload) -> LyricsProvider {
    match payload {
        LyricsPayload::Rich(rich) => rich.source_provider.unwrap_or(LyricsProvider::YouTubeMusic),
        LyricsPayload::Synced(_) | LyricsPayload::Plain(_) => LyricsProvider::YouTubeMusic,
    }
}

/// `true` when `new` should replace `old` in the single-row lyrics cache.
pub(crate) fn is_upgrade(old: Option<&LyricsPayload>, new: &LyricsPayload) -> bool {
    old.is_none_or(|o| payload_quality(new) > payload_quality(o))
}

/// Cache `payload` unless a better one is already stored for `video_id`.
pub(crate) fn save_if_better(
    store: &SqliteStore,
    video_id: &str,
    browse_id: Option<&str>,
    payload: &LyricsPayload,
) {
    let cached = store.load_cached_lyrics(video_id).ok().flatten();
    if cached.as_ref() == Some(payload) || !is_upgrade(cached.as_ref(), payload) {
        return;
    }
    if let Err(err) = store.save_cached_lyrics(video_id, browse_id, payload) {
        tracing::warn!(error = %err, "could not cache lyrics");
    }
}

/// Send the saved timing offset and pinned source for `video_id` (defaults when never saved).
pub(crate) fn emit_meta(store: &SqliteStore, video_id: &str, tx: &Sender<WorkerEvent>) {
    let meta = store.load_lyrics_meta(video_id).ok().flatten();
    let _ = tx.send(WorkerEvent::LyricsMetaLoaded {
        video_id: video_id.to_string(),
        offset_ms: meta.as_ref().map_or(0, |m| m.offset_ms),
        pin: meta
            .and_then(|m| m.pinned_provider)
            .and_then(|id| LyricsProvider::from_id(&id)),
    });
}

/// Read `<dir>/<video_id>.{ttml,lrc}` (bounded). `Ok(None)` = no file; `Err` = unreadable/invalid.
pub(crate) fn read_local_lyrics(
    dir: &Path,
    video_id: &str,
    duration_ms: Option<u64>,
) -> Result<Option<LyricsPayload>, String> {
    if !is_safe_video_id(video_id) {
        return Ok(None);
    }
    for ext in LOCAL_EXTENSIONS {
        let path = dir.join(format!("{video_id}.{ext}"));
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_LOCAL_LYRICS_BYTES {
            return Err(format!("lyrics file {video_id}.{ext} is larger than 1 MiB"));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read lyrics file {video_id}.{ext}: {e}"))?;
        return parse_local_lyrics(ext, &text, duration_ms)
            .map(|rich| Some(LyricsPayload::Rich(rich)))
            .map_err(|e| format!("lyrics file {video_id}.{ext}: {e}"));
    }
    Ok(None)
}

fn send(
    tx: &Sender<WorkerEvent>,
    video_id: &str,
    provider: LyricsProvider,
    result: Result<Option<LyricsPayload>, String>,
) {
    let _ = tx.send(WorkerEvent::LyricsPayloadLoaded {
        video_id: video_id.to_string(),
        provider,
        result,
    });
}

/// User file first, then the cache, then LRCLIB. `force` (Reload) asks LRCLIB even when synced
/// lyrics are already cached, so the source cycler has something to switch to.
pub(crate) fn spawn_account_free_lookup(
    state: &BackendState,
    video_id: String,
    query: TrackQuery,
    force: bool,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let store = Arc::clone(&state.store);
    let dir: PathBuf = state.paths.data_dir().join(LOCAL_LYRICS_DIR);
    let tx = tx.clone();
    let ctx = ctx.clone();
    tokio::spawn(async move {
        emit_meta(&store, &video_id, &tx);
        let duration_ms = query.duration_sec.map(|d| u64::from(d) * 1000);
        let (local_dir, local_id) = (dir, video_id.clone());
        let local = tokio::task::spawn_blocking(move || {
            read_local_lyrics(&local_dir, &local_id, duration_ms)
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        if !matches!(local, Ok(None)) {
            send(&tx, &video_id, LyricsProvider::LocalFile, local);
            ctx.request_repaint();
        }
        let cached = store.load_cached_lyrics(&video_id).ok().flatten();
        let mut have_synced = false;
        if let Some(payload) = cached {
            have_synced = payload_quality(&payload) >= SYNCED_QUALITY;
            send(&tx, &video_id, provider_of(&payload), Ok(Some(payload)));
            ctx.request_repaint();
        }
        if have_synced && !force {
            return;
        }
        let result = match transport() {
            Some(http) => fetch_lrclib(http.as_ref(), &query)
                .await
                .map_err(|e| e.to_string()),
            None => Err("lyrics HTTP client could not be created".to_string()),
        };
        if let Ok(Some(payload)) = &result {
            save_if_better(&store, &video_id, None, payload);
        }
        send(&tx, &video_id, LyricsProvider::Lrclib, result);
        ctx.request_repaint();
    });
}

fn report(tx: &Sender<WorkerEvent>, what: &str, err: &dyn std::fmt::Display) {
    let _ = tx.send(WorkerEvent::StatusToast {
        ok: false,
        message: format!("Could not save the lyrics {what}: {err}"),
    });
}

/// Persist the per-track timing offset and echo the stored settings back to the UI.
pub(crate) fn save_offset(
    state: &BackendState,
    video_id: &str,
    offset_ms: i64,
    tx: &Sender<WorkerEvent>,
) {
    let now = chrono::Utc::now().timestamp();
    match state.store.set_lyrics_offset(video_id, offset_ms, now) {
        Ok(()) => emit_meta(&state.store, video_id, tx),
        Err(err) => report(tx, "offset", &err),
    }
}

/// Persist (or clear) the pinned lyrics source for one track.
pub(crate) fn save_pin(
    state: &BackendState,
    video_id: &str,
    pin: Option<LyricsProvider>,
    tx: &Sender<WorkerEvent>,
) {
    let now = chrono::Utc::now().timestamp();
    let id = pin.map(LyricsProvider::id);
    if let Err(err) = state.store.set_lyrics_pin(video_id, id, now) {
        report(tx, "source", &err);
    }
}

#[cfg(test)]
#[path = "worker_lyrics_tests.rs"]
mod tests;
