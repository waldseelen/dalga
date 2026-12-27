//! Bounded in-memory coordinator for lyrics stale-answer dropping and `segmentMap` retiming.
//! Kept separate from `worker_lyrics.rs` so every file stays well under 400 lines.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use tokio::task::AbortHandle;
use ytm_core::lyrics::{SegmentMap, prepare_for_display};
use ytm_core::{LyricsPayload, LyricsProvider};

/// Bounded cache caps (CLAUDE.md 2.6).
pub(crate) const MAX_SEGMENT_MAPS: usize = 64;
pub(crate) const MAX_CACHED_TRACKS: usize = 32;
const MAX_ACTIVE_TASKS: usize = 8;

struct CachedTrackLyrics {
    key: String,
    duration_ms: Option<u64>,
    candidates: Vec<(LyricsProvider, LyricsPayload)>,
}

#[derive(Default)]
struct CoordinatorInner {
    active_key: Option<String>,
    generation: u64,
    active_tasks: Vec<AbortHandle>,
    segment_maps: VecDeque<(String, SegmentMap)>,
    raw_tracks: VecDeque<CachedTrackLyrics>,
}

/// Thread-safe, bounded state coordinating stale-answer dropping, task cancellation, and
/// `segmentMap` retiming.
#[derive(Default)]
pub(crate) struct LyricsCoordinator {
    inner: Mutex<CoordinatorInner>,
}

/// Raw candidates ready to be re-emitted once a `segmentMap` arrives for the active track.
pub(crate) struct RetimeBatch {
    pub(crate) req_gen: u64,
    pub(crate) duration_ms: Option<u64>,
    pub(crate) candidates: Vec<(LyricsProvider, LyricsPayload)>,
}

impl LyricsCoordinator {
    fn lock(&self) -> std::sync::MutexGuard<'_, CoordinatorInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn abort_all(tasks: &mut Vec<AbortHandle>) {
        for handle in tasks.drain(..) {
            handle.abort();
        }
    }

    pub(crate) fn begin_track(&self, key: &str, duration_ms: Option<u64>, force: bool) -> u64 {
        let mut g = self.lock();
        if g.active_key.as_deref() != Some(key) || force {
            Self::abort_all(&mut g.active_tasks);
            g.generation = g.generation.wrapping_add(1);
            g.active_key = Some(key.to_string());
        }
        if force && let Some(entry) = g.raw_tracks.iter_mut().find(|e| e.key == key) {
            entry.candidates.clear();
        }
        if let Some(dur) = duration_ms {
            Self::ensure_track_mut(&mut g.raw_tracks, key).duration_ms = Some(dur);
        }
        g.generation
    }

    /// Record that watch-next started for `video_id`; cancels stale lyrics only if the track
    /// changed. Returns the track's generation token to pass into the async task.
    pub(crate) fn note_track_if_new(&self, video_id: &str) -> u64 {
        let mut g = self.lock();
        if g.active_key.as_deref() != Some(video_id) {
            Self::abort_all(&mut g.active_tasks);
            g.generation = g.generation.wrapping_add(1);
            g.active_key = Some(video_id.to_string());
        }
        g.generation
    }

    /// Register a spawned task handle so track changes / `CancelLyrics` abort it immediately.
    pub(crate) fn track_task(&self, key: &str, req_gen: u64, handle: AbortHandle) {
        let mut g = self.lock();
        if g.active_key.as_deref() != Some(key) || g.generation != req_gen {
            handle.abort();
            return;
        }
        g.active_tasks.retain(|h| !h.is_finished());
        if g.active_tasks.len() >= MAX_ACTIVE_TASKS {
            g.active_tasks.remove(0).abort();
        }
        g.active_tasks.push(handle);
    }

    /// Cancel and abort any in-flight lyrics requests for the previous track.
    pub(crate) fn cancel_active(&self) {
        let mut g = self.lock();
        Self::abort_all(&mut g.active_tasks);
        g.generation = g.generation.wrapping_add(1);
        g.active_key = None;
    }

    pub(crate) fn is_current(&self, key: &str, req_gen: u64) -> bool {
        let g = self.lock();
        g.active_key.as_deref() == Some(key) && g.generation == req_gen
    }

    fn ensure_track_mut<'a>(
        tracks: &'a mut VecDeque<CachedTrackLyrics>,
        key: &str,
    ) -> &'a mut CachedTrackLyrics {
        if let Some(pos) = tracks.iter().position(|e| e.key == key) {
            let entry = tracks.remove(pos).expect("position valid");
            tracks.push_back(entry);
        } else {
            if tracks.len() >= MAX_CACHED_TRACKS {
                tracks.pop_front();
            }
            tracks.push_back(CachedTrackLyrics {
                key: key.to_string(),
                duration_ms: None,
                candidates: Vec::new(),
            });
        }
        tracks.back_mut().expect("pushed")
    }

    /// Store `map` (bounded) and return any already-emitted raw candidates for `video_id` when
    /// it is the currently active track so they can be re-emitted with the shift applied.
    pub(crate) fn store_segment_map(
        &self,
        video_id: &str,
        map: Option<SegmentMap>,
    ) -> Option<RetimeBatch> {
        let mut g = self.lock();
        let m = map?;
        g.segment_maps.retain(|(k, _)| k != video_id);
        if g.segment_maps.len() >= MAX_SEGMENT_MAPS {
            g.segment_maps.pop_front();
        }
        g.segment_maps.push_back((video_id.to_string(), m));
        if g.active_key.as_deref() != Some(video_id) {
            return None;
        }
        let entry = g.raw_tracks.iter().find(|e| e.key == video_id)?;
        let candidates: Vec<_> = entry
            .candidates
            .iter()
            .filter(|(p, _)| should_apply_segment_map(*p))
            .cloned()
            .collect();
        (!candidates.is_empty()).then_some(RetimeBatch {
            req_gen: g.generation,
            duration_ms: entry.duration_ms,
            candidates,
        })
    }

    /// Store a raw candidate and return its display copy (never mutating the raw payload) plus
    /// whether a plausible `segmentMap` shifted it.
    pub(crate) fn display_copy(
        &self,
        key: &str,
        provider: LyricsProvider,
        raw: &LyricsPayload,
    ) -> (LyricsPayload, bool) {
        let mut g = self.lock();
        let seg_map = g
            .segment_maps
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, m)| m.clone());
        let entry = Self::ensure_track_mut(&mut g.raw_tracks, key);
        entry.candidates.retain(|(p, _)| *p != provider);
        entry.candidates.push((provider, raw.clone()));
        let dur_ms = entry.duration_ms;
        let apply = should_apply_segment_map(provider);
        let retimed = apply
            && seg_map
                .as_ref()
                .is_some_and(|m| m.is_plausible(dur_ms) && m.has_shift());
        let shown = prepare_for_display(raw, seg_map.as_ref(), dur_ms, apply);
        (shown, retimed)
    }

    #[cfg(test)]
    pub(crate) fn raw_candidate(
        &self,
        key: &str,
        provider: LyricsProvider,
    ) -> Option<LyricsPayload> {
        let g = self.lock();
        g.raw_tracks
            .iter()
            .find(|e| e.key == key)?
            .candidates
            .iter()
            .find(|(p, _)| *p == provider)
            .map(|(_, p)| p.clone())
    }

    #[cfg(test)]
    pub(crate) fn cached_counts(&self) -> (usize, usize) {
        let g = self.lock();
        (g.segment_maps.len(), g.raw_tracks.len())
    }
}

/// Only counterpart/song sources are retimed onto a music video's timeline; manual captions from
/// the playing video and user-provided files are already aligned.
pub(crate) const fn should_apply_segment_map(provider: LyricsProvider) -> bool {
    matches!(
        provider,
        LyricsProvider::YouTubeMusic | LyricsProvider::Lrclib
    )
}

pub(crate) fn coordinator() -> &'static LyricsCoordinator {
    static COORD: OnceLock<LyricsCoordinator> = OnceLock::new();
    COORD.get_or_init(LyricsCoordinator::default)
}
