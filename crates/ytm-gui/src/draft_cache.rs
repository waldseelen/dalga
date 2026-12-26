use std::collections::HashMap;
use std::sync::Arc;

use ytm_core::Playlist;

use crate::state::DraftRevision;
use crate::sync_queue::SyncQueue;

#[derive(Debug, Clone)]
struct CachedDraft {
    revision: DraftRevision,
    playlist: Arc<Playlist>,
}

/// Frame-memoized cache of projected working-copy playlists keyed by `(playlist_id, DraftRevision)`.
#[derive(Debug, Clone, Default)]
pub struct DraftCache {
    entries: HashMap<String, CachedDraft>,
    /// First pages of playlists still loading. Kept apart from `playlist_cache`, whose entries
    /// are treated as complete by edits, sorting, export and shuffle.
    previews: HashMap<String, Preview>,
}

#[derive(Debug, Clone)]
pub(crate) struct Preview {
    pub(crate) playlist: Arc<Playlist>,
    /// [`PlayQueue::list_id`](crate::play_queue::PlayQueue) of the queue started from this page;
    /// the rest of the list is appended while the queue still is that one.
    pub(crate) queue_list: Option<u64>,
}

const MAX_PREVIEWS: usize = 4;

impl DraftCache {
    /// Returns an already-cached draft if its stored `DraftRevision` matches `revision`.
    #[must_use]
    pub fn get(&self, playlist_id: &str, revision: DraftRevision) -> Option<Arc<Playlist>> {
        self.entries
            .get(playlist_id)
            .filter(|entry| entry.revision == revision)
            .map(|entry| Arc::clone(&entry.playlist))
    }

    /// Returns a memoized working draft for `playlist_id`, recomputing only on revision mismatch.
    pub fn get_or_compute(
        &mut self,
        playlist_id: &str,
        sync_queue: &SyncQueue,
        base_cache: &HashMap<String, Playlist>,
    ) -> Option<Arc<Playlist>> {
        let rev = sync_queue.revision();
        if let Some(hit) = self.get(playlist_id, rev) {
            return Some(hit);
        }
        let Some(projected) = sync_queue.working_playlist(playlist_id, base_cache) else {
            self.entries.remove(playlist_id);
            return None;
        };
        let arc = Arc::new(projected);
        self.entries.insert(
            playlist_id.to_string(),
            CachedDraft {
                revision: rev,
                playlist: Arc::clone(&arc),
            },
        );
        Some(arc)
    }

    /// Returns the memoized draft track count for `playlist_id` without cloning `Playlist`.
    pub fn track_count(
        &mut self,
        playlist_id: &str,
        sync_queue: &SyncQueue,
        base_cache: &HashMap<String, Playlist>,
    ) -> Option<usize> {
        self.get_or_compute(playlist_id, sync_queue, base_cache)
            .map(|pl| pl.tracks.len())
    }

    /// Invalidates a single playlist entry when its underlying `playlist_cache` payload refreshes.
    pub fn invalidate_playlist(&mut self, playlist_id: &str) {
        self.entries.remove(playlist_id);
    }

    pub(crate) fn set_preview(&mut self, playlist_id: String, playlist: Playlist) {
        // A page that was played is what the queue holds: a repeat of it changes nothing.
        if self
            .preview(&playlist_id)
            .is_some_and(|p| p.queue_list.is_some())
        {
            return;
        }
        if self.previews.len() >= MAX_PREVIEWS {
            // Keep only the latest one played from, whose remaining tracks may still be due.
            let playing = self.previews.values().filter_map(|p| p.queue_list).max();
            self.previews
                .retain(|_, p| p.queue_list.is_some() && p.queue_list == playing);
        }
        let preview = Preview {
            playlist: Arc::new(playlist),
            queue_list: None,
        };
        self.previews.insert(playlist_id, preview);
    }

    pub(crate) fn preview(&self, playlist_id: &str) -> Option<&Preview> {
        self.previews.get(playlist_id)
    }

    pub(crate) fn preview_played(&mut self, playlist_id: &str, queue_list: u64) {
        if let Some(preview) = self.previews.get_mut(playlist_id) {
            preview.queue_list = Some(queue_list);
        }
    }

    pub(crate) fn take_preview(&mut self, playlist_id: &str) -> Option<Preview> {
        self.previews.remove(playlist_id)
    }

    /// Clears all memoized drafts (e.g., on full library/cache hydration).
    pub fn invalidate_all(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use ytm_core::{PlaylistPrivacy, Track};

    use super::*;
    use crate::sync_queue::StagedOp;

    fn mk_playlist(id: &str, title: &str) -> Playlist {
        Playlist {
            id: id.to_string(),
            title: title.to_string(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 0,
            tracks: Vec::<Track>::new(),
        }
    }

    #[test]
    fn draft_cache_returns_identical_arc_and_invalidates_on_revision_bump() {
        let mut base = HashMap::new();
        base.insert("PL1".to_string(), mk_playlist("PL1", "Initial"));

        let mut queue = SyncQueue::default();
        let mut cache = DraftCache::default();

        let first = cache
            .get_or_compute("PL1", &queue, &base)
            .expect("first draft");
        let second = cache
            .get("PL1", queue.revision())
            .expect("direct revision hit");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(cache.track_count("PL1", &queue, &base), Some(0));

        let old_rev = queue.revision();
        queue.push(StagedOp::UpdatePlaylistMeta {
            playlist_id: "PL1".to_string(),
            playlist_title: "Initial".to_string(),
            title: Some("Renamed".to_string()),
            description: None,
            privacy: None,
        });
        assert_ne!(queue.revision(), old_rev);
        assert!(cache.get("PL1", queue.revision()).is_none());

        let updated = cache
            .get_or_compute("PL1", &queue, &base)
            .expect("recomputed draft");
        assert!(!Arc::ptr_eq(&first, &updated));
        assert_eq!(updated.title, "Renamed");
        assert!(cache.get("PL1", old_rev).is_none());

        cache.invalidate_playlist("PL1");
        assert!(cache.get("PL1", queue.revision()).is_none());
    }

    #[test]
    fn the_preview_being_played_survives_newer_pages() {
        let mut cache = DraftCache::default();
        cache.set_preview("PLAYED".into(), mk_playlist("PLAYED", "p"));
        cache.preview_played("PLAYED", 3);
        for i in 0..MAX_PREVIEWS + 1 {
            cache.set_preview(format!("PL{i}"), mk_playlist("x", "x"));
        }
        assert!(
            cache.preview("PLAYED").is_some(),
            "its rest must still be added"
        );
        assert!(cache.previews.len() <= MAX_PREVIEWS);
        // A second first page must not forget that the queue came from the first one.
        cache.set_preview("PLAYED".into(), mk_playlist("PLAYED", "again"));
        let kept = cache.preview("PLAYED").and_then(|p| p.queue_list);
        assert_eq!(kept, Some(3));
    }
}
