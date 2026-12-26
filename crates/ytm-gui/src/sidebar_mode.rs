//! Responsive sidebar display modes, source-mode scoping, and transient UI state.

use ytm_media::{DownloadJob, JobState};

use crate::state::AppMode;

/// Logical width below which the sidebar collapses to a 48 pt icon rail with tooltips.
pub const SIDEBAR_RAIL_BELOW: f32 = 900.0;
/// Logical width below which the sidebar hides behind a top-bar drawer toggle.
pub const SIDEBAR_DRAWER_BELOW: f32 = 700.0;
/// Resizable expanded sidebar width bounds (default comes from `tokens::SIDEBAR_V2_WIDTH`).
pub const SIDEBAR_RESIZE_MIN: f32 = 152.0;
pub const SIDEBAR_RESIZE_MAX: f32 = 280.0;
/// Width of the floating drawer overlay on narrow (< 700 pt) viewports.
pub const SIDEBAR_DRAWER_WIDTH: f32 = 228.0;

/// Effective presentation of the single left sidebar at the current window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarMode {
    Expanded,
    Rail,
    Drawer,
}

/// Choose `Expanded`, `Rail`, or `Drawer` from logical viewport width and collapse toggle.
#[must_use]
pub fn sidebar_mode_for(screen_w: f32, user_collapsed: bool) -> SidebarMode {
    if screen_w < SIDEBAR_DRAWER_BELOW {
        SidebarMode::Drawer
    } else if screen_w < SIDEBAR_RAIL_BELOW || user_collapsed {
        SidebarMode::Rail
    } else {
        SidebarMode::Expanded
    }
}

/// Which destinations the sidebar exposes for the chosen `AppMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceScope {
    Full,
    RadioOnly,
    LocalOnly,
    WatchOnly,
}

impl SourceScope {
    #[must_use]
    pub const fn from_app_mode(mode: Option<AppMode>) -> Self {
        match mode {
            None | Some(AppMode::YouTubeMusic) => Self::Full,
            Some(AppMode::Radio) => Self::RadioOnly,
            Some(AppMode::LocalMusic) => Self::LocalOnly,
            Some(AppMode::WatchDownload) => Self::WatchOnly,
        }
    }

    /// True when the user actively uses YouTube Music (`None` keeps all sources available).
    #[must_use]
    pub const fn uses_youtube(self) -> bool {
        matches!(self, Self::Full)
    }

    /// True when the sidebar shows a quiet link to add or switch to another source.
    #[must_use]
    pub const fn is_restricted(self) -> bool {
        !matches!(self, Self::Full)
    }
}

/// Transient, non-persisted sidebar UI toggles.
#[derive(Debug, Clone, Default)]
pub struct SidebarUiState {
    pub drawer_open: bool,
    pub filter_open: bool,
    pub create_open: bool,
}

/// Number of download jobs actively running right now (`0` hides the badge).
#[must_use]
pub fn running_downloads_count(jobs: &[DownloadJob]) -> usize {
    jobs.iter()
        .filter(|j| matches!(j.state, JobState::Running { .. }))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_mode_follows_v2_breakpoints_and_collapse_flag() {
        assert_eq!(sidebar_mode_for(1280.0, false), SidebarMode::Expanded);
        assert_eq!(sidebar_mode_for(900.0, false), SidebarMode::Expanded);
        assert_eq!(sidebar_mode_for(900.0, true), SidebarMode::Rail);
        assert_eq!(sidebar_mode_for(899.0, false), SidebarMode::Rail);
        assert_eq!(sidebar_mode_for(700.0, false), SidebarMode::Rail);
        assert_eq!(sidebar_mode_for(699.0, false), SidebarMode::Drawer);
        assert_eq!(sidebar_mode_for(560.0, false), SidebarMode::Drawer);
        assert_eq!(sidebar_mode_for(560.0, true), SidebarMode::Drawer);
    }

    #[test]
    fn source_scope_matches_app_mode() {
        assert_eq!(SourceScope::from_app_mode(None), SourceScope::Full);
        assert_eq!(
            SourceScope::from_app_mode(Some(AppMode::YouTubeMusic)),
            SourceScope::Full
        );
        assert!(SourceScope::Full.uses_youtube());
        assert!(!SourceScope::Full.is_restricted());

        assert_eq!(
            SourceScope::from_app_mode(Some(AppMode::Radio)),
            SourceScope::RadioOnly
        );
        assert!(!SourceScope::RadioOnly.uses_youtube());
        assert!(SourceScope::RadioOnly.is_restricted());

        assert_eq!(
            SourceScope::from_app_mode(Some(AppMode::LocalMusic)),
            SourceScope::LocalOnly
        );
        assert_eq!(
            SourceScope::from_app_mode(Some(AppMode::WatchDownload)),
            SourceScope::WatchOnly
        );
    }
}
