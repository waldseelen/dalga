use eframe::egui;

use crate::app::YtmGuiApp;
use crate::contracts::{CloseAction, WindowCloseAction};
use crate::playback_ops::start_playing_item;
use crate::player::PlayerState;
use crate::tray::{TrayCommand, TraySnapshot};

/// Pure close-request reducer deciding action based on user preference and tray availability.
#[must_use]
pub fn resolve_close_request(
    close_requested: bool,
    tray_active: bool,
    close_action: WindowCloseAction,
    explicit_quit: bool,
) -> CloseAction {
    if !close_requested {
        return CloseAction::None;
    }
    if explicit_quit {
        return CloseAction::Quit;
    }
    match close_action {
        WindowCloseAction::Quit => CloseAction::Quit,
        // Hiding is only safe while something can bring the window back. Without a working
        // tray both hide modes fall back to minimize (`None`), never to a window nobody can find.
        WindowCloseAction::HideToTray | WindowCloseAction::HideWindow => {
            if tray_active {
                CloseAction::HideToTray
            } else {
                CloseAction::None
            }
        }
        WindowCloseAction::Minimize => CloseAction::None, // Caller handles minimize
    }
}

/// Apply tray configuration, sync tray menu/icon state, and drain pending tray commands.
pub(crate) fn process_tray_and_close(ctx: &egui::Context, app: &mut YtmGuiApp) {
    let egui_ctx = Some(ctx.clone());
    app.tray_ctrl
        .set_enabled(app.gui_config.tray_enabled, egui_ctx);

    let snap = app.player.snapshot();
    let is_playing = matches!(snap.state, PlayerState::Playing { .. });
    let track_label = app
        .play_queue
        .current_track()
        .map(|t| format!("{} — {}", t.title, t.primary_artist_name().unwrap_or("-")));
    app.tray_ctrl.sync_state(&TraySnapshot {
        window_visible: app.main_window_visible,
        is_playing,
        mini_player_open: app.mini_player.open,
        dark_theme: app.theme_state.palette.dark_mode,
        track_label,
        lang: app.lang(),
    });

    for cmd in app.tray_ctrl.poll_events() {
        match cmd {
            TrayCommand::ToggleWindow => {
                set_main_window_visible(ctx, app, !app.main_window_visible);
            }
            TrayCommand::PlayPause => crate::transport::play_pause(app),
            TrayCommand::Next => {
                if let Some(nxt) = app.play_queue.advance().cloned() {
                    start_playing_item(&nxt, app);
                }
            }
            TrayCommand::Previous => {
                if let Some(prev) = app.play_queue.previous().cloned() {
                    start_playing_item(&prev, app);
                }
            }
            TrayCommand::ToggleMiniPlayer => {
                app.mini_player.open = !app.mini_player.open;
            }
            TrayCommand::Quit => {
                app.explicit_quit = true;
                app.player.shutdown();
                begin_quit();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    let close_requested = ctx.input(|i| i.viewport().close_requested());
    let tray_active = app.tray_ctrl.is_active();
    let close_action = app.gui_config.close_action;
    let action = resolve_close_request(
        close_requested,
        tray_active,
        close_action,
        app.explicit_quit,
    );

    match close_effect(close_requested, action, close_action) {
        CloseEffect::None => {}
        CloseEffect::AllowClose => begin_quit(),
        CloseEffect::Minimize => {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            if hide_fell_back_to_minimize(close_action, tray_active) {
                let now = app.now_ms();
                app.status_bus.push_info(
                    false,
                    "No working tray icon, so Dalga minimized instead of hiding. \
                     Enable the tray in Settings to use hide-to-tray."
                        .to_string(),
                    now,
                );
            }
        }
        CloseEffect::HideWindow => {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            set_main_window_visible(ctx, app, false);
        }
    }
}

/// True when the user asked to hide the window but no tray exists to restore it from.
#[must_use]
pub(crate) fn hide_fell_back_to_minimize(pref: WindowCloseAction, tray_active: bool) -> bool {
    !tray_active
        && matches!(
            pref,
            WindowCloseAction::HideToTray | WindowCloseAction::HideWindow
        )
}

/// Concrete window effect for this frame's close state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloseEffect {
    /// No close request this frame: the window must be left exactly as it is.
    None,
    /// Let the close request proceed (application exits).
    AllowClose,
    /// Cancel the close and hide the window (tray / background).
    HideWindow,
    /// Cancel the close and minimize to the taskbar.
    Minimize,
}

/// Pure mapping from the close reducer outcome to a window effect. Without a close request this is
/// always [`CloseEffect::None`]; hiding on every frame was the Windows "window keeps vanishing" bug.
#[must_use]
pub(crate) fn close_effect(
    close_requested: bool,
    action: CloseAction,
    pref: WindowCloseAction,
) -> CloseEffect {
    if !close_requested {
        return CloseEffect::None;
    }
    match (action, pref) {
        (CloseAction::Quit, _) | (_, WindowCloseAction::Quit) => CloseEffect::AllowClose,
        (CloseAction::None, _) => CloseEffect::Minimize,
        (CloseAction::HideToTray, _) => CloseEffect::HideWindow,
    }
}

/// Quit is visible at once: the window disappears now, the teardown runs afterwards under a hard
/// deadline so a hung step can never leave a frozen window on screen.
fn begin_quit() {
    crate::win_reveal::hide_main_window();
    crate::shutdown_guard::arm_exit_deadline();
}

pub(crate) fn set_main_window_visible(ctx: &egui::Context, app: &mut YtmGuiApp, visible: bool) {
    tracing::info!(visible, "Main window visibility change requested");
    app.main_window_visible = visible;
    crate::win_hidden_pump::set_hidden(ctx, !visible);
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(visible));
    if !visible {
        crate::win_reveal::hide_main_window();
    }
    if visible {
        crate::win_reveal::force_show_and_focus_main_window("set_main_window_visible");
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_request_reducer_respects_window_close_action() {
        use WindowCloseAction::*;
        // Quit always quits
        assert_eq!(
            resolve_close_request(true, true, Quit, false),
            CloseAction::Quit
        );
        assert_eq!(
            resolve_close_request(true, false, Quit, false),
            CloseAction::Quit
        );

        // HideToTray with active tray hides to tray
        assert_eq!(
            resolve_close_request(true, true, HideToTray, false),
            CloseAction::HideToTray
        );
        // HideToTray without a working tray falls back to minimize (never quits, never hides)
        assert_eq!(
            resolve_close_request(true, false, HideToTray, false),
            CloseAction::None
        );

        // Minimize never closes
        assert_eq!(
            resolve_close_request(true, true, Minimize, false),
            CloseAction::None
        );
        assert_eq!(
            resolve_close_request(true, false, Minimize, false),
            CloseAction::None
        );

        // HideWindow hides only while a tray can restore it; otherwise minimize
        assert_eq!(
            resolve_close_request(true, true, HideWindow, false),
            CloseAction::HideToTray
        );
        assert_eq!(
            resolve_close_request(true, false, HideWindow, false),
            CloseAction::None
        );

        // Explicit quit always quits
        assert_eq!(
            resolve_close_request(true, true, HideToTray, true),
            CloseAction::Quit
        );
        assert_eq!(
            resolve_close_request(true, true, Minimize, true),
            CloseAction::Quit
        );

        // No close requested
        assert_eq!(
            resolve_close_request(false, true, HideToTray, false),
            CloseAction::None
        );
    }

    #[test]
    fn idle_frames_never_change_the_window_for_any_close_preference() {
        use WindowCloseAction::*;
        for pref in [Quit, HideToTray, Minimize, HideWindow] {
            for tray_active in [true, false] {
                let action = resolve_close_request(false, tray_active, pref, false);
                assert_eq!(
                    close_effect(false, action, pref),
                    CloseEffect::None,
                    "pref={pref:?} tray={tray_active} must not touch the window without a close request"
                );
            }
        }
    }

    #[test]
    fn close_requests_map_to_hide_minimize_or_quit() {
        use WindowCloseAction::*;
        let eff =
            |pref, tray| close_effect(true, resolve_close_request(true, tray, pref, false), pref);
        assert_eq!(eff(HideToTray, true), CloseEffect::HideWindow);
        assert_eq!(eff(HideToTray, false), CloseEffect::Minimize);
        assert_eq!(eff(HideWindow, false), CloseEffect::Minimize);
        assert_eq!(eff(HideWindow, true), CloseEffect::HideWindow);
        assert!(hide_fell_back_to_minimize(HideToTray, false));
        assert!(hide_fell_back_to_minimize(HideWindow, false));
        assert!(!hide_fell_back_to_minimize(HideWindow, true));
        assert!(!hide_fell_back_to_minimize(Minimize, false));
        assert!(!hide_fell_back_to_minimize(Quit, false));
        assert_eq!(eff(Minimize, true), CloseEffect::Minimize);
        assert_eq!(eff(Quit, true), CloseEffect::AllowClose);
        assert_eq!(
            close_effect(
                true,
                resolve_close_request(true, true, Minimize, true),
                Minimize
            ),
            CloseEffect::AllowClose
        );
    }

    /// Every (preference x tray x explicit quit x close request) combination: a close request
    /// always has a visible outcome, never a silent drop, and an idle frame never touches the window.
    #[test]
    fn close_matrix_always_yields_a_visible_outcome() {
        use WindowCloseAction::*;
        for pref in [Quit, HideToTray, Minimize, HideWindow] {
            for tray_active in [true, false] {
                for explicit_quit in [true, false] {
                    let idle = close_effect(
                        false,
                        resolve_close_request(false, tray_active, pref, explicit_quit),
                        pref,
                    );
                    assert_eq!(idle, CloseEffect::None, "idle {pref:?}");

                    let effect = close_effect(
                        true,
                        resolve_close_request(true, tray_active, pref, explicit_quit),
                        pref,
                    );
                    let ctx = format!("pref={pref:?} tray={tray_active} quit={explicit_quit}");
                    assert_ne!(effect, CloseEffect::None, "X was swallowed: {ctx}");
                    let may_quit = pref == Quit || explicit_quit;
                    assert_eq!(effect == CloseEffect::AllowClose, may_quit, "{ctx}");
                    // Hiding needs a tray that can bring the window back.
                    if effect == CloseEffect::HideWindow {
                        assert!(tray_active, "ghost window without a tray: {ctx}");
                    }
                    if !may_quit && !tray_active {
                        assert_eq!(effect, CloseEffect::Minimize, "{ctx}");
                    }
                }
            }
        }
    }
}
