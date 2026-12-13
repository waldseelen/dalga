//! Optional torrent / magnet downloads through an external `aria2c` child process.
//!
//! Dalga embeds no torrent engine. `aria2c` is detected as an *optional* tool; when it is absent
//! the Download view says so. Everything here is either pure (input validation, argv building,
//! progress parsing, line splitting) or a thin child-process loop (`run_torrent`).
//!
//! Safety rules: the input is a `magnet:?xt=urn:btih:...` link or an existing absolute `.torrent`
//! path, never anything else, so the value handed to `aria2c` can never start with `-` (no option
//! injection). User `aria2.conf` is ignored (`--no-conf`), seeding is disabled (`--seed-time=0`),
//! and the child is spawned with `CREATE_NO_WINDOW` and killed on cancel.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::io::AsyncReadExt;

use crate::error::MediaError;
use crate::progress::Progress;
use crate::silent_tokio_command;
#[cfg(test)]
use crate::torrent_progress::MAX_LINE_BYTES;
use crate::torrent_progress::{
    LineSplitter, clip, explain_aria2_exit, parse_aria2_line, percent_decode,
};

const MAX_MAGNET_LEN: usize = 4096;
const MAX_TORRENT_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_STDERR_LINES: usize = 50;

/// A validated torrent input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorrentSource {
    Magnet(String),
    File(PathBuf),
}

impl TorrentSource {
    /// The single argv element handed to `aria2c`.
    #[must_use]
    pub fn as_arg(&self) -> String {
        match self {
            Self::Magnet(uri) => uri.clone(),
            Self::File(path) => path.to_string_lossy().into_owned(),
        }
    }

    /// Short queue title: the magnet `dn=` name, the file name, or a generic label.
    #[must_use]
    pub fn display_title(&self) -> String {
        match self {
            Self::Magnet(uri) => magnet_param(uri, "dn")
                .map(|v| percent_decode(&v))
                .filter(|t| !t.trim().is_empty())
                .map_or_else(|| "Magnet link".to_string(), |t| clip(&t, 120)),
            Self::File(path) => path.file_name().map_or_else(
                || "Torrent".to_string(),
                |n| clip(&n.to_string_lossy(), 120),
            ),
        }
    }
}

/// Why an input was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorrentInputError {
    Empty,
    TooLong,
    ControlCharacters,
    NotMagnetOrTorrent,
    BadInfoHash,
    NotAbsolutePath,
    FileMissing,
    FileTooLarge,
}

impl std::fmt::Display for TorrentInputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "Nothing to download.",
            Self::TooLong => "The magnet link is too long.",
            Self::ControlCharacters => "The input contains control characters or spaces.",
            Self::NotMagnetOrTorrent => "Only magnet: links and .torrent files are supported.",
            Self::BadInfoHash => "The magnet link has no valid info hash (xt=urn:btih:...).",
            Self::NotAbsolutePath => "Use the full path of the .torrent file.",
            Self::FileMissing => "The .torrent file was not found.",
            Self::FileTooLarge => "The .torrent file is larger than 10 MiB.",
        })
    }
}

fn unquote(raw: &str) -> &str {
    raw.trim().trim_matches('"').trim()
}

/// Cheap, I/O-free classification used by the UI to pick the torrent path over the yt-dlp path.
#[must_use]
pub fn looks_like_torrent(raw: &str) -> bool {
    let s = unquote(raw).to_ascii_lowercase();
    s.starts_with("magnet:") || s.ends_with(".torrent")
}

/// Pure part of validation: only the magnet syntax (no filesystem access).
pub fn parse_magnet(raw: &str) -> Result<TorrentSource, TorrentInputError> {
    let s = unquote(raw);
    if s.is_empty() {
        return Err(TorrentInputError::Empty);
    }
    if s.len() > MAX_MAGNET_LEN {
        return Err(TorrentInputError::TooLong);
    }
    if s.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(TorrentInputError::ControlCharacters);
    }
    if !s.to_ascii_lowercase().starts_with("magnet:?") {
        return Err(TorrentInputError::NotMagnetOrTorrent);
    }
    let xt = magnet_param(s, "xt").ok_or(TorrentInputError::BadInfoHash)?;
    if !valid_info_hash(&xt) {
        return Err(TorrentInputError::BadInfoHash);
    }
    Ok(TorrentSource::Magnet(s.to_string()))
}

/// Full validation. Touches the filesystem for `.torrent` paths, so call it off the UI thread.
pub fn parse_torrent_input(raw: &str) -> Result<TorrentSource, TorrentInputError> {
    let s = unquote(raw);
    if s.to_ascii_lowercase().starts_with("magnet:") {
        return parse_magnet(s);
    }
    if s.is_empty() {
        return Err(TorrentInputError::Empty);
    }
    if s.chars().any(char::is_control) {
        return Err(TorrentInputError::ControlCharacters);
    }
    if !s.to_ascii_lowercase().ends_with(".torrent") {
        return Err(TorrentInputError::NotMagnetOrTorrent);
    }
    let path = PathBuf::from(s);
    // Absolute paths cannot begin with '-', so they can never be read as an aria2c option.
    if !path.is_absolute() || s.starts_with('-') {
        return Err(TorrentInputError::NotAbsolutePath);
    }
    let meta = std::fs::metadata(&path).map_err(|_| TorrentInputError::FileMissing)?;
    if !meta.is_file() {
        return Err(TorrentInputError::FileMissing);
    }
    if meta.len() > MAX_TORRENT_FILE_BYTES {
        return Err(TorrentInputError::FileTooLarge);
    }
    Ok(TorrentSource::File(path))
}

fn magnet_param(uri: &str, key: &str) -> Option<String> {
    let query = uri.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        k.eq_ignore_ascii_case(key).then(|| v.to_string())
    })
}

fn valid_info_hash(xt: &str) -> bool {
    let lower = xt.to_ascii_lowercase();
    if let Some(h) = lower.strip_prefix("urn:btih:") {
        let hex40 = h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit());
        let b32 = h.len() == 32 && h.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7'));
        return hex40 || b32;
    }
    if let Some(h) = lower.strip_prefix("urn:btmh:1220") {
        return h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit());
    }
    false
}

/// `aria2c` arguments for one download. No shell is involved; each item is one argv element.
#[must_use]
pub fn build_aria2_args(source: &TorrentSource, out_dir: &Path) -> Vec<String> {
    vec![
        "--no-conf=true".to_string(),
        format!("--dir={}", out_dir.display()),
        // Stop (and exit) as soon as the download completes instead of seeding.
        "--seed-time=0".to_string(),
        "--summary-interval=1".to_string(),
        "--human-readable=false".to_string(),
        "--console-log-level=warn".to_string(),
        "--file-allocation=none".to_string(),
        source.as_arg(),
    ]
}

/// Run one torrent download, streaming progress. The child is killed on cancel or drop.
pub async fn run_torrent<F>(
    aria2c: &Path,
    source: &TorrentSource,
    out_dir: &Path,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf, MediaError>
where
    F: FnMut(Progress),
{
    if cancel.load(Ordering::Relaxed) {
        return Err(MediaError::Cancelled);
    }
    let args = build_aria2_args(source, out_dir);
    tracing::info!(bin = %aria2c.display(), "Starting aria2c torrent download");
    let mut cmd = silent_tokio_command(aria2c);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            MediaError::Aria2Missing
        } else {
            MediaError::Io(e)
        }
    })?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| MediaError::Parse("failed to capture aria2c stdout".into()))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| MediaError::Parse("failed to capture aria2c stderr".into()))?;
    let stderr_task = tokio::spawn(async move {
        let mut splitter = LineSplitter::default();
        let mut tail: VecDeque<String> = VecDeque::with_capacity(MAX_STDERR_LINES);
        let mut chunk = [0_u8; 2048];
        while let Ok(n) = stderr.read(&mut chunk).await {
            if n == 0 {
                break;
            }
            for line in splitter.push(&chunk[..n]) {
                if tail.len() == MAX_STDERR_LINES {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        }
        tail.into_iter().collect::<Vec<_>>().join("\n")
    });

    let mut splitter = LineSplitter::default();
    let mut chunk = [0_u8; 4096];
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
            read = stdout.read(&mut chunk) => {
                let n = read?;
                if n == 0 {
                    break;
                }
                for line in splitter.push(&chunk[..n]) {
                    if let Some(p) = parse_aria2_line(&line) {
                        on_progress(p);
                    }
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
        return Err(MediaError::Extract {
            code: "aria2_failed",
            message: explain_aria2_exit(status.code(), &stderr_tail),
        });
    }
    Ok(out_dir.to_path_buf())
}

#[cfg(test)]
#[path = "torrent_tests.rs"]
mod tests;
