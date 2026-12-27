//! Per-track UI state and candidate selection for the V2 lyrics panel.

use ytm_core::lyrics::selection::payload_quality;
use ytm_core::{LyricsPayload, LyricsProvider};

#[path = "lyrics_model_math.rs"]
mod math;

pub(in crate::views) use math::{
    Row, TimedView, active_line_target_offset, detect_external_seek, has_copy_text,
    interlude_text_and_tick, is_offline_error, is_radio_source, ms_until_next_word,
    plain_copy_text, repaint_delay_ms, scroll_anim_offset, seek_target_sec, source_key,
    sung_prefix_len,
};
#[cfg(test)]
pub(in crate::views) use math::{active_row, rows};

/// Animation and scroll-tracking state owned by [`LyricsUi`].
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ScrollState {
    pub(super) offset_y: Option<f32>,
    pub(super) anim_from_y: f32,
    pub(super) anim_target_y: f32,
    pub(super) anim_start_t: f64,
    pub(super) anim_active: bool,
    pub(super) last_max_offset: f32,
    pub(super) last_layout_key: Option<(i32, i32, i32, i32)>,
    pub(super) last_playback_ms: Option<u64>,
    pub(super) last_frame_t: Option<f64>,
}

impl ScrollState {
    pub(super) const fn stop_anim(&mut self) {
        self.anim_active = false;
    }

    pub(super) fn start_or_snap(&mut self, target_y: f32, now_t: f64, reduced_motion: bool) -> f32 {
        let current = self.offset_y.unwrap_or(target_y);
        if reduced_motion || (target_y - current).abs() <= 1.0 {
            self.offset_y = Some(target_y);
            self.anim_from_y = target_y;
            self.anim_target_y = target_y;
            self.anim_active = false;
            return target_y;
        }
        if self.anim_active && (self.anim_target_y - target_y).abs() <= 1.0 {
            let (y, running) = scroll_anim_offset(
                self.anim_from_y,
                self.anim_target_y,
                now_t - self.anim_start_t,
                false,
            );
            self.offset_y = Some(y);
            self.anim_active = running;
            return y;
        }
        self.anim_from_y = current;
        self.anim_target_y = target_y;
        self.anim_start_t = now_t;
        self.anim_active = true;
        current
    }

    pub(super) fn tick(&mut self, now_t: f64, reduced_motion: bool) -> Option<f32> {
        if !self.anim_active {
            return None;
        }
        let (y, running) = scroll_anim_offset(
            self.anim_from_y,
            self.anim_target_y,
            now_t - self.anim_start_t,
            reduced_motion,
        );
        self.offset_y = Some(y);
        self.anim_active = running;
        Some(y)
    }
}

/// Per-track UI state of the lyrics panel.
#[derive(Debug, Default)]
pub struct LyricsUi {
    pub(super) video_id: Option<String>,
    pub(crate) offset_ms: i64,
    pub(super) account_free_requested: bool,
    pub(super) ytm_requested: bool,
    pub(super) force_lookup: bool,
    pub(super) scroll_paused: bool,
    pub(super) last_active: Option<usize>,
    /// Bumped whenever the displayed payload changes so layout caches stay exact.
    pub(super) payload_rev: u64,
    /// One payload per source that answered for this track (at most one per provider).
    pub(super) candidates: Vec<(LyricsProvider, LyricsPayload)>,
    /// Every source that has returned an answer (found, empty, or error) for this track.
    pub(super) tried: Vec<LyricsProvider>,
    /// Source the user pinned for this track; `None` = automatic.
    pub(super) pin: Option<LyricsProvider>,
    pub(super) scroll: ScrollState,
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

    /// Seed an already-loaded payload (used by `bench_scenes` and headless tests).
    pub(crate) fn seed_loaded(
        &mut self,
        video_id: &str,
        provider: LyricsProvider,
        payload: LyricsPayload,
    ) {
        self.reset_for(Some(video_id));
        self.account_free_requested = true;
        self.ytm_requested = true;
        self.offer(provider, payload);
    }

    pub(super) fn reset_for(&mut self, video_id: Option<&str>) {
        let next_rev = self.payload_rev.wrapping_add(1);
        *self = Self {
            video_id: video_id.map(str::to_string),
            payload_rev: next_rev,
            ..Self::default()
        };
    }

    pub(crate) const fn on_scroll(&mut self, event: ScrollEvent) {
        match event {
            ScrollEvent::UserScrolled => {
                self.scroll_paused = true;
                self.scroll.stop_anim();
            }
            ScrollEvent::Resume => {
                self.scroll_paused = false;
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

    pub(super) fn record_tried(&mut self, provider: LyricsProvider) {
        if !self.tried.contains(&provider) {
            self.tried.push(provider);
        }
    }

    /// Record a source's answer, replacing an earlier answer from the same source.
    pub(super) fn offer(&mut self, provider: LyricsProvider, payload: LyricsPayload) {
        self.record_tried(provider);
        self.candidates.retain(|(p, _)| *p != provider);
        self.candidates.push((provider, payload));
    }

    /// Automatic order, best first: a user file always wins, then timing quality, then rank.
    pub(super) fn ordered(&self) -> Vec<&(LyricsProvider, LyricsPayload)> {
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

    #[cfg(test)]
    pub(super) fn can_cycle(&self) -> bool {
        self.candidates.len() > 1
    }

    #[cfg(test)]
    pub(super) fn next_pin(&self) -> Option<LyricsProvider> {
        let available: Vec<LyricsProvider> = self.ordered().iter().map(|(p, _)| *p).collect();
        ytm_core::cycle_pin(self.pin, self.selected().map(|(p, _)| *p), &available)
    }

    /// Providers that were tried or requested when reporting "no lyrics found".
    pub(super) fn tried_providers(&self) -> Vec<LyricsProvider> {
        let mut list = self.tried.clone();
        if self.account_free_requested {
            for p in [LyricsProvider::LocalFile, LyricsProvider::Lrclib] {
                if !list.contains(&p) {
                    list.push(p);
                }
            }
        }
        if self.ytm_requested && !list.contains(&LyricsProvider::YouTubeMusic) {
            list.push(LyricsProvider::YouTubeMusic);
        }
        list
    }
}
