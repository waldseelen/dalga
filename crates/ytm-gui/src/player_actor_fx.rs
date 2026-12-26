//! What the actor keeps true across mpv processes and without the UI: the equalizer and speed
//! shown in the player bar, and the sleep timer.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;
use serde_json::json;

use super::{ActorCmd, MpvRuntime, request_repaint};
use crate::player::{PlayerSnapshot, PlayerState};

/// Effects last chosen in the UI. mpv forgets them with its process.
#[derive(Default)]
pub(super) struct Effects {
    pub(super) filters: String,
    pub(super) speed: Option<f64>,
}

impl Effects {
    /// Give a freshly spawned mpv these effects. Runs before `loadfile`; false if a write failed.
    pub(super) fn apply<R: MpvRuntime>(&self, runtime: &mut R) -> bool {
        (self.filters.is_empty()
            || runtime.send(&json!({ "command": ["af", "set", self.filters] })))
            && self.speed.is_none_or(|speed| {
                runtime.send(&json!({ "command": ["set_property", "speed", speed] }))
            })
    }
}

/// The next command, pausing playback if the sleep timer runs out first. Only an armed timer
/// makes the actor wake on its own; otherwise it blocks, with or without a UI.
pub(super) fn next_command<R: MpvRuntime>(
    cmd_rx: &Receiver<ActorCmd>,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<&egui::Context>,
    runtime: &mut R,
) -> Option<ActorCmd> {
    loop {
        let Some(deadline) = snapshot.lock().ok().and_then(|snap| snap.sleep_deadline) else {
            return cmd_rx.recv().ok();
        };
        match cmd_rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(cmd) => return Some(cmd),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {
                fall_asleep(snapshot, runtime, Instant::now());
                request_repaint(ctx);
            }
        }
    }
}

/// Disarm the expired timer and silence whatever is playing or about to play.
fn fall_asleep<R: MpvRuntime>(
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    runtime: &mut R,
    now: Instant,
) {
    let command = {
        let Ok(mut snap) = snapshot.lock() else {
            return;
        };
        if snap.sleep_deadline.is_none_or(|deadline| now < deadline) {
            return;
        }
        snap.sleep_deadline = None;
        snap.asleep = true;
        match &snap.state {
            PlayerState::Playing { video_id }
            | PlayerState::Buffering { video_id }
            | PlayerState::Paused { video_id } => {
                let video_id = video_id.clone();
                snap.state = PlayerState::Paused { video_id };
                snap.latency.clear();
                json!({ "command": ["set_property", "pause", true] })
            }
            // Nothing is audible yet: a reload or a radio host check must not start it later.
            PlayerState::Loading { .. } | PlayerState::Retrying { .. } => {
                snap.halt();
                json!({ "command": ["stop"] })
            }
            PlayerState::Stopped | PlayerState::Offline | PlayerState::Error(_) => return,
        }
    };
    let _ = runtime.send(&command);
}
