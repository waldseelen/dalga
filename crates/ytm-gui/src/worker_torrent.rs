//! Magnet / `.torrent` downloads through the optional external `aria2c` tool.
//!
//! Input is validated before anything is queued (`ytm_media::parse_torrent_input`), jobs reuse the
//! normal download queue (the job URL is the validated magnet or absolute `.torrent` path), and the
//! child is only ever spawned by `ytm_media::run_torrent`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use ytm_media::{
    Container, DownloadSpec, JobId, JobQueue, Preset, TorrentSource, parse_torrent_input, percent,
    run_torrent,
};

use crate::dep_check::DepKind;
use crate::dep_paths::resolve_tool_binary;
use crate::state::WorkerEvent;

/// Why a torrent request was refused before it reached the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TorrentRejection {
    /// `aria2c` is not installed (it is an optional dependency).
    Aria2Missing,
    /// Not a valid `magnet:` link or an existing absolute `.torrent` file.
    Invalid,
    /// The destination folder does not exist.
    FolderMissing,
}

/// Validate a request and turn it into a queue entry. Pure apart from the filesystem checks.
pub(crate) fn plan_enqueue(
    input: &str,
    out_dir: &Path,
    aria2c: Option<&str>,
) -> Result<(String, DownloadSpec), TorrentRejection> {
    let source = parse_torrent_input(input).map_err(|_| TorrentRejection::Invalid)?;
    if aria2c.is_none() {
        return Err(TorrentRejection::Aria2Missing);
    }
    if !out_dir.is_dir() {
        return Err(TorrentRejection::FolderMissing);
    }
    Ok((
        source.display_title(),
        DownloadSpec {
            url: source.as_arg(),
            out_dir: out_dir.to_path_buf(),
            // Preset is irrelevant to torrents; the field is required by the shared job model.
            preset: Preset::Video {
                max_height: None,
                container: Container::Mp4,
            },
            embed_metadata: false,
            archive: None,
            no_playlist: true,
        },
    ))
}

/// Run one queued torrent job to completion, streaming progress into the shared queue.
pub(crate) async fn execute(
    id: JobId,
    spec: &DownloadSpec,
    cancel: Arc<AtomicBool>,
    queue: &Arc<Mutex<JobQueue>>,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    // Re-validate: queue rows are persisted JSON and must not be trusted as argv input.
    let source: TorrentSource = parse_torrent_input(&spec.url).map_err(|e| e.to_string())?;
    let aria2c = resolve_tool_binary(DepKind::Aria2c).ok_or_else(|| {
        "aria2c not found (optional tool for torrents; see System Check)".to_string()
    })?;
    let mut last_emit = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    run_torrent(Path::new(&aria2c), &source, &spec.out_dir, cancel, |p| {
        if last_emit.elapsed() >= Duration::from_millis(250) {
            last_emit = Instant::now();
            let now = chrono::Utc::now().timestamp();
            let jobs = {
                let mut q = queue.lock().expect("dl queue lock");
                q.set_progress(id, percent(&p), p.speed_bps, p.eta_sec, now);
                q.jobs().to_vec()
            };
            let _ = tx.send(WorkerEvent::MediaJobsUpdated(jobs));
            ctx.request_repaint();
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "worker_torrent_tests.rs"]
mod tests;
