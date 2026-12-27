//! Empty/error states and narrow-viewport (Turkish @ 125% in 560x480) layout checks for lane 3B.

use std::sync::Arc;

use eframe::egui::{self, Vec2};
use ytm_core::{
    ArtistRef, BROWSE_HOME, BrowseCard, BrowseCardKind, BrowsePage, BrowsePageKind, BrowseSection,
};
use ytm_store::{LocalPlaylist, LocalTrack};

use super::{mk_station, mk_track, new_app, raw_input, setup_ctx};
use crate::contracts::{AccentPalette, UiLang};
use crate::i18n::ResolvedLang;
use crate::local_state::LocalSubView;
use crate::play_origin::ListOrigin;
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::theme::Palette;
use crate::views::{browse, home_explore_nav, local_library, radio, watch};

#[test]
fn empty_and_error_states_render_cleanly() {
    let ctx = setup_ctx();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (mut app, _rx) = new_app();
    app.radio.opened_once = true;
    app.local_lib.loaded_once = true;

    let run = |f: &mut dyn FnMut(&mut egui::Ui)| {
        let out = ctx.run(raw_input(egui::vec2(720.0, 480.0), 1.0, vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| f(ui));
        });
        assert!(!out.shapes.is_empty());
    };

    for state in [
        AsyncState::Idle,
        AsyncState::Failed("network down".to_string()),
    ] {
        run(&mut |ui| {
            let mut target = BROWSE_HOME.to_string();
            let _ = browse::show(
                ui,
                browse::BrowseCtx {
                    lang: ResolvedLang::En,
                    pal,
                    browse_target: &mut target,
                    browse_state: &state,
                    browse_from_cache: false,
                    play_queue: &app.play_queue,
                    playlists: &[],
                    sync_queue: &mut app.sync_queue,
                    artwork: &mut app.artwork,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
        });
    }

    for sub in [RadioSubView::Favorites, RadioSubView::Recent] {
        app.radio.sub_view = sub;
        run(&mut |ui| radio::show(ui, &mut app));
    }

    app.local_lib.tracks = Arc::from(Vec::new());
    run(&mut |ui| local_library::show(ui, &mut app));
    run(&mut |ui| watch::show(ui, &mut app));
}

#[test]
fn turkish_at_125_percent_in_560x480_stays_inside_window() {
    let ctx = setup_ctx();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (mut app, _rx) = new_app();
    app.gui_config.ui_lang = UiLang::Tr;
    app.radio.opened_once = true;
    app.local_lib.loaded_once = true;

    let logical = Vec2::new(560.0 / 1.25, 480.0 / 1.25);
    let check = |name: &str, f: &mut dyn FnMut(&mut egui::Ui)| {
        let mut right_edge = 0.0_f32;
        for _ in 0..2 {
            let _ = ctx.run(raw_input(logical, 1.25, vec![]), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    f(ui);
                    right_edge = ui.min_rect().right();
                });
            });
        }
        assert!(
            right_edge <= logical.x + 1.0,
            "{name} overflowed 560x480@125% TR: right={right_edge} > {}",
            logical.x
        );
    };

    app.play_queue
        .start_with(vec![mk_track("v0", "Uzun Şarkı Adı")], 0, 1);
    let page = BrowsePage {
        browse_id: BROWSE_HOME.to_string(),
        kind: BrowsePageKind::Home,
        title: "Ana Sayfa".to_string(),
        subtitle: None,
        artists: Vec::new(),
        thumbnail_url: None,
        sections: vec![BrowseSection {
            title: "Yeniden Dinle".to_string(),
            cards: vec![BrowseCard {
                kind: BrowseCardKind::Album,
                browse_id: Some("MPRE-1".to_string()),
                video_id: None,
                title: "Çok Uzun Albüm Başlığı".to_string(),
                subtitle: "Sanatçı".to_string(),
                thumbnail_url: None,
            }],
            tracks: vec![mk_track("v1", "Şarkı")],
            browse_id: None,
            browse_params: None,
        }],
        tracks: Vec::new(),
        continuation: None,
    };
    let ready = AsyncState::Ready(page);
    check("home", &mut |ui| {
        let _ = home_explore_nav::show(ui, &pal, ResolvedLang::Tr, GuiTab::Browse, BROWSE_HOME);
        let mut target = BROWSE_HOME.to_string();
        let _ = browse::show(
            ui,
            browse::BrowseCtx {
                lang: ResolvedLang::Tr,
                pal,
                browse_target: &mut target,
                browse_state: &ready,
                browse_from_cache: false,
                play_queue: &app.play_queue,
                playlists: &[],
                sync_queue: &mut app.sync_queue,
                artwork: &mut app.artwork,
                toast: &mut app.toast,
                cmd_tx: &app.cmd_tx,
            },
        );
    });

    let album = AsyncState::Ready(BrowsePage {
        browse_id: "MPRE-1".to_string(),
        kind: BrowsePageKind::Album,
        title: "Çok Uzun Bir Albüm Adı Örneği".to_string(),
        subtitle: Some("Açıklama metni".to_string()),
        artists: vec![ArtistRef {
            name: "Sanatçı".to_string(),
            browse_id: Some("UC-1".to_string()),
        }],
        thumbnail_url: None,
        sections: Vec::new(),
        tracks: vec![mk_track("v1", "Şarkı")],
        continuation: None,
    });
    check("album", &mut |ui| {
        let mut target = "MPRE-1".to_string();
        let _ = browse::show(
            ui,
            browse::BrowseCtx {
                lang: ResolvedLang::Tr,
                pal,
                browse_target: &mut target,
                browse_state: &album,
                browse_from_cache: false,
                play_queue: &app.play_queue,
                playlists: &[],
                sync_queue: &mut app.sync_queue,
                artwork: &mut app.artwork,
                toast: &mut app.toast,
                cmd_tx: &app.cmd_tx,
            },
        );
    });

    app.radio.country_stations =
        AsyncState::Ready(Arc::from(vec![mk_station(0, "Radyo İstasyonu")]));
    for sub in [
        RadioSubView::Country,
        RadioSubView::Explore,
        RadioSubView::Favorites,
        RadioSubView::Recent,
        RadioSubView::Search,
    ] {
        app.radio.sub_view = sub;
        check(&format!("radio-{sub:?}"), &mut |ui| {
            radio::show(ui, &mut app)
        });
    }

    check("local-empty", &mut |ui| local_library::show(ui, &mut app));
    app.local_lib.tracks = Arc::from(vec![LocalTrack {
        path: "/m/a.flac".to_string(),
        mtime: 1,
        title: "Şarkı".to_string(),
        artist: "Sanatçı".to_string(),
        album: "Albüm".to_string(),
        duration_sec: Some(180),
        track_number: Some(1),
        cover_path: None,
    }]);
    app.local_lib.playlists = vec![LocalPlaylist {
        id: "lp1".to_string(),
        name: "Listem".to_string(),
        track_paths: vec!["/m/a.flac".to_string()],
    }];
    for sub in [
        LocalSubView::Songs,
        LocalSubView::Albums,
        LocalSubView::Artists,
        LocalSubView::Playlists,
        LocalSubView::Favorites,
    ] {
        app.local_lib.sub_view = sub;
        check(&format!("local-{sub:?}"), &mut |ui| {
            local_library::show(ui, &mut app)
        });
    }

    check("watch", &mut |ui| watch::show(ui, &mut app));

    // Narrow Radio with filter panel open: panel is bounded/scrollable so list stays visible.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("radio_narrow_filters_open"), true));
    app.radio.sub_view = RadioSubView::Country;
    app.radio.countries = AsyncState::Ready(
        (0..20)
            .map(|i| ytm_core::RadioCountry {
                name: format!("Country {i}"),
                code: format!("C{i}"),
                station_count: 10,
            })
            .collect(),
    );
    app.radio.top_tags = AsyncState::Ready(
        (0..20)
            .map(|i| ytm_core::RadioTag {
                name: format!("tag{i}"),
                station_count: 10,
            })
            .collect(),
    );
    let mut filter_bottom = 0.0_f32;
    let mut station_y = 0.0_f32;
    let out = ctx.run(raw_input(logical, 1.25, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            radio::show(ui, &mut app);
            assert!(
                ui.min_rect().right() <= logical.x + 1.0,
                "radio open filters overflowed horizontally"
            );
            filter_bottom = ui.min_rect().bottom();
        });
    });
    for shape in &out.shapes {
        if let egui::Shape::Text(t) = &shape.shape
            && t.galley.text().contains("Radyo İstasyonu")
        {
            station_y = t.pos.y;
        }
    }
    assert!(
        station_y > 0.0 && station_y < logical.y - 24.0,
        "station row should remain visible with open narrow filters: station_y={station_y}, h={}",
        logical.y
    );
    assert!(filter_bottom <= logical.y + 4.0);
}

#[test]
fn regression_checks_for_astra_findings() {
    let ctx = setup_ctx();
    let (mut app, rx) = new_app();
    // 1. Saved radio_country is loaded on first open (not shadowed by default "TR").
    app.gui_config.radio_country = "DE".to_string();
    let _ = ctx.run(raw_input(egui::vec2(800.0, 500.0), 1.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| radio::show(ui, &mut app));
    });
    assert_eq!(app.radio.selected_country, "DE");

    // 2. Radio reveal switching to another country loads that country instead of dropping target.
    app.radio.country_stations = AsyncState::Ready(Arc::from(vec![mk_station(1, "DE One")]));
    let tr_station = mk_station(9, "TR Nine");
    let item = crate::radio_state::station_to_playable(&tr_station);
    app.play_queue.start_with_items_from(
        vec![item],
        ListOrigin::RadioStations {
            country_code: "TR".to_string(),
        },
        0,
        1,
    );
    crate::reveal::reveal_playing_entry(&mut app);
    assert_eq!(app.radio.selected_country, "TR");
    assert!(rx.try_iter().any(
        |c| matches!(c, WorkerCmd::RadioSelectCountry { country_code, .. } if country_code == "TR")
    ));
    // Render while still holding stale DE list: target must NOT be consumed yet.
    app.radio.country_stations = AsyncState::Ready(Arc::from(vec![mk_station(1, "DE One")]));
    let _ = ctx.run(raw_input(egui::vec2(800.0, 500.0), 1.0, vec![]), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| radio::show(ui, &mut app));
    });
    assert!(app.reveal.target.is_some());

    // 3. Same-named album with different artist must not open wrong artist's album.
    app.local_lib.tracks = Arc::from(vec![LocalTrack {
        path: "/m/other.flac".to_string(),
        mtime: 1,
        title: "Hit".to_string(),
        artist: "Other Artist".to_string(),
        album: "Greatest Hits".to_string(),
        duration_sec: Some(200),
        track_number: Some(1),
        cover_path: None,
    }]);
    let queen_item = crate::media_source::PlayableItem {
        title: "Bohemian".to_string(),
        artists: vec![ArtistRef {
            name: "Queen".to_string(),
            browse_id: None,
        }],
        album: Some(ytm_core::AlbumRef {
            name: "Greatest Hits".to_string(),
            browse_id: None,
        }),
        duration_sec: Some(300),
        artwork: None,
        set_video_id: None,
        source: crate::media_source::MediaSource::LocalFile {
            path: "/m/queen.flac".to_string(),
        },
    };
    crate::reveal::open_track_link(
        &queen_item,
        crate::reveal::MetadataLinkTarget::Album,
        &mut app,
    );
    assert!(
        app.reveal.target.is_none(),
        "must not jump to Other Artist's Greatest Hits"
    );
}
