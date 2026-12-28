//! Events the worker sends back to the UI.
use std::path::PathBuf;

use ytm_core::{
    ArtistHarvest, BrowsePage, FetchManifest, LyricsPayload, Playlist, PlaylistSummary,
    RadioCountry, RadioStation, RadioTag, SearchFilter, SearchPage, SessionStatus, Track,
    WatchNextResult,
};
use ytm_enrich::GenreSplitPlan;
use ytm_ops::{DedupePlan, DiffPlan, HealthReport, SmartRoutePlan, SortPlan};
use ytm_store::{LocalPlaylist, LocalTrack, Snapshot, SnapshotMetadata};

use crate::account_state::{ConnectStage, SessionError};
use crate::auth_store::AudioQuality;
use crate::state::{DispatchEntryOutcome, GuiAppConfig, JobId, MutationPolicy};
use crate::sync_queue::StagedEntry;
use crate::worker_auth::BrowserKind;

/// Events emitted from Tokio background worker back to UI thread.
#[derive(Debug, Clone)]
pub enum WorkerEvent {
    SessionLoaded(Result<SessionStatus, SessionError>),
    /// Startup found no saved credentials at all (no `auth.json`): connect-account state,
    /// not an error banner.
    AuthMissing,
    /// Startup skipped all YouTube networking because the chosen app mode is Radio/Local.
    YtStartupSkipped,
    LibraryLoaded(Result<Vec<PlaylistSummary>, String>),
    /// First page of a long playlist; `PlaylistLoaded` with the whole list follows.
    PlaylistFirstPage {
        playlist_id: String,
        playlist: Playlist,
    },
    PlaylistLoaded {
        playlist_id: String,
        result: Result<Playlist, String>,
    },
    SearchResults(Result<Vec<Track>, String>),
    SearchSuggestionsLoaded {
        req_id: u64,
        result: Result<Vec<String>, String>,
    },
    InstantLiveLoaded {
        req_id: u64,
        result: Result<SearchPage, String>,
    },
    LibraryCacheHydrated(Vec<PlaylistSummary>),
    CatalogSearchResults {
        query: String,
        filter: SearchFilter,
        append: bool,
        result: Result<SearchPage, String>,
    },
    JobStarted {
        job_id: JobId,
        label: String,
    },
    JobEnded(JobId),
    Progress {
        done: usize,
        total: usize,
        message: String,
    },
    /// Studio results name the playlist they were requested for, so a late one can be dropped.
    DedupePlanned(String, Result<DedupePlan, String>),
    SmartRoutePlanned(String, Result<SmartRoutePlan, String>),
    SortPlanned(String, Result<SortPlan, String>),
    SetOpPlanned(Result<DiffPlan, String>),
    HealthScanned(String, Result<HealthReport, String>),
    GenreSplitPlanned(String, Result<(Playlist, GenreSplitPlan), String>),
    SnapshotsLoaded(Result<Vec<SnapshotMetadata>, String>),
    SnapshotDetailLoaded(Result<Snapshot, String>),
    StatusToast {
        ok: bool,
        message: String,
    },
    MutationFinished {
        ok: bool,
        message: String,
        reload_ids: Vec<String>,
    },
    SyncEntryFinished {
        entry_id: u64,
        outcome: DispatchEntryOutcome,
    },
    LikeStatusResult {
        video_id: String,
        liked: bool,
        result: Result<(), String>,
    },
    BrowseLoaded {
        browse_id: String,
        result: Result<BrowsePage, String>,
    },
    ArtistHarvested(Result<ArtistHarvest, String>),
    BrowseCacheHydrated(BrowsePage),
    BrowseContinuationLoaded {
        browse_id: String,
        result: Result<BrowsePage, String>,
    },
    WatchNextLoaded {
        video_id: String,
        seed_radio: bool,
        result: Result<WatchNextResult, String>,
    },
    LyricsLoaded(Result<Option<String>, String>),
    /// Lyrics candidate from one provider. `video_id` holds the track key (`video_id` for
    /// YouTube tracks, or `track_key` such as `file:<path>` for local audio files).
    LyricsPayloadLoaded {
        video_id: String,
        provider: ytm_core::LyricsProvider,
        result: Result<Option<LyricsPayload>, String>,
    },
    /// Saved per-track lyrics settings (`video_id` holds the track key).
    LyricsMetaLoaded {
        video_id: String,
        offset_ms: i64,
        pin: Option<ytm_core::LyricsProvider>,
    },
    AudioConfigUpdated {
        cookie_jar: Option<PathBuf>,
        quality: AudioQuality,
        preferred_browser: Option<BrowserKind>,
    },
    PlaylistCacheHydrated(Vec<Playlist>),
    PlaylistManifestLoaded {
        playlist_id: String,
        manifest: FetchManifest,
    },
    StagedOpsLoaded(Vec<StagedEntry>),
    MutationPolicyLoaded(MutationPolicy),
    PlaybackSessionLoaded(String),
    GuiConfigLoaded(GuiAppConfig),
    GuiConfigSaved {
        folders_changed: bool,
    },
    SystemThemeChanged(bool),
    RadioCountriesLoaded(Result<Vec<RadioCountry>, String>),
    RadioTopTagsLoaded(Result<Vec<RadioTag>, String>),
    RadioCountryStationsLoaded {
        req_id: u64,
        country_code: String,
        result: Result<Vec<RadioStation>, String>,
    },
    RadioGlobalSearchLoaded {
        req_id: u64,
        result: Result<Vec<RadioStation>, String>,
    },
    /// Outcome of [`WorkerCmd::VetRadioStream`].
    RadioStreamVetted {
        token: u64,
        result: Result<(), String>,
    },
    RadioFavoritesLoaded(Vec<RadioStation>),
    RadioRecentLoaded(Vec<RadioStation>),
    LocalLibraryLoaded {
        tracks: Vec<LocalTrack>,
        playlists: Vec<LocalPlaylist>,
    },
    LocalFolderPicked(PathBuf),
    DropExpanded {
        seq: u64,
        items: Vec<crate::media_source::PlayableItem>,
    },
    /// A credentials file was chosen in the native picker; the UI re-issues it as `ImportAuthFile`.
    AuthFilePicked(PathBuf),
    /// The browser extension delivered credentials; the UI re-issues them as `ImportAuth`.
    ExtensionAuthReceived(String),
    /// A credential import failed; carries the full, secret-free reason for the Auth panel.
    AuthImportFailed(String),
    /// Imported credentials were verified and saved.
    AuthImported(ytm_core::SessionStatus),
    ConnectProgress(ConnectStage),
    /// A connect/import message, shown under `StatusCategory::Auth`.
    AuthNotice {
        ok: bool,
        message: String,
    },
    LocalScanFinished(Result<String, String>),
    LocalFavoritesLoaded(Vec<String>),
    /// Fresh runtime dependency probe result (see `WorkerCmd::DetectDeps`).
    DepStatuses(Vec<crate::dep_check::DepStatus>),
    DependencyInstalled {
        kind: crate::dep_check::DepKind,
        result: Result<String, String>,
    },
    MediaProbed(String, Result<ytm_media::ProbeInfo, String>),
    MediaJobsUpdated(Vec<ytm_media::DownloadJob>),
    MediaFolderPicked(PathBuf),
    MediaTorrentRejected(crate::worker_torrent::TorrentRejection),
    WatchResolved {
        item: crate::media_source::PlayableItem,
        add_to_queue: bool,
    },
}
