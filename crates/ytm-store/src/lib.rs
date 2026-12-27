pub mod browser_stage;
pub mod cookie_stage;
pub mod db;
pub mod download_jobs;
pub mod error;
pub mod export;
pub mod local_favorites;
pub mod local_library;
pub mod local_scanner;
pub mod lyrics_meta;
pub mod models;
pub mod offline_cache;
pub mod paths;
pub mod play_history;
pub mod playback_session;
pub mod playlist_cache;
pub mod radio;
pub mod radio_playlist;
pub mod snapshot;
pub mod staged_ops;
pub mod traits;
#[cfg(windows)]
mod win_acl;

pub use db::SqliteStore;
pub use download_jobs::{DownloadJobRow, MAX_PERSISTED_DOWNLOAD_JOBS};
pub use error::StoreError;
pub use export::{export_playlist_to_path, export_playlist_to_string, import_playlist_from_json};
pub use local_favorites::MAX_LOCAL_FAVORITES;
pub use local_library::{LocalPlaylist, LocalScanReport, LocalTrack};
pub use local_scanner::{
    expand_drop_paths, export_local_playlist_m3u8, import_local_playlist_m3u8,
    is_supported_audio_path, is_supported_video_path, read_embedded_lyrics, scan_audio_file,
};
pub use lyrics_meta::{LyricsMeta, clamp_offset_ms};
pub use models::{
    CachedArtistGenre, CachedPlaylistRecord, CachedTrack, CachedTrackEnrichment, ExportFormat,
    PersistedPlaybackSession, PersistedStagedOp, Snapshot, SnapshotMetadata,
};
pub use paths::{
    AppPaths, sweep_stale_secret_temps, take_secret_protection_warning, write_atomic,
    write_secret_file,
};
pub use play_history::PlayHistoryEntry;
pub use radio::{
    CacheFreshness, MAX_RADIO_FAVORITES, MAX_RADIO_RECENT, RADIO_CLICK_COOLDOWN_SECS,
    RADIO_COUNTRY_TTL_SECS, RADIO_DIRECTORY_TTL_SECS,
};
pub use radio_playlist::{
    MAX_IMPORT_WARNINGS, RadioImportReport, export_radio_m3u8, export_radio_xspf,
    import_radio_m3u8, import_radio_m3u8_capped, import_radio_xspf, import_radio_xspf_capped,
};
pub use traits::{EnrichmentCacheStore, SnapshotStore};
