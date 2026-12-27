//! One-shot reveal-in-origin-list state machine and shared artist/album link navigation (V5).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ytm_core::{ArtistRef, BrowsePage, Playlist, Track};

use crate::app::YtmGuiApp;
use crate::local_state::LocalSubView;
use crate::media_source::{MediaSource, PlayableItem};
use crate::play_origin::{EntryKey, ListOrigin, PlayOrigin};
use crate::playback_ops::open_browse_target;
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, GuiTab, WorkerCmd};

/// How long a revealed row stays softly highlighted.
pub const REVEAL_HIGHLIGHT_DURATION: Duration = Duration::from_secs(2);
/// Pending targets waiting on a network load expire after this window so late loads never jump.
pub const REVEAL_TARGET_TTL: Duration = Duration::from_secs(15);
/// Maximum number of recently visited browse pages kept in RAM for instant Back/Forward.
pub const BROWSE_HISTORY_CACHE_CAP: usize = 8;

/// Typed metadata link target shared by player bar, track rows, mini player, and queue (V5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataLinkTarget {
    /// Artist at zero-based index inside `item.artists`.
    Artist(usize),
    /// The item's album.
    Album,
}

/// One-shot reveal request waiting to be consumed by its target list view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevealTarget {
    pub list: ListOrigin,
    pub entry: EntryKey,
    pub requested_at: Instant,
    /// True while the target list is still being fetched from the worker.
    pub awaiting_load: bool,
    /// Artist fallback if the loaded list no longer contains the entry.
    pub fallback_artist: Option<ArtistRef>,
    /// Title fallback if neither artist browse ID nor artist name is available.
    pub fallback_title: String,
}

/// Transient highlight kept after a reveal target has been scrolled into view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevealHighlight {
    pub list: ListOrigin,
    pub entry: EntryKey,
    pub expires_at: Instant,
}

/// Per-frame reveal instruction returned to a list view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RevealRowEffect {
    /// Set only on the single frame the target is consumed (never fights user scrolling).
    pub scroll_to: Option<usize>,
    /// Set while the brief highlight is active.
    pub highlight_row: Option<usize>,
    /// Single repaint delay until the highlight expires (`None` once idle).
    pub repaint_after: Option<Duration>,
}

/// Bounded FIFO cache of recently visited [`BrowsePage`]s for zero-network Back/Forward.
#[derive(Debug, Default, Clone)]
pub struct BrowseHistoryCache {
    pages: VecDeque<BrowsePage>,
}

impl BrowseHistoryCache {
    pub fn insert(&mut self, page: BrowsePage) {
        self.pages.retain(|p| p.browse_id != page.browse_id);
        self.pages.push_back(page);
        while self.pages.len() > BROWSE_HISTORY_CACHE_CAP {
            self.pages.pop_front();
        }
    }

    #[must_use]
    pub fn get(&self, browse_id: &str) -> Option<&BrowsePage> {
        self.pages.iter().rev().find(|p| p.browse_id == browse_id)
    }
}

/// Owned reveal state stored on [`YtmGuiApp`].
#[derive(Debug, Default, Clone)]
pub struct RevealState {
    pub target: Option<RevealTarget>,
    pub highlight: Option<RevealHighlight>,
    pub browse_cache: BrowseHistoryCache,
}

impl RevealState {
    /// Discard any pending reveal target (called when navigating elsewhere so late visits never jump).
    pub fn clear_target(&mut self) {
        self.target = None;
    }

    /// Discard pending target if it does not belong to `playlist_id`.
    pub fn clear_unless_playlist(&mut self, playlist_id: Option<&str>) {
        let keep = self
            .target
            .as_ref()
            .is_some_and(|t| playlist_id.is_some_and(|pid| t.list.is_playlist(pid)));
        if !keep {
            self.target = None;
        }
    }

    /// Consume a pending playlist reveal once and/or report an active row highlight.
    ///
    /// Keeps idle repaint strictly zero: `repaint_after` is `Some` only until `expires_at`.
    pub fn consume_for_playlist(
        &mut self,
        playlist_id: &str,
        visible: &[&Track],
        now: Instant,
    ) -> RevealRowEffect {
        let mut effect = RevealRowEffect::default();

        if let Some(target) = self.target.as_ref() {
            if now.saturating_duration_since(target.requested_at) >= REVEAL_TARGET_TTL {
                self.target = None;
            } else if target.list.is_playlist(playlist_id) && !target.awaiting_load {
                if let Some(target) = self.target.take()
                    && let Some(idx) = target.entry.find_in_tracks(visible)
                {
                    self.highlight = Some(RevealHighlight {
                        list: target.list,
                        entry: target.entry,
                        expires_at: now + REVEAL_HIGHLIGHT_DURATION,
                    });
                    effect.scroll_to = Some(idx);
                    effect.highlight_row = Some(idx);
                    effect.repaint_after = Some(REVEAL_HIGHLIGHT_DURATION);
                    return effect;
                }
            } else if !target.list.is_playlist(playlist_id) {
                // User is viewing another playlist now; drop the stale target.
                self.target = None;
            }
        }

        if let Some(hl) = self.highlight.as_ref() {
            if now >= hl.expires_at || !hl.list.is_playlist(playlist_id) {
                self.highlight = None;
            } else {
                effect.highlight_row = hl.entry.find_in_tracks(visible);
                effect.repaint_after = Some(hl.expires_at.saturating_duration_since(now));
            }
        }

        effect
    }

    /// Consume a pending reveal target for any non-playlist list view matching `matches`.
    pub fn consume_matching<F>(&mut self, now: Instant, matches: F) -> Option<RevealTarget>
    where
        F: FnOnce(&ListOrigin) -> bool,
    {
        let target = self.target.as_ref()?;
        if now.saturating_duration_since(target.requested_at) >= REVEAL_TARGET_TTL {
            self.target = None;
            return None;
        }
        if !target.awaiting_load && matches(&target.list) {
            let taken = self.target.take()?;
            self.highlight = Some(RevealHighlight {
                list: taken.list.clone(),
                entry: taken.entry.clone(),
                expires_at: now + REVEAL_HIGHLIGHT_DURATION,
            });
            return Some(taken);
        }
        None
    }
}

/// Reveal the currently playing queue entry in its origin list (V5).
pub fn reveal_playing_entry(app: &mut YtmGuiApp) {
    let Some(item) = app.play_queue.current_track().cloned() else {
        return;
    };
    let origin = app
        .play_queue
        .current_origin()
        .cloned()
        .unwrap_or_else(|| PlayOrigin::none_for_playable(&item, 0));
    reveal_entry(&item, &origin, app);
}

/// Perform the full V5 reveal flow for `item` and its carried `origin`.
pub fn reveal_entry(item: &PlayableItem, origin: &PlayOrigin, app: &mut YtmGuiApp) {
    app.reveal.target = None;
    app.reveal.highlight = None;
    let now = Instant::now();

    match &origin.list {
        ListOrigin::YouTubePlaylist { playlist_id } => {
            if let Some(pl) = app.playlist_cache.get(playlist_id) {
                if origin.entry.find_in_track_slice(&pl.tracks).is_some() {
                    app.selected_playlist_id = Some(playlist_id.clone());
                    app.active_tab = GuiTab::Inspector;
                    app.inspect_search.clear();
                    app.reveal.target = Some(mk_target(item, origin, now, false));
                } else {
                    open_track_link(item, MetadataLinkTarget::Artist(0), app);
                }
            } else {
                app.selected_playlist_id = Some(playlist_id.clone());
                app.active_tab = GuiTab::Inspector;
                app.inspect_search.clear();
                app.reveal.target = Some(mk_target(item, origin, now, true));
                if app.loading_playlists.insert(playlist_id.clone()) {
                    let _ = app
                        .cmd_tx
                        .send(WorkerCmd::LoadPlaylist(playlist_id.clone()));
                }
            }
        }
        ListOrigin::Browse { browse_id, params } => {
            let ready_page = app
                .browse_state
                .data()
                .filter(|p| p.browse_id == *browse_id)
                .or_else(|| app.reveal.browse_cache.get(browse_id))
                .cloned();
            if let Some(page) = ready_page {
                if browse_contains_entry(&page, &origin.entry) {
                    app.browse_target = browse_id.clone();
                    app.browse_state = AsyncState::Ready(page);
                    app.browse_from_cache = false;
                    app.active_tab = GuiTab::Browse;
                    app.reveal.target = Some(mk_target(item, origin, now, false));
                } else {
                    open_track_link(item, MetadataLinkTarget::Artist(0), app);
                }
            } else {
                open_browse_target(browse_id.clone(), params.clone(), app);
                app.reveal.target = Some(mk_target(item, origin, now, true));
            }
        }
        ListOrigin::Search { query } => {
            let trimmed = query.trim();
            if trimmed.is_empty() {
                open_track_link(item, MetadataLinkTarget::Artist(0), app);
                return;
            }
            let is_ready = app
                .search_controller
                .is_current_catalog(trimmed, app.catalog_filter)
                && matches!(app.catalog_results, AsyncState::Ready(_));
            if is_ready && let Some(page) = app.catalog_results.data() {
                if origin.entry.find_in_track_slice(&page.tracks).is_some() {
                    app.catalog_query = trimmed.to_string();
                    app.search_controller.restore_query(trimmed);
                    app.active_tab = GuiTab::Search;
                    app.reveal.target = Some(mk_target(item, origin, now, false));
                } else {
                    open_track_link(item, MetadataLinkTarget::Artist(0), app);
                }
            } else if search_catalog_for(trimmed, app) {
                app.reveal.target = Some(mk_target(item, origin, now, true));
            }
        }
        ListOrigin::LocalSongs => reveal_local(item, origin, LocalSubView::Songs, None, now, app),
        ListOrigin::LocalFavorites => {
            reveal_local(item, origin, LocalSubView::Favorites, None, now, app);
        }
        ListOrigin::LocalPlaylist { .. } => {
            reveal_local(item, origin, LocalSubView::Playlists, None, now, app);
        }
        ListOrigin::LocalAlbum { album, artist } => {
            let has_album = app.local_lib.tracks.is_empty()
                || app.local_lib.tracks.iter().any(|t| t.album == *album);
            if has_album {
                reveal_local(item, origin, LocalSubView::Albums, None, now, app);
            } else {
                app.active_tab = GuiTab::LocalLibrary;
                app.local_lib.sub_view = LocalSubView::Artists;
                app.local_lib.filter = artist.clone();
            }
        }
        ListOrigin::LocalArtist { artist } => {
            reveal_local(
                item,
                origin,
                LocalSubView::Artists,
                Some(artist.as_str()),
                now,
                app,
            );
        }
        ListOrigin::RadioStations { country_code } => {
            helpers::trigger_radio_country_for_reveal(app, country_code);
            reveal_radio(item, origin, RadioSubView::Country, now, app);
        }
        ListOrigin::RadioFavorites => {
            reveal_radio(item, origin, RadioSubView::Favorites, now, app);
        }
        ListOrigin::RadioRecent => reveal_radio(item, origin, RadioSubView::Recent, now, app),
        ListOrigin::None => reveal_without_origin(item, origin, now, app),
    }
}

/// Open an artist (by index) or album link from any track source using V5 fallbacks.
pub fn open_track_link(item: &PlayableItem, target: MetadataLinkTarget, app: &mut YtmGuiApp) {
    match &item.source {
        MediaSource::LocalFile { .. } | MediaSource::Video { is_local: true, .. } => {
            open_local_link(item, target, app)
        }
        MediaSource::Radio { stationuuid, .. } => {
            let sub = select_station_by_id(app, stationuuid).unwrap_or(RadioSubView::Country);
            app.active_tab = GuiTab::Radio;
            app.radio.sub_view = sub;
        }
        MediaSource::YouTube { .. }
        | MediaSource::Video {
            is_local: false, ..
        } => open_remote_link(item, target, app),
    }
}

/// Called from `WorkerEvent::PlaylistLoaded` to settle a pending playlist reveal.
pub fn on_playlist_loaded(app: &mut YtmGuiApp, playlist_id: &str, result: Result<&Playlist, &str>) {
    let Some(target) = app.reveal.target.as_ref() else {
        return;
    };
    if !target.list.is_playlist(playlist_id) || !target.awaiting_load {
        return;
    }
    if app.active_tab != GuiTab::Inspector
        || app.selected_playlist_id.as_deref() != Some(playlist_id)
    {
        app.reveal.target = None;
        return;
    }
    match result {
        Ok(pl) if target.entry.find_in_track_slice(&pl.tracks).is_some() => {
            if let Some(t) = app.reveal.target.as_mut() {
                t.awaiting_load = false;
            }
        }
        _ => {
            if let Some(t) = app.reveal.target.take() {
                open_artist_or_title_fallback(t.fallback_artist.as_ref(), &t.fallback_title, app);
            }
        }
    }
}

/// Called from `WorkerEvent::BrowseLoaded` to cache the page and settle a pending browse reveal.
pub fn on_browse_loaded(app: &mut YtmGuiApp, browse_id: &str, result: Result<&BrowsePage, &str>) {
    if let Ok(page) = result {
        app.reveal.browse_cache.insert(page.clone());
    }
    let Some(target) = app.reveal.target.as_ref() else {
        return;
    };
    if !matches!(&target.list, ListOrigin::Browse { browse_id: id, .. } if id == browse_id)
        || !target.awaiting_load
    {
        return;
    }
    if app.active_tab != GuiTab::Browse || app.browse_target != browse_id {
        app.reveal.target = None;
        return;
    }
    match result {
        Ok(page) if browse_contains_entry(page, &target.entry) => {
            if let Some(t) = app.reveal.target.as_mut() {
                t.awaiting_load = false;
            }
        }
        _ => {
            if let Some(t) = app.reveal.target.take() {
                open_artist_or_title_fallback(t.fallback_artist.as_ref(), &t.fallback_title, app);
            }
        }
    }
}

#[path = "reveal_helpers.rs"]
mod helpers;
pub use helpers::on_catalog_loaded;
use helpers::{
    browse_contains_entry, mk_target, open_artist_or_title_fallback, open_local_link,
    open_remote_link, reveal_local, reveal_radio, reveal_without_origin, search_catalog_for,
    select_station_by_id,
};

#[cfg(test)]
#[path = "reveal_tests.rs"]
mod tests;
