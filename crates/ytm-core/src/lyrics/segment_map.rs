//! `segmentMap` ATV <-> OMV retiming and instrumental interludes. All functions are pure and
//! copy-on-shift: the input slice is never mutated, a fresh `Vec` is returned.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::model::{LineKind, LyricsProvider, RichLine, RichLyrics, TimedWord};
use super::normalize::MAX_TIMESTAMP_MS;
use crate::browse_models::LyricsPayload;
use crate::parser::{find_all_by_key, find_first_by_key};

/// Gaps longer than this get an interlude row (`> 5000 ms`, strictly).
pub const INTERLUDE_MIN_GAP_MS: u64 = 5_000;
/// Largest plausible shift between a music video and its song version (10 minutes).
pub const MAX_SEGMENT_SHIFT_MS: u64 = 10 * 60 * 1_000;
const MAX_SEGMENTS: usize = 256;
const DURATION_SLACK_MS: u64 = 5_000;
/// Rough sung duration of a line without word timing: base plus per-character time.
const SUNG_BASE_MS: u64 = 600;
const SUNG_PER_CHAR_MS: u64 = 85;
const SUNG_MAX_MS: u64 = 9_000;

/// One aligned stretch between the playing video (`primary`) and its counterpart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub primary_start_ms: u64,
    pub counterpart_start_ms: u64,
    pub duration_ms: u64,
}

/// Timing deltas between the audio-only (ATV) and music-video (OMV) versions of a track.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentMap {
    pub segments: Vec<Segment>,
}

fn ms(v: Option<&Value>) -> Option<u64> {
    let v = v?;
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn parse_segment_map_value(raw: &Value) -> Option<SegmentMap> {
    let segs = raw.get("segment").and_then(Value::as_array)?;
    if segs.is_empty() || segs.len() > MAX_SEGMENTS {
        return None;
    }
    let mut segments = Vec::with_capacity(segs.len());
    for s in segs {
        segments.push(Segment {
            primary_start_ms: ms(s.get("primaryVideoStartTimeMilliseconds"))?,
            counterpart_start_ms: ms(s.get("counterpartVideoStartTimeMilliseconds"))?,
            duration_ms: match s.get("durationMilliseconds") {
                Some(v) => ms(Some(v))?,
                None => 0,
            },
        });
    }
    // Require raw segments to be ordered by counterpart start; reject unsorted/corrupt maps.
    if segments
        .windows(2)
        .any(|w| w[1].counterpart_start_ms < w[0].counterpart_start_ms)
    {
        return None;
    }
    Some(SegmentMap { segments })
}

/// Extract `segmentMap.segment[]` from a watch-next (`next`) response, if present.
#[must_use]
pub fn parse_segment_map(response: &Value) -> Option<SegmentMap> {
    let raw = find_first_by_key(response, "segmentMap")?;
    parse_segment_map_value(raw)
}

/// Extract the `segmentMap` belonging to `playing_video_id` when wrappers are present.
/// If wrappers exist and none has `playing_video_id` as its `primaryRenderer`, returns `None`
/// (so another queued video's map is never stolen). If no wrappers exist at all, falls back to
/// [`parse_segment_map`].
#[must_use]
pub fn parse_segment_map_for_video(response: &Value, playing_video_id: &str) -> Option<SegmentMap> {
    let mut wrappers = Vec::new();
    find_all_by_key(response, "playlistPanelVideoWrapperRenderer", &mut wrappers);
    if wrappers.is_empty() {
        return parse_segment_map(response);
    }
    for wrapper in wrappers {
        let primary_vid = wrapper
            .get("primaryRenderer")
            .and_then(|p| find_first_by_key(p, "videoId"))
            .and_then(Value::as_str);
        if primary_vid == Some(playing_video_id)
            && let Some(raw) = wrapper
                .get("counterpart")
                .and_then(|c| find_first_by_key(c, "segmentMap"))
        {
            return parse_segment_map_value(raw);
        }
    }
    None
}

impl SegmentMap {
    /// Check that the map is safe and sensible to apply to a playing track:
    /// non-empty, bounded, monotonic in both timelines, finite shifts, and within the playing
    /// duration when known.
    #[must_use]
    pub fn is_plausible(&self, track_duration_ms: Option<u64>) -> bool {
        if self.segments.is_empty() || self.segments.len() > MAX_SEGMENTS {
            return false;
        }
        let mut prev_primary = 0u64;
        let mut prev_counterpart = 0u64;
        for (i, s) in self.segments.iter().enumerate() {
            if s.primary_start_ms > MAX_TIMESTAMP_MS
                || s.counterpart_start_ms > MAX_TIMESTAMP_MS
                || s.duration_ms > MAX_TIMESTAMP_MS
            {
                return false;
            }
            if s.primary_start_ms.abs_diff(s.counterpart_start_ms) > MAX_SEGMENT_SHIFT_MS {
                return false;
            }
            if let Some(dur) = track_duration_ms
                && dur > 0
                && s.primary_start_ms > dur.saturating_add(DURATION_SLACK_MS)
            {
                return false;
            }
            if i > 0
                && (s.primary_start_ms < prev_primary || s.counterpart_start_ms < prev_counterpart)
            {
                return false;
            }
            prev_primary = s.primary_start_ms;
            prev_counterpart = s.counterpart_start_ms;
        }
        true
    }

    /// `true` when at least one segment actually shifts the timeline.
    #[must_use]
    pub fn has_shift(&self) -> bool {
        self.segments
            .iter()
            .any(|s| s.primary_start_ms != s.counterpart_start_ms)
    }

    /// Map a time on the counterpart (lyrics) timeline onto the primary (playing) timeline.
    /// Inside a segment the delta is exact; before the first / between segments the nearest
    /// preceding segment's delta carries over (the first segment's delta for earlier times), but
    /// never past the start of the next segment: a part cut from the playing version collapses
    /// onto the cut, so times keep their order.
    #[must_use]
    pub fn to_primary(&self, counterpart_ms: u64) -> u64 {
        let started = self
            .segments
            .iter()
            .rposition(|s| s.counterpart_start_ms <= counterpart_ms);
        let Some(s) = self.segments.get(started.unwrap_or(0)) else {
            return counterpart_ms;
        };
        let delta = s.primary_start_ms as i128 - s.counterpart_start_ms as i128;
        let shifted = u64::try_from((counterpart_ms as i128 + delta).max(0)).unwrap_or(0);
        match started.and_then(|i| self.segments.get(i + 1)) {
            Some(next) => shifted.min(next.primary_start_ms),
            None => shifted,
        }
    }
}

/// Produce a display copy of `payload`: optionally shift onto the playing video timeline via a
/// plausible `segment_map`, then inject `Interlude` rows for silences strictly over 5 seconds.
/// Never mutates cached data.
#[must_use]
pub fn prepare_for_display(
    payload: &LyricsPayload,
    segment_map: Option<&SegmentMap>,
    duration_ms: Option<u64>,
    apply_segment_map: bool,
) -> LyricsPayload {
    let active_map = segment_map.filter(|m| apply_segment_map && m.is_plausible(duration_ms));
    match payload {
        LyricsPayload::Plain(_) => payload.clone(),
        LyricsPayload::Rich(rich) if rich.is_instrumental && rich.lines.is_empty() => {
            payload.clone()
        }
        LyricsPayload::Rich(rich) => {
            let shifted = match active_map {
                Some(map) => retime_to_segment_map(&rich.lines, map),
                None => rich.lines.clone(),
            };
            let with_breaks = insert_interludes(&shifted, duration_ms);
            LyricsPayload::Rich(RichLyrics {
                lines: with_breaks,
                is_instrumental: rich.is_instrumental,
                source_provider: rich.source_provider,
            })
        }
        LyricsPayload::Synced(lines) => {
            let rich_lines: Vec<RichLine> = lines
                .iter()
                .map(|l| RichLine::new(l.start_ms, l.end_ms, l.text.clone()))
                .collect();
            let shifted = match active_map {
                Some(map) => retime_to_segment_map(&rich_lines, map),
                None => rich_lines,
            };
            let with_breaks = insert_interludes(&shifted, duration_ms);
            let changed = active_map.is_some_and(SegmentMap::has_shift)
                || with_breaks.iter().any(|l| l.kind == LineKind::Interlude);
            if !changed {
                return payload.clone();
            }
            LyricsPayload::Rich(RichLyrics {
                lines: with_breaks,
                is_instrumental: false,
                source_provider: Some(LyricsProvider::YouTubeMusic),
            })
        }
    }
}

/// Shift lyrics written for the counterpart version onto the playing version's timeline. A line
/// that lies wholly in a part the playing version leaves out is not sung there and is dropped.
#[must_use]
pub fn retime_to_segment_map(lines: &[RichLine], map: &SegmentMap) -> Vec<RichLine> {
    lines
        .iter()
        .map(|l| RichLine {
            start_ms: map.to_primary(l.start_ms),
            end_ms: map.to_primary(l.end_ms),
            text: l.text.clone(),
            words: l
                .words
                .iter()
                .map(|w| TimedWord {
                    start_ms: map.to_primary(w.start_ms),
                    end_ms: map.to_primary(w.end_ms),
                    text: w.text.clone(),
                })
                .collect(),
            kind: l.kind,
        })
        .zip(lines)
        .filter(|(shifted, l)| shifted.start_ms < shifted.end_ms || l.start_ms >= l.end_ms)
        .map(|(shifted, _)| shifted)
        .collect()
}

/// When the last word of `line` is over: word timing if present, otherwise an estimate from the
/// text length, never later than the line's own end.
#[must_use]
pub fn sung_end(line: &RichLine) -> u64 {
    if let Some(w) = line.words.last() {
        return w.end_ms.max(line.start_ms);
    }
    let est = (SUNG_BASE_MS + SUNG_PER_CHAR_MS * line.text.chars().count() as u64).min(SUNG_MAX_MS);
    line.end_ms.min(line.start_ms + est).max(line.start_ms)
}

/// Insert an `Interlude` row for every silence longer than [`INTERLUDE_MIN_GAP_MS`]: before the
/// first line (intro), between lines and, when `track_end_ms` is known, after the last. Explicit
/// empty (interlude) lines already in the input mark where the vocals stopped and are coalesced
/// into the injected row; short explicit breaks are dropped. Returns a new vector.
#[must_use]
pub fn insert_interludes(lines: &[RichLine], track_end_ms: Option<u64>) -> Vec<RichLine> {
    let mut out: Vec<RichLine> = Vec::with_capacity(lines.len() + 4);
    // `vocals_end` = where the previous lyric stopped, or the first explicit break after it.
    let mut vocals_end: u64 = 0;
    let mut any_lyric = false;
    let mut explicit_break_at: Option<u64> = None;
    for line in lines {
        if line.kind == LineKind::Interlude || line.text.trim().is_empty() {
            explicit_break_at.get_or_insert(line.start_ms);
            continue;
        }
        let boundary = explicit_break_at
            .take()
            .map_or(vocals_end, |b| b.max(vocals_end));
        push_gap(&mut out, boundary, line.start_ms);
        out.push(line.clone());
        vocals_end = sung_end(line);
        any_lyric = true;
    }
    if let (Some(end), true) = (track_end_ms, any_lyric) {
        let boundary = explicit_break_at.unwrap_or(vocals_end).max(vocals_end);
        push_gap(&mut out, boundary, end);
    }
    out
}

fn push_gap(out: &mut Vec<RichLine>, from: u64, to: u64) {
    if to > from && to - from > INTERLUDE_MIN_GAP_MS {
        out.push(RichLine {
            start_ms: from,
            end_ms: to,
            text: String::new(),
            words: Vec::new(),
            kind: LineKind::Interlude,
        });
    }
}
