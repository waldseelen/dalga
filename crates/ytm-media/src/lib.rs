//! Pure-Rust media extraction, streaming format selection, and download queue engine (`yt-dlp` + `ffmpeg`).
//!
//! Designed for zero-shell argument construction, bounded concurrency, and zero Windows console flashes.

pub mod args;
pub mod error;
pub mod formats;
pub mod probe;
pub mod progress;
pub mod queue;
pub mod runner;
pub mod torrent;
mod torrent_progress;

use std::ffi::OsStr;
use std::process::Stdio;

pub use args::{
    AudioFormat, Container, DownloadSpec, Preset, build_download_args, build_probe_args,
};
pub use error::{MediaError, classify_stderr};
pub use formats::{available_heights, height_label, presets_for};
pub use probe::{ProbeEntry, ProbeInfo, parse_probe_json, probe};
pub use progress::{Progress, parse_progress_line, percent};
pub use queue::{DownloadJob, JobId, JobQueue, JobState, QueueFull};
pub use runner::run_download;
pub use torrent::{
    TorrentInputError, TorrentSource, build_aria2_args, looks_like_torrent, parse_magnet,
    parse_torrent_input, run_torrent,
};
pub use torrent_progress::parse_aria2_line;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a `tokio::process::Command` with `Stdio::null()` stdin and `CREATE_NO_WINDOW` on Windows.
pub(crate) fn silent_tokio_command<S: AsRef<OsStr>>(program: S) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
