use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use ytm_store::{LocalPlaylist, LocalTrack};

/// Sub-views inside the Local Library workspace (Task 28.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalSubView {
    #[default]
    Songs,
    Albums,
    Artists,
    Playlists,
    Favorites,
}

/// UI state for the Local Library workspace (K4).
#[derive(Default)]
pub struct LocalLibraryState {
    pub tracks: Arc<[LocalTrack]>,
    pub playlists: Vec<LocalPlaylist>,
    pub sub_view: LocalSubView,
    pub filter: String,
    pub new_folder_input: String,
    pub new_playlist_name: String,
    pub export_path: String,
    pub scanning: bool,
    pub last_report: Option<String>,
    pub loaded_once: bool,
    /// Albums view rows, kept between frames.
    pub album_rows: AlbumRows,
    /// Drag-and-drop walk waiting for the worker.
    pub drops: PendingDrop,
}

/// The newest dropped-path walk, and the queue generation it was requested against.
#[derive(Debug, Default)]
pub struct PendingDrop {
    seq: u64,
    queue_generation: Option<u64>,
}

impl PendingDrop {
    /// Register a new drop, superseding any earlier one; returns its sequence number.
    pub fn begin(&mut self, queue_generation: u64) -> u64 {
        self.seq = self.seq.wrapping_add(1);
        self.queue_generation = Some(queue_generation);
        self.seq
    }

    /// True when answer `seq` is still wanted: newest drop, and no other list was started since.
    pub fn accept(&mut self, seq: u64, queue_generation: u64) -> bool {
        seq == self.seq && self.queue_generation.take() == Some(queue_generation)
    }
}

/// One Albums view row; `tracks` indexes into the library it was built from.
#[derive(Debug)]
pub struct AlbumRow {
    pub album: String,
    pub artist: String,
    pub tracks: Vec<usize>,
}

/// Albums view rows, rebuilt only when the library slice is replaced.
#[derive(Debug, Default)]
pub struct AlbumRows {
    /// Weak, so an old library is not kept alive; it also pins the address against reuse.
    library: Option<Weak<[LocalTrack]>>,
    rows: Vec<AlbumRow>,
}

impl AlbumRows {
    pub fn rows(&mut self, library: &Arc<[LocalTrack]>) -> &[AlbumRow] {
        let current = self
            .library
            .as_ref()
            .is_some_and(|w| Weak::ptr_eq(w, &Arc::downgrade(library)));
        if !current {
            let mut map: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
            for (i, t) in library.iter().enumerate() {
                map.entry((&t.album, &t.artist)).or_default().push(i);
            }
            self.rows = map
                .into_iter()
                .map(|((album, artist), tracks)| AlbumRow {
                    album: album.to_string(),
                    artist: artist.to_string(),
                    tracks,
                })
                .collect();
            self.library = Some(Arc::downgrade(library));
        }
        &self.rows
    }
}

/// Zero-network local track search used by both the Local view and the global search dropdown (Task 28.3).
#[must_use]
pub fn search_local_cached<'a>(
    tracks: &'a [LocalTrack],
    query: &str,
    limit: usize,
) -> Vec<&'a LocalTrack> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return tracks.iter().take(limit).collect();
    }
    tracks
        .iter()
        .filter(|t| {
            t.title.to_ascii_lowercase().contains(&q)
                || t.artist.to_ascii_lowercase().contains(&q)
                || t.album.to_ascii_lowercase().contains(&q)
        })
        .take(limit)
        .collect()
}

/// Group local tracks by artist for the Artists view.
#[must_use]
pub fn group_by_artist<'a>(tracks: &'a [LocalTrack]) -> BTreeMap<String, Vec<&'a LocalTrack>> {
    let mut map: BTreeMap<String, Vec<&'a LocalTrack>> = BTreeMap::new();
    for t in tracks {
        map.entry(t.artist.clone()).or_default().push(t);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(title: &str, artist: &str, album: &str) -> LocalTrack {
        LocalTrack {
            path: format!("/music/{title}.flac"),
            mtime: 100,
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            duration_sec: Some(200),
            track_number: Some(1),
            cover_path: None,
        }
    }

    #[test]
    fn album_rows_group_by_album_and_artist_and_follow_the_library() {
        let mut cache = AlbumRows::default();
        let first: Arc<[LocalTrack]> = vec![
            mk("b", "X", "Two"),
            mk("a", "X", "One"),
            mk("c", "X", "Two"),
        ]
        .into();
        let rows = cache.rows(&first);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].album.as_str(), &rows[0].tracks), ("One", &vec![1]));
        assert_eq!(
            (rows[1].album.as_str(), &rows[1].tracks),
            ("Two", &vec![0, 2])
        );

        let built = cache.rows(&first).as_ptr();
        assert_eq!(built, cache.rows(&first).as_ptr());

        let second: Arc<[LocalTrack]> = vec![mk("d", "Y", "Three")].into();
        let rows = cache.rows(&second);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].artist, "Y");
    }

    #[test]
    fn a_dropped_walk_is_ignored_once_superseded() {
        let mut drops = PendingDrop::default();
        let first = drops.begin(1);
        let second = drops.begin(1);
        assert!(!drops.accept(first, 1), "older drop");
        assert!(drops.accept(second, 1));
        assert!(!drops.accept(second, 1), "answered once");
        let third = drops.begin(1);
        assert!(!drops.accept(third, 2), "another list was started");
    }

    #[test]
    fn search_local_cached_returns_hits_without_network() {
        let tracks = vec![
            mk("Night Drive", "Kavinsky", "OutRun"),
            mk("Resonance", "Home", "Odyssey"),
            mk("Sunset", "The Midnight", "Endless Summer"),
        ];
        let hits = search_local_cached(&tracks, "odyssey", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Resonance");

        let by_artist = search_local_cached(&tracks, "kavinsky", 10);
        assert_eq!(by_artist.len(), 1);
        assert_eq!(by_artist[0].title, "Night Drive");
    }
}
