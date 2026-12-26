//! mpv respawn helpers for the actor: resume capture, position-preserving respawn, backoff message.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::json;

use super::fx::Effects;
use super::{MpvRuntime, load_target, set_spawn_error, watch_url};
use crate::auth_store::AudioQuality;
use crate::media_source::MediaSource;
use crate::playback_retry::SpawnGate;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};
use std::path::Path;

pub(super) struct ResumeState {
    active_vid: Option<String>,
    saved_pos: f64,
    was_paused: bool,
    prev_title: String,
    vol: f64,
}

pub(super) fn capture_resume_state(snapshot: &Arc<Mutex<PlayerSnapshot>>) -> ResumeState {
    let snap = snapshot.lock().expect("lock player snapshot");
    let active_vid = snap.state.video_id().map(str::to_string);
    let prev_title = match &snap.state {
        PlayerState::Loading { title, .. } => title.clone(),
        _ => active_vid.clone().unwrap_or_default(),
    };
    ResumeState {
        active_vid,
        saved_pos: snap.position_sec,
        was_paused: matches!(snap.state, PlayerState::Paused { .. }),
        prev_title,
        vol: snap.volume,
    }
}

pub(super) struct SpawnCtx<'a> {
    pub(super) cookie_jar: Option<&'a Path>,
    pub(super) quality: AudioQuality,
    pub(super) video_mode: bool,
    pub(super) current_source: Option<&'a MediaSource>,
    pub(super) effects: &'a Effects,
}

pub(super) fn respawn_preserving_position<R: MpvRuntime>(
    resume: ResumeState,
    spawn_ctx: &SpawnCtx<'_>,
    runtime: &mut R,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<&egui::Context>,
    gate: &mut SpawnGate,
) {
    let Some(vid) = resume.active_vid else {
        return;
    };
    if let Ok(mut snap) = snapshot.lock() {
        snap.state = PlayerState::Loading {
            video_id: vid.clone(),
            title: resume.prev_title,
        };
        snap.last_error_kind = None;
        snap.position_sec = resume.saved_pos;
        // A click that was still waiting for its URL is loaded from here.
        snap.awaiting_loadfile = false;
        snap.direct_stream = false;
    }
    if let Err(wait) = gate.check(Instant::now()) {
        set_spawn_error(snapshot, ctx, spawn_held_back(wait));
        return;
    }
    match runtime.spawn(
        resume.vol,
        spawn_ctx.cookie_jar,
        spawn_ctx.quality,
        spawn_ctx.video_mode,
    ) {
        Ok(()) => {
            gate.succeeded();
            let start_ok = if resume.saved_pos > 0.0 {
                runtime.send(&json!({
                    "command": ["set_property", "start", format!("{:.3}", resume.saved_pos)]
                }))
            } else {
                true
            };
            let target = spawn_ctx
                .current_source
                .map_or_else(|| watch_url(&vid), load_target);
            let ok = start_ok
                && spawn_ctx.effects.apply(runtime)
                && runtime
                    .send(&json!({ "command": ["set_property", "pause", resume.was_paused] }))
                && runtime.send(&json!({ "command": ["loadfile", target, "replace"] }));
            if !ok {
                runtime.shutdown();
                set_spawn_error(
                    snapshot,
                    ctx,
                    PlaybackErrorKind::Other("mpv IPC write failed".into()),
                );
            }
        }
        Err(kind) => {
            gate.failed(Instant::now());
            set_spawn_error(snapshot, ctx, kind);
        }
    }
}

/// Play `target` from its start. A failed write drops mpv and shows an error, keeping the more
/// specific one if the runtime already set it.
pub(super) fn load_file<R: MpvRuntime>(
    target: &str,
    runtime: &mut R,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<&egui::Context>,
) {
    let ok = runtime.send(&json!({ "command": ["set_property", "start", "none"] }))
        && runtime.send(&json!({ "command": ["set_property", "pause", false] }))
        && runtime.send(&json!({ "command": ["loadfile", target, "replace"] }));
    if !ok {
        runtime.shutdown();
        if !snapshot
            .lock()
            .is_ok_and(|s| matches!(s.state, PlayerState::Error(_)))
        {
            let kind = PlaybackErrorKind::Other("mpv IPC write failed".into());
            set_spawn_error(snapshot, ctx, kind);
        }
    }
}

/// Error shown instead of re-launching mpv while the spawn backoff is running.
pub(super) fn spawn_held_back(wait: Duration) -> PlaybackErrorKind {
    PlaybackErrorKind::Other(format!(
        "mpv failed to start; next attempt allowed in {} s (check System Check)",
        wait.as_secs() + 1
    ))
}
