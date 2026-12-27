//! Local lyrics file loaders: per-`video_id` overrides under `<data dir>/lyrics`, sidecar
//! `.ttml`/`.lrc` files next to local audio files, embedded tag reading via `ytm-store` (`lofty`),
//! and the local-file lookup pipeline (sidecar -> embedded tag -> LRCLIB fallback; zero YouTube).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::lyrics::http::LyricsTransport;
use ytm_core::lyrics::local::{LOCAL_EXTENSIONS, is_safe_video_id, parse_local_lyrics};
use ytm_core::lyrics::lrc::{parse_lrc, with_provider};
use ytm_core::lyrics::lrclib::{TrackQuery, fetch_lrclib};
use ytm_core::lyrics::normalize::clean_text;
use ytm_core::lyrics::race::PROVIDER_TIMEOUT;
use ytm_core::{LyricsPayload, LyricsProvider};
use ytm_store::SqliteStore;

use super::remote::lrclib_transport;
use super::{LyricsCoordinator, coordinator, emit_if_current, emit_meta};
use crate::worker::BackendState;
use crate::worker_msgs::WorkerEvent;

/// Largest user lyrics file read from disk (1 MiB).
pub(crate) const MAX_LOCAL_LYRICS_BYTES: u64 = 1024 * 1024;
/// Folder under the data dir holding `<video_id>.lrc` / `<video_id>.ttml` overrides.
pub(crate) const LOCAL_LYRICS_DIR: &str = "lyrics";

fn read_bounded_lyrics_file(
    path: &Path,
    ext: &str,
    duration_ms: Option<u64>,
) -> Result<Option<LyricsPayload>, String> {
    let Ok(meta) = std::fs::metadata(path) else {
        return Ok(None);
    };
    if !meta.is_file() {
        return Ok(None);
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("lyrics");
    if meta.len() > MAX_LOCAL_LYRICS_BYTES {
        return Err(format!("lyrics file {name} is larger than 1 MiB"));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read lyrics file {name}: {e}"))?;
    parse_local_lyrics(ext, &text, duration_ms)
        .map(|rich| Some(LyricsPayload::Rich(rich)))
        .map_err(|e| format!("lyrics file {name}: {e}"))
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
        match read_bounded_lyrics_file(&path, ext, duration_ms) {
            Ok(None) => continue,
            other => return other,
        }
    }
    Ok(None)
}

/// Read a `.ttml`/`.lrc` sidecar sitting next to `audio_path` with the same base name.
/// Checks both lowercase and uppercase extensions so case-sensitive filesystems work too.
/// If an earlier format is corrupt or oversized, logs it and keeps trying the remaining formats.
pub(crate) fn read_sidecar_lyrics(
    audio_path: &Path,
    duration_ms: Option<u64>,
) -> Result<Option<LyricsPayload>, String> {
    let mut last_err: Option<String> = None;
    for ext in LOCAL_EXTENSIONS {
        for variant in [ext, &ext.to_ascii_uppercase()] {
            let candidate = audio_path.with_extension(variant);
            if candidate == audio_path {
                continue;
            }
            match read_bounded_lyrics_file(&candidate, ext, duration_ms) {
                Ok(None) => continue,
                Ok(Some(payload)) => return Ok(Some(payload)),
                Err(err) => {
                    tracing::debug!(error = %err, "skipping unreadable sidecar lyrics file");
                    last_err = Some(err);
                }
            }
        }
    }
    match last_err {
        Some(err) => Err(err),
        None => Ok(None),
    }
}

/// Convert raw embedded lyrics tag text into a `LyricsPayload` (Enhanced/plain LRC if timed,
/// otherwise cleaned plain text).
pub(crate) fn parse_embedded_lyrics(raw: &str, duration_ms: Option<u64>) -> Option<LyricsPayload> {
    if let Ok(rich) = parse_lrc(raw, duration_ms)
        && !rich.is_empty()
    {
        return Some(LyricsPayload::Rich(with_provider(
            rich,
            LyricsProvider::LocalFile,
        )));
    }
    let cleaned: Vec<String> = raw.lines().map(clean_text).collect();
    let text = cleaned.join("\n").trim_matches('\n').to_string();
    (!text.trim().is_empty()).then_some(LyricsPayload::Plain(text))
}

/// Core local-file pipeline (injectable coordinator + transport for tests):
/// 1. sidecar `.ttml` / `.lrc` next to the audio file
/// 2. embedded lyrics tag via `lofty`
/// 3. LRCLIB fallback by title, artist, album and duration
///
/// Never calls YouTube and never writes into YouTube's `lyrics_cache`.
pub(crate) struct LocalFileLookup<'a> {
    pub(crate) coord: &'a LyricsCoordinator,
    pub(crate) store: &'a SqliteStore,
    pub(crate) track_key: &'a str,
    pub(crate) req_gen: u64,
    pub(crate) tx: &'a Sender<WorkerEvent>,
}

pub(crate) async fn run_local_file_lookup(
    ctx: LocalFileLookup<'_>,
    audio_path: PathBuf,
    query: TrackQuery,
    transport: Option<&dyn LyricsTransport>,
) -> bool {
    if !ctx.coord.is_current(ctx.track_key, ctx.req_gen) {
        return false;
    }
    emit_meta(ctx.store, ctx.track_key, ctx.tx);
    let duration_ms = query.duration_sec.map(|d| u64::from(d) * 1000);
    let (sidecar_path, tag_path) = (audio_path.clone(), audio_path);

    let sidecar =
        tokio::task::spawn_blocking(move || read_sidecar_lyrics(&sidecar_path, duration_ms))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
    if !ctx.coord.is_current(ctx.track_key, ctx.req_gen) {
        return false;
    }
    if let Ok(Some(payload)) = sidecar {
        return emit_if_current(
            ctx.coord,
            ctx.tx,
            ctx.track_key,
            ctx.req_gen,
            LyricsProvider::LocalFile,
            Ok(Some(payload)),
        );
    }
    if let Err(err) = sidecar {
        tracing::warn!(error = %err, "unreadable sidecar lyrics file");
    }

    let embedded = tokio::task::spawn_blocking(move || {
        ytm_store::read_embedded_lyrics(&tag_path)
            .map(|opt| opt.and_then(|raw| parse_embedded_lyrics(&raw, duration_ms)))
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    if !ctx.coord.is_current(ctx.track_key, ctx.req_gen) {
        return false;
    }
    if let Ok(Some(payload)) = embedded {
        return emit_if_current(
            ctx.coord,
            ctx.tx,
            ctx.track_key,
            ctx.req_gen,
            LyricsProvider::LocalFile,
            Ok(Some(payload)),
        );
    }
    if let Err(err) = embedded {
        tracing::debug!(error = %err, "could not read embedded lyrics tag");
    }

    let result = match transport {
        Some(http) => tokio::time::timeout(PROVIDER_TIMEOUT, fetch_lrclib(http, &query))
            .await
            .map_or_else(
                |_| Err("lrclib request timed out".to_string()),
                |r| r.map_err(|e| e.to_string()),
            ),
        None => Err("lyrics HTTP client could not be created".to_string()),
    };
    emit_if_current(
        ctx.coord,
        ctx.tx,
        ctx.track_key,
        ctx.req_gen,
        LyricsProvider::Lrclib,
        result,
    )
}

/// Spawn a local-file lyrics lookup from the worker command handler.
pub(crate) fn spawn_local_file_lookup(
    state: &BackendState,
    track_key: String,
    path: PathBuf,
    query: TrackQuery,
    force: bool,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let coord = coordinator();
    let duration_ms = query.duration_sec.map(|d| u64::from(d) * 1000);
    let req_gen = coord.begin_track(&track_key, duration_ms, force);
    let store = Arc::clone(&state.store);
    let tx = tx.clone();
    let ctx = ctx.clone();
    let key_for_task = track_key.clone();
    let handle = tokio::spawn(async move {
        let http = lrclib_transport();
        let sent = run_local_file_lookup(
            LocalFileLookup {
                coord,
                store: &store,
                track_key: &track_key,
                req_gen,
                tx: &tx,
            },
            path,
            query,
            http.as_deref().map(|t| t as &dyn LyricsTransport),
        )
        .await;
        if sent {
            ctx.request_repaint();
        }
    });
    coord.track_task(&key_for_task, req_gen, handle.abort_handle());
}
