//! Bounded Back/Forward navigation history storing tabs, playlists, browse targets, and sub-views.

use crate::app::YtmGuiApp;
use crate::local_state::LocalSubView;
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, GuiTab, WorkerCmd};

/// Snapshot of current navigation target for Back/Forward mouse and keyboard gestures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavEntry {
    pub tab: GuiTab,
    pub playlist_id: Option<String>,
    pub browse_target: String,
    pub local_sub_view: LocalSubView,
    pub radio_sub_view: RadioSubView,
}

impl NavEntry {
    #[must_use]
    pub fn simple(tab: GuiTab, playlist_id: Option<String>) -> Self {
        Self {
            tab,
            playlist_id,
            browse_target: ytm_core::BROWSE_HOME.to_string(),
            local_sub_view: LocalSubView::default(),
            radio_sub_view: RadioSubView::default(),
        }
    }

    /// True when two entries represent the same visible view (ignores irrelevant hidden state).
    #[must_use]
    pub fn same_view(&self, other: &Self) -> bool {
        if self.tab != other.tab {
            return false;
        }
        match self.tab {
            GuiTab::Browse => self.browse_target == other.browse_target,
            GuiTab::LocalLibrary => self.local_sub_view == other.local_sub_view,
            GuiTab::Radio => self.radio_sub_view == other.radio_sub_view,
            tab if crate::studio_menu::workspace_uses_playlist_sidebar(tab) => {
                self.playlist_id == other.playlist_id
            }
            _ => true,
        }
    }
}

/// Bounded browser-style Back/Forward navigation history.
#[derive(Debug, Clone)]
pub struct NavHistory {
    current: NavEntry,
    back_stack: Vec<NavEntry>,
    forward_stack: Vec<NavEntry>,
    max_len: usize,
}

impl NavHistory {
    #[must_use]
    pub fn new(tab: GuiTab, playlist_id: Option<String>) -> Self {
        Self::new_entry(NavEntry::simple(tab, playlist_id))
    }

    #[must_use]
    pub fn new_entry(current: NavEntry) -> Self {
        Self {
            current,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            max_len: 64,
        }
    }

    #[must_use]
    pub fn current(&self) -> &NavEntry {
        &self.current
    }

    pub fn record(&mut self, tab: GuiTab, playlist_id: Option<String>) {
        self.record_entry(NavEntry::simple(tab, playlist_id));
    }

    pub fn record_entry(&mut self, next: NavEntry) {
        if next.same_view(&self.current) {
            return;
        }
        let prev = std::mem::replace(&mut self.current, next);
        self.back_stack.push(prev);
        if self.back_stack.len() > self.max_len {
            self.back_stack.remove(0);
        }
        self.forward_stack.clear();
    }

    pub fn go_back(&mut self) -> Option<NavEntry> {
        let prev = self.back_stack.pop()?;
        let cur = std::mem::replace(&mut self.current, prev.clone());
        self.forward_stack.push(cur);
        if self.forward_stack.len() > self.max_len {
            self.forward_stack.remove(0);
        }
        Some(prev)
    }

    pub fn go_forward(&mut self) -> Option<NavEntry> {
        let next = self.forward_stack.pop()?;
        let cur = std::mem::replace(&mut self.current, next.clone());
        self.back_stack.push(cur);
        if self.back_stack.len() > self.max_len {
            self.back_stack.remove(0);
        }
        Some(next)
    }

    #[must_use]
    pub fn can_back(&self) -> bool {
        !self.back_stack.is_empty()
    }

    #[must_use]
    pub fn can_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }
}

/// Snapshot the currently visible tab, playlist, browse target, and sub-views from `app`.
#[must_use]
pub fn snapshot_nav_entry(app: &YtmGuiApp) -> NavEntry {
    NavEntry {
        tab: app.active_tab,
        playlist_id: app.selected_playlist_id.clone(),
        browse_target: app.browse_target.clone(),
        local_sub_view: app.local_lib.sub_view,
        radio_sub_view: app.radio.sub_view,
    }
}

/// Record `app`'s current view only when it differs from the current history entry.
pub fn record_current_view(app: &mut YtmGuiApp) {
    let cur = &app.nav_history.current;
    let matches = cur.tab == app.active_tab
        && match app.active_tab {
            GuiTab::Browse => cur.browse_target == app.browse_target,
            GuiTab::LocalLibrary => cur.local_sub_view == app.local_lib.sub_view,
            GuiTab::Radio => cur.radio_sub_view == app.radio.sub_view,
            tab if crate::studio_menu::workspace_uses_playlist_sidebar(tab) => {
                cur.playlist_id == app.selected_playlist_id
            }
            _ => true,
        };
    if !matches {
        app.nav_history.record_entry(snapshot_nav_entry(app));
    }
}

/// Apply an optional top-bar Back/Forward navigation request and combine its flag.
pub fn finish_top_bar_nav(
    app: &mut YtmGuiApp,
    pending_nav: Option<NavEntry>,
    navigated_via_history: bool,
) -> bool {
    let hit = navigated_via_history || pending_nav.is_some();
    if let Some(entry) = pending_nav {
        apply_nav_entry(entry, app);
    }
    hit
}

/// Restore a Back/Forward entry onto `app`, reusing cached browse/playlist data where held.
/// Does not push a new history entry.
pub fn apply_nav_entry(entry: NavEntry, app: &mut YtmGuiApp) {
    app.reveal.clear_target();
    app.active_tab = entry.tab;
    app.selected_playlist_id = entry.playlist_id.clone();
    app.local_lib.sub_view = entry.local_sub_view;
    app.radio.sub_view = entry.radio_sub_view;
    if entry.tab == GuiTab::Browse {
        let already_shown = app
            .browse_state
            .data()
            .is_some_and(|p| p.browse_id == entry.browse_target);
        if already_shown {
            app.browse_target = entry.browse_target;
        } else if let Some(cached) = app.reveal.browse_cache.get(&entry.browse_target).cloned() {
            app.browse_target = entry.browse_target;
            app.browse_state = AsyncState::Ready(cached);
            app.browse_from_cache = false;
        } else {
            crate::playback_ops::open_browse_target(entry.browse_target, None, app);
        }
    } else {
        app.browse_target = entry.browse_target;
    }
    if crate::studio_menu::workspace_uses_playlist_sidebar(entry.tab)
        && let Some(pid) = entry.playlist_id
        && !app.playlist_cache.contains_key(&pid)
        && app.loading_playlists.insert(pid.clone())
    {
        let _ = app.cmd_tx.send(WorkerCmd::LoadPlaylist(pid));
    }
}

#[cfg(test)]
#[path = "nav_history_tests.rs"]
mod tests;
