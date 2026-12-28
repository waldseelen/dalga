use eframe::egui;
use serde::{Deserialize, Serialize};
use ytm_core::Track;

pub use crate::contracts::{
    AccentPalette, CloseAction, MiniPlayerGeometry, MiniPlayerMode, StatusMessage, StatusPriority,
    ThemeMode, UiLang, WindowCloseAction,
};
pub use crate::gui_config::GuiAppConfig;
use crate::i18n::{ResolvedLang, txt};
use crate::sync_queue::StagedEntry;

#[path = "state_forms.rs"]
mod forms;
pub use forms::*;

/// Governance mode controlling whether `SetLikeStatus` stages in `SyncQueue` or executes immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MutationPolicy {
    #[default]
    StrictLock,
    QuickLike,
}

/// Monotonic counter incremented on every `SyncQueue` edit to key memoized drafts.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct DraftRevision(pub u64);

impl DraftRevision {
    /// Increments the draft revision in place and returns the new revision.
    pub fn bump(&mut self) -> Self {
        self.0 += 1;
        *self
    }
}

/// Deterministic fingerprint locking tool previews to their source playlist, draft, and form state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanFingerprint {
    pub playlist_id: String,
    pub draft_revision: DraftRevision,
    pub form_hash: u64,
}

/// Identifier for a cancellable background worker job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct JobId(pub u64);

/// Per-entry verification result emitted during `SyncQueue` dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DispatchEntryOutcome {
    Succeeded {
        entry_id: u64,
        chunks_sent: usize,
        confirmed_items: usize,
        readback_verified: bool,
    },
    AbortedDrift {
        entry_id: u64,
        reason: String,
    },
    Failed {
        entry_id: u64,
        completed_chunks: usize,
        total_chunks: usize,
        error: String,
    },
}

/// Explicit state machine preventing invalid parallel boolean flags.
#[derive(Debug, Clone, Default)]
pub enum AsyncState<T, E = String> {
    #[default]
    Idle,
    Loading(String),
    Ready(T),
    Failed(E),
}

impl<T, E> AsyncState<T, E> {
    #[must_use]
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading(_))
    }

    #[must_use]
    pub fn data(&self) -> Option<&T> {
        match self {
            Self::Ready(val) => Some(val),
            _ => None,
        }
    }
}

/// Top-level workspace tabs in `ytm-gui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiTab {
    Browse,
    Radio,
    LocalLibrary,
    Watch,
    Download,
    Search,
    QueueLyrics,
    Inspector,
    Dedupe,
    SmartRoute,
    Sort,
    SetOps,
    Health,
    GenreSplit,
    Snapshots,
    Sync,
    Auth,
    Settings,
}

impl GuiTab {
    pub const ALL: [Self; 18] = [
        Self::Browse,
        Self::Radio,
        Self::LocalLibrary,
        Self::Watch,
        Self::Download,
        Self::Search,
        Self::QueueLyrics,
        Self::Inspector,
        Self::Dedupe,
        Self::SmartRoute,
        Self::Sort,
        Self::SetOps,
        Self::Health,
        Self::GenreSplit,
        Self::Snapshots,
        Self::Sync,
        Self::Auth,
        Self::Settings,
    ];

    /// Tabs that need a YouTube session; they render the connect-account card when
    /// `no_account` is set (radio, local files, queue, auth and settings stay usable).
    #[must_use]
    pub const fn requires_account(self) -> bool {
        matches!(
            self,
            Self::Browse
                | Self::Inspector
                | Self::Dedupe
                | Self::SmartRoute
                | Self::Sort
                | Self::SetOps
                | Self::Health
                | Self::GenreSplit
                | Self::Snapshots
                | Self::Sync
        )
    }

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Browse => txt(lang, "Ana Sayfa ve Keşfet", "Home & Explore"),
            Self::Radio => txt(lang, "Radyo", "Radio"),
            Self::LocalLibrary => txt(lang, "Yerel Dosyalar", "Local Files"),
            Self::Watch => txt(lang, "İzle", "Watch"),
            Self::Download => txt(lang, "İndir", "Download"),
            Self::Search => txt(lang, "Ara", "Search"),
            Self::QueueLyrics => txt(lang, "Sıra ve Sözler", "Queue & Lyrics"),
            Self::Inspector => txt(lang, "Liste Ayrıntısı", "Inspector"),
            Self::Dedupe => txt(lang, "Tekrarları bul", "Find duplicates"),
            Self::SmartRoute => txt(lang, "Akıllı dağıtım", "Smart route"),
            Self::Sort => txt(lang, "Listeyi sırala", "Sort playlist"),
            Self::SetOps => txt(lang, "Karşılaştır ve birleştir", "Compare and combine"),
            Self::Health => txt(lang, "Liste sağlığı", "Playlist health"),
            Self::GenreSplit => txt(lang, "Türe göre böl", "Split by genre"),
            Self::Snapshots => txt(lang, "Yedekler", "Backups"),
            Self::Sync => txt(lang, "Değişiklikler", "Changes"),
            Self::Auth => txt(lang, "Hesap", "Account"),
            Self::Settings => txt(lang, "Ayarlar", "Settings"),
        }
    }
}

/// First-run starting mode chosen in the mode picker (`None` = not chosen yet).
///
/// Modes that do not need YouTube credentials must not touch the network at startup
/// (disabled-feature zero side effects, CODE.md §3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppMode {
    Radio,
    LocalMusic,
    YouTubeMusic,
    WatchDownload,
}

impl AppMode {
    pub const ALL: [Self; 4] = [
        Self::Radio,
        Self::LocalMusic,
        Self::YouTubeMusic,
        Self::WatchDownload,
    ];

    /// Initial tab for this mode.
    #[must_use]
    pub const fn tab(self) -> GuiTab {
        match self {
            Self::Radio => GuiTab::Radio,
            Self::LocalMusic => GuiTab::LocalLibrary,
            Self::YouTubeMusic => GuiTab::Browse,
            Self::WatchDownload => GuiTab::Watch,
        }
    }

    /// Whether startup may verify the InnerTube session and load the YT library.
    #[must_use]
    pub const fn yt_enabled(self) -> bool {
        matches!(self, Self::YouTubeMusic)
    }
}

/// Sortable columns inside the Inspector track table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectColumn {
    Position,
    Title,
    Artist,
    Album,
    Duration,
    Type,
    Status,
}

/// View-only table sort state in Inspector (plus optional one-click LIS staging).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectSortState {
    pub column: InspectColumn,
    pub asc: bool,
}

impl Default for InspectSortState {
    fn default() -> Self {
        Self {
            column: InspectColumn::Position,
            asc: true,
        }
    }
}

/// Diff category filter inside Split View.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiffFilter {
    #[default]
    All,
    OnlyA,
    OnlyB,
    InBoth,
}

/// Side-by-side Split Pane & live Diff configuration.
#[derive(Debug, Clone)]
pub struct SplitPaneState {
    pub enabled: bool,
    pub playlist_b_id: Option<String>,
    pub search_a: String,
    pub search_b: String,
    pub fuzzy: bool,
    pub filter: DiffFilter,
    pub split_ratio: f32,
    pub selected_a: std::collections::HashSet<usize>,
    pub selected_b: std::collections::HashSet<usize>,
}

impl Default for SplitPaneState {
    fn default() -> Self {
        Self {
            enabled: false,
            playlist_b_id: None,
            search_a: String::new(),
            search_b: String::new(),
            fuzzy: false,
            filter: DiffFilter::All,
            split_ratio: 0.5,
            selected_a: std::collections::HashSet::new(),
            selected_b: std::collections::HashSet::new(),
        }
    }
}

/// Payload carried when dragging single or multiple tracks across UI targets.
#[derive(Debug, Clone)]
pub struct DragTrackPayload {
    pub source_playlist_id: String,
    pub tracks: Vec<Track>,
}

/// Kubuntu/Dolphin-style popup menu shown when dropping tracks onto another playlist.
#[derive(Debug, Clone)]
pub struct DropPrompt {
    pub pos: egui::Pos2,
    pub source_playlist_id: String,
    pub source_playlist_title: String,
    pub target_playlist_id: String,
    pub target_playlist_title: String,
    pub tracks: Vec<Track>,
}

/// Confirmed immediate actions gated behind modal confirmation.
#[derive(Debug, Clone)]
pub enum ConfirmedMutation {
    RestoreSnapshot {
        snapshot_id: String,
    },
    ExecuteSync {
        entries: Vec<StagedEntry>,
    },
    DeletePlaylist {
        playlist_id: String,
        playlist_title: String,
    },
}

/// Confirmation dialog payload displayed before any remote InnerTube mutation.
#[derive(Debug, Clone)]
pub struct PendingMutation {
    pub title: String,
    pub summary: String,
    pub action: ConfirmedMutation,
}

pub use crate::worker_auth::BrowserKind;
pub use crate::worker_msgs::{WorkerCmd, WorkerEvent};

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
