//! Headless V2 shell verification tests: layout breakpoints, TR/EN & 100/125% scaling,
//! source modes, top-bar Settings gear visibility, keyboard/mouse reachability, and V9 pill safety.

use std::sync::mpsc;
use std::time::Duration;

use eframe::App as _;
use eframe::egui;
use ytm_media::{Container, DownloadJob, DownloadSpec, JobId, JobState, Preset};

use crate::app::YtmGuiApp;
use crate::contracts::UiLang;
use crate::sidebar_mode::{SidebarMode, SourceScope, running_downloads_count, sidebar_mode_for};
use crate::state::{AppMode, GuiTab, WorkerEvent};
use crate::sync_queue::StagedOp;
use crate::tab_bar::{Workspace, workspace_of};
use crate::top_bar::{TopBarCtx, show_top_bar_with_metrics};

fn make_app(mode: Option<AppMode>, lang: UiLang) -> YtmGuiApp {
    let (cmd_tx, _cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    app.gui_config.app_mode = mode;
    app.gui_config.ui_lang = lang;
    app.gui_config.system_check_done = true;
    app.gui_config.greetings_enabled = false;
    app.apply_event(WorkerEvent::YtStartupSkipped);
    if let Some(earlier) = app.start_instant.checked_sub(Duration::from_secs(60)) {
        app.start_instant = earlier;
    }
    app
}

fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    ctx
}

fn raw_input(width: f32, height: f32, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, height),
        )),
        events,
        ..Default::default()
    }
}

#[test]
fn top_bar_settings_gear_visible_and_non_overlapping_across_matrix() {
    for lang in [UiLang::Tr, UiLang::En] {
        for (w, h) in [(560.0_f32, 480.0), (900.0, 600.0), (1280.0, 820.0)] {
            for scale in [1.0_f32, 1.25] {
                let mut app = make_app(Some(AppMode::YouTubeMusic), lang);
                app.sync_queue.push(StagedOp::DeletePlaylist {
                    playlist_id: "PL_PENDING".into(),
                    playlist_title: "Mix".into(),
                });
                let ctx = setup_ctx(scale);
                let pal = app.theme_state.palette;
                let logical_w = w / scale;
                let logical_h = h / scale;
                let sidebar_mode = sidebar_mode_for(logical_w, false);
                let system = crate::system_status::SystemStatus::default();
                let mut metrics = None;
                let mut top_bar_bottom = 0.0_f32;
                let resolved = app.lang();

                let account = app.account_view();
                for _ in 0..3 {
                    let _ = ctx.run(raw_input(logical_w, logical_h, Vec::new()), |ctx| {
                        let mut account_click = None;
                        let mut pending_nav = None;
                        let frame = egui::Frame::NONE
                            .fill(pal.bg_canvas)
                            .inner_margin(egui::Margin::symmetric(12, 8));
                        egui::TopBottomPanel::top("top_bar")
                            .exact_height(crate::tokens::TOP_BAR_HEIGHT)
                            .frame(frame)
                            .show_separator_line(false)
                            .show(ctx, |ui| {
                                metrics = Some(show_top_bar_with_metrics(
                                    ui,
                                    &mut TopBarCtx {
                                        lang: resolved,
                                        palette: &pal,
                                        sidebar_mode,
                                        sidebar_drawer_open: &mut app.sidebar_ui.drawer_open,
                                        uses_youtube: true,
                                        search_youtube: true,
                                        account,
                                        account_click: &mut account_click,
                                        session: &app.session,
                                        active_tab: &mut app.active_tab,
                                        selected_playlist_id: &mut app.selected_playlist_id,
                                        nav_history: &mut app.nav_history,
                                        pending_nav: &mut pending_nav,
                                        ui_scale: &mut app.ui_scale,
                                        gui_config: &mut app.gui_config,
                                        search_controller: &mut app.search_controller,
                                        catalog_query: &mut app.catalog_query,
                                        catalog_filter: app.catalog_filter,
                                        focus_search_once: false,
                                        status_bus: &mut app.status_bus,
                                        sync_queue: &mut app.sync_queue,
                                        sync_drawer_open: &mut app.sync_drawer_open,
                                        system: &system,
                                        now_ms: 0,
                                        cmd_tx: &app.cmd_tx,
                                    },
                                ));
                            });
                        top_bar_bottom = ctx.available_rect().top();
                    });
                }

                let m = metrics.expect("top bar rendered");
                assert!(
                    top_bar_bottom <= crate::tokens::TOP_BAR_HEIGHT + 2.0,
                    "top bar grew to {top_bar_bottom} at {w}x{h} scale={scale} {lang:?}"
                );
                assert!(
                    m.settings_rect.width() >= 28.0 && m.settings_rect.height() >= 28.0,
                    "settings gear too small: {:?} at {w}x{h} scale={scale} {lang:?}",
                    m.settings_rect
                );
                assert!(
                    m.settings_rect.right() <= logical_w + 1.0,
                    "settings gear clipped: right={} > logical_w={logical_w} ({w}x{h} scale={scale} {lang:?})",
                    m.settings_rect.right()
                );
                assert!(
                    !m.search_bar_rect.intersects(m.settings_rect),
                    "search bar {:?} overlaps settings gear {:?} at {w}x{h} scale={scale} {lang:?}",
                    m.search_bar_rect,
                    m.settings_rect
                );
            }
        }
    }
}

#[test]
fn full_shell_renders_cleanly_in_both_languages_and_scales() {
    for lang in [UiLang::Tr, UiLang::En] {
        for (w, h) in [(560.0_f32, 480.0), (900.0, 600.0), (1280.0, 820.0)] {
            for scale in [1.0_f32, 1.25] {
                let mut app = make_app(Some(AppMode::YouTubeMusic), lang);
                app.gui_config.font_scale = scale;
                app.active_tab = GuiTab::Dedupe;
                let ctx = setup_ctx(scale);
                let mut frame = eframe::Frame::_new_kittest();
                for _ in 0..3 {
                    let _ = ctx.run(raw_input(w / scale, h / scale, Vec::new()), |ctx| {
                        app.update(ctx, &mut frame);
                    });
                }
            }
        }
    }
}

#[test]
fn ctrl_comma_shortcut_opens_settings() {
    let mut app = make_app(Some(AppMode::Radio), UiLang::En);
    app.active_tab = GuiTab::Radio;
    let ctx = setup_ctx(1.0);
    let mut frame = eframe::Frame::_new_kittest();
    let event = egui::Event::Key {
        key: egui::Key::Comma,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::CTRL,
    };
    let mut input = raw_input(1280.0, 820.0, vec![event]);
    input.modifiers = egui::Modifiers::CTRL;
    let _ = ctx.run(input, |ctx| app.update(ctx, &mut frame));
    assert_eq!(app.active_tab, GuiTab::Settings);
}

#[test]
fn every_gui_tab_is_reachable_from_shell_ui_and_has_a_workspace() {
    for tab in GuiTab::ALL {
        let ws = workspace_of(tab);
        assert!(
            ws.sub_tabs().contains(&tab),
            "{tab:?} must belong to workspace {ws:?}"
        );
        // Verify every tab is covered by either sidebar, Studio bar, Home sub-tabs,
        // search bar, right drawer, top-bar Settings gear, or Account button.
        let reachable = matches!(
            ws,
            Workspace::HomeExplore
                | Workspace::Radio
                | Workspace::LocalLibrary
                | Workspace::Watch
                | Workspace::Download
                | Workspace::LibraryPlaylist
                | Workspace::Studio
                | Workspace::SettingsAuth
        );
        assert!(reachable, "{tab:?} has no shell entry point");
    }

    // Exercise keyboard focus/label accessibility across the expanded sidebar + Studio bar.
    let mut app = make_app(Some(AppMode::YouTubeMusic), UiLang::En);
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let mut frame = eframe::Frame::_new_kittest();
    app.active_tab = GuiTab::Dedupe;
    let out = ctx.run(raw_input(1280.0, 820.0, Vec::new()), |ctx| {
        app.update(ctx, &mut frame);
    });
    let tree = out
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(str::to_string))
        .collect();
    for expected in [
        "Home",
        "Radio",
        "Local files",
        "Liked songs",
        "Albums",
        "Watch",
        "Downloads",
        "Studio",
        "Find duplicates",
        "Smart route",
        "Sort playlist",
        "Compare and combine",
        "Playlist health",
        "Split by genre",
        "Changes",
        "Backups",
    ] {
        assert!(
            labels.iter().any(|l| l.contains(expected)),
            "expected accessible control containing {expected:?}, got {labels:?}"
        );
    }
    assert!(
        labels.iter().any(|l| l.contains("Settings")),
        "Settings gear missing from AccessKit tree: {labels:?}"
    );
}

#[test]
fn source_modes_scope_sidebar_and_hide_youtube_warnings() {
    let cases = [
        (
            AppMode::Radio,
            vec!["Radio", "Add source"],
            vec!["Studio", "Playlists", "Not connected"],
        ),
        (
            AppMode::LocalMusic,
            vec![
                "Local files",
                "Favorites",
                "Albums",
                "Artists",
                "Playlists",
                "Add source",
            ],
            vec!["Radio", "Studio", "Not connected"],
        ),
        (
            AppMode::WatchDownload,
            vec!["Watch", "Downloads", "Add source"],
            vec!["Radio", "Studio", "Playlists", "Not connected"],
        ),
    ];

    for (mode, must_have, must_omit) in cases {
        let mut app = make_app(Some(mode), UiLang::En);
        app.no_account = true;
        app.active_tab = mode.tab();
        let ctx = setup_ctx(1.0);
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run(raw_input(1280.0, 820.0, Vec::new()), |ctx| {
            app.update(ctx, &mut frame);
        });
        let tree = out
            .platform_output
            .accesskit_update
            .expect("accesskit tree");
        let labels: Vec<String> = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label().map(str::to_string))
            .collect();
        for needle in must_have {
            assert!(
                labels.iter().any(|l| l.contains(needle)),
                "{mode:?} missing {needle:?} in {labels:?}"
            );
        }
        for forbidden in must_omit {
            assert!(
                !labels.iter().any(|l| l.contains(forbidden)),
                "{mode:?} must not show {forbidden:?}, found in {labels:?}"
            );
        }
        assert!(!SourceScope::from_app_mode(Some(mode)).uses_youtube());
    }
}

#[test]
fn downloads_badge_counts_only_running_jobs() {
    let mk = |id: u64, state: JobState| DownloadJob {
        id: JobId(id),
        title: format!("job-{id}"),
        spec: DownloadSpec {
            url: "https://example.com".into(),
            out_dir: std::path::PathBuf::from("."),
            preset: Preset::Video {
                max_height: None,
                container: Container::Mp4,
            },
            embed_metadata: true,
            archive: None,
            no_playlist: true,
        },
        state,
        created_at: 0,
        updated_at: 0,
    };
    let jobs = vec![
        mk(1, JobState::Queued),
        mk(
            2,
            JobState::Running {
                pct: Some(42.0),
                speed_bps: None,
                eta_sec: None,
            },
        ),
        mk(
            3,
            JobState::Done {
                path: std::path::PathBuf::from("out.mp4"),
            },
        ),
    ];
    assert_eq!(running_downloads_count(&jobs), 1);
    assert_eq!(running_downloads_count(&jobs[..1]), 0);
}

#[test]
fn sidebar_breakpoint_returns_drawer_mode_on_560_width() {
    assert_eq!(sidebar_mode_for(560.0, false), SidebarMode::Drawer);
    assert_eq!(sidebar_mode_for(780.0, false), SidebarMode::Rail);
    assert_eq!(sidebar_mode_for(1280.0, false), SidebarMode::Expanded);
}
