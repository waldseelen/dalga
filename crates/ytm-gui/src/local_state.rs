use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Weak};

use ytm_store::{LocalPlaylist, LocalTrack};

use crate::media_source::PlayableItem;
use crate::play_origin::ListOrigin;
use crate::text_match::contains_ignore_ascii_case;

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
    pub artist_rows: ArtistRows,
    /// Songs view rows after the filter box.
    pub song_rows: SongRows,
    /// Tracks of the open local playlist.
    pub playlist_rows: PlaylistRows,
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

/// The library's favourites, in library order.
#[must_use]
pub fn favorite_tracks<'a>(tracks: &'a [LocalTrack], ids: &HashSet<String>) -> Vec<&'a LocalTrack> {
    let paths: HashSet<&str> = ids
        .iter()
        .filter_map(|id| id.strip_prefix("file:"))
        .collect();
    tracks
        .iter()
        .filter(|t| paths.contains(t.path.as_str()))
        .collect()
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
        if !is_built_from(self.library.as_ref(), library) {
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
    let q = query.trim();
    tracks
        .iter()
        .filter(|t| matches_query(t, q))
        .take(limit)
        .collect()
}

fn matches_query(t: &LocalTrack, q: &str) -> bool {
    contains_ignore_ascii_case(&t.title, q)
        || contains_ignore_ascii_case(&t.artist, q)
        || contains_ignore_ascii_case(&t.album, q)
}

/// Indexes of the tracks matching the Songs filter, recomputed when the library or text changes.
#[derive(Debug, Default)]
pub struct SongRows {
    library: Option<Weak<[LocalTrack]>>,
    query: String,
    rows: Arc<[usize]>,
}

impl SongRows {
    pub fn rows(&mut self, library: &Arc<[LocalTrack]>, query: &str) -> Arc<[usize]> {
        let q = query.trim();
        if self.query != q || !is_built_from(self.library.as_ref(), library) {
            self.rows = (0..library.len())
                .filter(|&i| matches_query(&library[i], q))
                .collect();
            self.query = q.to_string();
            self.library = Some(Arc::downgrade(library));
        }
        Arc::clone(&self.rows)
    }
}

/// Start playing local `items` while preserving the local sub-view they came from.
pub(crate) fn play_local_items(
    app: &mut crate::app::YtmGuiApp,
    items: Vec<PlayableItem>,
    origin: ListOrigin,
    start_idx: usize,
) {
    if let Some(cur) = app
        .play_queue
        .start_with_items_from(items, origin, start_idx, 1)
        .cloned()
    {
        crate::playback_ops::start_playing_item(&cur, app);
    }
}

/// Whether a cached result still belongs to `library` (pointer identity).
fn is_built_from(cached: Option<&Weak<[LocalTrack]>>, library: &Arc<[LocalTrack]>) -> bool {
    cached.is_some_and(|w| Weak::ptr_eq(w, &Arc::downgrade(library)))
}

/// One Artists view row; `tracks` indexes into the library it was built from.
#[derive(Debug)]
pub struct ArtistRow {
    pub artist: String,
    pub tracks: Vec<usize>,
}

/// Artists view rows, rebuilt only when the library slice is replaced.
#[derive(Debug, Default)]
pub struct ArtistRows {
    library: Option<Weak<[LocalTrack]>>,
    rows: Vec<ArtistRow>,
}

impl ArtistRows {
    pub fn rows(&mut self, library: &Arc<[LocalTrack]>) -> &[ArtistRow] {
        if !is_built_from(self.library.as_ref(), library) {
            let mut map: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            for (i, t) in library.iter().enumerate() {
                map.entry(&t.artist).or_default().push(i);
            }
            self.rows = map
                .into_iter()
                .map(|(artist, tracks)| ArtistRow {
                    artist: artist.to_string(),
                    tracks,
                })
                .collect();
            self.library = Some(Arc::downgrade(library));
        }
        &self.rows
    }
}

/// Tracks of one local playlist, resolved again only when the library or its paths change.
#[derive(Debug, Default)]
pub struct PlaylistRows {
    library: Option<Weak<[LocalTrack]>>,
    paths: Vec<String>,
    rows: Arc<[LocalTrack]>,
}

impl PlaylistRows {
    pub fn rows(&mut self, library: &Arc<[LocalTrack]>, paths: &[String]) -> Arc<[LocalTrack]> {
        if self.paths != paths || !is_built_from(self.library.as_ref(), library) {
            let by_path: HashMap<&str, &LocalTrack> =
                library.iter().map(|t| (t.path.as_str(), t)).collect();
            self.rows = paths
                .iter()
                .map(|p| {
                    by_path
                        .get(p.as_str())
                        .map_or_else(|| track_missing_from_library(p), |t| (*t).clone())
                })
                .collect();
            self.paths = paths.to_vec();
            self.library = Some(Arc::downgrade(library));
        }
        Arc::clone(&self.rows)
    }
}

/// A playlist entry the library no longer knows, named after its file.
fn track_missing_from_library(path: &str) -> LocalTrack {
    LocalTrack {
        path: path.to_string(),
        mtime: 0,
        title: std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_string(),
        artist: String::new(),
        album: String::new(),
        duration_sec: None,
        track_number: None,
        cover_path: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_rows_keep_order_and_follow_the_library_and_the_playlist() {
        let mut cache = PlaylistRows::default();
        let lib: Arc<[LocalTrack]> = vec![mk("a", "X", "One"), mk("b", "X", "One")].into();
        let mut paths = vec!["/music/b.flac".to_string(), "/gone/old song.mp3".into()];
        let first = cache.rows(&lib, &paths);
        assert_eq!(
            (first[0].title.as_str(), first[1].title.as_str()),
            ("b", "old song")
        );
        assert!(Arc::ptr_eq(&first, &cache.rows(&lib, &paths)), "reused");

        paths.push("/music/a.flac".into());
        assert_eq!(cache.rows(&lib, &paths).len(), 3);

        let mut retagged = mk("b", "X", "One");
        retagged.title = "B (live)".into();
        let lib: Arc<[LocalTrack]> = vec![retagged].into();
        assert_eq!(cache.rows(&lib, &paths)[0].title, "B (live)");
    }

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
    fn song_and_artist_rows_follow_the_filter_and_the_library() {
        let first: Arc<[LocalTrack]> = vec![
            mk("One", "X", "A"),
            mk("Two", "Y", "A"),
            mk("One b", "X", "B"),
        ]
        .into();
        let mut songs = SongRows::default();
        assert_eq!(&*songs.rows(&first, ""), [0, 1, 2]);
        assert_eq!(&*songs.rows(&first, " ONE "), [0, 2]);
        assert!(Arc::ptr_eq(
            &songs.rows(&first, "one"),
            &songs.rows(&first, "one")
        ));
        let mut artists = ArtistRows::default();
        let rows = artists.rows(&first);
        assert_eq!(
            (rows[0].artist.as_str(), &rows[0].tracks),
            ("X", &vec![0, 2])
        );

        let second: Arc<[LocalTrack]> = vec![mk("New one", "Z", "A")].into();
        assert_eq!(&*songs.rows(&second, "one"), [0]);
        assert_eq!(artists.rows(&second)[0].artist, "Z");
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
