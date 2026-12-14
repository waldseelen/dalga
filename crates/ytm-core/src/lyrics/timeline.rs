//! Playback-time maths for the lyrics view: per-track offset and binary-search lookup of the
//! active line / word. Pure and allocation-free so it can run every frame.

use super::model::{RichLine, TimedWord};

/// Manual offsets offered by the toolbar, in ms (`Reset` sets 0).
pub const OFFSET_STEPS_MS: [i64; 4] = [-500, -100, 100, 500];

/// Lyric-timeline position for a playback position. A positive `offset_ms` delays the lyrics
/// (lines show later), a negative one makes them show earlier. Never underflows.
#[must_use]
pub fn lyric_position_ms(playback_ms: u64, offset_ms: i64) -> u64 {
    let shifted = i128::from(playback_ms) - i128::from(offset_ms);
    u64::try_from(shifted.max(0)).unwrap_or(u64::MAX)
}

/// New offset after one toolbar press, clamped to +/-`max_ms`.
#[must_use]
pub fn step_offset(current_ms: i64, delta_ms: i64, max_ms: i64) -> i64 {
    current_ms.saturating_add(delta_ms).clamp(-max_ms, max_ms)
}

/// Index of the last line that has started at `pos_ms` (`lines` sorted by `start_ms`). Lines
/// stay "active" until the next one starts, so short silences never blank the highlight.
#[must_use]
pub fn active_line_index(lines: &[RichLine], pos_ms: u64) -> Option<usize> {
    lines
        .partition_point(|l| l.start_ms <= pos_ms)
        .checked_sub(1)
}

/// Index of the word being sung at `pos_ms` inside a line (the last word started).
#[must_use]
pub fn active_word_index(words: &[TimedWord], pos_ms: u64) -> Option<usize> {
    words
        .partition_point(|w| w.start_ms <= pos_ms)
        .checked_sub(1)
}

/// Progress through word `idx` in `0.0..=1.0` (1.0 once it has ended).
#[must_use]
pub fn word_progress(words: &[TimedWord], idx: usize, pos_ms: u64) -> f32 {
    let Some(w) = words.get(idx) else { return 0.0 };
    if pos_ms >= w.end_ms {
        return 1.0;
    }
    let span = w.end_ms.saturating_sub(w.start_ms).max(1);
    (pos_ms.saturating_sub(w.start_ms) as f32 / span as f32).clamp(0.0, 1.0)
}

/// Whole seconds left until `next_start_ms` (rounded up), for the interlude countdown.
#[must_use]
pub fn countdown_secs(pos_ms: u64, next_start_ms: u64) -> u64 {
    next_start_ms.saturating_sub(pos_ms).div_ceil(1000)
}

/// Ms until the displayed line / word could change, or `None` when nothing is scheduled (the
/// caller uses this to bound `request_repaint_after`).
#[must_use]
pub fn ms_until_change(lines: &[RichLine], pos_ms: u64) -> Option<u64> {
    let next_line = lines
        .get(lines.partition_point(|l| l.start_ms <= pos_ms))
        .map(|l| l.start_ms);
    let next_word = active_line_index(lines, pos_ms).and_then(|i| {
        let words = &lines[i].words;
        words
            .get(words.partition_point(|w| w.start_ms <= pos_ms))
            .map(|w| w.start_ms)
    });
    [next_line, next_word]
        .into_iter()
        .flatten()
        .min()
        .map(|t| t.saturating_sub(pos_ms))
}
