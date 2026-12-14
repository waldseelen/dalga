//! User-supplied lyrics files (`.lrc` / `.ttml`): format dispatch by extension and the name
//! rules. The worker does the file reads (bounded); this module is pure.

use super::lrc::{parse_lrc, with_provider};
use super::model::{LyricsProvider, RichLyrics};
use super::normalize::LyricsParseError;
use super::ttml::parse_ttml;

/// Extensions tried, best first (TTML can carry word timing).
pub const LOCAL_EXTENSIONS: [&str; 2] = ["ttml", "lrc"];

/// A YouTube video id is exactly 11 characters of `[A-Za-z0-9_-]`; anything else is never used
/// to build a file name (path traversal).
#[must_use]
pub fn is_safe_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Parse a lyrics file by extension (case-insensitive); other extensions are refused.
pub fn parse_local_lyrics(
    extension: &str,
    content: &str,
    duration_ms: Option<u64>,
) -> Result<RichLyrics, LyricsParseError> {
    let parsed = match extension.to_ascii_lowercase().as_str() {
        "lrc" => parse_lrc(content, duration_ms)?,
        "ttml" | "xml" => parse_ttml(content)?,
        other => {
            return Err(LyricsParseError::Malformed(format!(
                "unsupported lyrics file type '{other}'"
            )));
        }
    };
    Ok(with_provider(parsed, LyricsProvider::LocalFile))
}
