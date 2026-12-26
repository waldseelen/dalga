//! Tail of the mpv log file, used to classify playback and spawn failures.

use std::path::Path;

use super::PlaybackErrorKind;

pub(crate) fn read_mpv_log_tail(log_path: &Path) -> String {
    let Ok(bytes) = std::fs::read(log_path) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(4096);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

/// Classify the root cause from the tail of `dalga-mpv.log`.
#[must_use]
pub fn classify_mpv_log_error(log_tail: &str, fallback: &str) -> PlaybackErrorKind {
    let lower = log_tail.to_ascii_lowercase();
    let table = [
        ("ytdl_hook] failed to run", PlaybackErrorKind::MissingYtdlp),
        ("yt-dlp: not found", PlaybackErrorKind::MissingYtdlp),
        ("yt-dlp not found", PlaybackErrorKind::MissingYtdlp),
        (
            "sign in to confirm you're not a bot",
            PlaybackErrorKind::CookieExpired,
        ),
        (
            "cookies are no longer valid",
            PlaybackErrorKind::CookieExpired,
        ),
        ("http error 403", PlaybackErrorKind::CookieExpired),
        ("login required", PlaybackErrorKind::CookieExpired),
        (
            "sign in to confirm your age",
            PlaybackErrorKind::AgeRestricted,
        ),
        ("age-restricted", PlaybackErrorKind::AgeRestricted),
        (
            "not made this video available in your country",
            PlaybackErrorKind::GeoBlocked,
        ),
        ("geo-restricted", PlaybackErrorKind::GeoBlocked),
        ("blocked it in your country", PlaybackErrorKind::GeoBlocked),
        ("timed out", PlaybackErrorKind::Network),
        ("could not resolve host", PlaybackErrorKind::Network),
        ("connection reset", PlaybackErrorKind::Network),
        ("network is unreachable", PlaybackErrorKind::Network),
    ];
    for (needle, kind) in table {
        if lower.contains(needle) {
            return kind;
        }
    }
    let detail = log_tail
        .lines()
        .rev()
        .find(|l| l.to_ascii_lowercase().contains("error"))
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .unwrap_or(fallback);
    PlaybackErrorKind::Other(detail.to_string())
}
