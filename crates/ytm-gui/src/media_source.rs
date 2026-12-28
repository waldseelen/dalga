use serde::{Deserialize, Serialize};
use ytm_core::{AlbumRef, ArtistRef, MusicVideoType, Track, TrackAvailability};

/// Stand-in artist of a file without tags, in English and Turkish.
pub(crate) const LOCAL_FILE_ARTIST: [&str; 2] = ["Local File", "Yerel Dosya"];

/// Source abstraction for a playable item (K5).
///
/// `Track` stays YouTube-specific; `MediaSource` is the single source of truth
/// that drives the player, queue, session restore, and MPRIS. `LocalFile` and
/// `Video` variants are added by Tasks 28/29; `Radio` carries both the
/// `stationuuid` and the resolved stream `url` so the player never hard-codes a
/// `watch_url`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MediaSource {
    /// YouTube Music track identified by its `video_id`.
    YouTube { video_id: String },
    /// Radio Browser station: stable `stationuuid` plus the resolved stream `url`.
    Radio { stationuuid: String, url: String },
    /// Local audio file on disk (Task 28).
    LocalFile { path: String },
    /// Video item (YouTube video or local video file, Task 29).
    Video { source: String, is_local: bool },
}

impl MediaSource {
    /// The YouTube `video_id` if this is a YouTube source; `None` for radio/local.
    #[must_use]
    pub fn video_id(&self) -> Option<&str> {
        match self {
            Self::YouTube { video_id } => Some(video_id),
            Self::Radio { .. } | Self::LocalFile { .. } | Self::Video { .. } => None,
        }
    }

    /// Stable source-scoped identifier used by MPRIS/SMTC change tracking.
    #[must_use]
    pub fn stable_id(&self) -> String {
        match self {
            Self::YouTube { video_id } => format!("yt:{video_id}"),
            Self::Radio { stationuuid, .. } => format!("radio:{stationuuid}"),
            Self::LocalFile { path } => format!("file:{path}"),
            Self::Video { source, .. } => format!("video:{source}"),
        }
    }

    /// Key lyrics requests, answers and saved settings are filed under: the plain `video_id` for
    /// YouTube, [`Self::stable_id`] for local files, `None` when the source has no lyrics.
    #[must_use]
    pub fn lyrics_key(&self) -> Option<String> {
        match self {
            Self::YouTube { video_id } => Some(video_id.clone()),
            Self::LocalFile { .. } => Some(self.stable_id()),
            Self::Radio { .. } | Self::Video { .. } => None,
        }
    }

    /// `true` when `key` is this source's [`Self::lyrics_key`]; allocation-free for per-frame use.
    #[must_use]
    pub fn has_lyrics_key(&self, key: &str) -> bool {
        match self {
            Self::YouTube { video_id } => video_id == key,
            Self::LocalFile { path } => key.strip_prefix("file:") == Some(path.as_str()),
            Self::Radio { .. } | Self::Video { .. } => false,
        }
    }

    /// Returns `true` if this source supports opening in mpv video window mode (K3).
    #[must_use]
    pub const fn supports_video(&self) -> bool {
        matches!(self, Self::YouTube { .. } | Self::Video { .. })
    }

    /// `true` only for sources that belong to the signed-in YouTube Music account (H-D1).
    #[must_use]
    pub const fn is_remote_account(&self) -> bool {
        matches!(self, Self::YouTube { .. })
    }
}

/// A single playable item resolved from any [`MediaSource`].
///
/// Losslessly represents a YouTube [`Track`] for queue rendering and play
/// history (artists with `browse_id`, album, `set_video_id`) while staying
/// source-agnostic for radio and future local/video sources.
///
/// Deserialization accepts both v0.5.0 `PlayableItem` payloads (`source`,
/// `artwork`) and pre-v0.5.0 `Track` session fixtures (`video_id`,
/// `thumbnail_url` without `source`), defaulting missing `source` to YouTube.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PlayableItemWire")]
pub struct PlayableItem {
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_sec: Option<u32>,
    pub artwork: Option<String>,
    pub set_video_id: Option<String>,
    pub source: MediaSource,
}

#[derive(Debug, Deserialize)]
struct PlayableItemWire {
    title: String,
    #[serde(default)]
    artists: Vec<ArtistRef>,
    #[serde(default)]
    album: Option<AlbumRef>,
    #[serde(default)]
    duration_sec: Option<u32>,
    #[serde(default)]
    artwork: Option<String>,
    #[serde(default)]
    thumbnail_url: Option<String>,
    #[serde(default)]
    set_video_id: Option<String>,
    #[serde(default)]
    source: Option<MediaSource>,
    #[serde(default)]
    video_id: Option<String>,
}

impl From<PlayableItemWire> for PlayableItem {
    fn from(wire: PlayableItemWire) -> Self {
        let source = wire.source.unwrap_or_else(|| MediaSource::YouTube {
            video_id: wire.video_id.unwrap_or_default(),
        });
        let artwork = wire.artwork.or(wire.thumbnail_url).or_else(|| {
            source
                .video_id()
                .filter(|id| !id.is_empty())
                .map(|id| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
        });
        Self {
            title: wire.title,
            artists: wire.artists,
            album: wire.album,
            duration_sec: wire.duration_sec,
            artwork,
            set_video_id: wire.set_video_id,
            source,
        }
    }
}

impl PlayableItem {
    /// Primary artist display name if present.
    #[must_use]
    pub fn primary_artist_name(&self) -> Option<&str> {
        self.artists.first().map(|a| a.name.as_str())
    }

    /// The YouTube `video_id` if this item is a YouTube source; `None` for radio.
    #[must_use]
    pub fn video_id(&self) -> Option<&str> {
        self.source.video_id()
    }

    /// Best artwork URL for UI display (stored at construction from the source).
    #[must_use]
    pub fn effective_thumbnail_url(&self) -> Option<String> {
        self.artwork.clone()
    }

    /// Build a [`PlayableItem`] from an indexed [`ytm_store::LocalTrack`] (Task 28).
    #[must_use]
    pub fn from_local_track(track: &ytm_store::LocalTrack) -> Self {
        Self {
            title: track.title.clone(),
            artists: vec![ArtistRef {
                name: track.artist.clone(),
                browse_id: None,
            }],
            album: Some(AlbumRef {
                name: track.album.clone(),
                browse_id: None,
            }),
            duration_sec: track.duration_sec,
            artwork: track.cover_path.clone(),
            set_video_id: None,
            source: MediaSource::LocalFile {
                path: track.path.clone(),
            },
        }
    }

    /// Build a [`PlayableItem`] from an arbitrary local audio or video file path (Tasks 28.4 & 29.1).
    #[must_use]
    pub fn from_local_path(path: &std::path::Path) -> Self {
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Media")
            .to_string();
        let path_str = path.to_string_lossy().to_string();
        let source = if ytm_store::is_supported_video_path(path) {
            MediaSource::Video {
                source: path_str,
                is_local: true,
            }
        } else {
            MediaSource::LocalFile { path: path_str }
        };
        Self {
            title,
            artists: vec![ArtistRef {
                name: LOCAL_FILE_ARTIST[0].to_string(),
                browse_id: None,
            }],
            album: None,
            duration_sec: None,
            artwork: None,
            set_video_id: None,
            source,
        }
    }
}

impl From<&Track> for PlayableItem {
    fn from(track: &Track) -> Self {
        Self {
            title: track.title.clone(),
            artists: track.artists.clone(),
            album: track.album.clone(),
            duration_sec: track.duration_sec,
            artwork: track.effective_thumbnail_url(),
            set_video_id: track.set_video_id.clone(),
            source: MediaSource::YouTube {
                video_id: track.video_id.clone(),
            },
        }
    }
}

/// Display-only reconstruction of a YouTube [`Track`] from a [`PlayableItem`].
///
/// Used solely to feed the shared `ContextTarget::Track` menu from queue rows.
/// Fields not carried by `PlayableItem` (`position`, `release_year`,
/// `music_video_type`, `availability`) fall back to neutral defaults; radio items
/// reconstruct with an empty `video_id` and never reach YouTube-only menu paths.
impl From<&PlayableItem> for Track {
    fn from(item: &PlayableItem) -> Self {
        Self {
            video_id: item.video_id().unwrap_or_default().to_string(),
            set_video_id: item.set_video_id.clone(),
            position: 0,
            title: item.title.clone(),
            artists: item.artists.clone(),
            album: item.album.clone(),
            duration_sec: item.duration_sec,
            release_year: None,
            music_video_type: MusicVideoType::AudioTrack,
            availability: TrackAvailability::Available,
            thumbnail_url: item.artwork.clone(),
        }
    }
}

#[cfg(test)]
#[path = "media_source_tests.rs"]
mod tests;
