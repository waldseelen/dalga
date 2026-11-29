use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use serde_json::{Value, json};

use crate::auth_store::{AudioQuality, remove_mpv_cookie_jar_at};
use crate::media_source::MediaSource;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};

#[path = "player_process.rs"]
mod process;

use process::RealMpvRuntime;

pub(crate) enum ActorCmd {
    Configure {
        cookie_jar: Option<PathBuf>,
        quality: AudioQuality,
    },
    ApplyPendingConfigure,
    Play {
        source: MediaSource,
    },
    /// Re-issue the current source load after a transient stream failure (R6).
    Reload,
    PrefetchNext {
        video_id: String,
    },
    Ipc(Value),
    SetAudioFilters(String),
    SetPlaybackSpeed(f64),
    SetSleepTimer(Duration),
    CancelSleepTimer,
    SetVideoMode(bool),
    Stop,
    Shutdown,
}

pub(crate) trait MpvRuntime {
    fn is_alive(&mut self) -> bool;
    fn spawn(
        &mut self,
        vol: f64,
        cookie_jar: Option<&Path>,
        quality: AudioQuality,
        video_mode: bool,
    ) -> Result<(), PlaybackErrorKind>;
    fn send(&mut self, value: &Value) -> bool;
    fn shutdown(&mut self);
}

pub(crate) fn should_defer_configure(state: &PlayerState) -> bool {
    state.is_active()
}

fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={video_id}")
}

/// Resolve the mpv `loadfile` target for a source (YouTube, Radio, LocalFile, Video; K5).
fn load_target(source: &MediaSource) -> String {
    match source {
        MediaSource::YouTube { video_id } => watch_url(video_id),
        MediaSource::Radio { url, .. } => url.clone(),
        MediaSource::LocalFile { path } => path.clone(),
        MediaSource::Video { source, .. } => source.clone(),
    }
}

fn request_repaint(ctx: Option<&egui::Context>) {
    if let Some(c) = ctx {
        c.request_repaint();
    }
}

fn set_spawn_error(
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<&egui::Context>,
    kind: PlaybackErrorKind,
) {
    if let Ok(mut snap) = snapshot.lock() {
        snap.state = PlayerState::Error(kind.user_message());
        snap.last_error_kind = Some(kind);
    }
    request_repaint(ctx);
}

fn apply_pending<R: MpvRuntime>(
    pending: &mut Option<(Option<PathBuf>, AudioQuality)>,
    cookie_jar: &mut Option<PathBuf>,
    quality: &mut AudioQuality,
    runtime: &mut R,
    prefetched_video_id: &mut Option<String>,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
) {
    if let Some((jar, qual)) = pending.take() {
        *cookie_jar = jar;
        *quality = qual;
        *prefetched_video_id = None;
        if let Ok(mut snap) = snapshot.lock() {
            snap.pending_configure = None;
        }
        runtime.shutdown();
    }
}

struct ResumeState {
    active_vid: Option<String>,
    saved_pos: f64,
    was_paused: bool,
    prev_title: String,
    vol: f64,
}

fn capture_resume_state(snapshot: &Arc<Mutex<PlayerSnapshot>>) -> ResumeState {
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

struct SpawnCtx<'a> {
    cookie_jar: Option<&'a Path>,
    quality: AudioQuality,
    video_mode: bool,
    current_source: Option<&'a MediaSource>,
}

fn respawn_preserving_position<R: MpvRuntime>(
    resume: ResumeState,
    spawn_ctx: &SpawnCtx<'_>,
    runtime: &mut R,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<&egui::Context>,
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
    }
    match runtime.spawn(
        resume.vol,
        spawn_ctx.cookie_jar,
        spawn_ctx.quality,
        spawn_ctx.video_mode,
    ) {
        Ok(()) => {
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
        Err(kind) => set_spawn_error(snapshot, ctx, kind),
    }
}

pub(crate) fn run_mpv_actor(
    cmd_rx: Receiver<ActorCmd>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<egui::Context>,
) {
    let mut runtime = RealMpvRuntime::new(Arc::clone(&snapshot), ctx.clone());
    run_mpv_actor_with(cmd_rx, snapshot, ctx, &mut runtime);
}

pub(crate) fn run_mpv_actor_with<R: MpvRuntime>(
    cmd_rx: Receiver<ActorCmd>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<egui::Context>,
    runtime: &mut R,
) {
    let mut cookie_jar: Option<PathBuf> = None;
    let mut quality = AudioQuality::default();
    let mut pending: Option<(Option<PathBuf>, AudioQuality)> = None;
    let mut prefetched_video_id: Option<String> = None;
    let mut current_source: Option<MediaSource> = None;
    let mut video_mode = false;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            ActorCmd::Shutdown => break,
            ActorCmd::Configure {
                cookie_jar: nj,
                quality: nq,
            } => {
                if nj == cookie_jar && nq == quality {
                    if pending.take().is_some() {
                        if let Ok(mut snap) = snapshot.lock() {
                            snap.pending_configure = None;
                        }
                        request_repaint(ctx.as_ref());
                    }
                    continue;
                }
                pending = Some((nj, nq));
                let active = snapshot
                    .lock()
                    .is_ok_and(|s| should_defer_configure(&s.state));
                if !active || !runtime.is_alive() {
                    apply_pending(
                        &mut pending,
                        &mut cookie_jar,
                        &mut quality,
                        runtime,
                        &mut prefetched_video_id,
                        &snapshot,
                    );
                } else if let Ok(mut snap) = snapshot.lock() {
                    snap.pending_configure = Some(nq);
                    drop(snap);
                    request_repaint(ctx.as_ref());
                }
            }
            ActorCmd::ApplyPendingConfigure => {
                if pending.is_none() {
                    continue;
                }
                let resume = capture_resume_state(&snapshot);
                apply_pending(
                    &mut pending,
                    &mut cookie_jar,
                    &mut quality,
                    runtime,
                    &mut prefetched_video_id,
                    &snapshot,
                );
                let spawn_ctx = SpawnCtx {
                    cookie_jar: cookie_jar.as_deref(),
                    quality,
                    video_mode,
                    current_source: current_source.as_ref(),
                };
                respawn_preserving_position(resume, &spawn_ctx, runtime, &snapshot, ctx.as_ref());
                request_repaint(ctx.as_ref());
            }
            ActorCmd::Play { source } => {
                apply_pending(
                    &mut pending,
                    &mut cookie_jar,
                    &mut quality,
                    runtime,
                    &mut prefetched_video_id,
                    &snapshot,
                );
                let want_video = match &source {
                    MediaSource::Video { .. } => true,
                    MediaSource::Radio { .. } | MediaSource::LocalFile { .. } => false,
                    MediaSource::YouTube { .. } => video_mode,
                };
                if want_video != video_mode {
                    video_mode = want_video;
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.video_mode = video_mode;
                    }
                    runtime.shutdown();
                }
                if !runtime.is_alive() {
                    runtime.shutdown();
                    prefetched_video_id = None;
                    let vol = snapshot.lock().expect("lock").volume;
                    if let Err(kind) =
                        runtime.spawn(vol, cookie_jar.as_deref(), quality, video_mode)
                    {
                        set_spawn_error(&snapshot, ctx.as_ref(), kind);
                        continue;
                    }
                }
                prefetched_video_id = None;
                let target = load_target(&source);
                current_source = Some(source);
                let ok = runtime.send(&json!({ "command": ["set_property", "start", "none"] }))
                    && runtime.send(&json!({ "command": ["set_property", "pause", false] }))
                    && runtime.send(&json!({ "command": ["loadfile", target, "replace"] }));
                if !ok {
                    runtime.shutdown();
                    set_spawn_error(
                        &snapshot,
                        ctx.as_ref(),
                        PlaybackErrorKind::Other("mpv IPC write failed".into()),
                    );
                }
            }
            ActorCmd::Reload => {
                if let Some(source) = current_source.clone() {
                    let target = load_target(&source);
                    let ok = runtime.send(&json!({ "command": ["set_property", "start", "none"] }))
                        && runtime.send(&json!({ "command": ["set_property", "pause", false] }))
                        && runtime.send(&json!({ "command": ["loadfile", target, "replace"] }));
                    if !ok {
                        runtime.shutdown();
                        set_spawn_error(
                            &snapshot,
                            ctx.as_ref(),
                            PlaybackErrorKind::Other("mpv IPC write failed".into()),
                        );
                    }
                }
            }
            ActorCmd::PrefetchNext { video_id } => {
                if runtime.is_alive()
                    && prefetched_video_id.as_deref() != Some(video_id.as_str())
                    && runtime.send(&json!({ "command": ["set_property", "start", "none"] }))
                    && runtime
                        .send(&json!({ "command": ["loadfile", watch_url(&video_id), "append"] }))
                {
                    prefetched_video_id = Some(video_id);
                }
            }
            ActorCmd::Ipc(val) => {
                let _ = runtime.send(&val);
            }
            ActorCmd::SetAudioFilters(filters) => {
                let _ = runtime.send(&json!({ "command": ["af", "set", filters] }));
            }
            ActorCmd::SetPlaybackSpeed(speed) => {
                let _ = runtime.send(&json!({ "command": ["set_property", "speed", speed] }));
            }
            ActorCmd::SetSleepTimer(_duration) => {}
            ActorCmd::CancelSleepTimer => {}
            ActorCmd::SetVideoMode(enable) => {
                if video_mode == enable {
                    continue;
                }
                let resume = capture_resume_state(&snapshot);
                video_mode = enable;
                prefetched_video_id = None;
                runtime.shutdown();
                if let Ok(mut snap) = snapshot.lock() {
                    snap.video_mode = enable;
                }
                let spawn_ctx = SpawnCtx {
                    cookie_jar: cookie_jar.as_deref(),
                    quality,
                    video_mode,
                    current_source: current_source.as_ref(),
                };
                respawn_preserving_position(resume, &spawn_ctx, runtime, &snapshot, ctx.as_ref());
                request_repaint(ctx.as_ref());
            }
            ActorCmd::Stop => {
                prefetched_video_id = None;
                let _ = runtime.send(&json!({ "command": ["stop"] }));
                apply_pending(
                    &mut pending,
                    &mut cookie_jar,
                    &mut quality,
                    runtime,
                    &mut prefetched_video_id,
                    &snapshot,
                );
            }
        }
    }

    runtime.shutdown();
    if let Some(jar) = cookie_jar.as_deref() {
        remove_mpv_cookie_jar_at(jar);
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
