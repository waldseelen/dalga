//! V2 regression tests for unified Search filters, modes, and multi-playlist library origins.

use std::sync::mpsc;

use eframe::egui;
use ytm_core::{Playlist, PlaylistPrivacy, RadioStation, SearchFilter};
use ytm_store::LocalTrack;

use super::{a11y_nodes, mk_track, raw, setup_ctx};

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

#[test]
fn radio_only_filters_and_local_filters_match_available_sources() {
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let (tx, _rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(tx, evt_rx, "./backups".to_string(), None);
    app.gui_config.app_mode = Some(crate::state::AppMode::Radio);
    app.radio.favorites.push(mk_station("r1", "Night FM"));
    app.search_controller.query = "night".into();
    app.catalog_query = "night".into();
    app.catalog_filter = SearchFilter::Songs;

    let out = ctx.run(raw(1000.0, 800.0, Vec::new()), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = crate::views::search::show_tab(ui, &mut app);
        });
    });
    let labels: Vec<String> = a11y_nodes(&out).into_iter().map(|(l, _)| l).collect();
    assert!(
        labels.iter().any(|l| l == "Night FM"),
        "Radio-only must show radio stations instead of staying on Songs: {labels:?}"
    );
    assert_eq!(app.catalog_filter, SearchFilter::Top);
    assert!(!labels.iter().any(|l| l == "Songs"));
    assert!(!labels.iter().any(|l| l == "Albums"));
    assert!(!labels.iter().any(|l| l == "Artists"));
    assert!(!labels.iter().any(|l| l == "Videos"));
    assert!(!labels.iter().any(|l| l == "Playlists"));

    // Local-only mode with local tracks offers All/Songs/Albums/Artists only (no Videos/Playlists).
    app.gui_config.app_mode = Some(crate::state::AppMode::LocalMusic);
    app.local_lib.tracks = vec![LocalTrack {
        path: "/m/night.flac".into(),
        mtime: 1,
        title: "Night Local".into(),
        artist: "Nora".into(),
        album: "Night Album".into(),
        duration_sec: Some(180),
        track_number: Some(1),
        cover_path: None,
    }]
    .into();
    app.catalog_filter = SearchFilter::Videos;
    let out_local = ctx.run(raw(1000.0, 800.0, Vec::new()), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = crate::views::search::show_tab(ui, &mut app);
        });
    });
    let local_labels: Vec<String> = a11y_nodes(&out_local).into_iter().map(|(l, _)| l).collect();
    assert_eq!(app.catalog_filter, SearchFilter::Top);
    assert!(local_labels.iter().any(|l| l == "All"));
    assert!(local_labels.iter().any(|l| l == "Songs"));
    assert!(local_labels.iter().any(|l| l == "Albums"));
    assert!(local_labels.iter().any(|l| l == "Artists"));
    assert!(!local_labels.iter().any(|l| l == "Videos"));
    assert!(!local_labels.iter().any(|l| l == "Playlists"));
}

#[test]
fn library_search_rows_keep_each_tracks_own_playlist_origin() {
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let (tx, _rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(tx, evt_rx, "./backups".to_string(), None);
    let mut t1 = mk_track("v1", "Night One", "Nora");
    t1.set_video_id = Some("sv-1".into());
    t1.position = 3;
    let mut t2 = mk_track("v2", "Night Two", "Nora");
    t2.set_video_id = Some("sv-2".into());
    t2.position = 7;
    app.playlist_cache.insert(
        "PL_A".into(),
        Playlist {
            id: "PL_A".into(),
            title: "Alpha".into(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 1,
            tracks: vec![t1],
        },
    );
    app.playlist_cache.insert(
        "PL_B".into(),
        Playlist {
            id: "PL_B".into(),
            title: "Beta".into(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 1,
            tracks: vec![t2],
        },
    );
    app.search_controller.query = "night".into();
    app.catalog_query = "night".into();
    app.catalog_filter = SearchFilter::Songs;

    let first = ctx.run(raw(1000.0, 800.0, Vec::new()), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let actions = crate::views::search::show_tab(ui, &mut app);
            crate::playback_ops::dispatch_play_actions(actions, &mut app);
        });
    });
    let row_pos = first
        .platform_output
        .accesskit_update
        .as_ref()
        .and_then(|u| {
            u.nodes.iter().find_map(|(_, n)| {
                let lbl = n.label().or_else(|| n.value())?;
                (lbl == "Night One" || lbl == "Night Two")
                    .then(|| n.bounds().map(|r| (r.x0 + 120.0, (r.y0 + r.y1) * 0.5)))
                    .flatten()
            })
        })
        .expect("library track row bounds");
    let pos = egui::pos2(row_pos.0 as f32, row_pos.1 as f32);
    let click = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let events = vec![
        egui::Event::PointerMoved(pos),
        click(true),
        click(false),
        click(true),
        click(false),
    ];
    let _ = ctx.run(raw(1000.0, 800.0, events), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let actions = crate::views::search::show_tab(ui, &mut app);
            crate::playback_ops::dispatch_play_actions(actions, &mut app);
        });
    });

    assert_eq!(
        app.play_queue.tracks().len(),
        2,
        "both library tracks queued"
    );
    for (idx, item) in app.play_queue.tracks().iter().enumerate() {
        let vid = item.video_id().expect("video_id");
        let expected_pl = if vid == "v1" { "PL_A" } else { "PL_B" };
        let expected_pos = if vid == "v1" { 3 } else { 7 };
        let origin = app.play_queue.origin_at(idx).expect("origin");
        assert!(
            origin.list.is_playlist(expected_pl),
            "track {vid} at queue index {idx} had origin {:?}, expected {expected_pl}",
            origin.list
        );
        assert_eq!(origin.entry.position, expected_pos);
    }

    // Advancing from track 0 to track 1 switches current_origin() to the second playlist.
    assert!(app.play_queue.jump_to(0).is_some());
    let first_pl = app.play_queue.current_origin().unwrap().list.clone();
    assert!(app.play_queue.advance().is_some());
    let second_pl = app.play_queue.current_origin().unwrap().list.clone();
    assert_ne!(first_pl, second_pl);
}

#[test]
fn clicking_local_album_in_search_sets_albums_subview_and_local_detail() {
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let (tx, _rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(tx, evt_rx, "./backups".to_string(), None);
    app.gui_config.app_mode = Some(crate::state::AppMode::LocalMusic);
    app.local_lib.sub_view = crate::local_state::LocalSubView::Songs;
    app.local_lib.tracks = vec![LocalTrack {
        path: "/m/night.flac".into(),
        mtime: 1,
        title: "Track One".into(),
        artist: "Nora".into(),
        album: "Night Album".into(),
        duration_sec: Some(180),
        track_number: Some(1),
        cover_path: None,
    }]
    .into();
    app.search_controller.query = "night".into();
    app.catalog_query = "night".into();
    app.catalog_filter = SearchFilter::Albums;

    let first = ctx.run(raw(1000.0, 800.0, Vec::new()), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = crate::views::search::show_tab(ui, &mut app);
        });
    });
    let pos_opt = first
        .platform_output
        .accesskit_update
        .as_ref()
        .and_then(|u| {
            u.nodes.iter().find_map(|(_, n)| {
                let lbl = n.label().or_else(|| n.value())?;
                (lbl == "Night Album")
                    .then(|| n.bounds().map(|r| (r.x0 + 80.0, (r.y0 + r.y1) * 0.5)))
                    .flatten()
            })
        })
        .expect("local album row bounds");
    let pos = egui::pos2(pos_opt.0 as f32, pos_opt.1 as f32);
    let click = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let _ = ctx.run(
        raw(
            1000.0,
            800.0,
            vec![egui::Event::PointerMoved(pos), click(true), click(false)],
        ),
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = crate::views::search::show_tab(ui, &mut app);
            });
        },
    );
    assert_eq!(app.active_tab, crate::state::GuiTab::LocalLibrary);
    assert_eq!(
        app.local_lib.sub_view,
        crate::local_state::LocalSubView::Albums
    );
    assert_eq!(
        crate::views::local_library_detail::LocalDetail::load(&ctx),
        Some(crate::views::local_library_detail::LocalDetail::Album {
            album: "Night Album".into(),
            artist: "Nora".into(),
        })
    );
}
