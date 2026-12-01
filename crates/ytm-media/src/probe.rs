//! Offline-safe `yt-dlp --dump-single-json --flat-playlist` probe & parser.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::args::build_probe_args;
use crate::error::{MediaError, classify_stderr};
use crate::silent_tokio_command;

const PROBE_TIMEOUT_SECS: u64 = 30;

/// One entry inside a probed playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration_sec: Option<u64>,
}

/// Probed media metadata for a single video or playlist URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeInfo {
    pub title: String,
    pub uploader: Option<String>,
    pub duration_sec: Option<u64>,
    pub thumbnail: Option<String>,
    pub is_playlist: bool,
    pub entries: Vec<ProbeEntry>,
    pub heights: Vec<u32>,
}

/// Parse `yt-dlp --dump-single-json` output safely without hardcoded index chains.
pub fn parse_probe_json(raw: &str) -> Result<ProbeInfo, MediaError> {
    let val: Value = serde_json::from_str(raw).map_err(|e| MediaError::Parse(e.to_string()))?;
    let title = val
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled")
        .to_string();
    let uploader = val
        .get("uploader")
        .or_else(|| val.get("channel"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let duration_sec = val
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|v| *v >= 0.0)
        .map(|v| v as u64);
    let thumbnail = val
        .get("thumbnail")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut entries = Vec::new();
    if let Some(arr) = val.get("entries").and_then(Value::as_array) {
        for item in arr {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let item_title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Untitled")
                .to_string();
            let item_url = item
                .get("webpage_url")
                .or_else(|| item.get("url"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if id.is_empty() {
                        String::new()
                    } else {
                        format!("https://www.youtube.com/watch?v={id}")
                    }
                });
            let item_dur = item
                .get("duration")
                .and_then(Value::as_f64)
                .filter(|v| *v >= 0.0)
                .map(|v| v as u64);
            if !item_url.is_empty() {
                entries.push(ProbeEntry {
                    id,
                    title: item_title,
                    url: item_url,
                    duration_sec: item_dur,
                });
            }
        }
    }

    let mut height_set = BTreeSet::new();
    if let Some(formats) = val.get("formats").and_then(Value::as_array) {
        for fmt in formats {
            if let Some(h) = fmt.get("height").and_then(Value::as_u64)
                && h > 0
                && h <= 8192
            {
                height_set.insert(h as u32);
            }
        }
    }
    let heights: Vec<u32> = height_set.into_iter().rev().collect();
    let is_playlist = !entries.is_empty()
        || val
            .get("_type")
            .and_then(Value::as_str)
            .is_some_and(|t| t == "playlist");

    Ok(ProbeInfo {
        title,
        uploader,
        duration_sec,
        thumbnail,
        is_playlist,
        entries,
        heights,
    })
}

/// Probe `url` using `yt-dlp` with a 30-second timeout and `kill_on_drop(true)`.
pub async fn probe(yt_dlp: &Path, url: &str) -> Result<ProbeInfo, MediaError> {
    let args = build_probe_args(url);
    tracing::info!(bin = %yt_dlp.display(), url, "Probing media URL via yt-dlp");
    let mut cmd = silent_tokio_command(yt_dlp);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(PROBE_TIMEOUT_SECS), cmd.output())
        .await
        .map_err(|_| MediaError::Timeout(PROBE_TIMEOUT_SECS))?
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                MediaError::YtDlpMissing
            } else {
                MediaError::Io(e)
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let (code, message) = classify_stderr(&stderr);
        return Err(MediaError::Extract { code, message });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_probe_json(&stdout)
}
