//! Typed origin list and duplicate-safe entry identity carried by every queue entry (V5).

use serde::{Deserialize, Serialize};
use ytm_core::Track;

use crate::media_source::{MediaSource, PlayableItem};

/// Identifies which list a queue entry was started from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ListOrigin {
    YouTubePlaylist {
        playlist_id: String,
    },
    /// Album, artist, or any other InnerTube browse page.
    Browse {
        browse_id: String,
        #[serde(default)]
        params: Option<String>,
    },
    /// Catalog or dropdown search results.
    Search {
        query: String,
    },
    LocalSongs,
    LocalFavorites,
    LocalPlaylist {
        id: String,
    },
    LocalAlbum {
        album: String,
        artist: String,
    },
    LocalArtist {
        artist: String,
    },
    RadioStations {
        #[serde(default)]
        country_code: String,
    },
    RadioFavorites,
    RadioRecent,
    #[default]
    None,
}

impl ListOrigin {
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// True when this origin points to YouTube playlist `playlist_id`.
    #[must_use]
    pub fn is_playlist(&self, playlist_id: &str) -> bool {
        matches!(self, Self::YouTubePlaylist { playlist_id: id } if id == playlist_id)
    }
}

/// Stable identity of one exact entry inside its origin list.
///
/// Two copies of the same song in one playlist are told apart by `set_video_id`
/// when available, otherwise by `position` plus `item_id`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EntryKey {
    /// Playlist item id when present (uniquely identifies duplicate songs in one YT playlist).
    #[serde(default)]
    pub set_video_id: Option<String>,
    /// Source-scoped id (`video_id`, local file `path`, radio `stationuuid`, or video `source`).
    #[serde(default)]
    pub item_id: String,
    /// Zero-based position inside the origin list when playback started.
    #[serde(default)]
    pub position: usize,
}

impl EntryKey {
    /// Build an identity key for a YouTube `Track` inside `list` at `position`.
    #[must_use]
    pub fn from_track(track: &Track, position: usize) -> Self {
        Self {
            set_video_id: track.set_video_id.clone().filter(|s| !s.is_empty()),
            item_id: track.video_id.clone(),
            position,
        }
    }

    /// Build an identity key for a multi-source [`PlayableItem`] at `position`.
    #[must_use]
    pub fn from_playable(item: &PlayableItem, position: usize) -> Self {
        Self {
            set_video_id: item.set_video_id.clone().filter(|s| !s.is_empty()),
            item_id: item_id_of(&item.source).to_string(),
            position,
        }
    }

    /// Find the matching row index in a slice of YouTube track references.
    ///
    /// Rules:
    /// 1. When `set_video_id` is recorded, match strictly by `set_video_id`.
    ///    If that exact copy was deleted, return `None` rather than jumping to another copy.
    /// 2. Otherwise match `item_id` at the recorded `position` (either slice index or
    ///    `track.position` for sorted/filtered slices).
    /// 3. If no exact position matches (reordered without `set_video_id`), fall back to the
    ///    first track with the same `item_id`.
    #[must_use]
    pub fn find_in_tracks(&self, tracks: &[&Track]) -> Option<usize> {
        if let Some(svid) = self.set_video_id.as_deref().filter(|s| !s.is_empty()) {
            return tracks
                .iter()
                .position(|t| t.set_video_id.as_deref() == Some(svid));
        }
        if self.item_id.is_empty() {
            return None;
        }
        if tracks
            .get(self.position)
            .is_some_and(|t| t.video_id == self.item_id)
        {
            return Some(self.position);
        }
        if let Some(idx) = tracks
            .iter()
            .position(|t| t.position == self.position && t.video_id == self.item_id)
        {
            return Some(idx);
        }
        tracks.iter().position(|t| t.video_id == self.item_id)
    }

    /// Find the matching row index in an owned slice of YouTube tracks.
    #[must_use]
    pub fn find_in_track_slice(&self, tracks: &[Track]) -> Option<usize> {
        if let Some(svid) = self.set_video_id.as_deref().filter(|s| !s.is_empty()) {
            return tracks
                .iter()
                .position(|t| t.set_video_id.as_deref() == Some(svid));
        }
        if self.item_id.is_empty() {
            return None;
        }
        if tracks
            .get(self.position)
            .is_some_and(|t| t.video_id == self.item_id)
        {
            return Some(self.position);
        }
        if let Some(idx) = tracks
            .iter()
            .position(|t| t.position == self.position && t.video_id == self.item_id)
        {
            return Some(idx);
        }
        tracks.iter().position(|t| t.video_id == self.item_id)
    }

    /// Find the matching index in an ordered list of raw IDs (paths or station UUIDs).
    #[must_use]
    pub fn find_in_ids<S: AsRef<str>>(&self, ids: &[S]) -> Option<usize> {
        if self.item_id.is_empty() {
            return None;
        }
        if ids
            .get(self.position)
            .is_some_and(|id| id.as_ref() == self.item_id)
        {
            return Some(self.position);
        }
        ids.iter().position(|id| id.as_ref() == self.item_id)
    }
}

/// Origin list plus exact entry identity carried alongside each queued item.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayOrigin {
    #[serde(default)]
    pub list: ListOrigin,
    #[serde(default)]
    pub entry: EntryKey,
}

impl PlayOrigin {
    #[must_use]
    pub fn none_for_track(track: &Track, position: usize) -> Self {
        Self {
            list: ListOrigin::None,
            entry: EntryKey::from_track(track, position),
        }
    }

    #[must_use]
    pub fn none_for_playable(item: &PlayableItem, position: usize) -> Self {
        Self {
            list: ListOrigin::None,
            entry: EntryKey::from_playable(item, position),
        }
    }

    #[must_use]
    pub fn for_track(list: ListOrigin, track: &Track, position: usize) -> Self {
        Self {
            list,
            entry: EntryKey::from_track(track, position),
        }
    }

    #[must_use]
    pub fn for_playable(list: ListOrigin, item: &PlayableItem, position: usize) -> Self {
        Self {
            list,
            entry: EntryKey::from_playable(item, position),
        }
    }
}

/// Build per-entry origins for a list of tracks played from `list`.
///
/// For `YouTubePlaylist`, preserves each track's real `track.position` when populated
/// (so filtered/sorted slices still remember the true playlist position), falling back
/// to slice index when all positions are zero.
#[must_use]
pub(crate) fn origins_for_tracks(tracks: &[Track], list: &ListOrigin) -> Vec<PlayOrigin> {
    let use_track_pos = matches!(list, ListOrigin::YouTubePlaylist { .. })
        && !(tracks.len() > 1 && tracks.iter().all(|t| t.position == 0));
    tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let pos = if use_track_pos { t.position } else { i };
            PlayOrigin::for_track(list.clone(), t, pos)
        })
        .collect()
}

/// Build per-entry origins for tracks gathered from different YouTube playlists.
#[must_use]
pub(crate) fn origins_for_playlist_tracks(entries: &[(String, Track)]) -> Vec<PlayOrigin> {
    entries
        .iter()
        .map(|(playlist_id, track)| {
            PlayOrigin::for_track(
                ListOrigin::YouTubePlaylist {
                    playlist_id: playlist_id.clone(),
                },
                track,
                track.position,
            )
        })
        .collect()
}

/// Build per-entry origins for a list of multi-source items played from `list`.
#[must_use]
pub(crate) fn origins_for_items(items: &[PlayableItem], list: &ListOrigin) -> Vec<PlayOrigin> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| PlayOrigin::for_playable(list.clone(), item, i))
        .collect()
}

/// Source-scoped raw identifier used by [`EntryKey`].
#[must_use]
pub(crate) fn item_id_of(source: &MediaSource) -> &str {
    match source {
        MediaSource::YouTube { video_id } => video_id,
        MediaSource::Radio { stationuuid, .. } => stationuuid,
        MediaSource::LocalFile { path } => path,
        MediaSource::Video { source, .. } => source,
    }
}

/// Pad or truncate snapshot origins to stay strictly aligned with `tracks_len`.
#[must_use]
pub(crate) fn align_origins(saved: &[PlayOrigin], tracks_len: usize) -> Vec<PlayOrigin> {
    let mut out = Vec::with_capacity(tracks_len);
    for idx in 0..tracks_len {
        out.push(saved.get(idx).cloned().unwrap_or_default());
    }
    out
}

#[cfg(test)]
#[path = "play_origin_tests.rs"]
mod tests;
