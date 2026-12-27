//! Origin-preserving queue helpers and shuffle/move alignment for [`PlayQueue`].

use ytm_core::Track;

use super::{PlayQueue, into_items};
use crate::media_source::PlayableItem;
use crate::play_origin::{ListOrigin, PlayOrigin, origins_for_items, origins_for_tracks};

impl PlayQueue {
    /// Per-entry origins parallel to [`Self::tracks`].
    #[must_use]
    pub fn origins(&self) -> &[PlayOrigin] {
        &self.origins
    }

    /// Origin of the currently selected queue entry, if any.
    #[must_use]
    pub fn current_origin(&self) -> Option<&PlayOrigin> {
        self.current_index.and_then(|idx| self.origins.get(idx))
    }

    /// Origin of queue entry at `idx`, if in bounds.
    #[must_use]
    pub fn origin_at(&self, idx: usize) -> Option<&PlayOrigin> {
        self.origins.get(idx)
    }

    /// Replace queue with `tracks` played from `origin`, starting at `start_idx`.
    pub fn start_with_from(
        &mut self,
        tracks: Vec<Track>,
        origin: ListOrigin,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        let origins = origins_for_tracks(&tracks, &origin);
        self.start_with_items_and_origins(into_items(tracks), origins, start_idx, seed)
    }

    /// Replace queue with `tracks` paired with per-entry `origins`, starting at `start_idx`.
    pub fn start_with_tracks_and_origins(
        &mut self,
        tracks: Vec<Track>,
        origins: Vec<PlayOrigin>,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        let items = into_items(tracks);
        debug_assert_eq!(items.len(), origins.len());
        let aligned = crate::play_origin::align_origins(&origins, items.len());
        self.start_with_items_and_origins(items, aligned, start_idx, seed)
    }

    /// Replace queue with source-agnostic `items` played from `origin`, starting at `start_idx`.
    pub fn start_with_items_from(
        &mut self,
        items: Vec<PlayableItem>,
        origin: ListOrigin,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        let origins = origins_for_items(&items, &origin);
        self.start_with_items_and_origins(items, origins, start_idx, seed)
    }

    /// Insert `track` with `origin` immediately after the currently playing item.
    pub fn play_next_from(&mut self, track: Track, origin: PlayOrigin) -> bool {
        self.insert_item(PlayableItem::from(&track), origin, true)
    }

    /// Append `track` with `origin` to the end of the queue.
    pub fn append_from(&mut self, track: Track, origin: PlayOrigin) -> bool {
        self.insert_item(PlayableItem::from(&track), origin, false)
    }

    /// Append a multi-source item with `origin` to the end of the queue.
    pub fn append_item_from(&mut self, item: PlayableItem, origin: PlayOrigin) -> bool {
        self.insert_item(item, origin, false)
    }

    pub(super) fn start_with_items_and_origins(
        &mut self,
        items: Vec<PlayableItem>,
        origins: Vec<PlayOrigin>,
        start_idx: usize,
        seed: u64,
    ) -> Option<&PlayableItem> {
        self.generation = self.generation.wrapping_add(1);
        self.list_id += 1;
        self.original = items;
        self.original_origins = origins;
        if self.original.is_empty() {
            self.tracks.clear();
            self.origins.clear();
            self.current_index = None;
            return None;
        }
        let clamped = start_idx.min(self.original.len() - 1);
        if self.shuffle {
            self.apply_shuffle_keeping(clamped, seed);
        } else {
            self.tracks = self.original.clone();
            self.origins = self.original_origins.clone();
            self.current_index = Some(clamped);
        }
        self.record_current_recent();
        self.current_track()
    }

    pub(super) fn apply_shuffle_keeping(&mut self, anchor_orig_idx: usize, seed: u64) {
        let mut rest_idx: Vec<usize> = (0..self.original.len())
            .filter(|&i| i != anchor_orig_idx)
            .collect();
        let mut state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        for i in (1..rest_idx.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            rest_idx.swap(i, (state as usize) % (i + 1));
        }
        let mut tracks = Vec::with_capacity(self.original.len());
        let mut origins = Vec::with_capacity(self.original.len());
        tracks.push(self.original[anchor_orig_idx].clone());
        origins.push(self.original_origins[anchor_orig_idx].clone());
        for i in rest_idx {
            tracks.push(self.original[i].clone());
            origins.push(self.original_origins[i].clone());
        }
        self.tracks = tracks;
        self.origins = origins;
        self.current_index = Some(0);
    }

    pub(super) fn restore_unshuffled_index(
        &self,
        cur_origin: Option<&PlayOrigin>,
        cur_video: Option<&str>,
    ) -> Option<usize> {
        if let Some(origin) = cur_origin
            && !origin.list.is_none()
            && let Some(pos) = self.origins.iter().position(|o| o == origin)
        {
            return Some(pos);
        }
        if let Some(origin) = cur_origin
            && let Some(svid) = origin.entry.set_video_id.as_deref()
            && let Some(pos) = self
                .origins
                .iter()
                .position(|o| o.entry.set_video_id.as_deref() == Some(svid))
        {
            return Some(pos);
        }
        cur_video
            .and_then(|v| self.tracks.iter().position(|t| t.video_id() == Some(v)))
            .or(Some(0))
    }
}
