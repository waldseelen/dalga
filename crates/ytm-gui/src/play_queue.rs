use ytm_core::Track;

pub use crate::play_queue_types::{PlayQueueSnapshot, RepeatMode};

use crate::media_source::PlayableItem;
use crate::play_origin::{ListOrigin, PlayOrigin, align_origins};

#[path = "play_queue_origin.rs"]
mod origin_ops;

const MAX_RECENTLY_PLAYED: usize = 50;

/// Ordered audio playback queue with shuffle and repeat state.
///
/// Stores source-agnostic [`PlayableItem`]s (K5); the `Track`-typed API converts
/// at the boundary via `From<&Track>` so existing callers stay unchanged.
#[derive(Debug, Clone, Default)]
pub struct PlayQueue {
    tracks: Vec<PlayableItem>,
    origins: Vec<PlayOrigin>,
    original: Vec<PlayableItem>,
    original_origins: Vec<PlayOrigin>,
    current_index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    liked_video_ids: std::collections::HashSet<String>,
    recently_played: Vec<PlayableItem>,
    /// Bumped whenever a new list replaces the queue.
    generation: u64,
    /// Bumped whenever the queued songs stop being the list playback was started from: a new
    /// list, clear, radio replacing what is upcoming, a restored session, a first song added.
    list_id: u64,
}

fn into_items(tracks: Vec<Track>) -> Vec<PlayableItem> {
    tracks.iter().map(PlayableItem::from).collect()
}

impl PlayQueue {
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    #[must_use]
    pub(crate) fn list_id(&self) -> u64 {
        self.list_id
    }

    #[must_use]
    pub fn tracks(&self) -> &[PlayableItem] {
        &self.tracks
    }

    #[must_use]
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    #[must_use]
    pub fn current_track(&self) -> Option<&PlayableItem> {
        self.current_index.and_then(|idx| self.tracks.get(idx))
    }

    /// Peeks the next track that would play on EOF without mutating queue position.
    #[must_use]
    pub fn peek_next(&self) -> Option<&PlayableItem> {
        let cur = self.current_index?;
        match self.repeat {
            RepeatMode::One => self.tracks.get(cur),
            RepeatMode::All if !self.tracks.is_empty() => {
                self.tracks.get((cur + 1) % self.tracks.len())
            }
            _ => self.tracks.get(cur + 1),
        }
    }

    #[must_use]
    pub const fn is_shuffle(&self) -> bool {
        self.shuffle
    }

    #[must_use]
    pub const fn repeat_mode(&self) -> RepeatMode {
        self.repeat
    }

    #[must_use]
    pub fn recently_played(&self) -> &[PlayableItem] {
        &self.recently_played
    }

    #[must_use]
    pub fn current_art_url(&self) -> Option<String> {
        self.current_track()
            .and_then(PlayableItem::effective_thumbnail_url)
    }

    pub fn to_snapshot(&self, volume: f64) -> PlayQueueSnapshot {
        PlayQueueSnapshot {
            tracks: self.tracks.clone(),
            current_index: self.current_index,
            shuffle: self.shuffle,
            repeat: self.repeat,
            recently_played: self.recently_played.clone(),
            origins: self.origins.clone(),
            volume,
        }
    }

    pub fn restore_from_snapshot(&mut self, snap: &PlayQueueSnapshot) {
        // Not `generation`: a session restored at startup must not cancel a pending file open.
        self.list_id += 1;
        self.tracks = snap.tracks.clone();
        self.origins = align_origins(&snap.origins, self.tracks.len());
        self.original = snap.tracks.clone();
        self.original_origins = self.origins.clone();
        self.shuffle = snap.shuffle;
        self.repeat = snap.repeat;
        self.recently_played = snap.recently_played.clone();
        self.current_index = snap
            .current_index
            .filter(|_| !self.tracks.is_empty())
            .map(|idx| idx.min(self.tracks.len() - 1));
    }

    fn record_current_recent(&mut self) {
        if let Some(item) = self.current_track().cloned()
            && let Some(vid) = item.video_id()
        {
            self.recently_played.retain(|t| t.video_id() != Some(vid));
            self.recently_played.insert(0, item);
            self.recently_played.truncate(MAX_RECENTLY_PLAYED);
        }
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.cycle();
        self.repeat
    }

    #[must_use]
    pub fn is_liked(&self, video_id: &str) -> bool {
        self.liked_video_ids.contains(video_id)
    }

    pub fn set_liked(&mut self, video_id: &str, liked: bool) {
        if liked {
            self.liked_video_ids.insert(video_id.to_string());
        } else {
            self.liked_video_ids.remove(video_id);
        }
    }

    pub fn seed_liked_from_tracks(&mut self, tracks: &[Track]) {
        self.liked_video_ids
            .extend(tracks.iter().map(|t| t.video_id.clone()));
    }

    /// Replace queue with `tracks`, starting playback at `start_idx`.
    pub fn start_with(
        &mut self,
        tracks: Vec<Track>,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        self.start_with_items(into_items(tracks), start_idx, seed)
    }

    /// Replace queue with source-agnostic `items`, starting playback at `start_idx`.
    pub fn start_with_items(
        &mut self,
        items: Vec<PlayableItem>,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        self.start_with_items_from(items, ListOrigin::None, start_idx, seed)
    }

    /// Insert `item` immediately after active item (`after_current = true`) or append to end.
    fn insert_item(&mut self, item: PlayableItem, origin: PlayOrigin, after_current: bool) -> bool {
        if self.tracks.is_empty() {
            self.list_id += 1;
            self.original = vec![item.clone()];
            self.original_origins = vec![origin.clone()];
            self.tracks = vec![item];
            self.origins = vec![origin];
            self.current_index = Some(0);
            self.record_current_recent();
            return true;
        }
        if after_current {
            let idx = self
                .current_index
                .map_or(0, |i| (i + 1).min(self.tracks.len()));
            self.tracks.insert(idx, item.clone());
            self.origins.insert(idx, origin.clone());
        } else {
            self.tracks.push(item.clone());
            self.origins.push(origin.clone());
        }
        self.original.push(item);
        self.original_origins.push(origin);
        false
    }

    /// Insert `track` immediately after the currently playing item (or start if empty).
    pub fn play_next(&mut self, track: Track) -> bool {
        let origin = PlayOrigin::none_for_track(&track, 0);
        self.insert_item(PlayableItem::from(&track), origin, true)
    }

    /// Append `track` to the end of the queue. Returns `true` if queue was previously empty.
    pub fn append(&mut self, track: Track) -> bool {
        let origin = PlayOrigin::none_for_track(&track, 0);
        self.insert_item(PlayableItem::from(&track), origin, false)
    }

    /// Append a multi-source [`PlayableItem`] to the end of the queue.
    pub fn append_item(&mut self, item: PlayableItem) -> bool {
        let origin = PlayOrigin::none_for_playable(&item, 0);
        self.insert_item(item, origin, false)
    }

    /// Replace upcoming tracks (after `current_index`) with `radio_tracks`, preserving active item.
    pub fn replace_upcoming(&mut self, radio_tracks: Vec<Track>) {
        self.list_id += 1;
        let items = into_items(radio_tracks);
        let Some(cur_idx) = self.current_index else {
            let _ = self.start_with(Vec::new(), 0, 1);
            let origins = items
                .iter()
                .enumerate()
                .map(|(i, it)| PlayOrigin::none_for_playable(it, i))
                .collect::<Vec<_>>();
            self.original = items.clone();
            self.original_origins = origins.clone();
            self.tracks = items;
            self.origins = origins;
            self.current_index = (!self.tracks.is_empty()).then_some(0);
            self.record_current_recent();
            return;
        };
        let cur_vid = self
            .tracks
            .get(cur_idx)
            .and_then(PlayableItem::video_id)
            .map(str::to_string);
        self.tracks.truncate(cur_idx + 1);
        self.origins.truncate(cur_idx + 1);
        for (i, item) in items
            .into_iter()
            .filter(|t| t.video_id() != cur_vid.as_deref())
            .enumerate()
        {
            self.origins.push(PlayOrigin::none_for_playable(&item, i));
            self.tracks.push(item);
        }
        self.original = self.tracks.clone();
        self.original_origins = self.origins.clone();
    }

    /// Advance to the next track according to `repeat` mode.
    pub fn advance(&mut self) -> Option<&PlayableItem> {
        let cur = self.current_index?;
        if self.tracks.is_empty() {
            self.current_index = None;
            return None;
        }
        let next = match self.repeat {
            RepeatMode::One => cur,
            RepeatMode::All => (cur + 1) % self.tracks.len(),
            RepeatMode::Off if cur + 1 < self.tracks.len() => cur + 1,
            RepeatMode::Off => return None,
        };
        self.current_index = Some(next);
        self.record_current_recent();
        self.tracks.get(next)
    }

    /// Move to previous track (wrapping when `RepeatMode::All` is active).
    pub fn previous(&mut self) -> Option<&PlayableItem> {
        let cur = self.current_index?;
        if self.tracks.is_empty() {
            return None;
        }
        let prev = if cur > 0 {
            cur - 1
        } else if self.repeat == RepeatMode::All {
            self.tracks.len() - 1
        } else {
            0
        };
        self.current_index = Some(prev);
        self.record_current_recent();
        self.tracks.get(prev)
    }

    /// Jump directly to queue position `idx`.
    pub fn jump_to(&mut self, idx: usize) -> Option<&PlayableItem> {
        if idx < self.tracks.len() {
            self.current_index = Some(idx);
            self.record_current_recent();
            self.tracks.get(idx)
        } else {
            None
        }
    }

    /// Move queue item at `from` to `to`, keeping `current_index` pointing at the active track.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let item = self.tracks.remove(from);
        let origin = self.origins.remove(from);
        self.tracks.insert(to, item);
        self.origins.insert(to, origin);
        self.current_index = self.current_index.map(|cur| match cur {
            c if c == from => to,
            c if from < c && c <= to => c - 1,
            c if to <= c && c < from => c + 1,
            c => c,
        });
    }

    /// Remove item at `idx`, adjusting `current_index` cleanly.
    pub fn remove(&mut self, idx: usize) {
        if idx >= self.tracks.len() {
            return;
        }
        self.tracks.remove(idx);
        self.origins.remove(idx);
        self.current_index = if self.tracks.is_empty() {
            None
        } else {
            self.current_index.map(|cur| {
                if idx < cur {
                    cur - 1
                } else {
                    cur.min(self.tracks.len() - 1)
                }
            })
        };
    }

    /// Clear all queued tracks and stop selection.
    pub fn clear(&mut self) {
        self.list_id += 1;
        self.tracks.clear();
        self.origins.clear();
        self.original.clear();
        self.original_origins.clear();
        self.current_index = None;
    }

    pub fn toggle_shuffle(&mut self, seed: u64) {
        let cur_origin = self.current_origin().cloned();
        let cur_video = self
            .current_track()
            .and_then(PlayableItem::video_id)
            .map(str::to_string);
        self.shuffle = !self.shuffle;
        if self.tracks.is_empty() {
            return;
        }
        if self.shuffle {
            self.original = self.tracks.clone();
            self.original_origins = self.origins.clone();
            let anchor = self.current_index.unwrap_or(0).min(self.original.len() - 1);
            self.apply_shuffle_keeping(anchor, seed);
        } else if !self.original.is_empty() {
            self.tracks = self.original.clone();
            self.origins = self.original_origins.clone();
            self.current_index =
                self.restore_unshuffled_index(cur_origin.as_ref(), cur_video.as_deref());
        }
    }
}

#[cfg(test)]
#[path = "play_queue_tests.rs"]
mod tests;
