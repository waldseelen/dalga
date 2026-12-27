//! Headless egui tests for lane 3B listening pages:
//! - shelf card click opens and hover Play plays without moving layout geometry
//! - radio single-click tunes and reveal scrolls to the station (clearing hiding filters)
//! - local artist/album link opens the matching detail (including case differences)

use std::sync::{Arc, mpsc};

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{
    AlbumRef, ArtistRef, BrowseCard, BrowseCardKind, MusicVideoType, RadioStation, Track,
    TrackAvailability,
};
use ytm_store::LocalTrack;

use crate::app::YtmGuiApp;
use crate::artwork::ArtworkCache;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::media_source::PlayableItem;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::player::PlayerSnapshot;
use crate::reveal::{MetadataLinkTarget, open_track_link, reveal_playing_entry};
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::home_cards::{ShelfUiEnv, render_shelf_card};
use crate::views::local_library;
use crate::views::local_library_detail::LocalDetail;
use crate::views::radio;
use crate::views::radio_list::{RadioListAction, show_station_rows_with_reveal};

#[path = "home_lane3b_layout_tests.rs"]
mod layout_tests;

pub(super) fn setup_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    egui_extras::install_image_loaders(&ctx);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    crate::theme::apply_palette(&ctx, &pal, false, 1.0);
    ctx
}

pub(super) fn new_app() -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    app.artwork = ArtworkCache::offline();
    (app, cmd_rx)
}

pub(super) fn mk_station(i: usize, name: &str) -> RadioStation {
    RadioStation {
        stationuuid: format!("u-{i}"),
        name: name.to_string(),
        url: format!("https://stream.example/{i}.mp3"),
        url_resolved: String::new(),
        homepage: String::new(),
        favicon: String::new(),
        countrycode: "TR".to_string(),
        country: "Turkey".to_string(),
        tags: "jazz".to_string(),
        codec: "MP3".to_string(),
        bitrate: 128,
        votes: 1,
        clickcount: 1,
        hls: false,
    }
}

pub(super) fn mk_track(vid: &str, title: &str) -> Track {
    Track {
        video_id: vid.to_string(),
        set_video_id: None,
        position: 0,
        title: title.to_string(),
        artists: vec![ArtistRef {
            name: "Artist One".to_string(),
            browse_id: Some("UC-1".to_string()),
        }],
        album: Some(AlbumRef {
            name: "Album One".to_string(),
            browse_id: Some("MPRE-1".to_string()),
        }),
        duration_sec: Some(200),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

pub(super) fn raw_input(size: Vec2, ppp: f32, events: Vec<egui::Event>) -> egui::RawInput {
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    input
}

fn click_events(pos: Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn card_click_opens_and_hover_play_plays_without_layout_movement() {
    let ctx = setup_ctx();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let mut artwork = ArtworkCache::offline();
    let mut sync_queue = SyncQueue::default();
    let mut toast = None;

    let album_card = BrowseCard {
        kind: BrowseCardKind::Album,
        browse_id: Some("MPRE-ALB".to_string()),
        video_id: None,
        title: "Night Album".to_string(),
        subtitle: "Artist".to_string(),
        thumbnail_url: None,
    };
    let track_card = BrowseCard {
        kind: BrowseCardKind::Track,
        browse_id: None,
        video_id: Some("vid-99".to_string()),
        title: "Night Drive".to_string(),
        subtitle: "Artist".to_string(),
        thumbnail_url: None,
    };

    let mut run_shelf = |events: Vec<egui::Event>| -> (Rect, Vec<PlayAction>) {
        let mut actions = Vec::new();
        let mut shelf_rect = Rect::NOTHING;
        let _ = ctx.run(raw_input(egui::vec2(800.0, 400.0), 1.0, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut env = ShelfUiEnv {
                    lang: ResolvedLang::En,
                    playlists: &[],
                    sync_queue: &mut sync_queue,
                    artwork: &mut artwork,
                    toast: &mut toast,
                    actions: &mut actions,
                };
                shelf_rect = ui
                    .horizontal(|ui| {
                        let id0 = ui.make_persistent_id("test_album_card");
                        render_shelf_card(ui, &pal, &album_card, id0, 148.0, &mut env);
                        let id1 = ui.make_persistent_id("test_track_card");
                        render_shelf_card(ui, &pal, &track_card, id1, 148.0, &mut env);
                    })
                    .response
                    .rect;
            });
        });
        (shelf_rect, actions)
    };

    let (idle_rect, _) = run_shelf(vec![]);
    let (idle_rect2, _) = run_shelf(vec![]);
    assert_eq!(idle_rect, idle_rect2);

    // Hover over track card cover: layout rect must remain identical.
    let track_cover_center = Pos2::new(idle_rect.left() + 148.0 + 74.0, idle_rect.top() + 74.0);
    let (hover_rect, _) = run_shelf(vec![egui::Event::PointerMoved(track_cover_center)]);
    assert_eq!(
        idle_rect, hover_rect,
        "hover play overlay must not move shelf layout"
    );

    // Click the overlay Play button in bottom-right of the track cover.
    let play_pos = Pos2::new(
        idle_rect.left() + 148.0 + 148.0 - 26.0,
        idle_rect.top() + 148.0 - 26.0,
    );
    let _ = run_shelf(vec![egui::Event::PointerMoved(play_pos)]);
    let (_, play_actions) = run_shelf(click_events(play_pos));
    assert!(
        play_actions.iter().any(
            |a| matches!(a, PlayAction::PlayFromList { tracks, .. } if tracks[0].video_id == "vid-99")
        ),
        "expected PlayFromList for track card play overlay, got {play_actions:?}"
    );

    // Click the album card: emits OpenBrowse.
    let album_pos = Pos2::new(idle_rect.left() + 74.0, idle_rect.top() + 74.0);
    let (_, open_actions) = run_shelf(click_events(album_pos));
    assert!(
        open_actions
            .iter()
            .any(|a| matches!(a, PlayAction::OpenBrowse(id) if id == "MPRE-ALB")),
        "expected OpenBrowse for album card click, got {open_actions:?}"
    );
}

#[test]
fn radio_single_click_tunes_and_reveal_scrolls_to_station() {
    let ctx = setup_ctx();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (mut app, _rx) = new_app();
    app.radio.opened_once = true;
    let stations: Vec<RadioStation> = (0..60)
        .map(|i| mk_station(i, &format!("Station {i}")))
        .collect();
    app.radio.country_stations = AsyncState::Ready(Arc::from(stations.clone()));
    app.radio.local_filter = "nonexistent".to_string();

    let refs: Vec<&RadioStation> = stations.iter().collect();
    let snap = PlayerSnapshot::default();
    let _ = ctx.run(raw_input(egui::vec2(700.0, 400.0), 1.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = show_station_rows_with_reveal(
                ui,
                &pal,
                ResolvedLang::En,
                &refs,
                &app.radio,
                &snap,
                &mut app.artwork,
                &app.cmd_tx,
                None,
                None,
            );
        });
    });
    let mut clicked = None;
    let _ = ctx.run(
        raw_input(
            egui::vec2(700.0, 400.0),
            1.0,
            click_events(Pos2::new(120.0, 28.0)),
        ),
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                clicked = show_station_rows_with_reveal(
                    ui,
                    &pal,
                    ResolvedLang::En,
                    &refs,
                    &app.radio,
                    &snap,
                    &mut app.artwork,
                    &app.cmd_tx,
                    None,
                    None,
                );
            });
        },
    );
    assert!(
        matches!(clicked, Some(RadioListAction::Play(ref st)) if st.stationuuid == "u-0"),
        "single click must tune station 0, got {clicked:?}"
    );

    let target_item = crate::radio_state::station_to_playable(&stations[50]);
    app.play_queue.start_with_items_from(
        vec![target_item],
        ListOrigin::RadioStations {
            country_code: "TR".to_string(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app);
    for _ in 0..3 {
        let _ = ctx.run(raw_input(egui::vec2(900.0, 460.0), 1.0, vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                radio::show(ui, &mut app);
            });
        });
    }
    assert!(
        app.radio.local_filter.is_empty(),
        "reveal should clear filter hiding the station"
    );
    assert!(
        app.reveal.target.is_none(),
        "reveal target must be consumed"
    );
    assert_eq!(
        app.reveal
            .highlight
            .as_ref()
            .map(|h| h.entry.item_id.as_str()),
        Some("u-50")
    );
}

#[test]
fn local_artist_and_album_links_open_detail_case_insensitively() {
    let ctx = setup_ctx();
    let (mut app, _rx) = new_app();
    app.local_lib.loaded_once = true;
    app.local_lib.tracks = Arc::from(vec![LocalTrack {
        path: "/music/track.flac".to_string(),
        mtime: 1,
        title: "Track".to_string(),
        artist: "Duman".to_string(),
        album: "Belki Alisman Lazim".to_string(),
        duration_sec: Some(210),
        track_number: Some(1),
        cover_path: None,
    }]);

    let wrong_case = PlayableItem {
        title: "Track".to_string(),
        artists: vec![ArtistRef {
            name: "duman".to_string(),
            browse_id: None,
        }],
        album: Some(AlbumRef {
            name: "belki alisman lazim".to_string(),
            browse_id: None,
        }),
        duration_sec: Some(210),
        artwork: None,
        set_video_id: None,
        source: crate::media_source::MediaSource::LocalFile {
            path: "/music/track.flac".to_string(),
        },
    };

    open_track_link(&wrong_case, MetadataLinkTarget::Artist(0), &mut app);
    let _ = ctx.run(raw_input(egui::vec2(800.0, 500.0), 1.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| local_library::show(ui, &mut app));
    });
    assert_eq!(
        LocalDetail::load(&ctx),
        Some(LocalDetail::Artist {
            artist: "Duman".to_string()
        })
    );
    assert!(
        app.reveal.target.is_none(),
        "link target consumed for Back button"
    );

    LocalDetail::clear(&ctx);
    open_track_link(&wrong_case, MetadataLinkTarget::Album, &mut app);
    let _ = ctx.run(raw_input(egui::vec2(800.0, 500.0), 1.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| local_library::show(ui, &mut app));
    });
    assert_eq!(
        LocalDetail::load(&ctx),
        Some(LocalDetail::Album {
            album: "Belki Alisman Lazim".to_string(),
            artist: "Duman".to_string(),
        })
    );
}
