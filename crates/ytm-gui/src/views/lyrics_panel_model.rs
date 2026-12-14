//! Pure state and row maths of the lyrics panel (no egui).

use ytm_core::lyrics::selection::payload_quality;
use ytm_core::{LineKind, LyricsPayload, LyricsProvider, TimedWord, cycle_pin};

use crate::i18n::Key;

/// Per-track UI state of the lyrics panel.
#[derive(Debug, Default)]
pub struct LyricsUi {
    /// Track this state belongs to; a different current track resets everything.
    pub(super) video_id: Option<String>,
    pub(crate) offset_ms: i64,
    pub(super) account_free_requested: bool,
    pub(super) ytm_requested: bool,
    /// Next account-free request asks LRCLIB even when synced lyrics are cached (Reload).
    pub(super) force_lookup: bool,
    pub(super) scroll_paused: bool,
    pub(super) last_active: Option<usize>,
    /// One payload per source that answered for this track (at most one per provider).
    pub(super) candidates: Vec<(LyricsProvider, LyricsPayload)>,
    /// Source the user pinned for this track; `None` = automatic.
    pub(super) pin: Option<LyricsProvider>,
}

/// What happened to the lyrics scroll position this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollEvent {
    UserScrolled,
    Resume,
}

impl LyricsUi {
    /// Preview harness only: state for a track whose lyrics are already seeded (no requests).
    #[cfg(feature = "screenshot-harness")]
    pub(crate) fn preloaded(video_id: &str) -> Self {
        Self {
            video_id: Some(video_id.to_string()),
            account_free_requested: true,
            ytm_requested: true,
            ..Self::default()
        }
    }

    pub(super) fn reset_for(&mut self, video_id: Option<&str>) {
        *self = Self {
            video_id: video_id.map(str::to_string),
            ..Self::default()
        };
    }

    pub(crate) const fn on_scroll(&mut self, event: ScrollEvent) {
        match event {
            ScrollEvent::UserScrolled => self.scroll_paused = true,
            ScrollEvent::Resume => {
                self.scroll_paused = false;
                // Forces one scroll-to-active on the next frame.
                self.last_active = None;
            }
        }
    }

    /// `true` when the active line changed and auto-scroll should follow it.
    pub(super) const fn should_follow(&self, active: Option<usize>) -> bool {
        !self.scroll_paused
            && active.is_some()
            && !matches!((self.last_active, active), (Some(a), Some(b)) if a == b)
    }

    /// Record a source's answer, replacing an earlier answer from the same source.
    pub(super) fn offer(&mut self, provider: LyricsProvider, payload: LyricsPayload) {
        self.candidates.retain(|(p, _)| *p != provider);
        self.candidates.push((provider, payload));
    }

    /// Automatic order, best first: a user file always wins, then timing quality, then rank.
    fn ordered(&self) -> Vec<&(LyricsProvider, LyricsPayload)> {
        let mut all: Vec<_> = self.candidates.iter().collect();
        all.sort_by_key(|(p, payload)| {
            std::cmp::Reverse((
                *p == LyricsProvider::LocalFile,
                payload_quality(payload),
                p.rank(),
            ))
        });
        all
    }

    /// What to display: the pinned source when it answered, otherwise the automatic best.
    pub(super) fn selected(&self) -> Option<&(LyricsProvider, LyricsPayload)> {
        let ordered = self.ordered();
        self.pin
            .and_then(|pin| ordered.iter().find(|(p, _)| *p == pin).copied())
            .or_else(|| ordered.first().copied())
    }

    /// `true` when more than one source answered (the cycler has somewhere to go).
    pub(super) fn can_cycle(&self) -> bool {
        self.candidates.len() > 1
    }

    /// Pin after one press of the source cycler (`Auto -> next best -> ... -> Auto`).
    pub(super) fn next_pin(&self) -> Option<LyricsProvider> {
        let available: Vec<LyricsProvider> = self.ordered().iter().map(|(p, _)| *p).collect();
        cycle_pin(self.pin, self.selected().map(|(p, _)| *p), &available)
    }
}

/// One renderable row, borrowed from either timed payload shape.
pub(super) struct Row<'a> {
    pub(super) start_ms: u64,
    pub(super) text: &'a str,
    pub(super) words: &'a [TimedWord],
    pub(super) interlude: bool,
}

pub(super) fn rows(payload: &LyricsPayload) -> Vec<Row<'_>> {
    match payload {
        LyricsPayload::Synced(lines) => lines
            .iter()
            .map(|l| Row {
                start_ms: l.start_ms,
                text: &l.text,
                words: &[],
                interlude: false,
            })
            .collect(),
        LyricsPayload::Rich(rich) => rich
            .lines
            .iter()
            .map(|l| Row {
                start_ms: l.start_ms,
                text: &l.text,
                words: &l.words,
                interlude: l.kind == LineKind::Interlude,
            })
            .collect(),
        LyricsPayload::Plain(_) => Vec::new(),
    }
}

/// Index of the last row that has started at `pos_ms`, and ms until the next row starts.
pub(super) fn active_row(rows: &[Row<'_>], pos_ms: u64) -> (Option<usize>, Option<u64>) {
    let next = rows.partition_point(|r| r.start_ms <= pos_ms);
    let until = rows.get(next).map(|r| r.start_ms.saturating_sub(pos_ms));
    (next.checked_sub(1), until)
}

/// Byte length of the part of `text` already sung at `pos_ms`, on a char boundary. Words are
/// located in `text` in order, so provider whitespace differences never shift the split; a word
/// that cannot be found ends the sweep where it stands.
pub(super) fn sung_prefix_len(text: &str, words: &[TimedWord], pos_ms: u64) -> usize {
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
pub(super) fn ms_until_next_word(words: &[TimedWord], pos_ms: u64) -> Option<u64> {
    words
        .get(words.partition_point(|w| w.start_ms <= pos_ms))
        .map(|w| w.start_ms.saturating_sub(pos_ms))
}

/// Playback position (seconds) that puts lyric time `start_ms` on screen given the offset.
pub(super) fn seek_target_sec(start_ms: u64, offset_ms: i64) -> f64 {
    let ms = i128::from(start_ms) + i128::from(offset_ms);
    ms.max(0) as f64 / 1000.0
}

pub(super) const fn source_key(provider: LyricsProvider) -> Key {
    match provider {
        LyricsProvider::Lrclib => Key::LyricsSourceLrclib,
        LyricsProvider::YouTubeCaptions => Key::LyricsSourceCaptions,
        LyricsProvider::LocalFile => Key::LyricsSourceLocal,
        LyricsProvider::YouTubeMusic => Key::LyricsSourceYtm,
    }
}

/// Longest wait between repaints while a timed line is pending (matches the playback tick).
const MAX_REPAINT_MS: u64 = 500;

/// Delay until the next timed-lyrics repaint, or `None` when no repaint should be scheduled:
/// nothing pending, playback not running, or the window is minimized / in the background (the
/// frame loop's own >= 1500 ms background tick still catches up the highlight).
pub(super) fn repaint_delay_ms(
    until_next_change_ms: Option<u64>,
    playing: bool,
    window_active: bool,
) -> Option<u64> {
    (playing && window_active)
        .then_some(until_next_change_ms)
        .flatten()
        .map(|ms| ms.clamp(16, MAX_REPAINT_MS))
}
