//! UI state for the Phase 5.6 Watch & Download workspaces.

use std::collections::HashSet;

use ytm_media::{Container, DownloadJob, Preset, ProbeInfo};

use crate::state::AsyncState;

/// Streaming video quality selector for the Watch tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatchQuality {
    #[default]
    Auto,
    P1080,
    P720,
    P480,
}

impl WatchQuality {
    pub const ALL: [Self; 4] = [Self::Auto, Self::P1080, Self::P720, Self::P480];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::P480 => "480p",
        }
    }

    #[must_use]
    pub const fn ytdl_format(self) -> &'static str {
        match self {
            Self::Auto => "bestvideo+bestaudio/best",
            Self::P1080 => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
            Self::P720 => "bestvideo[height<=720]+bestaudio/best[height<=720]",
            Self::P480 => "bestvideo[height<=480]+bestaudio/best[height<=480]",
        }
    }
}

/// State owned by `views::download`.
#[derive(Debug, Clone)]
pub struct DownloadViewState {
    pub url_input: String,
    pub out_dir: String,
    pub probe_state: AsyncState<ProbeInfo>,
    pub selected_preset: Preset,
    pub selected_entries: HashSet<String>,
    pub jobs: Vec<DownloadJob>,
    pub loaded_once: bool,
}

impl Default for DownloadViewState {
    fn default() -> Self {
        let default_dir = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| ".".to_string());
        Self {
            url_input: String::new(),
            out_dir: default_dir,
            probe_state: AsyncState::Idle,
            selected_preset: Preset::Video {
                max_height: Some(1080),
                container: Container::Mp4,
            },
            selected_entries: HashSet::new(),
            jobs: Vec::new(),
            loaded_once: false,
        }
    }
}

/// State owned by `views::watch`.
#[derive(Debug, Clone, Default)]
pub struct WatchViewState {
    pub url_input: String,
    pub quality: WatchQuality,
    pub resolving: bool,
}
