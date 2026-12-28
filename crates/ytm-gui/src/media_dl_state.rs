//! UI state for the Phase 5.6 Watch & Download workspaces.

use std::collections::HashSet;

use crate::i18n::{ResolvedLang, txt};
use ytm_media::{Container, DownloadJob, Preset, ProbeEntry, ProbeInfo};

use crate::state::AsyncState;

/// Streaming video quality selector for the Watch tab (8K → 360p + Audio Only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatchQuality {
    #[default]
    Auto,
    P4320,
    P2160,
    P1440,
    P1080,
    P720,
    P480,
    P360,
    AudioOnly,
}

impl WatchQuality {
    pub const ALL: [Self; 9] = [
        Self::Auto,
        Self::P4320,
        Self::P2160,
        Self::P1440,
        Self::P1080,
        Self::P720,
        Self::P480,
        Self::P360,
        Self::AudioOnly,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Auto => txt(lang, "En iyi (otomatik)", "Best (Auto)"),
            Self::P4320 => "4320p (8K)",
            Self::P2160 => "2160p (4K)",
            Self::P1440 => "1440p (2K)",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::P480 => "480p",
            Self::P360 => "360p",
            Self::AudioOnly => txt(lang, "Yalnız ses", "Audio Only"),
        }
    }

    #[must_use]
    pub const fn ytdl_format(self) -> &'static str {
        match self {
            Self::Auto => "bestvideo+bestaudio/best",
            Self::P4320 => "bestvideo[height<=4320]+bestaudio/best[height<=4320]",
            Self::P2160 => "bestvideo[height<=2160]+bestaudio/best[height<=2160]",
            Self::P1440 => "bestvideo[height<=1440]+bestaudio/best[height<=1440]",
            Self::P1080 => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
            Self::P720 => "bestvideo[height<=720]+bestaudio/best[height<=720]",
            Self::P480 => "bestvideo[height<=480]+bestaudio/best[height<=480]",
            Self::P360 => "bestvideo[height<=360]+bestaudio/best[height<=360]",
            Self::AudioOnly => "bestaudio/best",
        }
    }
}

/// State owned by `views::download`.
#[derive(Debug, Clone)]
pub struct DownloadViewState {
    pub url_input: String,
    /// The address behind `probe_state`; the field may have been edited since.
    pub probed_url: String,
    pub out_dir: String,
    pub probe_state: AsyncState<ProbeInfo>,
    pub selected_preset: Preset,
    pub selected_entries: HashSet<String>,
    pub jobs: Vec<DownloadJob>,
    pub loaded_once: bool,
    /// Why the last magnet / `.torrent` request was refused (shown under the URL field).
    pub torrent_notice: Option<crate::worker_torrent::TorrentRejection>,
}

impl Default for DownloadViewState {
    fn default() -> Self {
        let default_dir = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| ".".to_string());
        Self {
            url_input: String::new(),
            probed_url: String::new(),
            out_dir: default_dir,
            probe_state: AsyncState::Idle,
            selected_preset: Preset::Video {
                max_height: None,
                container: Container::Mp4,
            },
            selected_entries: HashSet::new(),
            jobs: Vec::new(),
            loaded_once: false,
            torrent_notice: None,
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

/// Playlist entries the user ticked, in list order. An empty selection means "nothing": the
/// previous "empty means everything" rule turned "Select none" + Enqueue into a full download.
#[must_use]
pub fn ticked_entries<'a>(
    entries: &'a [ProbeEntry],
    selected: &HashSet<String>,
) -> Vec<&'a ProbeEntry> {
    entries
        .iter()
        .filter(|entry| selected.contains(&entry.url))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(url: &str) -> ProbeEntry {
        ProbeEntry {
            id: url.to_string(),
            url: url.to_string(),
            title: url.to_string(),
            duration_sec: None,
        }
    }

    #[test]
    fn ticked_entries_follow_selection_and_empty_means_none() {
        let entries = vec![entry("a"), entry("b"), entry("c")];
        assert!(ticked_entries(&entries, &HashSet::new()).is_empty());
        let sel: HashSet<String> = ["c".to_string(), "a".to_string()].into();
        let urls: Vec<&str> = ticked_entries(&entries, &sel)
            .iter()
            .map(|e| e.url.as_str())
            .collect();
        assert_eq!(urls, ["a", "c"]);
    }
}
