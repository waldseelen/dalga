//! YouTube manual caption lyrics: `captionTracks` selection (never auto-generated ASR) and the
//! `fmt=json3` event parser. Track discovery uses the recursive JSON search helpers; the URL
//! that comes out of a response is only accepted for `https` YouTube hosts.

use serde_json::Value;

use super::http::{LyricsHttpError, LyricsTransport};
use super::lrc::with_provider;
use super::model::{LineKind, LyricsProvider, RichLine, RichLyrics, TimedWord};
use super::normalize::{
    DEFAULT_LAST_LINE_MS, LyricsParseError, MAX_LINES, MAX_TIMESTAMP_MS, check_size, sanitize,
};
use crate::browse_models::LyricsPayload;
use crate::error::CoreError;
use crate::parser::{extract_runs_text, find_all_by_key, find_first_by_key};

/// Maximum manual caption tracks tried per video before giving up.
const MAX_CAPTION_ATTEMPTS: usize = 3;

/// One selectable caption track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptionTrack {
    pub base_url: String,
    pub language: String,
    pub name: String,
}

fn is_auto_generated(track: &Value, name: &str) -> bool {
    track.get("kind").and_then(Value::as_str) == Some("asr")
        || name.to_ascii_lowercase().contains("auto-generated")
        || name.to_ascii_lowercase().contains("otomatik")
        || track
            .get("vssId")
            .and_then(Value::as_str)
            .is_some_and(|v| v.starts_with("a."))
}

fn base_lang(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or(code)
}

fn lang_rank(track_lang: &str, preferred: &[&str]) -> (usize, u8) {
    if let Some(pos) = preferred
        .iter()
        .position(|p| !p.is_empty() && track_lang.eq_ignore_ascii_case(p))
    {
        return (pos, 0);
    }
    let tbase = base_lang(track_lang);
    if let Some(pos) = preferred.iter().position(|p| {
        let pbase = base_lang(p);
        !pbase.is_empty() && !tbase.is_empty() && tbase.eq_ignore_ascii_case(pbase)
    }) {
        return (pos, 1);
    }
    (usize::MAX, 2)
}

/// Best-effort detection of the track's own/original language from a `player` response via
/// `playerCaptionsTracklistRenderer.defaultAudioTrackIndex -> audioTracks[].defaultCaptionTrackIndex`.
#[must_use]
pub fn default_caption_language(player: &Value) -> Option<String> {
    let renderer = find_first_by_key(player, "playerCaptionsTracklistRenderer")?;
    let default_audio = renderer
        .get("defaultAudioTrackIndex")
        .and_then(Value::as_u64)
        .and_then(|i| usize::try_from(i).ok())
        .unwrap_or(0);
    let audio_track = renderer
        .get("audioTracks")
        .and_then(Value::as_array)
        .and_then(|a| a.get(default_audio))?;
    let cap_idx = audio_track
        .get("defaultCaptionTrackIndex")
        .and_then(Value::as_u64)
        .and_then(|i| usize::try_from(i).ok())?;
    let lang = renderer
        .get("captionTracks")
        .and_then(Value::as_array)
        .and_then(|t| t.get(cap_idx))
        .and_then(|t| t.get("languageCode"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(lang.to_string())
}

/// Manual caption tracks ordered by the track's original language first, then `ui_lang`.
#[must_use]
pub fn manual_caption_tracks_for_ui(player: &Value, ui_lang: &str) -> Vec<CaptionTrack> {
    let original = default_caption_language(player);
    let mut preferred: Vec<&str> = Vec::with_capacity(2);
    if let Some(orig) = original.as_deref() {
        preferred.push(orig);
    }
    let ui = ui_lang.trim();
    if !ui.is_empty() && !preferred.iter().any(|p| p.eq_ignore_ascii_case(ui)) {
        preferred.push(ui);
    }
    manual_caption_tracks(player, &preferred)
}

/// Manual caption tracks of a `player` response in source order (`preferred` languages first).
#[must_use]
pub fn manual_caption_tracks(player: &Value, preferred: &[&str]) -> Vec<CaptionTrack> {
    let mut lists = Vec::new();
    find_all_by_key(player, "captionTracks", &mut lists);
    let mut tracks: Vec<CaptionTrack> = lists
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|t| {
            let base_url = t.get("baseUrl")?.as_str()?.to_string();
            let name = t.get("name").map(extract_runs_text).unwrap_or_default();
            if is_auto_generated(t, &name) {
                return None;
            }
            let language = t
                .get("languageCode")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(CaptionTrack {
                base_url,
                language,
                name,
            })
        })
        .collect();
    tracks.sort_by_key(|t| lang_rank(&t.language, preferred));
    tracks
}

/// `https://*.youtube.com/...` only (parsed via `reqwest::Url`, no userinfo, no custom port, no
/// backslash smuggling); returns the URL with `fmt=json3` forced and fragments stripped.
#[must_use]
pub fn json3_url(base_url: &str) -> Option<String> {
    if base_url.contains('\\') {
        return None;
    }
    let mut parsed = reqwest::Url::parse(base_url).ok()?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return None;
    }
    let host_lower = parsed.host_str()?.to_ascii_lowercase();
    if host_lower != "youtube.com" && !host_lower.ends_with(".youtube.com") {
        return None;
    }
    parsed.set_fragment(None);
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| k != "fmt")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
        let mut qp = parsed.query_pairs_mut();
        qp.clear();
        for (k, v) in kept {
            qp.append_pair(&k, &v);
        }
        qp.append_pair("fmt", "json3");
    }
    Some(parsed.to_string())
}

/// Fetch and parse manual captions from a `player` response using `transport` (no credentials).
/// Tries the track's own/original language first, then `ui_lang`, skipping auto-generated tracks
/// and invalid hosts. Never logs signed caption URLs.
pub async fn fetch_captions_from_player(
    player: &Value,
    transport: &dyn LyricsTransport,
    ui_lang: &str,
) -> Result<Option<LyricsPayload>, CoreError> {
    let tracks = manual_caption_tracks_for_ui(player, ui_lang);
    let mut last_err: Option<CoreError> = None;
    let mut tried = 0usize;
    for track in tracks {
        if tried >= MAX_CAPTION_ATTEMPTS {
            break;
        }
        let Some(url) = json3_url(&track.base_url) else {
            continue;
        };
        tried += 1;
        let reply = match transport.get(&url).await {
            Ok(r) => r,
            Err(LyricsHttpError::Timeout) => {
                return Err(CoreError::HttpError("captions request timed out".into()));
            }
            Err(e) => {
                last_err = Some(CoreError::HttpError(format!("captions: {e}")));
                continue;
            }
        };
        if reply.status == 404 || reply.body.trim().is_empty() {
            continue;
        }
        if reply.status != 200 {
            last_err = Some(CoreError::HttpError(format!(
                "captions HTTP {}",
                reply.status
            )));
            continue;
        }
        match parse_json3(&reply.body) {
            Ok(rich) if !rich.is_empty() => {
                return Ok(Some(LyricsPayload::Rich(with_provider(
                    rich,
                    LyricsProvider::YouTubeCaptions,
                ))));
            }
            Ok(_) | Err(LyricsParseError::AutoGenerated) | Err(LyricsParseError::NoTimedLines) => {
                continue;
            }
            Err(e) => {
                last_err = Some(CoreError::ParseError {
                    context: "captions".into(),
                    detail: e.to_string(),
                });
            }
        }
    }
    match last_err {
        Some(err) => Err(err),
        None => Ok(None),
    }
}

fn num(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// Parse a manual-caption `json3` document. Auto-generated (ASR) documents are rejected.
pub fn parse_json3(input: &str) -> Result<RichLyrics, LyricsParseError> {
    check_size(input)?;
    let doc: Value =
        serde_json::from_str(input).map_err(|e| LyricsParseError::Malformed(e.to_string()))?;
    let events = doc
        .get("events")
        .and_then(Value::as_array)
        .ok_or_else(|| LyricsParseError::Malformed("missing events".into()))?;
    let with_segs = events.iter().filter(|e| e.get("segs").is_some()).count();
    let asr = events
        .iter()
        .filter_map(|e| e.get("segs").and_then(Value::as_array))
        .filter(|segs| segs.iter().any(|s| s.get("acAsrConf").is_some()))
        .count();
    if with_segs > 0 && asr * 2 >= with_segs {
        return Err(LyricsParseError::AutoGenerated);
    }
    let mut lines = Vec::new();
    for ev in events.iter().take(MAX_LINES * 2) {
        let (Some(start), Some(segs)) = (
            num(ev.get("tStartMs")),
            ev.get("segs").and_then(Value::as_array),
        ) else {
            continue;
        };
        if start > MAX_TIMESTAMP_MS {
            continue;
        }
        let end = start + num(ev.get("dDurationMs")).unwrap_or(DEFAULT_LAST_LINE_MS);
        let mut words: Vec<TimedWord> = Vec::new();
        let mut text = String::new();
        // The first seg of a timed event usually omits `tOffsetMs` (offset 0).
        let has_offsets = segs.iter().any(|s| s.get("tOffsetMs").is_some());
        for seg in segs {
            let piece = seg.get("utf8").and_then(Value::as_str).unwrap_or("");
            if has_offsets {
                words.push(TimedWord {
                    start_ms: start + num(seg.get("tOffsetMs")).unwrap_or(0),
                    end_ms: end,
                    text: piece.to_string(),
                });
            }
            text.push_str(piece);
        }
        if text.trim().is_empty() {
            continue; // pure line-break events
        }
        // End each word where the next begins; single-word lines carry no extra information.
        for i in 0..words.len().saturating_sub(1) {
            words[i].end_ms = words[i + 1].start_ms;
        }
        if words.len() < 2 {
            words.clear();
        }
        lines.push(RichLine {
            start_ms: start,
            end_ms: end,
            text: text.replace('\n', " "),
            words,
            kind: LineKind::Lyric,
        });
    }
    if lines.is_empty() {
        return Err(LyricsParseError::NoTimedLines);
    }
    Ok(sanitize(RichLyrics {
        lines,
        is_instrumental: false,
        source_provider: None,
    }))
}
