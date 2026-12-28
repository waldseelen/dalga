use ytm_core::{MusicVideoType, PlaylistPrivacy, TrackAvailability};

use super::*;

fn mk_playlist(id: &str, tracks: Vec<Track>) -> Playlist {
    Playlist {
        id: id.to_string(),
        title: id.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: tracks.len(),
        tracks,
    }
}

#[test]
fn stage_move_tracks_creates_single_entry_and_single_undo_reverts_both() {
    let track = Track {
        video_id: "V1".to_string(),
        set_video_id: Some("S1".to_string()),
        position: 0,
        title: "Song".to_string(),
        artists: Vec::new(),
        album: None,
        duration_sec: Some(120),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    };
    let mut cache = HashMap::new();
    cache.insert("SRC".to_string(), mk_playlist("SRC", vec![track.clone()]));
    cache.insert("DST".to_string(), mk_playlist("DST", Vec::new()));

    let mut q = SyncQueue::default();
    let mut toast = None;
    stage_move_tracks(
        &mut q,
        ("SRC", "Src"),
        ("DST", "Dst"),
        vec![track],
        &mut toast,
        ResolvedLang::En,
    );

    assert_eq!(q.len(), 1);
    assert!(matches!(q.entries()[0].op, StagedOp::MoveTracks { .. }));
    assert!(q.working_playlist("SRC", &cache).unwrap().tracks.is_empty());
    assert_eq!(q.working_playlist("DST", &cache).unwrap().tracks.len(), 1);

    let eid = q.last_entry_id().expect("entry id");
    assert!(q.remove_entry(eid));
    assert_eq!(q.working_playlist("SRC", &cache).unwrap().tracks.len(), 1);
    assert!(q.working_playlist("DST", &cache).unwrap().tracks.is_empty());
}

#[test]
fn escape_with_right_drawer_and_search_dropdown_closes_dropdown_first() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    app.right_drawer = crate::right_drawer::RightDrawerTab::Queue;
    app.search_controller.dropdown_open = true;
    app.search_bar_rect =
        egui::Rect::from_min_size(egui::pos2(200.0, 8.0), egui::vec2(300.0, 32.0));

    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, 1.0);
    let esc = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 820.0),
        )),
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let _ = ctx.run(esc, |ctx| {
        crate::app_shell::update(&mut app, ctx);
    });
    assert!(
        !app.search_controller.dropdown_open,
        "Escape must close search dropdown first"
    );
    assert_eq!(
        app.right_drawer,
        crate::right_drawer::RightDrawerTab::Queue,
        "right drawer must remain open after first Escape"
    );
}

fn esc_input(size: egui::Vec2) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events: vec![
            egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    }
}

#[test]
fn escape_closes_exactly_one_layer_per_press_in_canonical_order() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    let ctx = egui::Context::default();
    let narrow = egui::vec2(600.0, 500.0);

    // Arm all 7 layers at once.
    app.active_tab = crate::state::GuiTab::Inspector;
    app.palette_open = true; // 1. modal
    ctx.memory_mut(|m| m.open_popup(egui::Id::new("test_popup"))); // 2. popup
    app.search_controller.dropdown_open = true; // 3. search dropdown
    app.search_bar_rect =
        egui::Rect::from_min_size(egui::pos2(100.0, 8.0), egui::vec2(200.0, 32.0));
    app.lightbox.open("T", "A", "https://example.com/a.jpg"); // 4. lightbox
    app.right_drawer = crate::right_drawer::RightDrawerTab::Queue; // 5. drawer overlay
    app.sidebar_ui.drawer_open = true; // 6. sidebar drawer
    app.inspect_selected.insert(0); // 7. selection
    app.inspect_focused_row = Some(0);

    let press_esc = |app: &mut crate::app::YtmGuiApp| {
        let mut consumed = false;
        let _ = ctx.run(esc_input(narrow), |ctx| {
            let handled = consume_top_escape_layer(ctx, app);
            consumed = handled && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        });
        assert!(consumed, "Escape press must be handled and consumed");
    };

    // 1. Modal
    press_esc(&mut app);
    assert!(!app.palette_open);
    assert!(ctx.memory(|m| m.any_popup_open()));

    // 2. Open menu or popup
    press_esc(&mut app);
    assert!(!ctx.memory(|m| m.any_popup_open()));
    assert!(app.search_controller.dropdown_open);

    // 3. Search dropdown
    press_esc(&mut app);
    assert!(!app.search_controller.dropdown_open);
    assert!(app.lightbox.is_open());

    // 4. Lightbox
    press_esc(&mut app);
    assert!(!app.lightbox.is_open());
    assert!(app.right_drawer.is_open());

    // 5. Drawer overlay
    press_esc(&mut app);
    assert!(!app.right_drawer.is_open());
    assert!(app.sidebar_ui.drawer_open);

    // 6. Sidebar drawer
    press_esc(&mut app);
    assert!(!app.sidebar_ui.drawer_open);
    assert!(!app.inspect_selected.is_empty());

    // 7. Selection
    press_esc(&mut app);
    assert!(app.inspect_selected.is_empty());
    assert!(app.inspect_focused_row.is_none());
}

#[test]
fn first_run_mode_picker_consumes_escape_without_closing_lower_layers() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    app.gui_config.app_mode = None;
    app.mode_picker_open = true;
    app.lightbox.open("T", "A", "https://example.com/a.jpg");

    let ctx = egui::Context::default();
    let _ = ctx.run(esc_input(egui::vec2(800.0, 600.0)), |ctx| {
        assert!(consume_top_escape_layer(ctx, &mut app));
        assert!(!ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    });
    assert!(app.mode_picker_open, "first-run mode picker stays open");
    assert!(app.lightbox.is_open(), "lightbox beneath stays open");
}

#[test]
fn escape_closes_sync_drawer_before_sidebar_or_selection() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    app.active_tab = crate::state::GuiTab::Inspector;
    app.sync_drawer_open = true;
    app.sidebar_ui.drawer_open = true;
    app.inspect_selected.insert(0);

    let ctx = egui::Context::default();
    let _ = ctx.run(esc_input(egui::vec2(600.0, 500.0)), |ctx| {
        assert!(consume_top_escape_layer(ctx, &mut app));
        assert!(!ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    });
    assert!(!app.sync_drawer_open);
    assert!(app.sidebar_ui.drawer_open);
    assert!(!app.inspect_selected.is_empty());
}

#[test]
fn escape_ignores_auto_repeat_and_reserves_for_recent_context_menu() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    app.lightbox.open("T", "A", "https://example.com/a.jpg");
    let ctx = egui::Context::default();

    // First press holds Escape down (no release event), then a held repeat must NOT close lightbox.
    let hold_esc = |repeat: bool| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let _ = ctx.run(hold_esc(false), |ctx| {
        assert!(consume_top_escape_layer(ctx, &mut app));
    });
    assert!(!app.lightbox.is_open());

    // Reopen while Escape is still held; the auto-repeat event must NOT close it and must be eaten.
    app.lightbox.open("T", "A", "https://example.com/a.jpg");
    let _ = ctx.run(hold_esc(true), |ctx| {
        assert!(!consume_top_escape_layer(ctx, &mut app));
        assert!(!ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    });
    assert!(app.lightbox.is_open());

    // Release Escape before testing context-menu reservation.
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |_ctx| {},
    );

    // Recent context menu reserves Escape without closing lightbox beneath it.
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        crate::interaction::mark_context_menu_open(ctx);
    });
    let _ = ctx.run(esc_input(egui::vec2(800.0, 600.0)), |ctx| {
        assert!(consume_top_escape_layer(ctx, &mut app));
        assert!(crate::interaction::escape_reserved_for_menu(ctx));
    });
    assert!(app.lightbox.is_open());
}
