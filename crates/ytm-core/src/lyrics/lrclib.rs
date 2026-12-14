//! LRCLIB (`lrclib.net`) REST client: exact `GET /api/get` (artist + title + duration) with a
//! fuzzy `GET /api/search` fallback bounded by duration. Keyless, no CAPTCHA.

use serde::Deserialize;

use super::http::{LyricsHttpError, LyricsTransport};
use super::lrc::{parse_lrc, with_provider};
use super::model::{LyricsProvider, RichLyrics};
use super::normalize::{MAX_INPUT_BYTES, clean_text};
use crate::browse_models::LyricsPayload;
use crate::error::CoreError;

pub const LRCLIB_BASE: &str = "https://lrclib.net/api";
pub const LRCLIB_USER_AGENT: &str = concat!(
    "Dalga/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/waldseelen/dalga)"
);
/// Duration tolerance for the exact lookup and for the fuzzy fallback (seconds).
pub const EXACT_TOLERANCE_SEC: f64 = 3.0;
pub const FUZZY_TOLERANCE_SEC: f64 = 8.0;
/// Wider bound used when the track has a `segmentMap` (the video version differs in length).
pub const SEGMENTED_TOLERANCE_SEC: f64 = 45.0;
const MAX_SEARCH_RESULTS: usize = 25;

/// What to look up.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackQuery {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_sec: Option<u32>,
    /// A `segmentMap` exists: accept a larger duration difference in the fuzzy fallback.
    pub segmented: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

fn url(path: &str, params: &[(&str, String)]) -> Result<String, CoreError> {
    reqwest::Url::parse_with_params(&format!("{LRCLIB_BASE}/{path}"), params)
        .map(String::from)
        .map_err(|e| CoreError::InvalidInput(format!("lrclib url: {e}")))
}

fn json_err(e: serde_json::Error) -> CoreError {
    CoreError::ParseError {
        context: "lrclib".into(),
        detail: e.to_string(),
    }
}

fn net(e: LyricsHttpError) -> CoreError {
    CoreError::HttpError(format!("lrclib: {e}"))
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn payload_from(rec: &Record, duration_ms: Option<u64>) -> Option<LyricsPayload> {
    if rec.instrumental {
        return Some(LyricsPayload::Rich(RichLyrics::instrumental(
            LyricsProvider::Lrclib,
        )));
    }
    if let Some(synced) = rec
        .synced_lyrics
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        && let Ok(rich) = parse_lrc(synced, duration_ms)
        && !rich.is_empty()
    {
        return Some(LyricsPayload::Rich(with_provider(
            rich,
            LyricsProvider::Lrclib,
        )));
    }
    let plain = rec.plain_lyrics.as_deref()?;
    if plain.len() > MAX_INPUT_BYTES {
        return None;
    }
    let cleaned: Vec<String> = plain.lines().map(clean_text).collect();
    let text = cleaned.join("\n");
    let text = text.trim_matches('\n').to_string();
    (!text.trim().is_empty()).then_some(LyricsPayload::Plain(text))
}

/// Look the track up. `Ok(None)` = LRCLIB answered and has nothing; `Err` = transport / HTTP
/// failure (so the caller can tell "no lyrics" from "could not ask").
pub async fn fetch_lrclib(
    transport: &dyn LyricsTransport,
    q: &TrackQuery,
) -> Result<Option<LyricsPayload>, CoreError> {
    if q.title.trim().is_empty() || q.artist.trim().is_empty() {
        return Ok(None);
    }
    let duration_ms = q.duration_sec.map(|d| u64::from(d) * 1000);
    let mut params = vec![
        ("artist_name", q.artist.clone()),
        ("track_name", q.title.clone()),
    ];
    if let Some(album) = q.album.as_ref().filter(|a| !a.trim().is_empty()) {
        params.push(("album_name", album.clone()));
    }
    if let Some(d) = q.duration_sec {
        params.push(("duration", d.to_string()));
    }
    let reply = transport.get(&url("get", &params)?).await.map_err(net)?;
    match reply.status {
        200 => {
            let rec: Record = serde_json::from_str(&reply.body).map_err(json_err)?;
            if let Some(p) = payload_from(&rec, duration_ms) {
                return Ok(Some(p));
            }
        }
        404 => {}
        s => return Err(CoreError::HttpError(format!("lrclib HTTP {s}"))),
    }
    fuzzy(transport, q, duration_ms).await
}

async fn fuzzy(
    transport: &dyn LyricsTransport,
    q: &TrackQuery,
    duration_ms: Option<u64>,
) -> Result<Option<LyricsPayload>, CoreError> {
    let params = [
        ("track_name", q.title.clone()),
        ("artist_name", q.artist.clone()),
    ];
    let reply = transport.get(&url("search", &params)?).await.map_err(net)?;
    if reply.status == 404 {
        return Ok(None);
    }
    if reply.status != 200 {
        return Err(CoreError::HttpError(format!(
            "lrclib HTTP {}",
            reply.status
        )));
    }
    let records: Vec<Record> = serde_json::from_str(&reply.body).map_err(json_err)?;
    let tolerance = if q.segmented {
        SEGMENTED_TOLERANCE_SEC
    } else {
        FUZZY_TOLERANCE_SEC
    };
    let want = q.duration_sec.map(f64::from);
    let (title, artist) = (norm(&q.title), norm(&q.artist));
    let mut best: Option<(f64, &Record)> = None;
    for rec in records.iter().take(MAX_SEARCH_RESULTS) {
        if norm(&rec.track_name) != title {
            continue;
        }
        let artist_hit = {
            let a = norm(&rec.artist_name);
            a == artist || a.contains(&artist) || artist.contains(&a)
        };
        if !artist_hit {
            continue;
        }
        let diff = match (want, rec.duration) {
            (Some(w), Some(d)) => (w - d).abs(),
            _ => 0.0,
        };
        if want.is_some() && rec.duration.is_some() && diff > tolerance {
            continue;
        }
        // Prefer synced text, then the closest duration.
        let synced_bonus = if rec
            .synced_lyrics
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        {
            -1_000.0
        } else {
            0.0
        };
        let score = synced_bonus + diff;
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, rec));
        }
    }
    Ok(best.and_then(|(_, rec)| payload_from(rec, duration_ms)))
}
