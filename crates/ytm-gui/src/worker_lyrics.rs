//! Lyrics worker pipeline: user files, SQLite cache, LRCLIB, YouTube Music, and manual YouTube
//! captions, plus bounded `segmentMap` retiming and stale-answer dropping.
//!
//! Account-free sources run before the "not authenticated" gate. YouTube captions and YouTube
//! Music only run when `state.client` is `Some(...)`. One `reqwest::Client` serves each external
//! service (CLAUDE.md 2.7).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::lyrics::lrclib::TrackQuery;
use ytm_core::lyrics::selection::payload_quality;
use ytm_core::lyrics::{SegmentMap, prepare_for_display};
use ytm_core::{LyricsPayload, LyricsProvider};
use ytm_store::SqliteStore;

use crate::i18n::{ResolvedLang, resolve_lang};
use crate::worker::BackendState;
#[path = "worker_lyrics_local.rs"]
pub(crate) mod local;
#[path = "worker_lyrics_remote.rs"]
pub(crate) mod remote;
#[path = "worker_lyrics_state.rs"]
pub(crate) mod state;
use crate::worker_msgs::WorkerEvent;
use local::{LOCAL_LYRICS_DIR, read_local_lyrics};
pub(crate) use remote::spawn_ytm_lyrics_lookup;
use remote::{CaptionLookup, captions_transport, fetch_lrclib_bounded, run_captions_lookup};
pub(crate) use state::{LyricsCoordinator, coordinator};

/// A cached payload at or above this quality is line-synced: no LRCLIB lookup is needed.
const SYNCED_QUALITY: u8 = 2;

fn ui_lang_code(state: &BackendState) -> &'static str {
    match resolve_lang(state.config.ui_lang) {
        ResolvedLang::En => "en",
        ResolvedLang::Tr => "tr",
    }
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

/// Cache raw `payload` unless a better one is already stored for `video_id`.
/// Serialized in-process so parallel providers can never overwrite a higher-quality result.
pub(crate) fn save_if_better(
    store: &SqliteStore,
    video_id: &str,
    browse_id: Option<&str>,
    payload: &LyricsPayload,
) {
    static CACHE_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CACHE_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

/// Emit `result` only if `(key, req_gen)` is still the active track request.
pub(crate) fn emit_if_current(
    coord: &LyricsCoordinator,
    tx: &Sender<WorkerEvent>,
    key: &str,
    req_gen: u64,
    provider: LyricsProvider,
    result: Result<Option<LyricsPayload>, String>,
) -> bool {
    if !coord.is_current(key, req_gen) {
        return false;
    }
    let out = match result {
        Ok(Some(raw)) => {
            let (shown, retimed) = coord.display_copy(key, provider, &raw);
            if retimed {
                let _ = tx.send(WorkerEvent::LyricsRetimed {
                    video_id: key.to_string(),
                    active: true,
                });
            }
            Ok(Some(shown))
        }
        other => other,
    };
    let _ = tx.send(WorkerEvent::LyricsPayloadLoaded {
        video_id: key.to_string(),
        provider,
        result: out,
    });
    true
}

/// Called synchronously when `LoadWatchNext` is dispatched (cancels stale lyrics when switching
/// tracks and returns the generation token to pass into the async task).
pub(crate) fn note_watch_next_started(video_id: &str) -> u64 {
    coordinator().note_track_if_new(video_id)
}

/// Cancel any in-flight lyrics lookup for the previous track.
pub(crate) fn cancel_active() {
    coordinator().cancel_active();
}

/// Store a `segmentMap` from watch-next and re-emit retimed copies for any already-arrived
/// counterpart lyrics of the active track (only when `watch_gen` is still current).
pub(crate) fn record_segment_map(
    video_id: &str,
    watch_gen: u64,
    map: Option<SegmentMap>,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    if !coordinator().is_current(video_id, watch_gen) {
        return;
    }
    let Some(batch) = coordinator().store_segment_map(video_id, map.clone()) else {
        return;
    };
    let Some(map) = map else {
        return;
    };
    if !map.is_plausible(batch.duration_ms) || !map.has_shift() {
        return;
    }
    let _ = tx.send(WorkerEvent::LyricsRetimed {
        video_id: video_id.to_string(),
        active: true,
    });
    let mut sent = false;
    for (provider, raw) in batch.candidates {
        if !coordinator().is_current(video_id, batch.req_gen) {
            break;
        }
        let shown = prepare_for_display(&raw, Some(&map), batch.duration_ms, true);
        let _ = tx.send(WorkerEvent::LyricsPayloadLoaded {
            video_id: video_id.to_string(),
            provider,
            result: Ok(Some(shown)),
        });
        sent = true;
    }
    if sent {
        ctx.request_repaint();
    }
}

/// User file first, then the cache, then LRCLIB. When signed in, also starts manual YouTube
/// captions in an independent parallel task (never delays or hides the other sources; sends
/// nothing to YouTube when signed out or in Local/Radio mode).
pub(crate) fn spawn_account_free_lookup(
    state: &BackendState,
    video_id: String,
    query: TrackQuery,
    force: bool,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let coord = coordinator();
    let duration_ms = query.duration_sec.map(|d| u64::from(d) * 1000);
    let req_gen = coord.begin_track(&video_id, duration_ms, force);
    let store = Arc::clone(&state.store);
    let dir: PathBuf = state.paths.data_dir().join(LOCAL_LYRICS_DIR);
    let ui_lang = ui_lang_code(state);

    if let Some(client) = state.client.as_ref().map(Arc::clone) {
        let (store_c, vid_c, tx_c, ctx_c) = (
            Arc::clone(&store),
            video_id.clone(),
            tx.clone(),
            ctx.clone(),
        );
        let cap_handle = tokio::spawn(async move {
            let Some(http) = captions_transport() else {
                return;
            };
            if run_captions_lookup(
                CaptionLookup {
                    coord,
                    store: &store_c,
                    video_id: &vid_c,
                    req_gen,
                    ui_lang,
                    tx: &tx_c,
                },
                &client,
                http.as_ref(),
            )
            .await
            {
                ctx_c.request_repaint();
            }
        });
        coord.track_task(&video_id, req_gen, cap_handle.abort_handle());
    }

    let vid_for_task = video_id.clone();
    let (tx, ctx) = (tx.clone(), ctx.clone());
    let lrc_handle = tokio::spawn(async move {
        if !coord.is_current(&video_id, req_gen) {
            return;
        }
        emit_meta(&store, &video_id, &tx);
        let (local_dir, local_id) = (dir, video_id.clone());
        let local = tokio::task::spawn_blocking(move || {
            read_local_lyrics(&local_dir, &local_id, duration_ms)
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        if !matches!(local, Ok(None))
            && emit_if_current(
                coord,
                &tx,
                &video_id,
                req_gen,
                LyricsProvider::LocalFile,
                local,
            )
        {
            ctx.request_repaint();
        }
        let cached = store.load_cached_lyrics(&video_id).ok().flatten();
        let mut have_synced = false;
        if let Some(payload) = cached {
            have_synced = payload_quality(&payload) >= SYNCED_QUALITY;
            if emit_if_current(
                coord,
                &tx,
                &video_id,
                req_gen,
                provider_of(&payload),
                Ok(Some(payload)),
            ) {
                ctx.request_repaint();
            }
        }
        if (have_synced && !force) || !coord.is_current(&video_id, req_gen) {
            return;
        }
        let result = fetch_lrclib_bounded(&query).await;
        if !coord.is_current(&video_id, req_gen) {
            return;
        }
        if let Ok(Some(payload)) = &result {
            save_if_better(&store, &video_id, None, payload);
        }
        if emit_if_current(
            coord,
            &tx,
            &video_id,
            req_gen,
            LyricsProvider::Lrclib,
            result,
        ) {
            ctx.request_repaint();
        }
    });
    coord.track_task(&vid_for_task, req_gen, lrc_handle.abort_handle());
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
    if let Err(err) = state
        .store
        .set_lyrics_pin(video_id, pin.map(LyricsProvider::id), now)
    {
        report(tx, "source", &err);
    }
}

#[cfg(test)]
#[path = "worker_lyrics_tests.rs"]
mod tests;
