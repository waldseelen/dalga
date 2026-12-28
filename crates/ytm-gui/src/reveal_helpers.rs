//! Helper routines for [`crate::reveal`] to keep module size focused and under 400 lines.

use std::time::{Duration, Instant};

use ytm_core::{ArtistRef, BrowsePage};

use crate::app::YtmGuiApp;
use crate::local_state::LocalSubView;
use crate::media_source::{LOCAL_FILE_ARTIST, MediaSource, PlayableItem};
use crate::play_origin::{EntryKey, ListOrigin, PlayOrigin};
use crate::playback_ops::open_browse_target;
use crate::radio_state::RadioSubView;
use crate::state::GuiTab;

use super::{MetadataLinkTarget, RevealState, RevealTarget};

impl RevealState {
    /// Check the active reveal highlight without consuming any pending target.
    ///
    /// Clears expired highlights so `repaint_after` drops to `None` (zero idle repaint).
    pub fn active_highlight<F>(&mut self, now: Instant, matches: F) -> Option<(EntryKey, Duration)>
    where
        F: FnOnce(&ListOrigin) -> bool,
    {
        let hl = self.highlight.as_ref()?;
        if now >= hl.expires_at {
            self.highlight = None;
            return None;
        }
        if !matches(&hl.list) {
            return None;
        }
        Some((
            hl.entry.clone(),
            hl.expires_at.saturating_duration_since(now),
        ))
    }
}

pub(super) fn mk_target(
    item: &PlayableItem,
    origin: &PlayOrigin,
    now: Instant,
    awaiting_load: bool,
) -> RevealTarget {
    RevealTarget {
        list: origin.list.clone(),
        entry: origin.entry.clone(),
        requested_at: now,
        awaiting_load,
        fallback_artist: item.artists.first().cloned(),
        fallback_title: item.title.clone(),
    }
}

pub(super) fn browse_contains_entry(page: &BrowsePage, entry: &EntryKey) -> bool {
    if entry.find_in_track_slice(&page.tracks).is_some() {
        return true;
    }
    page.sections
        .iter()
        .any(|s| entry.find_in_track_slice(&s.tracks).is_some())
}

pub(super) fn search_catalog_for(query: &str, app: &mut YtmGuiApp) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    let uses_youtube =
        crate::sidebar_mode::SourceScope::from_app_mode(app.gui_config.app_mode).uses_youtube();
    app.catalog_query = q.to_string();
    app.search_controller.restore_query(q);
    app.active_tab = GuiTab::Search;
    if !uses_youtube || app.no_account {
        app.search_controller.clear_catalog();
        app.catalog_results = crate::state::AsyncState::Idle;
        return false;
    }
    app.search_controller.start_catalog(q, app.catalog_filter);
    app.open_youtube_if_shown();
    app.search_controller.send_catalog(&app.cmd_tx);
    true
}

pub(super) fn open_artist_or_title_fallback(
    artist: Option<&ArtistRef>,
    title: &str,
    app: &mut YtmGuiApp,
) {
    if let Some(a) = artist {
        if let Some(bid) = a.browse_id.as_deref().filter(|s| !s.is_empty()) {
            open_browse_target(bid.to_string(), None, app);
            return;
        }
        if !a.name.trim().is_empty() {
            search_catalog_for(&a.name, app);
            return;
        }
    }
    if !title.trim().is_empty() {
        search_catalog_for(title, app);
    }
}

pub(super) fn open_remote_link(
    item: &PlayableItem,
    target: MetadataLinkTarget,
    app: &mut YtmGuiApp,
) {
    match target {
        MetadataLinkTarget::Artist(idx) => {
            if let Some(artist) = item.artists.get(idx) {
                open_artist_or_title_fallback(Some(artist), "", app);
            } else if idx == 0 {
                open_artist_or_title_fallback(None, &item.title, app);
            }
        }
        MetadataLinkTarget::Album => {
            if let Some(al) = &item.album {
                if let Some(bid) = al.browse_id.as_deref().filter(|s| !s.is_empty()) {
                    open_browse_target(bid.to_string(), None, app);
                    return;
                }
                if !al.name.trim().is_empty() {
                    search_catalog_for(&al.name, app);
                    return;
                }
            }
            open_remote_link(item, MetadataLinkTarget::Artist(0), app);
        }
    }
}

pub(crate) fn local_names_match(a: &str, b: &str) -> bool {
    let a = a.trim();
    let b = b.trim();
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

pub(super) fn open_local_link(
    item: &PlayableItem,
    target: MetadataLinkTarget,
    app: &mut YtmGuiApp,
) {
    app.active_tab = GuiTab::LocalLibrary;
    app.reveal.target = None;
    match target {
        MetadataLinkTarget::Album => {
            if let Some(al) = item.album.as_ref().filter(|a| !a.name.trim().is_empty()) {
                app.local_lib.sub_view = LocalSubView::Albums;
                app.local_lib.filter = al.name.clone();
                let artist_hint = item
                    .artists
                    .first()
                    .map(|a| a.name.trim())
                    .filter(|n| !n.is_empty() && !LOCAL_FILE_ARTIST.contains(n));
                let matched = if let Some(hint) = artist_hint {
                    app.local_lib.tracks.iter().find(|t| {
                        local_names_match(&t.album, &al.name) && local_names_match(&t.artist, hint)
                    })
                } else {
                    app.local_lib
                        .tracks
                        .iter()
                        .find(|t| local_names_match(&t.album, &al.name))
                };
                if let Some(tr) = matched {
                    app.reveal.target = Some(RevealTarget {
                        list: ListOrigin::LocalAlbum {
                            album: tr.album.clone(),
                            artist: tr.artist.clone(),
                        },
                        entry: EntryKey::default(),
                        requested_at: Instant::now(),
                        awaiting_load: false,
                        fallback_artist: None,
                        fallback_title: String::new(),
                    });
                }
            } else {
                open_local_link(item, MetadataLinkTarget::Artist(0), app);
            }
        }
        MetadataLinkTarget::Artist(idx) => {
            let name = item
                .artists
                .get(idx)
                .map(|a| a.name.trim())
                .filter(|n| !n.is_empty() && !LOCAL_FILE_ARTIST.contains(n));
            if let Some(artist) = name {
                app.local_lib.sub_view = LocalSubView::Artists;
                app.local_lib.filter = artist.to_string();
                if let Some(tr) = app
                    .local_lib
                    .tracks
                    .iter()
                    .find(|t| local_names_match(&t.artist, artist))
                {
                    app.reveal.target = Some(RevealTarget {
                        list: ListOrigin::LocalArtist {
                            artist: tr.artist.clone(),
                        },
                        entry: EntryKey::default(),
                        requested_at: Instant::now(),
                        awaiting_load: false,
                        fallback_artist: None,
                        fallback_title: String::new(),
                    });
                }
            } else {
                app.local_lib.sub_view = LocalSubView::Songs;
            }
        }
    }
}

pub(super) fn reveal_local(
    item: &PlayableItem,
    origin: &PlayOrigin,
    sub_view: LocalSubView,
    filter: Option<&str>,
    now: Instant,
    app: &mut YtmGuiApp,
) {
    let path = match &item.source {
        MediaSource::LocalFile { path } => Some(path.as_str()),
        MediaSource::Video {
            source,
            is_local: true,
        } => Some(source.as_str()),
        _ => None,
    };
    if sub_view == LocalSubView::Songs
        && !app.local_lib.tracks.is_empty()
        && let Some(p) = path
        && !app.local_lib.tracks.iter().any(|t| t.path == p)
    {
        open_local_link(item, MetadataLinkTarget::Artist(0), app);
        return;
    }
    app.active_tab = GuiTab::LocalLibrary;
    app.local_lib.sub_view = sub_view;
    if let Some(f) = filter {
        app.local_lib.filter = f.to_string();
    } else if sub_view == LocalSubView::Songs && !app.local_lib.filter.is_empty() {
        app.local_lib.filter.clear();
    }
    app.reveal.target = Some(mk_target(item, origin, now, false));
}

pub(super) fn trigger_radio_country_for_reveal(app: &mut YtmGuiApp, country_code: &str) {
    if country_code.is_empty() {
        return;
    }
    let cc = country_code.to_ascii_uppercase();
    let changed = !app.radio.selected_country.eq_ignore_ascii_case(&cc);
    app.radio.selected_country = cc.clone();
    if app.radio.opened_once && changed {
        let req_id = app.radio.allocate_req_id();
        app.radio.active_country_req_id = req_id;
        app.radio.tag_filter = None;
        app.radio.country_stations =
            crate::state::AsyncState::Loading(format!("Loading {cc} stations..."));
        let _ = app
            .cmd_tx
            .send(crate::state::WorkerCmd::RadioSelectCountry {
                req_id,
                country_code: cc,
                force_refresh: false,
            });
    }
}

pub(super) fn reveal_radio(
    item: &PlayableItem,
    origin: &PlayOrigin,
    sub_view: RadioSubView,
    now: Instant,
    app: &mut YtmGuiApp,
) {
    if let MediaSource::Radio { stationuuid, .. } = &item.source {
        let _ = select_station_in(app, stationuuid, sub_view);
    }
    app.active_tab = GuiTab::Radio;
    app.radio.sub_view = sub_view;
    app.reveal.target = Some(mk_target(item, origin, now, false));
}

pub(super) fn reveal_without_origin(
    item: &PlayableItem,
    origin: &PlayOrigin,
    now: Instant,
    app: &mut YtmGuiApp,
) {
    match &item.source {
        MediaSource::LocalFile { path } => {
            if app.local_lib.tracks.iter().any(|t| t.path == *path) {
                reveal_local(item, origin, LocalSubView::Songs, None, now, app);
            } else {
                open_local_link(item, MetadataLinkTarget::Artist(0), app);
            }
        }
        MediaSource::Video { is_local: true, .. } => {
            open_local_link(item, MetadataLinkTarget::Artist(0), app)
        }
        MediaSource::Radio { stationuuid, .. } => {
            let sub = select_station_by_id(app, stationuuid).unwrap_or(RadioSubView::Country);
            reveal_radio(item, origin, sub, now, app);
        }
        MediaSource::YouTube { .. }
        | MediaSource::Video {
            is_local: false, ..
        } => open_remote_link(item, MetadataLinkTarget::Artist(0), app),
    }
}

pub(super) fn select_station_by_id(app: &mut YtmGuiApp, uuid: &str) -> Option<RadioSubView> {
    [
        RadioSubView::Favorites,
        RadioSubView::Recent,
        RadioSubView::Country,
    ]
    .into_iter()
    .find(|&sub| select_station_in(app, uuid, sub))
}

fn select_station_in(app: &mut YtmGuiApp, uuid: &str, sub: RadioSubView) -> bool {
    let found = match sub {
        RadioSubView::Favorites => app
            .radio
            .favorites
            .iter()
            .find(|s| s.stationuuid == uuid)
            .cloned(),
        RadioSubView::Recent => app
            .radio
            .recent
            .iter()
            .find(|s| s.stationuuid == uuid)
            .cloned(),
        RadioSubView::Country | RadioSubView::Explore | RadioSubView::Search => app
            .radio
            .country_stations
            .data()
            .and_then(|list| list.iter().find(|s| s.stationuuid == uuid).cloned()),
    };
    if let Some(st) = found {
        app.radio.selected_station = Some(st);
        true
    } else {
        false
    }
}

/// Called from `WorkerEvent::CatalogSearchResults` to settle a pending Search reveal.
pub fn on_catalog_loaded(app: &mut YtmGuiApp, query: &str, filter: ytm_core::SearchFilter) {
    let trimmed = query.trim();
    let Some(target) = app.reveal.target.as_ref() else {
        return;
    };
    let matches_target = matches!(
        &target.list,
        ListOrigin::Search { query: q } if q.trim() == trimmed
    );
    if !matches_target || !target.awaiting_load {
        return;
    }
    if !app.search_controller.is_current_catalog(trimmed, filter) {
        return;
    }
    if app.active_tab != GuiTab::Search {
        app.reveal.target = None;
        return;
    }
    let found = match &app.catalog_results {
        crate::state::AsyncState::Ready(page) => {
            target.entry.find_in_track_slice(&page.tracks).is_some()
        }
        _ => false,
    };
    if found {
        if let Some(t) = app.reveal.target.as_mut() {
            t.awaiting_load = false;
        }
    } else if let Some(t) = app.reveal.target.take() {
        open_artist_or_title_fallback(t.fallback_artist.as_ref(), &t.fallback_title, app);
    }
}
