//! Async `yt-dlp` download runner with progress streaming, bounded stderr tail, and cancellation.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};

use crate::args::{DownloadSpec, build_download_args};
use crate::error::{MediaError, classify_stderr};
use crate::progress::{Progress, parse_progress_line};
use crate::silent_tokio_command;

const MAX_STDERR_LINES: usize = 50;

/// Execute a single `DownloadSpec` via `yt-dlp`, streaming parsed [`Progress`] updates.
pub async fn run_download<F>(
    yt_dlp: &Path,
    ffmpeg: &Path,
    spec: &DownloadSpec,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf, MediaError>
where
    F: FnMut(Progress),
{
    if cancel.load(Ordering::Relaxed) {
        return Err(MediaError::Cancelled);
    }
    let args = build_download_args(spec, ffmpeg);
    tracing::info!(bin = %yt_dlp.display(), url = %spec.url, "Starting yt-dlp download");
    let mut cmd = silent_tokio_command(yt_dlp);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            MediaError::YtDlpMissing
        } else {
            MediaError::Io(e)
        }
    })?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| MediaError::Parse("failed to capture yt-dlp stdout".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| MediaError::Parse("failed to capture yt-dlp stderr".into()))?;

    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut tail: VecDeque<String> = VecDeque::with_capacity(MAX_STDERR_LINES);
        while let Ok(Some(line)) = lines.next_line().await {
            if tail.len() == MAX_STDERR_LINES {
                tail.pop_front();
            }
            tail.push_back(line);
        }
        tail.into_iter().collect::<Vec<_>>().join("\n")
    });

    let mut stdout_lines = BufReader::new(stdout).lines();
    let mut final_path: Option<PathBuf> = None;
    let mut cancel_poll = tokio::time::interval(Duration::from_millis(150));

    loop {
        tokio::select! {
            _ = cancel_poll.tick() => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    return Err(MediaError::Cancelled);
                }
            }
            line_res = stdout_lines.next_line() => {
                match line_res? {
                    Some(line) => {
                        if let Some(p) = parse_progress_line(&line) {
                            on_progress(p);
                        } else {
                            let trimmed = line.trim();
                            if !trimmed.is_empty() && !trimmed.starts_with('[') {
                                final_path = Some(PathBuf::from(trimmed));
                            }
                        }
                    }
                    None => break,
                }
            }
        }
    }

    let status = child.wait().await?;
    let stderr_tail = stderr_task.await.unwrap_or_default();
    if cancel.load(Ordering::Relaxed) {
        return Err(MediaError::Cancelled);
    }
    if !status.success() {
        let (code, message) = classify_stderr(&stderr_tail);
        return Err(MediaError::Extract { code, message });
    }
    Ok(final_path.unwrap_or_else(|| spec.out_dir.clone()))
}
