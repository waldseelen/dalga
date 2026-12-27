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
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, GuiTab};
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
}
