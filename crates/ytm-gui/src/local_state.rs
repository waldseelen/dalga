use std::collections::BTreeMap;
use std::sync::Arc;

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

/// Group local tracks by `(album, artist)` for the Albums view.
#[must_use]
pub fn group_by_album<'a>(
    tracks: &'a [LocalTrack],
) -> BTreeMap<(String, String), Vec<&'a LocalTrack>> {
    let mut map: BTreeMap<(String, String), Vec<&'a LocalTrack>> = BTreeMap::new();
    for t in tracks {
        map.entry((t.album.clone(), t.artist.clone()))
            .or_default()
            .push(t);
    }
    map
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
