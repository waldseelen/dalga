//! Headless egui tests for V2 unified search page & controller (V8).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

use eframe::egui;
use ytm_core::{
    ArtistRef, MusicVideoType, Playlist, PlaylistPrivacy, PlaylistSummary, RadioStation,
    SearchFilter, SearchPage, Track, TrackAvailability,
};
use ytm_store::LocalTrack;

use crate::artwork::ArtworkCache;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::radio_state::RadioState;
use crate::reveal::RevealState;
use crate::search_controller::SearchController;
use crate::state::{AsyncState, GuiTab};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::repertoire_tree;
use crate::views::search::{SearchPageCtx, format_search_error, show};
use crate::views::track_row::TrackRowFields;

pub(super) fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, true, font_scale);
    ctx
}

pub(super) fn raw(w: f32, h: f32, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, h),
        )),
        events,
        ..Default::default()
    }
}

pub(super) fn key_evt(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

pub(super) fn mk_track(id: &str, title: &str, artist: &str) -> Track {
    Track {
        video_id: id.into(),
        set_video_id: None,
        position: 0,
        title: title.into(),
        artists: vec![ArtistRef {
            name: artist.into(),
            browse_id: None,
        }],
        album: None,
        duration_sec: Some(200),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

fn mk_local(path: &str, title: &str, artist: &str) -> LocalTrack {
    LocalTrack {
        path: path.into(),
        mtime: 1,
        title: title.into(),
        artist: artist.into(),
        album: "Album".into(),
        duration_sec: Some(180),
        track_number: Some(1),
        cover_path: None,
    }
}

fn mk_station(uuid: &str, name: &str) -> RadioStation {
    RadioStation {
        stationuuid: uuid.into(),
        name: name.into(),
        url: "https://example.com/stream.mp3".into(),
        url_resolved: String::new(),
        homepage: String::new(),
        favicon: String::new(),
        countrycode: "TR".into(),
        country: "Turkey".into(),
        tags: "jazz, synth".into(),
        codec: "MP3".into(),
        bitrate: 128,
        votes: 1,
        clickcount: 1,
        hls: false,
    }
}

pub(super) fn sample_data() -> (
    Vec<PlaylistSummary>,
    HashMap<String, Playlist>,
    Arc<[LocalTrack]>,
    RadioState,
) {
    let summaries = vec![PlaylistSummary {
        id: "PL1".into(),
        title: "Night Synth".into(),
        track_count: Some(1),
        owned: true,
        is_liked_music: false,
    }];
    let mut cache = HashMap::new();
    cache.insert(
        "PL1".into(),
        Playlist {
            id: "PL1".into(),
            title: "Night Synth".into(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 1,
            tracks: vec![mk_track("lib1", "Night Library Track", "Nora")],
        },
    );
    let locals: Arc<[LocalTrack]> = vec![mk_local("/m/night.flac", "Night Local", "Nora")].into();
    let radio = RadioState {
        favorites: vec![mk_station("r1", "Night FM")],
        ..Default::default()
    };
    (summaries, cache, locals, radio)
}

pub(super) fn a11y_nodes(out: &egui::FullOutput) -> Vec<(String, Option<f64>)> {
    out.platform_output
        .accesskit_update
        .as_ref()
        .map(|u| {
            u.nodes
                .iter()
                .filter_map(|(_, n)| {
                    n.label()
                        .or_else(|| n.value())
                        .map(|l| (l.to_string(), n.bounds().map(|r| r.y0)))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn format_search_error_maps_timeouts_connect_and_auth() {
    let timeout = format_search_error(ResolvedLang::En, "request timed out on search");
    assert!(timeout.contains("didn't respond in time"));
    let conn = format_search_error(ResolvedLang::Tr, "connection failed on search");
    assert!(conn.contains("bağlanılamadı"));
    let auth = format_search_error(ResolvedLang::En, "HTTP 401 unauthorized");
    assert!(auth.contains("reconnected"));
}

#[test]
fn stale_live_answer_or_error_never_replaces_newer_query() {
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("first", 0);
    let (id1, _) = ctrl.poll_due(300).fetch_live.unwrap();
    ctrl.on_query_change("second", 400);
    let (id2, _) = ctrl.poll_due(700).fetch_live.unwrap();

    assert!(!ctrl.apply_live_results(
        id1,
        SearchPage {
            tracks: vec![mk_track("old", "Old Song", "Old")],
            cards: Vec::new(),
            continuation: None,
        },
    ));
    assert!(!ctrl.apply_live_error(id1, "old error".into()));
    assert!(ctrl.live_page.is_none());
    assert!(ctrl.live_error.is_none());
    assert!(ctrl.live_loading);

    assert!(ctrl.apply_live_results(
        id2,
        SearchPage {
            tracks: vec![mk_track("new", "New Song", "New")],
            cards: Vec::new(),
            continuation: None,
        },
    ));
    assert!(!ctrl.live_loading);
    assert_eq!(ctrl.live_page.as_ref().unwrap().tracks[0].video_id, "new");
}

#[test]
fn typing_never_opens_organizer() {
    let ctx = setup_ctx(1.0);
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("night", 10);
    assert!(!repertoire_tree::is_open(&ctx));
    repertoire_tree::request_open(&ctx);
    assert!(repertoire_tree::is_open(&ctx));
    repertoire_tree::close(&ctx);
    assert!(!repertoire_tree::is_open(&ctx));
}

#[test]
fn youtube_failure_keeps_local_sections_and_shows_retry_and_local_mode_hides_yt() {
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (playlists, cache, locals, radio) = sample_data();
    let (tx, _rx) = mpsc::channel();
    let mut ctrl = SearchController::default();
    ctrl.start_catalog("night", SearchFilter::Top);
    ctrl.catalog_started = false;

    let mut render_page = |uses_yt: bool, results: &mut AsyncState<SearchPage>| {
        let mut cat_q = "night".to_string();
        let mut filter = SearchFilter::Top;
        let mut sync = SyncQueue::default();
        let mut art = ArtworkCache::offline();
        let mut toast = None;
        let mut sel_pl = None;
        let mut loading = HashSet::new();
        let mut tab = GuiTab::Search;
        let mut reveal = RevealState::default();
        ctx.run(raw(1000.0, 800.0, Vec::new()), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = show(
                    ui,
                    SearchPageCtx {
                        lang: ResolvedLang::En,
                        pal: &pal,
                        fields: TrackRowFields::default(),
                        catalog_query: &mut cat_q,
                        filter: &mut filter,
                        results,
                        search: &mut ctrl,
                        playlists: &playlists,
                        playlist_cache: &cache,
                        local_tracks: &locals,
                        radio: &radio,
                        uses_youtube: uses_yt,
                        no_account: false,
                        offline_mode: false,
                        playing_video_id: None,
                        playing_local_path: None,
                        is_playing: false,
                        sync_queue: &mut sync,
                        artwork: &mut art,
                        toast: &mut toast,
                        selected_playlist_id: &mut sel_pl,
                        loading_playlists: &mut loading,
                        active_tab: &mut tab,
                        reveal: &mut reveal,
                        cmd_tx: &tx,
                    },
                );
            });
        })
    };

    let mut failed = AsyncState::Failed("request timed out".into());
    let labels_fail: Vec<String> = a11y_nodes(&render_page(true, &mut failed))
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(labels_fail.iter().any(|l| l == "Night Local"));
    assert!(labels_fail.iter().any(|l| l == "Night FM"));
    assert!(labels_fail.iter().any(|l| l == "Retry"));
    assert!(labels_fail.iter().any(|l| l.contains("didn't respond")));

    let mut idle = AsyncState::Idle;
    let labels_local: Vec<String> = a11y_nodes(&render_page(false, &mut idle))
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(labels_local.iter().any(|l| l == "Night Local"));
    assert!(!labels_local.iter().any(|l| l == "YouTube Music"));
    assert!(!labels_local.iter().any(|l| l == "Retry"));
}

#[test]
fn local_mode_disables_debounce_wakeup_and_stale_catalog_stays_hidden() {
    let (tx, rx) = mpsc::channel();
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("night", 10);
    ctrl.send_due(false, 500, &tx);
    assert_eq!(ctrl.due_in(500), None);
    assert!(!ctrl.live_loading);
    assert!(rx.try_recv().is_err());

    ctrl.start_catalog("first", SearchFilter::Top);
    assert!(ctrl.is_current_catalog("first", SearchFilter::Top));
    assert!(!ctrl.is_current_catalog("second", SearchFilter::Top));
}

#[path = "search_v2_tests.rs"]
mod v2_tests;

#[path = "search_dropdown_tests.rs"]
mod dropdown_tests;
