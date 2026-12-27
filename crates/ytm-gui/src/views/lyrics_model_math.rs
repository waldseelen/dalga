//! Pure timed-row view, scroll animation maths, interlude countdown, and copy/offline helpers.

use ytm_core::lyrics::timeline::countdown_secs;
use ytm_core::{LineKind, LyricsPayload, LyricsProvider, RichLine, TimedLyricLine, TimedWord};

use crate::i18n::{Key, ResolvedLang, txt};
use crate::media_source::{MediaSource, PlayableItem};

/// Smooth scroll animation duration (within V10's 150–200 ms window).
pub(in crate::views) const SCROLL_ANIM_SECS: f64 = 0.18;
/// Target vertical position of the active line as a fraction of viewport height.
pub(in crate::views) const ACTIVE_LINE_ANCHOR: f32 = 1.0 / 3.0;
/// Longest wait between repaints while a timed line is pending (matches the playback tick).
const MAX_REPAINT_MS: u64 = 500;
/// Playback delta mismatch (vs. elapsed wall time) that counts as a user seek.
const SEEK_DETECT_TOLERANCE_MS: i64 = 2_000;

/// One renderable row, borrowed from either timed payload shape.
#[derive(Debug, Clone, Copy)]
pub(in crate::views) struct Row<'a> {
    pub(in crate::views) start_ms: u64,
    pub(in crate::views) text: &'a str,
    pub(in crate::views) words: &'a [TimedWord],
    pub(in crate::views) interlude: bool,
}

/// Zero-allocation borrowed view over timed lyric rows.
#[derive(Clone, Copy)]
pub(in crate::views) enum TimedView<'a> {
    Synced(&'a [TimedLyricLine]),
    Rich(&'a [RichLine]),
    Empty,
}

impl<'a> TimedView<'a> {
    pub(in crate::views) fn from_payload(payload: &'a LyricsPayload) -> Self {
        match payload {
            LyricsPayload::Synced(lines) => Self::Synced(lines),
            LyricsPayload::Rich(rich) => Self::Rich(&rich.lines),
            LyricsPayload::Plain(_) => Self::Empty,
        }
    }

    pub(in crate::views) fn len(self) -> usize {
        match self {
            Self::Synced(lines) => lines.len(),
            Self::Rich(lines) => lines.len(),
            Self::Empty => 0,
        }
    }

    pub(in crate::views) fn is_empty(self) -> bool {
        self.len() == 0
    }

    pub(in crate::views) fn get(self, idx: usize) -> Option<Row<'a>> {
        match self {
            Self::Synced(lines) => lines.get(idx).map(|l| Row {
                start_ms: l.start_ms,
                text: &l.text,
                words: &[],
                interlude: false,
            }),
            Self::Rich(lines) => lines.get(idx).map(|l| Row {
                start_ms: l.start_ms,
                text: &l.text,
                words: &l.words,
                interlude: l.kind == LineKind::Interlude,
            }),
            Self::Empty => None,
        }
    }

    pub(in crate::views) fn start_ms(self, idx: usize) -> u64 {
        match self {
            Self::Synced(lines) => lines.get(idx).map_or(0, |l| l.start_ms),
            Self::Rich(lines) => lines.get(idx).map_or(0, |l| l.start_ms),
            Self::Empty => 0,
        }
    }

    /// Cheap O(1) identity key for layout caching (paired with `LyricsUi::payload_rev`).
    pub(in crate::views) fn identity(self) -> (u8, usize, usize, u64, u64) {
        match self {
            Self::Synced(lines) => (
                1,
                lines.as_ptr() as usize,
                lines.len(),
                lines.first().map_or(0, |l| l.start_ms),
                lines.last().map_or(0, |l| l.start_ms),
            ),
            Self::Rich(lines) => (
                2,
                lines.as_ptr() as usize,
                lines.len(),
                lines.first().map_or(0, |l| l.start_ms),
                lines.last().map_or(0, |l| l.start_ms),
            ),
            Self::Empty => (0, 0, 0, 0, 0),
        }
    }

    /// Index of the last row started at `pos_ms`, and ms until the next row starts.
    pub(in crate::views) fn active_row(self, pos_ms: u64) -> (Option<usize>, Option<u64>) {
        let next = match self {
            Self::Synced(lines) => lines.partition_point(|r| r.start_ms <= pos_ms),
            Self::Rich(lines) => lines.partition_point(|r| r.start_ms <= pos_ms),
            Self::Empty => 0,
        };
        let until = (next < self.len()).then(|| self.start_ms(next).saturating_sub(pos_ms));
        (next.checked_sub(1), until)
    }

    pub(in crate::views) fn is_all_interludes(self) -> bool {
        (0..self.len()).all(|i| {
            self.get(i)
                .is_some_and(|r| r.interlude || r.text.trim().is_empty())
        })
    }
}

/// Byte length of the part of `text` already sung at `pos_ms`, on a char boundary.
pub(in crate::views) fn sung_prefix_len(text: &str, words: &[TimedWord], pos_ms: u64) -> usize {
    let mut cursor = 0;
    for word in words {
        if word.start_ms > pos_ms {
            break;
        }
        let needle = word.text.trim();
        if needle.is_empty() {
            continue;
        }
        let Some(found) = text[cursor..].find(needle) else {
            break;
        };
        cursor += found + needle.len();
    }
    cursor
}

/// Ms until the sung prefix grows (next word start), if the row has word timing.
pub(in crate::views) fn ms_until_next_word(words: &[TimedWord], pos_ms: u64) -> Option<u64> {
    words
        .get(words.partition_point(|w| w.start_ms <= pos_ms))
        .map(|w| w.start_ms.saturating_sub(pos_ms))
}

/// Playback position (seconds) that puts lyric time `start_ms` on screen given the offset.
pub(in crate::views) fn seek_target_sec(start_ms: u64, offset_ms: i64) -> f64 {
    let ms = i128::from(start_ms) + i128::from(offset_ms);
    ms.max(0) as f64 / 1000.0
}

pub(in crate::views) const fn source_key(provider: LyricsProvider) -> Key {
    match provider {
        LyricsProvider::Lrclib => Key::LyricsSourceLrclib,
        LyricsProvider::YouTubeCaptions => Key::LyricsSourceCaptions,
        LyricsProvider::LocalFile => Key::LyricsSourceLocal,
        LyricsProvider::YouTubeMusic => Key::LyricsSourceYtm,
    }
}

/// Delay until the next timed-lyrics repaint, or `None` when paused/inactive/idle.
pub(in crate::views) fn repaint_delay_ms(
    until_next_change_ms: Option<u64>,
    playing: bool,
    window_active: bool,
) -> Option<u64> {
    (playing && window_active)
        .then_some(until_next_change_ms)
        .flatten()
        .map(|ms| ms.clamp(16, MAX_REPAINT_MS))
}

/// Scroll offset placing `row_center_y` at about one third of `view_h`.
pub(in crate::views) fn active_line_target_offset(
    row_center_y: f32,
    view_h: f32,
    max_offset: f32,
) -> f32 {
    (row_center_y - view_h * ACTIVE_LINE_ANCHOR).clamp(0.0, max_offset.max(0.0))
}

/// Smooth ease-out cubic scroll interpolation (returns `(offset_y, still_running)`).
pub(in crate::views) fn scroll_anim_offset(
    from: f32,
    to: f32,
    elapsed_secs: f64,
    reduced_motion: bool,
) -> (f32, bool) {
    if reduced_motion || elapsed_secs >= SCROLL_ANIM_SECS {
        return (to, false);
    }
    let t = (elapsed_secs.max(0.0) / SCROLL_ANIM_SECS) as f32;
    let eased = 1.0 - (1.0 - t).powi(3);
    (from + (to - from) * eased, true)
}

/// `true` when playback position jumped differently from normal elapsed time (external seek).
pub(in crate::views) fn detect_external_seek(
    prev_playback_ms: Option<u64>,
    prev_t: Option<f64>,
    playback_ms: u64,
    now_t: f64,
    playing: bool,
) -> bool {
    let Some(prev_ms) = prev_playback_ms else {
        return false;
    };
    let actual_delta = i128::from(playback_ms) - i128::from(prev_ms);
    let wall_dt_ms = prev_t.map_or(0.0, |pt| (now_t - pt).max(0.0) * 1000.0);
    let expected = if playing { wall_dt_ms as i128 } else { 0 };
    (actual_delta - expected).abs() > i128::from(SEEK_DETECT_TOLERANCE_MS)
}

/// Calm text and next-second repaint wait for an interlude row.
pub(in crate::views) fn interlude_text_and_tick(
    active: bool,
    pos_ms: u64,
    next_start_ms: Option<u64>,
    lang: ResolvedLang,
) -> (String, Option<u64>) {
    if !active {
        return ("· · ·".to_string(), None);
    }
    let Some(next_ms) = next_start_ms else {
        return ("· · ·".to_string(), None);
    };
    let rem_ms = next_ms.saturating_sub(pos_ms);
    let secs = countdown_secs(pos_ms, next_ms);
    if secs == 0 {
        return ("· · ·".to_string(), None);
    }
    let unit = txt(lang, "sn", "s");
    let tick = rem_ms.saturating_sub(secs.saturating_sub(1) * 1000).max(16);
    (format!("· · ·  {secs} {unit}"), Some(tick))
}

/// Allocation-free check for whether `payload` contains any copyable lyric text.
pub(in crate::views) fn has_copy_text(payload: &LyricsPayload) -> bool {
    match payload {
        LyricsPayload::Plain(text) => !text.trim().is_empty(),
        LyricsPayload::Synced(lines) => lines.iter().any(|l| !l.text.trim().is_empty()),
        LyricsPayload::Rich(rich) => rich
            .lines
            .iter()
            .any(|l| l.kind != LineKind::Interlude && !l.text.trim().is_empty()),
    }
}

/// Clean newline-joined lyrics text for the Copy lyrics menu action.
pub(in crate::views) fn plain_copy_text(payload: &LyricsPayload) -> Option<String> {
    let text = match payload {
        LyricsPayload::Plain(text) => text.trim().to_string(),
        LyricsPayload::Synced(lines) => lines
            .iter()
            .map(|l| l.text.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        LyricsPayload::Rich(rich) => rich
            .lines
            .iter()
            .filter(|l| l.kind != LineKind::Interlude)
            .map(|l| l.text.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    };
    (!text.is_empty()).then_some(text)
}

/// `true` when the item is a live radio stream (never fetches lyrics).
pub(in crate::views) const fn is_radio_source(item: &PlayableItem) -> bool {
    matches!(item.source, MediaSource::Radio { .. })
}

/// `true` when an error message looks like an offline / network failure.
pub(in crate::views) fn is_offline_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    [
        "offline",
        "connect",
        "dns",
        "timeout",
        "timed out",
        "network",
        "unreachable",
        "failed to lookup",
        "resolve",
        "no route",
        "socket",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

#[cfg(test)]
pub(in crate::views) fn rows(payload: &LyricsPayload) -> Vec<Row<'_>> {
    let view = TimedView::from_payload(payload);
    (0..view.len()).filter_map(|i| view.get(i)).collect()
}

#[cfg(test)]
pub(in crate::views) fn active_row(rows: &[Row<'_>], pos_ms: u64) -> (Option<usize>, Option<u64>) {
    let next = rows.partition_point(|r| r.start_ms <= pos_ms);
    let until = rows.get(next).map(|r| r.start_ms.saturating_sub(pos_ms));
    (next.checked_sub(1), until)
}
