//! Play/pause for every control surface: bar, mini player, Space, tray and OS media keys.

use crate::app::YtmGuiApp;
use crate::media_controls::{MediaKeyEvent, os_playing};
use crate::playback_ops::{start_playing_item, step_queue};
use crate::player::PlayerState;

/// What the play button does in a given state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayPress {
    /// Pause or resume what is loaded.
    Toggle,
    /// Nothing is loaded (fresh start, stop, end of queue): play the current queue item.
    Start,
    /// Load the failed item again.
    Retry,
}

const fn play_press(state: &PlayerState) -> PlayPress {
    match state {
        PlayerState::Stopped => PlayPress::Start,
        PlayerState::Offline | PlayerState::Error(_) => PlayPress::Retry,
        PlayerState::Loading { .. }
        | PlayerState::Playing { .. }
        | PlayerState::Buffering { .. }
        | PlayerState::Paused { .. }
        | PlayerState::Retrying { .. } => PlayPress::Toggle,
    }
}

/// Play/pause, or start/retry the current queue item when nothing is loaded. A retry goes through
/// the same path as a click, so radio hosts are checked again and a dead mpv is started again.
pub(crate) fn play_pause(app: &mut YtmGuiApp) {
    match play_press(&app.player.snapshot().state) {
        PlayPress::Toggle => app.player.toggle_pause(),
        PlayPress::Start => {
            if let Some(item) = app.play_queue.current_track().cloned() {
                start_playing_item(&item, app);
            }
        }
        PlayPress::Retry => {
            if let Some(item) = app.play_queue.current_track().cloned() {
                crate::radio_vet::begin_playback(&item, app);
            }
        }
    }
}

/// `Play` never pauses and `Pause` never resumes; only the combined key toggles.
fn media_key_toggles(key: MediaKeyEvent, state: &PlayerState) -> bool {
    let audible = os_playing(state) == Some(true);
    match key {
        MediaKeyEvent::Play => !audible,
        MediaKeyEvent::Pause => audible,
        _ => true,
    }
}

/// Poll OS media keys (`MPRIS2` / `SMTC`) and synchronize track metadata/playback state.
pub(crate) fn poll_os_media_bridge(app: &mut YtmGuiApp) {
    for ev in app.media_bridge.poll_events() {
        match ev {
            MediaKeyEvent::TogglePause | MediaKeyEvent::Play | MediaKeyEvent::Pause => {
                if media_key_toggles(ev, &app.player.snapshot().state) {
                    play_pause(app);
                }
            }
            MediaKeyEvent::Next => step_queue(app, true),
            MediaKeyEvent::Previous => step_queue(app, false),
            MediaKeyEvent::Stop => app.player.stop(),
            MediaKeyEvent::SeekTo(position) => app.player.seek_absolute(position.as_secs_f64()),
        }
    }
    app.media_bridge
        .sync_state(app.play_queue.current_track(), &app.player.snapshot());
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;
