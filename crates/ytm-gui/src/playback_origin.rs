//! Origin-aware playback start helpers extracted from [`crate::playback_ops`].

use ytm_core::Track;

use crate::app::YtmGuiApp;
use crate::play_origin::ListOrigin;

use super::{current_unix_secs, start_playing_item};

pub(super) fn play_list_with_origin(
    tracks: Vec<Track>,
    origin: ListOrigin,
    start_idx: usize,
    app: &mut YtmGuiApp,
) {
    let seed = current_unix_secs();
    if let Some(item) = app
        .play_queue
        .start_with_from(tracks, origin, start_idx, seed)
        .cloned()
    {
        start_playing_item(&item, app);
    }
}

pub(super) fn play_shuffled_with_origin(
    tracks: Vec<Track>,
    origin: ListOrigin,
    app: &mut YtmGuiApp,
) {
    if !tracks.is_empty() {
        let seed = current_unix_secs();
        if !app.play_queue.is_shuffle() {
            app.play_queue.toggle_shuffle(seed);
        }
        let start_idx = (seed as usize) % tracks.len();
        if let Some(item) = app
            .play_queue
            .start_with_from(tracks, origin, start_idx, seed)
            .cloned()
        {
            start_playing_item(&item, app);
        }
    }
}

/// Move to the next or previous queue item, or station while a radio list is active.
pub(crate) fn step_queue(app: &mut YtmGuiApp, forward: bool) {
    if crate::playback_favorites::step_radio(app, forward) {
        return;
    }
    let item = if forward {
        app.play_queue.advance()
    } else {
        app.play_queue.previous()
    };
    if let Some(item) = item.cloned() {
        start_playing_item(&item, app);
    }
}

/// Toggle mute/unmute preserving the previous non-zero volume.
pub fn toggle_mute_state(app: &mut YtmGuiApp) {
    if app.muted {
        app.player.set_volume(app.prev_volume.max(10.0));
        app.muted = false;
    } else {
        app.prev_volume = app.player.snapshot().volume;
        app.player.set_volume(0.0);
        app.muted = true;
    }
}
