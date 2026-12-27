//! Bounded Back/Forward navigation history storing tabs, playlists, browse targets, search
//! queries/filters, local detail views, and sub-views.

use std::collections::VecDeque;

use eframe::egui;
use ytm_core::{SearchFilter, SearchPage};

use crate::app::YtmGuiApp;
use crate::local_state::LocalSubView;
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
pub(crate) use crate::views::local_library_detail::LocalDetail;

/// Maximum number of recently fetched search result pages kept for instant Back/Forward.
pub const SEARCH_HISTORY_CACHE_CAP: usize = 8;
/// Maximum combined tracks + cards stored in a single cached search page.
pub const SEARCH_CACHE_MAX_ITEMS_PER_PAGE: usize = 200;
/// Maximum combined tracks + cards retained across the entire search history cache.
pub const SEARCH_CACHE_MAX_TOTAL_ITEMS: usize = 600;
/// Approximate byte ceiling across the entire search history cache (1 MiB).
pub const SEARCH_CACHE_MAX_TOTAL_BYTES: usize = 1_048_576;

pub(crate) fn search_page_within_item_cap(page: &SearchPage) -> bool {
    page.tracks.len().saturating_add(page.cards.len()) <= SEARCH_CACHE_MAX_ITEMS_PER_PAGE
}

fn approx_search_page_bytes(page: &SearchPage) -> usize {
    let tracks_b: usize = page
        .tracks
        .iter()
        .map(|t| {
            64 + t.video_id.len()
                + t.title.len()
                + t.artists
                    .iter()
                    .map(|a| a.name.len() + a.browse_id.as_ref().map_or(0, String::len))
                    .sum::<usize>()
                + t.album.as_ref().map_or(0, |a| a.name.len())
                + t.thumbnail_url.as_ref().map_or(0, String::len)
        })
        .sum();
    let cards_b: usize = page
        .cards
        .iter()
        .map(|c| {
            64 + c.title.len()
                + c.subtitle.len()
                + c.browse_id.as_ref().map_or(0, String::len)
                + c.thumbnail_url.as_ref().map_or(0, String::len)
        })
        .sum();
    tracks_b
        .saturating_add(cards_b)
        .saturating_add(page.continuation.as_ref().map_or(0, String::len))
}

/// Snapshot of current navigation target for Back/Forward mouse and keyboard gestures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavEntry {
    pub tab: GuiTab,
    pub playlist_id: Option<String>,
    pub browse_target: String,
    pub local_sub_view: LocalSubView,
    pub radio_sub_view: RadioSubView,
    pub search_query: String,
    pub search_filter: SearchFilter,
    pub(crate) local_detail: Option<LocalDetail>,
}

fn detail_for_subview(sub: LocalSubView, detail: Option<&LocalDetail>) -> Option<&LocalDetail> {
    match (sub, detail) {
        (LocalSubView::Albums, Some(d @ LocalDetail::Album { .. })) => Some(d),
        (LocalSubView::Artists, Some(d @ LocalDetail::Artist { .. })) => Some(d),
        (LocalSubView::Playlists, Some(d @ LocalDetail::Playlist { .. })) => Some(d),
        _ => None,
    }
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
            search_query: String::new(),
            search_filter: SearchFilter::Top,
            local_detail: None,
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
            GuiTab::Search => {
                self.search_query == other.search_query && self.search_filter == other.search_filter
            }
            GuiTab::LocalLibrary => {
                self.local_sub_view == other.local_sub_view
                    && detail_for_subview(self.local_sub_view, self.local_detail.as_ref())
                        == detail_for_subview(other.local_sub_view, other.local_detail.as_ref())
            }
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
    search_cache: VecDeque<((String, SearchFilter), SearchPage)>,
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
            search_cache: VecDeque::new(),
        }
    }

    #[must_use]
    pub fn current(&self) -> &NavEntry {
        &self.current
    }

    pub fn cache_search(&mut self, query: &str, filter: SearchFilter, page: SearchPage) {
        let key = (query.trim().to_string(), filter);
        if key.0.is_empty()
            || !search_page_within_item_cap(&page)
            || approx_search_page_bytes(&page) > SEARCH_CACHE_MAX_TOTAL_BYTES
        {
            self.search_cache.retain(|(k, _)| *k != key);
            return;
        }
        self.search_cache.retain(|(k, _)| *k != key);
        self.search_cache.push_back((key, page));
        while self.search_cache.len() > SEARCH_HISTORY_CACHE_CAP
            || self.search_cache_totals().0 > SEARCH_CACHE_MAX_TOTAL_ITEMS
            || self.search_cache_totals().1 > SEARCH_CACHE_MAX_TOTAL_BYTES
        {
            if self.search_cache.pop_front().is_none() {
                break;
            }
        }
    }

    fn search_cache_totals(&self) -> (usize, usize) {
        self.search_cache
            .iter()
            .fold((0usize, 0usize), |(i, b), (_, p)| {
                (
                    i.saturating_add(p.tracks.len())
                        .saturating_add(p.cards.len()),
                    b.saturating_add(approx_search_page_bytes(p)),
                )
            })
    }

    #[must_use]
    pub fn cached_search(&self, query: &str, filter: SearchFilter) -> Option<&SearchPage> {
        let trimmed = query.trim();
        self.search_cache
            .iter()
            .rev()
            .find(|((q, f), _)| q == trimmed && *f == filter)
            .map(|(_, page)| page)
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

/// Snapshot the currently visible tab, playlist, browse target, search, and sub-views from `app`.
#[must_use]
pub fn snapshot_nav_entry(app: &YtmGuiApp) -> NavEntry {
    snapshot_nav_entry_with_ctx(app, app.egui_ctx.as_ref())
}

/// Snapshot navigation state, reading [`LocalDetail`] from `ctx` when provided.
#[must_use]
pub fn snapshot_nav_entry_with_ctx(app: &YtmGuiApp, ctx: Option<&egui::Context>) -> NavEntry {
    let raw_detail = ctx.or(app.egui_ctx.as_ref()).and_then(LocalDetail::load);
    let local_detail = detail_for_subview(app.local_lib.sub_view, raw_detail.as_ref()).cloned();
    NavEntry {
        tab: app.active_tab,
        playlist_id: app.selected_playlist_id.clone(),
        browse_target: app.browse_target.clone(),
        local_sub_view: app.local_lib.sub_view,
        radio_sub_view: app.radio.sub_view,
        search_query: app.catalog_query.trim().to_string(),
        search_filter: app.catalog_filter,
        local_detail,
    }
}

/// Record `app`'s current view only when it differs from the current history entry.
pub fn record_current_view(app: &mut YtmGuiApp) {
    record_current_view_with_ctx(app, None);
}

/// Record `app`'s current view using `ctx` to inspect the active [`LocalDetail`].
pub fn record_current_view_with_ctx(app: &mut YtmGuiApp, ctx: Option<&egui::Context>) {
    let raw_detail = ctx.or(app.egui_ctx.as_ref()).and_then(LocalDetail::load);
    let active_detail = detail_for_subview(app.local_lib.sub_view, raw_detail.as_ref());
    let q = app.catalog_query.trim();
    let cur = &app.nav_history.current;
    let matches = cur.tab == app.active_tab
        && match app.active_tab {
            GuiTab::Browse => cur.browse_target == app.browse_target,
            GuiTab::Search => cur.search_query == q && cur.search_filter == app.catalog_filter,
            GuiTab::LocalLibrary => {
                cur.local_sub_view == app.local_lib.sub_view
                    && detail_for_subview(cur.local_sub_view, cur.local_detail.as_ref())
                        == active_detail
            }
            GuiTab::Radio => cur.radio_sub_view == app.radio.sub_view,
            tab if crate::studio_menu::workspace_uses_playlist_sidebar(tab) => {
                cur.playlist_id == app.selected_playlist_id
            }
            _ => true,
        };
    if !matches {
        app.nav_history
            .record_entry(snapshot_nav_entry_with_ctx(app, ctx));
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

/// Restore a Back/Forward entry onto `app`, reusing cached browse/playlist/search data.
/// Does not push a new history entry.
pub fn apply_nav_entry(entry: NavEntry, app: &mut YtmGuiApp) {
    apply_nav_entry_with_ctx(entry, app, None);
}

/// Restore a Back/Forward entry onto `app`, updating [`LocalDetail`] in `ctx` when provided.
pub fn apply_nav_entry_with_ctx(entry: NavEntry, app: &mut YtmGuiApp, ctx: Option<&egui::Context>) {
    app.reveal.clear_target();
    app.active_tab = entry.tab;
    app.selected_playlist_id = entry.playlist_id.clone();
    app.local_lib.sub_view = entry.local_sub_view;
    app.radio.sub_view = entry.radio_sub_view;
    if entry.tab == GuiTab::LocalLibrary
        && let Some(c) = ctx.or(app.egui_ctx.as_ref())
    {
        match detail_for_subview(entry.local_sub_view, entry.local_detail.as_ref()) {
            Some(detail) => LocalDetail::open(c, detail.clone()),
            None => LocalDetail::clear(c),
        }
    }
    if entry.tab == GuiTab::Search {
        restore_search_entry(&entry.search_query, entry.search_filter, app);
    }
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

fn restore_search_entry(query: &str, filter: SearchFilter, app: &mut YtmGuiApp) {
    let trimmed = query.trim().to_string();
    let uses_youtube =
        crate::sidebar_mode::SourceScope::from_app_mode(app.gui_config.app_mode).uses_youtube();
    app.catalog_query = trimmed.clone();
    app.catalog_filter = filter;
    app.search_controller.restore_query(&trimmed);

    if trimmed.is_empty() || !uses_youtube || app.no_account {
        app.search_controller.clear_catalog();
        app.catalog_results = AsyncState::Idle;
        return;
    }
    let already_ready = app.search_controller.is_current_catalog(&trimmed, filter)
        && matches!(
            app.catalog_results,
            AsyncState::Ready(_) | AsyncState::Loading(_)
        );
    if already_ready {
        return;
    }
    if let Some(cached) = app.nav_history.cached_search(&trimmed, filter).cloned() {
        app.search_controller.restore_catalog(&trimmed, filter);
        app.catalog_results = AsyncState::Ready(cached);
    } else {
        let msg = format!(
            "{} '{trimmed}'...",
            crate::i18n::txt(app.lang(), "Aranıyor", "Searching")
        );
        app.catalog_results = AsyncState::Loading(msg);
        app.search_controller.start_catalog(&trimmed, filter);
        app.search_controller.send_catalog(&app.cmd_tx);
    }
}

#[cfg(test)]
#[path = "nav_history_tests.rs"]
mod tests;
