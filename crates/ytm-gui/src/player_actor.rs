use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::json;

use crate::auth_store::remove_mpv_cookie_jar_at;
use crate::media_source::MediaSource;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};
use crate::player_preload::PreloadCache;

#[path = "player_actor_fx.rs"]
mod fx;
#[path = "player_actor_play.rs"]
mod play;
#[path = "player_process.rs"]
mod process;
#[path = "player_respawn.rs"]
mod respawn;
#[path = "player_actor_types.rs"]
mod types;

use play::{JOIN_POLL, Loader};
use respawn::{SpawnCtx, capture_resume_state, respawn_preserving_position, spawn_held_back};
use types::ActorCfg;
pub(crate) use types::{ActorCmd, MpvRuntime, should_defer_configure};

use process::RealMpvRuntime;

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
    let cache = PreloadCache::default();
    run_mpv_actor_resolving(cmd_rx, snapshot, ctx, runtime, cache, play::JOIN_LIMIT);
}

/// The actor with its resolver and join limit given by the caller.
pub(crate) fn run_mpv_actor_resolving<R: MpvRuntime>(
    cmd_rx: Receiver<ActorCmd>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<egui::Context>,
    runtime: &mut R,
    preload_cache: PreloadCache,
    join_limit: Duration,
) {
    let mut cfg = ActorCfg {
        preload_cache,
        ..ActorCfg::default()
    };
    let mut current_source: Option<MediaSource> = None;
    let mut video_mode = false;
    // A click waiting for its stream URL.
    let mut joining = None;

    loop {
        let poll = joining.as_ref().map(|_| JOIN_POLL);
        let Some(wake) = fx::next_command(&cmd_rx, &snapshot, ctx.as_ref(), runtime, poll) else {
            break;
        };
        if joining.is_some() {
            Loader {
                cache: &cfg.preload_cache,
                runtime: &mut *runtime,
                snapshot: &snapshot,
                ctx: ctx.as_ref(),
                join_limit,
            }
            .settle(&mut joining);
        }
        let Some(cmd) = wake else {
            continue;
        };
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
                joining = None;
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
                joining = None;
                // A lookahead resolve for anything but this click is now wasted work.
                let keep = source.video_id().filter(|_| !video_mode);
                cfg.preload_cache.cancel_except(keep);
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
                current_source = Some(source.clone());
                let mut loader = Loader {
                    cache: &cfg.preload_cache,
                    runtime: &mut *runtime,
                    snapshot: &snapshot,
                    ctx: ctx.as_ref(),
                    join_limit,
                };
                match source.video_id() {
                    Some(id) if !video_mode => {
                        let id = id.to_string();
                        joining = loader.youtube(source, id);
                    }
                    _ => loader.load(&requested, &load_target(&source), false),
                }
            }
            ActorCmd::Reload => {
                // A retry asked for just before the sleep timer fired must not start anything.
                if snapshot.lock().is_ok_and(|s| s.asleep) {
                    continue;
                }
                joining = None;
                // Vetted again: the LAN switch may have changed since the station was started.
                match current_source
                    .clone()
                    .map(crate::player_target::vet_radio_source)
                {
                    Some(Ok(source)) => {
                        // A ready URL that failed is not used again; mpv resolves the page anew.
                        if let Some(id) = source.video_id() {
                            cfg.preload_cache.reject(id);
                        }
                        Loader {
                            cache: &cfg.preload_cache,
                            runtime: &mut *runtime,
                            snapshot: &snapshot,
                            ctx: ctx.as_ref(),
                            join_limit,
                        }
                        .load(&source, &load_target(&source), false);
                    }
                    Some(Err(message)) => {
                        let kind = PlaybackErrorKind::Other(message);
                        set_spawn_error(&snapshot, ctx.as_ref(), kind);
                    }
                    None => {}
                }
            }
            ActorCmd::PrefetchNext { video_id } => {
                if !video_mode && cfg.prefetched_video_id.as_deref() != Some(video_id.as_str()) {
                    cfg.prefetched_video_id = Some(video_id.clone());
                    cfg.preload_cache.prefetch_next(cfg.request(video_id));
                }
            }
            ActorCmd::ResolveAhead { video_id, urgency } => {
                // The item on the player is loading or loaded already.
                let current = snapshot.lock().is_ok_and(|s| {
                    s.state.is_active() && s.state.video_id() == Some(video_id.as_str())
                });
                if !video_mode && !current {
                    cfg.preload_cache
                        .prefetch_intent(cfg.request(video_id), urgency);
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
                joining = None;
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
                joining = None;
                cfg.prefetched_video_id = None;
                let _ = runtime.send(&json!({ "command": ["stop"] }));
                cfg.apply_pending(runtime, &snapshot);
            }
        }
    }

    cfg.preload_cache.clear();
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

#[cfg(test)]
#[path = "player_join_tests.rs"]
mod join_tests;
