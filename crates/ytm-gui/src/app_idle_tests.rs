//! Runs the whole window without a screen and reads when egui was asked to draw again.

use std::sync::mpsc;
use std::time::Duration;

use eframe::App as _;
use eframe::egui;

use crate::app::YtmGuiApp;
use crate::media_source::PlayableItem;
use crate::state::{AppMode, GuiTab, WorkerCmd, WorkerEvent};

struct Headless {
    app: YtmGuiApp,
    ctx: egui::Context,
    frame: eframe::Frame,
    focused: bool,
}

impl Headless {
    fn new() -> Self {
        Self::with_commands().0
    }

    fn with_commands() -> (Self, mpsc::Receiver<WorkerCmd>) {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (_evt_tx, evt_rx) = mpsc::channel();
        let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
        app.gui_config.app_mode = Some(AppMode::Radio);
        app.gui_config.system_check_done = true;
        app.gui_config.greetings_enabled = false;
        app.apply_event(WorkerEvent::YtStartupSkipped);
        // Past the launch splash.
        if let Some(earlier) = app.start_instant.checked_sub(Duration::from_secs(60)) {
            app.start_instant = earlier;
        }
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        crate::fonts::install(&ctx);
        crate::theme::apply_theme(&ctx, true, 1.0);
        let win = Self {
            app,
            ctx,
            frame: eframe::Frame::_new_kittest(),
            focused: true,
        };
        (win, cmd_rx)
    }

    /// Draw until the layout has settled, then return the requested delay to the next frame.
    fn settled_delay(&mut self) -> Duration {
        let mut delay = Duration::ZERO;
        for step in 0..40 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 820.0),
                )),
                time: Some(f64::from(step) * 0.1),
                focused: self.focused,
                ..Default::default()
            };
            if let Some(vp) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
                vp.focused = Some(self.focused);
            }
            let (app, frame) = (&mut self.app, &mut self.frame);
            let out = self.ctx.run(input, |ctx| app.update(ctx, frame));
            delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        }
        delay
    }
}

fn is_asleep(delay: Duration) -> bool {
    delay > Duration::from_secs(3600)
}

#[test]
fn an_idle_window_and_an_unread_error_do_not_redraw() {
    let mut win = Headless::new();
    assert!(is_asleep(win.settled_delay()), "idle");
    win.app
        .status_bus
        .push_info(false, "Radio stream blocked", 0);
    assert!(is_asleep(win.settled_delay()), "sticky error");
}

#[test]
fn paused_playback_does_not_redraw_but_connecting_does() {
    let mut win = Headless::new();
    let item = PlayableItem::from_local_path(std::path::Path::new("song.mp3"));
    win.app
        .play_queue
        .start_with_items(vec![item.clone()], 0, 1);
    win.app.player.mark_loading(&item);
    assert!(!is_asleep(win.settled_delay()), "connecting");
    win.app.player.pause_for_test();
    assert!(is_asleep(win.settled_delay()), "paused");
}

#[test]
fn an_expiring_message_wakes_the_window_when_it_ends() {
    let mut win = Headless::new();
    let now = win.app.now_ms();
    win.app.status_bus.push_info(true, "Saved", now);
    let delay = win.settled_delay();
    assert!(
        delay > Duration::from_millis(500) && delay <= Duration::from_secs(5),
        "{delay:?}"
    );
}

#[test]
fn a_youtube_tab_after_a_quiet_start_loads_youtube_once() {
    let (mut win, commands) = Headless::with_commands();
    win.app.active_tab = GuiTab::Radio;
    win.settled_delay();
    let opens = |rx: &mpsc::Receiver<WorkerCmd>| {
        rx.try_iter()
            .filter(|c| format!("{c:?}") == "OpenYouTube")
            .count()
    };
    assert_eq!(opens(&commands), 0, "radio stays quiet");
    win.app.active_tab = GuiTab::Browse;
    win.settled_delay();
    assert_eq!(opens(&commands), 1);
    assert!(
        win.app.library.is_loading(),
        "the sidebar says it is loading"
    );
}

#[test]
fn a_radio_search_typed_just_before_leaving_the_tab_is_sent_and_the_window_sleeps() {
    let (mut win, commands) = Headless::with_commands();
    win.app.active_tab = GuiTab::Download;
    win.app.radio.global_query = "jazz".into();
    let typed = std::time::Instant::now() - Duration::from_secs(1);
    win.app.radio.schedule_global_search(typed);
    let delay = win.settled_delay();
    assert!(is_asleep(delay), "overdue search kept waking: {delay:?}");
    let sent = commands
        .try_iter()
        .filter(|c| matches!(c, WorkerCmd::RadioSearchGlobal { query, .. } if query == "jazz"))
        .count();
    assert_eq!(sent, 1);
}

/// Names of the commands that need the client, and the one that loads it, in send order.
fn youtube_commands(rx: &mpsc::Receiver<WorkerCmd>) -> Vec<&'static str> {
    rx.try_iter()
        .filter_map(|c| match c {
            WorkerCmd::OpenYouTube => Some("open"),
            WorkerCmd::SearchCatalog { .. } => Some("search"),
            _ => None,
        })
        .collect()
}

#[test]
fn a_search_after_a_quiet_start_opens_youtube_first() {
    let (mut win, commands) = Headless::with_commands();
    win.app.active_tab = GuiTab::Radio;
    win.settled_delay();
    youtube_commands(&commands);
    win.app.active_tab = GuiTab::Search;
    win.app.catalog_query = "daft punk".into();
    win.app
        .search_controller
        .start_catalog("daft punk", ytm_core::SearchFilter::Top);
    win.settled_delay();
    assert_eq!(youtube_commands(&commands), ["open", "search"]);
}

#[test]
fn the_mini_player_keeps_the_clock_moving_while_the_main_window_is_in_the_background() {
    let mut win = Headless::new();
    let item = PlayableItem::from_local_path(std::path::Path::new("song.mp3"));
    win.app
        .play_queue
        .start_with_items(vec![item.clone()], 0, 1);
    win.app.player.mark_loading(&item);
    win.app.player.play_for_test();
    win.focused = false;
    // egui shortens a requested delay by one frame time.
    assert!(win.settled_delay() > Duration::from_secs(1));
    win.app.mini_player.open = true;
    let delay = win.settled_delay();
    assert!(delay <= Duration::from_millis(500), "{delay:?}");
    win.app.player.pause_for_test();
    assert!(is_asleep(win.settled_delay()), "paused");
}

#[test]
fn typing_in_search_without_an_account_asks_youtube_nothing_and_the_window_sleeps() {
    let (mut win, commands) = Headless::with_commands();
    win.app.gui_config.app_mode = Some(AppMode::YouTubeMusic);
    win.app.no_account = true;
    win.app.active_tab = GuiTab::Search;
    win.settled_delay();
    commands.try_iter().for_each(drop);
    win.app.search_controller.on_query_change("daft punk", 0);
    let delay = win.settled_delay();
    assert!(is_asleep(delay), "kept waking: {delay:?}");
    let asked = commands.try_iter().any(|c| {
        matches!(
            c,
            WorkerCmd::SearchCatalog { .. }
                | WorkerCmd::FetchSearchSuggestions { .. }
                | WorkerCmd::SearchInstantLive { .. }
                | WorkerCmd::OpenYouTube
        )
    });
    assert!(!asked);
}
