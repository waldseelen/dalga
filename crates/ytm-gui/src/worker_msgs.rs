use std::path::PathBuf;

use ytm_core::{
    ArtistHarvest, ArtistHarvestOptions, BrowsePage, FetchManifest, LyricsPayload, Playlist,
    PlaylistSummary, RadioCountry, RadioStation, RadioTag, SearchFilter, SearchPage, SessionStatus,
    Track, WatchNextResult,
};
use ytm_enrich::GenreSplitPlan;
use ytm_ops::{
    DedupeConfig, DedupePlan, DiffPlan, HealthReport, KeeperStrategy, MatchMode, SetAlgebraOp,
    SmartRouteConfig, SmartRoutePlan, SortPlan, SortSpec,
};
use ytm_store::{ExportFormat, LocalPlaylist, LocalTrack, Snapshot, SnapshotMetadata};

use crate::account_state::{ConnectStage, SessionError};
use crate::auth_store::AudioQuality;
use crate::state::{ConfirmedMutation, DispatchEntryOutcome, GuiAppConfig, JobId, MutationPolicy};
use crate::sync_queue::StagedEntry;
use crate::worker_auth::BrowserKind;

/// Commands dispatched from UI thread to Tokio 3-lane background worker.
#[derive(Debug, Clone)]
pub enum WorkerCmd {
    Bootstrap,
    RefreshLibrary,
    ImportAuth(String),
    /// Import credentials from a file path; the worker reads it (never the UI thread).
    ImportAuthFile(String),
    ImportBrowserAuth(BrowserKind),
    /// Verify the stored session again; imports nothing.
    RecheckSession,
    ImportClipboardAuth,
    /// Open YouTube Music and wait for the Dalga browser extension to hand over the session.
    ConnectWithExtension,
    /// Stop waiting for the extension.
    CancelConnect,
    /// Open the native file picker for a cookies.txt / headers file, then import it.
    PickAuthFile,
    LoadPlaylist(String),
    SearchTracks(String),
    FetchSearchSuggestions {
        req_id: u64,
        query: String,
    },
    SearchInstantLive {
        req_id: u64,
        query: String,
    },
    SearchCatalog {
        query: String,
        filter: SearchFilter,
        continuation: Option<String>,
    },
    BackupPlaylist {
        target: String,
        format: ExportFormat,
        out_dir: PathBuf,
    },
    PlanDedupe {
        playlist_id: String,
        config: DedupeConfig,
    },
    PlanDedupeDraft {
        playlist: Playlist,
        config: DedupeConfig,
    },
    PlanSmartRoute {
        source: Playlist,
        config: SmartRouteConfig,
    },
    PlanSort {
        playlist_id: String,
        spec: SortSpec,
    },
    PlanSortDraft {
        playlist: Playlist,
        spec: SortSpec,
    },
    PlanSetOp {
        op: SetAlgebraOp,
        mode: MatchMode,
        playlist_a: String,
        playlist_b: String,
        target: Option<String>,
    },
    ScanHealth {
        playlist_id: String,
        find_official: bool,
    },
    PlanGenreSplit {
        playlist_id: String,
        min_tracks: usize,
        custom_genres_path: Option<PathBuf>,
    },
    RefreshSnapshots,
    LoadSnapshot(String),
    ExecuteMutation(ConfirmedMutation),
    SaveStagedOps(Vec<StagedEntry>),
    SavePlaybackSession(Box<crate::play_queue::PlayQueueSnapshot>),
    UpdateGuiConfig(GuiAppConfig),
    SetLikeStatus {
        video_id: String,
        liked: bool,
    },
    LoadBrowse {
        browse_id: String,
        params: Option<String>,
    },
    HarvestArtist {
        artist_id: String,
        options: ArtistHarvestOptions,
    },
    LoadBrowseContinuation {
        browse_id: String,
        token: String,
    },
    LoadWatchNext {
        video_id: String,
        playlist_id: Option<String>,
        seed_radio: bool,
    },
    LoadLyrics {
        browse_id: String,
    },
    LoadLyricsPayload {
        video_id: String,
        browse_id: String,
    },
    /// Account-free lookup: user file, cache, then LRCLIB (`force` asks LRCLIB even when synced
    /// lyrics are cached).
    LoadLyricsAccountFree {
        video_id: String,
        query: ytm_core::lyrics::lrclib::TrackQuery,
        force: bool,
    },
    SetLyricsPin {
        video_id: String,
        pin: Option<ytm_core::LyricsProvider>,
    },
    SetLyricsOffset {
        video_id: String,
        offset_ms: i64,
    },
    SetAudioQuality(AudioQuality),
    RecordPlayHistory {
        video_id: String,
        title: String,
        artists_json: String,
        album: Option<String>,
        duration_sec: Option<u32>,
    },
    IndexAllPlaylists {
        missing_only: bool,
    },
    /// Walk dropped files/folders off the UI thread (answer: `DropExpanded` with the same `seq`).
    ExpandDrop {
        seq: u64,
        paths: Vec<PathBuf>,
    },
    /// Resolve a radio stream host and reject it when any address is off limits (item `token`).
    VetRadioStream {
        token: u64,
        url: String,
        allow_lan: bool,
    },
    RadioOpenTab {
        req_id: u64,
        country_code: String,
    },
    RadioSelectCountry {
        req_id: u64,
        country_code: String,
        force_refresh: bool,
    },
    RadioLoadTopTags,
    RadioSearchGlobal {
        req_id: u64,
        query: String,
    },
    RadioToggleFavorite(RadioStation),
    RadioStationPlayed(RadioStation),
    RadioImportFile(PathBuf),
    RadioExportFile {
        path: PathBuf,
        stations: Vec<RadioStation>,
    },
    LocalLoadIndex,
    LocalPickFolder,
    LocalScanFolders(Vec<PathBuf>),
    LocalSavePlaylist(LocalPlaylist),
    LocalExportPlaylistM3u8 {
        path: PathBuf,
        track_paths: Vec<String>,
    },
    LocalToggleFavorite {
        path: String,
    },
    LocalLoadFavorites,
    InstallDependency(crate::dep_check::DepKind),
    /// Probe `mpv`/`yt-dlp`/`ffmpeg`/`deno` off the UI thread; answered by `DepStatuses`.
    DetectDeps,
    ExportMaintenanceLog {
        target_dir: PathBuf,
    },
    MediaLoadJobs,
    MediaProbe {
        url: String,
    },
    MediaEnqueue {
        title: String,
        spec: ytm_media::DownloadSpec,
    },
    MediaCancel {
        id: ytm_media::JobId,
    },
    MediaRetry {
        id: ytm_media::JobId,
    },
    MediaPickFolder,
    /// Queue a magnet link or `.torrent` file for the optional `aria2c` tool.
    MediaEnqueueTorrent {
        input: String,
        out_dir: PathBuf,
    },
    WatchOpen {
        url: String,
        add_to_queue: bool,
    },
    CancelJob(JobId),
}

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
    DedupePlanned(Result<DedupePlan, String>),
    SmartRoutePlanned(Result<SmartRoutePlan, String>),
    SortPlanned(Result<SortPlan, String>),
    SetOpPlanned(Result<DiffPlan, String>),
    HealthScanned(Result<HealthReport, String>),
    GenreSplitPlanned(Result<(Playlist, GenreSplitPlan), String>),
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
    LyricsPayloadLoaded {
        video_id: String,
        provider: ytm_core::LyricsProvider,
        result: Result<Option<LyricsPayload>, String>,
    },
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

// Keep unused-import-free compilation cleanly if KeeperStrategy isn't directly named here.
pub type _UnusedCheck = Option<KeeperStrategy>;
