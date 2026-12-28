use std::path::PathBuf;

use ytm_core::{ArtistHarvestOptions, Playlist, RadioStation, SearchFilter};
use ytm_ops::{DedupeConfig, MatchMode, SetAlgebraOp, SmartRouteConfig, SortSpec};
use ytm_store::{ExportFormat, LocalPlaylist};

use crate::auth_store::AudioQuality;
use crate::state::{ConfirmedMutation, GuiAppConfig, JobId};
use crate::sync_queue::StagedEntry;
use crate::worker_auth::BrowserKind;

pub use crate::worker_events::WorkerEvent;

/// Commands dispatched from UI thread to Tokio 3-lane background worker.
#[derive(Debug, Clone)]
pub enum WorkerCmd {
    Bootstrap,
    /// A YouTube tab is shown after a Radio/Local start: load what `Bootstrap` skipped.
    OpenYouTube,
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
        playlist_id: String,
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
    /// Store the open view in `config.toml`, without a message.
    SaveLastView(String),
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
    /// lyrics are cached). When signed in, also starts manual YouTube captions in parallel.
    LoadLyricsAccountFree {
        video_id: String,
        query: ytm_core::lyrics::lrclib::TrackQuery,
        force: bool,
    },
    /// Local audio file lookup: sidecar `.ttml`/`.lrc`, embedded tag, then LRCLIB fallback.
    /// Sends nothing to YouTube. Emits `LyricsPayloadLoaded` / `LyricsMetaLoaded` under `track_key`.
    LoadLocalFileLyrics {
        track_key: String,
        path: PathBuf,
        query: ytm_core::lyrics::lrclib::TrackQuery,
        force: bool,
    },
    /// Cancel/drop any in-flight lyrics requests for the previous track (e.g. Radio/Local switch).
    CancelLyrics,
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
