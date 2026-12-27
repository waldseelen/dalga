use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use crate::media_source::MediaSource;
use crate::playback_retry::RetryDecision;
use crate::player::{PlayerSnapshot, PlayerState};

#[path = "player_log_tail.rs"]
mod log_tail;
pub use log_tail::classify_mpv_log_error;
pub(crate) use log_tail::read_mpv_log_tail;

const TIME_POS_REPAINT_MIN_INTERVAL: Duration = Duration::from_millis(200);
/// A live stream that ran this long has recovered: the next failure gets a fresh retry budget.
/// Shorter runs keep counting, so a stream that ends right away cannot reload forever.
const LIVE_RECOVERED_AFTER: Duration = Duration::from_secs(10);
const TIME_POS_BACKGROUND_REPAINT_INTERVAL: Duration = Duration::from_millis(1500);

#[cfg(unix)]
pub(crate) type IpcStream = std::os::unix::net::UnixStream;
#[cfg(windows)]
pub(crate) type IpcStream = std::fs::File;

/// Structured classification of `mpv` / `yt-dlp` stream playback failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackErrorKind {
    CookieExpired,
    GeoBlocked,
    AgeRestricted,
    MissingYtdlp,
    Network,
    Other(String),
}

impl PlaybackErrorKind {
    #[must_use]
    pub fn user_message(&self) -> String {
        match self {
            Self::CookieExpired => "Stream blocked: YouTube cookies expired — refresh Auth.".into(),
            Self::GeoBlocked => "Stream unavailable in your region (geo-blocked).".into(),
            Self::AgeRestricted => {
                "Age-restricted track requires signed-in browser cookies.".into()
            }
            Self::MissingYtdlp => "yt-dlp not found in PATH — install yt-dlp to play audio.".into(),
            Self::Network => "Network error while resolving or buffering audio stream.".into(),
            Self::Other(msg) => msg.clone(),
        }
    }
}

#[must_use]
pub fn default_ipc_endpoint(pid: u32) -> String {
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!("dalga-mpv-{pid}.sock"))
            .to_string_lossy()
            .into_owned()
    }
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\dalga-mpv-{pid}")
    }
}

pub(crate) fn cleanup_ipc_endpoint(endpoint: &str) {
    #[cfg(unix)]
    let _ = std::fs::remove_file(endpoint);
    #[cfg(not(unix))]
    let _ = endpoint;
}

#[must_use]
pub fn resolve_mpv_binary() -> String {
    if let Some(found) = crate::dep_check::resolve_tool_binary(crate::dep_check::DepKind::Mpv) {
        return found;
    }
    #[cfg(unix)]
    if Path::new("/usr/bin/mpv").exists() {
        return "/usr/bin/mpv".to_string();
    }
    #[cfg(windows)]
    {
        "mpv.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        "mpv".to_string()
    }
}

pub(crate) fn connect_with_backoff(
    endpoint: &str,
    timeout: Duration,
) -> std::io::Result<IpcStream> {
    let deadline = Instant::now() + timeout;
    loop {
        #[cfg(unix)]
        let attempt = std::os::unix::net::UnixStream::connect(endpoint);
        #[cfg(windows)]
        let attempt = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(endpoint);
        match attempt {
            Ok(s) => return Ok(s),
            Err(err) if Instant::now() >= deadline => return Err(err),
            // A short step: the pipe appears some 20 ms after the spawn, and each click waits.
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

pub(crate) fn write_json_line(stream: &mut IpcStream, value: &Value) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(value).unwrap_or_default();
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

pub(crate) fn spawn_ipc_reader(
    read_stream: IpcStream,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<egui::Context>,
    log_path: PathBuf,
    mpv_pid: u32,
) {
    std::thread::spawn(move || {
        let mut last_time_pos: Option<Instant> = None;
        for raw in BufReader::new(read_stream).lines().map_while(Result::ok) {
            let Ok(val) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            if opened_audio_output(&val) {
                crate::win_audio_session::brand_player(mpv_pid);
            }
            if apply_ipc_event_throttled(
                &val,
                &snapshot,
                &mut last_time_pos,
                Instant::now(),
                Some(&log_path),
            ) && let Some(c) = &ctx
            {
                crate::win_hidden_pump::wake(c);
            }
        }
    });
}

/// mpv opened or reopened its audio output; without one the property is null or missing.
fn opened_audio_output(event: &Value) -> bool {
    event.get("name").and_then(Value::as_str) == Some("audio-out-params")
        && event.get("data").is_some_and(Value::is_object)
}

/// Apply an `mpv` JSON IPC event line while throttling `time-pos` repaints to `>= 200ms`.
pub(crate) fn apply_ipc_event_throttled(
    event: &Value,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    last_time_pos_repaint: &mut Option<Instant>,
    now: Instant,
    log_path: Option<&Path>,
) -> bool {
    let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
    let mut snap = snapshot.lock().expect("lock player snapshot");
    match kind {
        "property-change" => apply_property_change(event, &mut snap, last_time_pos_repaint, now),
        "log-message" => {
            if let Some(txt) = event.get("text").and_then(Value::as_str) {
                let prefix = event.get("prefix").and_then(Value::as_str).unwrap_or("mpv");
                let level = event.get("level").and_then(Value::as_str).unwrap_or("warn");
                tracing::warn!(mpv_prefix = %prefix, mpv_level = %level, msg = %txt.trim(), "mpv log");
            }
            false
        }
        "file-loaded" | "playback-restart" if !snap.awaiting_loadfile => {
            let next_vid = match &snap.state {
                PlayerState::Loading { video_id, .. }
                | PlayerState::Buffering { video_id }
                | PlayerState::Retrying { video_id, .. } => Some(video_id.clone()),
                _ => None,
            };
            if let Some(video_id) = next_vid {
                snap.state = PlayerState::Playing { video_id };
                snap.last_error_kind = None;
                if snap.is_live {
                    snap.live_since = Some(now);
                } else {
                    snap.retry.reset();
                }
                snap.retry_at = None;
                snap.log_play_latency(now);
                return true;
            }
            false
        }
        "end-file" if !snap.awaiting_loadfile => {
            let reason = event.get("reason").and_then(Value::as_str).unwrap_or("");
            // After the sleep timer a failed or dropped stream is not retried: a reload would
            // start it again. A file that played to its end is still counted below.
            if snap.asleep && (reason == "error" || (reason == "eof" && snap.is_live)) {
                snap.halt();
                return true;
            }
            match reason {
                // A live stream has no end: the station closed the connection.
                "eof" if snap.is_live => stream_failed(&mut snap, PlaybackErrorKind::Network, now),
                // A resolved URL that does not open (e.g. 403): reload, which asks for the page.
                "error" if snap.direct_stream && snap.state.is_connecting() => {
                    snap.direct_stream = false;
                    snap.retry_at = Some(now);
                    true
                }
                "eof" => {
                    snap.ended_counter = snap.ended_counter.saturating_add(1);
                    snap.latency.skip_next();
                    snap.position_sec = 0.0;
                    true
                }
                "error" => {
                    let err_txt = event
                        .get("file_error")
                        .and_then(Value::as_str)
                        .unwrap_or("Stream playback failed");
                    let tail = log_path.map(read_mpv_log_tail).unwrap_or_default();
                    let err_kind = classify_mpv_log_error(&tail, err_txt);
                    stream_failed(&mut snap, err_kind, now)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Schedule a reload while the retry budget lasts, else show the failure. Always changes the view.
fn stream_failed(snap: &mut PlayerSnapshot, kind: PlaybackErrorKind, now: Instant) -> bool {
    let retryable = matches!(
        kind,
        PlaybackErrorKind::Network | PlaybackErrorKind::Other(_)
    );
    let is_radio = matches!(snap.current_source, Some(MediaSource::Radio { .. }));
    let message = kind.user_message();
    snap.last_error_kind = Some(kind);
    snap.live_since = None;
    snap.retry_at = None;
    if is_radio || retryable {
        match snap.retry.on_error() {
            RetryDecision::Retry { attempt, delay } => {
                let video_id = snap.state.video_id().unwrap_or_default().to_string();
                snap.state = PlayerState::Retrying { video_id, attempt };
                snap.retry_at = Some(now + delay);
                return true;
            }
            RetryDecision::Offline if is_radio => {
                snap.state = PlayerState::Offline;
                return true;
            }
            RetryDecision::Offline => {}
        }
    }
    snap.state = PlayerState::Error(message);
    true
}

fn apply_property_change(
    event: &Value,
    snap: &mut PlayerSnapshot,
    last_time_pos_repaint: &mut Option<Instant>,
    now: Instant,
) -> bool {
    let name = event.get("name").and_then(Value::as_str).unwrap_or("");
    let Some(data) = event.get("data") else {
        return false;
    };
    match name {
        "time-pos" => {
            if let Some(pos) = data.as_f64() {
                snap.position_sec = pos.max(0.0);
                if snap
                    .live_since
                    .is_some_and(|t| now.saturating_duration_since(t) >= LIVE_RECOVERED_AFTER)
                {
                    snap.live_since = None;
                    snap.retry.reset();
                }
                let interval = if snap.window_active {
                    TIME_POS_REPAINT_MIN_INTERVAL
                } else {
                    TIME_POS_BACKGROUND_REPAINT_INTERVAL
                };
                if last_time_pos_repaint
                    .is_none_or(|prev| now.saturating_duration_since(prev) >= interval)
                {
                    *last_time_pos_repaint = Some(now);
                    return true;
                }
            }
        }
        "duration" => {
            if snap.is_live {
                return false;
            }
            if let Some(dur) = data.as_f64()
                && dur > 0.0
            {
                snap.duration_sec = dur;
                return true;
            }
        }
        "pause" => {
            if let Some(paused) = data.as_bool()
                && (paused || !snap.state.is_connecting()) // `pause=false` is not audio yet
                && let Some(vid) = snap.state.video_id().map(str::to_string)
            {
                snap.state = if paused {
                    PlayerState::Paused { video_id: vid }
                } else {
                    snap.asleep = false; // resumed, e.g. from the video window
                    PlayerState::Playing { video_id: vid }
                };
                return true;
            }
        }
        "core-idle" => {
            if let Some(idle) = data.as_bool() {
                match (&snap.state, idle) {
                    (PlayerState::Playing { video_id }, true) => {
                        snap.state = PlayerState::Buffering {
                            video_id: video_id.clone(),
                        };
                        return true;
                    }
                    (PlayerState::Buffering { video_id }, false) => {
                        snap.state = PlayerState::Playing {
                            video_id: video_id.clone(),
                        };
                        return true;
                    }
                    _ => {}
                }
            }
        }
        "audio-codec-name" => {
            let next = data
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if next != snap.codec_name {
                snap.codec_name = next;
                return true;
            }
        }
        "audio-bitrate" => {
            if let Some(bps) = data.as_f64()
                && bps > 0.0
                && let Ok(kbps) = format!("{:.0}", bps / 1000.0).parse::<u32>()
                && Some(kbps) != snap.bitrate_kbps
            {
                snap.bitrate_kbps = Some(kbps);
                return true;
            }
        }
        "media-title" => {
            let next = data
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if next != snap.media_title {
                snap.media_title = next;
                return true;
            }
        }
        _ => {}
    }
    false
}

#[cfg(test)]
#[path = "player_ipc_tests.rs"]
mod tests;
