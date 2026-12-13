//! Structured media extraction & download errors with Ravn-inspired `yt-dlp` stderr mapping.

use thiserror::Error;

/// Structured error type for `ytm-media` operations.
#[derive(Debug, Error)]
pub enum MediaError {
    #[error("yt-dlp executable not found")]
    YtDlpMissing,
    #[error("aria2c executable not found")]
    Aria2Missing,
    #[error("ffmpeg executable not found")]
    FfmpegMissing,
    #[error("{code}: {message}")]
    Extract { code: &'static str, message: String },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(String),
    #[error("cancelled")]
    Cancelled,
    #[error("timed out after {0}s")]
    Timeout(u64),
}

/// Map `yt-dlp` stderr text to a machine-readable `(code, user_message)` pair.
#[must_use]
pub fn classify_stderr(stderr: &str) -> (&'static str, String) {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("video unavailable") {
        return (
            "unavailable",
            "Video is unavailable or has been removed.".to_string(),
        );
    }
    if lower.contains("private video") {
        return ("private", "This video is private.".to_string());
    }
    if lower.contains("sign in to confirm your age") || lower.contains("age-restricted") {
        return (
            "age_restricted",
            "Age-restricted video requires authentication.".to_string(),
        );
    }
    if lower.contains("members-only") || lower.contains("join this channel") {
        return (
            "members_only",
            "Members-only content requires channel membership.".to_string(),
        );
    }
    if lower.contains("unsupported url") {
        return (
            "unsupported_url",
            "Unsupported or invalid media URL.".to_string(),
        );
    }
    if lower.contains("no video formats") || lower.contains("requested format is not available") {
        return (
            "no_formats",
            "Requested media format is not available for this URL.".to_string(),
        );
    }
    if lower.contains("http error 429") || lower.contains("too many requests") {
        return (
            "rate_limited",
            "Rate limited by remote host (HTTP 429); try again later.".to_string(),
        );
    }
    let last_line = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("yt-dlp failed without output");
    ("unknown", last_line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_ytdlp_errors() {
        assert_eq!(
            classify_stderr("ERROR: [youtube] abc: Video unavailable").0,
            "unavailable"
        );
        assert_eq!(classify_stderr("ERROR: Private video").0, "private");
        assert_eq!(
            classify_stderr("Sign in to confirm your age").0,
            "age_restricted"
        );
        assert_eq!(classify_stderr("Unsupported URL: foo").0, "unsupported_url");
        assert_eq!(classify_stderr("No video formats found").0, "no_formats");
        assert_eq!(classify_stderr("HTTP Error 429").0, "rate_limited");
        assert_eq!(
            classify_stderr("line1\nERROR: boom\n"),
            ("unknown", "ERROR: boom".to_string())
        );
    }
}
