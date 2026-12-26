use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::{Value, json};

use crate::auth_store::{AudioQuality, remove_mpv_cookie_jar_at};
use crate::media_source::MediaSource;
use crate::playback_retry::SpawnGate;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};
use crate::player_preload::PreloadCache;

#[path = "player_actor_fx.rs"]
mod fx;
#[path = "player_process.rs"]
mod process;
#[path = "player_respawn.rs"]
mod respawn;

use respawn::{SpawnCtx, capture_resume_state, respawn_preserving_position, spawn_held_back};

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
        snap.awaiting_loadfile = false;
    }
    request_repaint(ctx);
}

#[derive(Default)]
struct ActorCfg {
    cookie_jar: Option<PathBuf>,
    quality: AudioQuality,
    pending: Option<(Option<PathBuf>, AudioQuality)>,
    prefetched_video_id: Option<String>,
    preload_cache: PreloadCache,
    spawn_gate: SpawnGate,
    effects: fx::Effects,
}

impl ActorCfg {
    fn apply_pending<R: MpvRuntime>(&mut self, runtime: &mut R, snap: &Arc<Mutex<PlayerSnapshot>>) {
        if let Some((jar, qual)) = self.pending.take() {
            self.cookie_jar = jar;
            self.quality = qual;
            self.prefetched_video_id = None;
            self.preload_cache.clear();
            if let Ok(mut s) = snap.lock() {
                s.pending_configure = None;
            }
            runtime.shutdown();
        }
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
    let mut cfg = ActorCfg::default();
    let mut current_source: Option<MediaSource> = None;
    let mut video_mode = false;

    while let Some(cmd) = fx::next_command(&cmd_rx, &snapshot, ctx.as_ref(), runtime) {
        match cmd {
            ActorCmd::Shutdown => break,
            ActorCmd::Configure {
                cookie_jar: nj,
                quality: nq,
            } => {
                if nj == cfg.cookie_jar && nq == cfg.quality {
                    if cfg.pending.take().is_some() {
                        if let Ok(mut snap) = snapshot.lock() {
                            snap.pending_configure = None;
                        }
                        request_repaint(ctx.as_ref());
                    }
                    continue;
                }
                cfg.pending = Some((nj, nq));
                let active = snapshot
                    .lock()
                    .is_ok_and(|s| should_defer_configure(&s.state));
                if !active || !runtime.is_alive() {
                    cfg.apply_pending(runtime, &snapshot);
                } else if let Ok(mut snap) = snapshot.lock() {
                    snap.pending_configure = Some(nq);
                    drop(snap);
                    request_repaint(ctx.as_ref());
                }
            }
            ActorCmd::ApplyPendingConfigure => {
                if cfg.pending.is_none() {
                    continue;
                }
                let resume = capture_resume_state(&snapshot);
                cfg.apply_pending(runtime, &snapshot);
                let spawn_ctx = SpawnCtx {
                    cookie_jar: cfg.cookie_jar.as_deref(),
                    quality: cfg.quality,
                    video_mode,
                    current_source: current_source.as_ref(),
                    effects: &cfg.effects,
                };
                respawn_preserving_position(
                    resume,
                    &spawn_ctx,
                    runtime,
                    &snapshot,
                    ctx.as_ref(),
                    &mut cfg.spawn_gate,
                );
                request_repaint(ctx.as_ref());
            }
            ActorCmd::Play { source } => {
                // Skipping: a lookahead resolve for the old queue position is now wasted work.
                cfg.preload_cache.cancel_in_flight();
                let requested = source.clone();
                // The vetted (normalised) source replaces the original, so mpv, Reload and
                // respawn all use exactly the string that passed the SSRF guard.
                let source = match crate::player_target::vet_radio_source(source) {
                    Ok(vetted) => vetted,
                    Err(message) => {
                        set_spawn_error(&snapshot, ctx.as_ref(), PlaybackErrorKind::Other(message));
                        continue;
                    }
                };
                cfg.apply_pending(runtime, &snapshot);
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
                    cfg.prefetched_video_id = None;
                    if let Err(wait) = cfg.spawn_gate.check(Instant::now()) {
                        set_spawn_error(&snapshot, ctx.as_ref(), spawn_held_back(wait));
                        continue;
                    }
                    let vol = snapshot.lock().expect("lock").volume;
                    let spawn_started = Instant::now();
                    if let Err(kind) =
                        runtime.spawn(vol, cfg.cookie_jar.as_deref(), cfg.quality, video_mode)
                    {
                        cfg.spawn_gate.failed(Instant::now());
                        set_spawn_error(&snapshot, ctx.as_ref(), kind);
                        continue;
                    }
                    cfg.spawn_gate.succeeded();
                    tracing::debug!(
                        elapsed_ms = spawn_started.elapsed().as_millis(),
                        "mpv spawned"
                    );
                    // A failed write also fails `loadfile` below, which reports it.
                    let _ = cfg.effects.apply(runtime);
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.latency.mark_spawned();
                    }
                }
                cfg.prefetched_video_id = None;
                let target = match &source {
                    MediaSource::YouTube { video_id } if !video_mode => cfg
                        .preload_cache
                        .get(video_id)
                        .unwrap_or_else(|| load_target(&source)),
                    _ => load_target(&source),
                };
                tracing::debug!(
                    source_kind = crate::play_latency::source_kind(&source),
                    "mpv loadfile"
                );
                current_source = Some(source);
                // Events from here on belong to the new file, unless a newer item was marked.
                if let Ok(mut snap) = snapshot.lock()
                    && snap.current_source.as_ref() == Some(&requested)
                {
                    snap.awaiting_loadfile = false;
                }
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
                if !video_mode && cfg.prefetched_video_id.as_deref() != Some(video_id.as_str()) {
                    cfg.prefetched_video_id = Some(video_id.clone());
                    cfg.preload_cache
                        .prefetch(video_id, cfg.cookie_jar.clone(), cfg.quality);
                }
            }
            ActorCmd::Ipc(val) => {
                let _ = runtime.send(&val);
            }
            ActorCmd::SetAudioFilters(filters) => {
                let _ = runtime.send(&json!({ "command": ["af", "set", filters] }));
                cfg.effects.filters = filters;
            }
            ActorCmd::SetPlaybackSpeed(speed) => {
                let _ = runtime.send(&json!({ "command": ["set_property", "speed", speed] }));
                cfg.effects.speed = Some(speed);
            }
            ActorCmd::SetSleepTimer(duration) => {
                if let Ok(mut snap) = snapshot.lock() {
                    snap.sleep_deadline = Some(Instant::now() + duration);
                }
                request_repaint(ctx.as_ref());
            }
            ActorCmd::CancelSleepTimer => {
                if let Ok(mut snap) = snapshot.lock() {
                    snap.sleep_deadline = None;
                }
                request_repaint(ctx.as_ref());
            }
            ActorCmd::SetVideoMode(enable) => {
                if video_mode == enable {
                    continue;
                }
                let resume = capture_resume_state(&snapshot);
                video_mode = enable;
                cfg.prefetched_video_id = None;
                runtime.shutdown();
                if let Ok(mut snap) = snapshot.lock() {
                    snap.video_mode = enable;
                }
                let spawn_ctx = SpawnCtx {
                    cookie_jar: cfg.cookie_jar.as_deref(),
                    quality: cfg.quality,
                    video_mode,
                    current_source: current_source.as_ref(),
                    effects: &cfg.effects,
                };
                respawn_preserving_position(
                    resume,
                    &spawn_ctx,
                    runtime,
                    &snapshot,
                    ctx.as_ref(),
                    &mut cfg.spawn_gate,
                );
                request_repaint(ctx.as_ref());
            }
            ActorCmd::Stop => {
                cfg.prefetched_video_id = None;
                let _ = runtime.send(&json!({ "command": ["stop"] }));
                cfg.apply_pending(runtime, &snapshot);
            }
        }
    }

    runtime.shutdown();
    if let Some(jar) = cfg.cookie_jar.as_deref() {
        remove_mpv_cookie_jar_at(jar);
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "player_spawn_gate_tests.rs"]
mod spawn_gate_tests;

#[cfg(test)]
#[path = "player_actor_fx_tests.rs"]
mod fx_tests;
