use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use eframe::egui;
use serde_json::json;

use crate::auth_store::AudioQuality;
use crate::media_source::{MediaSource, PlayableItem};
use crate::play_latency::PlayLatency;
use crate::playback_retry::RetryState;
pub use crate::player_ipc::PlaybackErrorKind;
use crate::player_preload::Urgency;

#[path = "player_actor.rs"]
mod actor;
#[path = "player_sleep.rs"]
mod sleep;

#[cfg(test)]
pub(crate) use actor::should_defer_configure;
use actor::{ActorCmd, run_mpv_actor};

/// Explicit playback finite-state machine (no parallel boolean flags).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Loading {
        video_id: String,
        title: String,
    },
    Playing {
        video_id: String,
    },
    /// Active playback paused briefly while `mpv` refills its demuxer cache (`core-idle=true`).
    Buffering {
        video_id: String,
    },
    Paused {
        video_id: String,
    },
    /// Stream reload pending after a transient failure (radio retry budget, R6).
    Retrying {
        video_id: String,
        attempt: u8,
    },
    /// Retries exhausted; station stays selected, never auto-switches (R6).
    Offline,
    Error(String),
}

impl PlayerState {
    #[must_use]
    pub const fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Loading { .. }
                | Self::Playing { .. }
                | Self::Buffering { .. }
                | Self::Paused { .. }
                | Self::Retrying { .. }
        )
    }

    /// Waiting for a load or reload to deliver audio.
    #[must_use]
    pub(crate) const fn is_connecting(&self) -> bool {
        matches!(self, Self::Loading { .. } | Self::Retrying { .. })
    }

    #[must_use]
    pub fn video_id(&self) -> Option<&str> {
        match self {
            Self::Loading { video_id, .. }
            | Self::Playing { video_id }
            | Self::Buffering { video_id }
            | Self::Paused { video_id }
            | Self::Retrying { video_id, .. } => Some(video_id),
            Self::Stopped | Self::Offline | Self::Error(_) => None,
        }
    }
}

/// Snapshot of live playback progress synchronized from the `mpv` IPC listener.
#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub state: PlayerState,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub volume: f64,
    pub ended_counter: u64,
    pub codec_name: Option<String>,
    pub bitrate_kbps: Option<u32>,
    pub last_error_kind: Option<PlaybackErrorKind>,
    pub pending_configure: Option<AudioQuality>,
    pub window_active: bool,
    /// ICY / `media-title` now-playing string reported by mpv (radio metadata, R5).
    pub media_title: Option<String>,
    /// Active stream retry state machine (R6).
    pub retry: RetryState,
    /// Earliest instant the actor should reload after a transient failure.
    pub retry_at: Option<Instant>,
    /// Source currently loaded in the actor (drives reload without a hard-coded URL).
    pub current_source: Option<MediaSource>,
    /// Whether the single mpv instance is currently rendering a separate borderless video window (K3).
    pub video_mode: bool,
    /// Whether the loaded source is a live stream (radio): no seek slider, no duration (H-D3).
    pub is_live: bool,
    /// Play request still waiting for audio (click-to-audio timing).
    pub latency: PlayLatency,
    /// A new source is marked but its `loadfile` has not been written yet, so file events
    /// still belong to the previous item.
    pub awaiting_loadfile: bool,
    /// When the live stream last started delivering audio.
    pub live_since: Option<Instant>,
    /// When the armed sleep timer pauses playback; `None` while disarmed. The actor owns it.
    pub sleep_deadline: Option<Instant>,
    /// The sleep timer fired and nobody has asked for playback since.
    pub asleep: bool,
    /// mpv was given a resolved stream URL, not the page: if it fails, load the page once.
    pub direct_stream: bool,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            state: PlayerState::Stopped,
            position_sec: 0.0,
            duration_sec: 0.0,
            volume: 85.0,
            ended_counter: 0,
            codec_name: None,
            bitrate_kbps: None,
            last_error_kind: None,
            pending_configure: None,
            window_active: true,
            media_title: None,
            retry: RetryState::default(),
            retry_at: None,
            current_source: None,
            video_mode: false,
            is_live: false,
            latency: PlayLatency::default(),
            awaiting_loadfile: false,
            live_since: None,
            sleep_deadline: None,
            asleep: false,
            direct_stream: false,
        }
    }
}

impl PlayerSnapshot {
    fn reset_media(&mut self) {
        self.position_sec = 0.0;
        self.codec_name = None;
        self.bitrate_kbps = None;
        self.media_title = None;
        self.live_since = None;
    }

    /// Forget what is loaded or loading.
    pub(crate) fn halt(&mut self) {
        self.state = PlayerState::Stopped;
        // A stopped stream must not come back when its reload delay runs out.
        self.retry.reset();
        self.retry_at = None;
        self.latency.clear();
        self.awaiting_loadfile = false;
        self.reset_media();
    }
}

/// Non-blocking local `mpv` JSON IPC playback controller (Unix socket / Windows Named Pipe).
pub struct PlayerController {
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    cmd_tx: Sender<ActorCmd>,
}

impl PlayerController {
    #[must_use]
    pub fn new(ctx: Option<egui::Context>) -> Self {
        let snapshot = Arc::new(Mutex::new(PlayerSnapshot::default()));
        let (cmd_tx, cmd_rx) = mpsc::channel::<ActorCmd>();
        let actor_snap = Arc::clone(&snapshot);
        thread::spawn(move || run_mpv_actor(cmd_rx, actor_snap, ctx));
        Self { snapshot, cmd_tx }
    }

    #[must_use]
    pub fn snapshot(&self) -> PlayerSnapshot {
        self.snapshot.lock().expect("lock player snapshot").clone()
    }

    /// Queue item playback asynchronously (never blocks the UI thread).
    ///
    /// Loads the item's [`MediaSource`] directly — YouTube `video_id` or radio
    /// stream `url` — with no hard-coded `watch_url`.
    pub fn play_item(&self, item: &PlayableItem) {
        self.mark_loading(item);
        self.dispatch_play(item);
    }

    /// Show `item` as loading without starting mpv (radio waits for the stream host check).
    pub fn mark_loading(&self, item: &PlayableItem) {
        let vid = item.video_id().unwrap_or_default().to_string();
        let dur = f64::from(item.duration_sec.unwrap_or(0));
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.wake(Instant::now());
            snap.state = PlayerState::Loading {
                video_id: vid,
                title: item.title.clone(),
            };
            snap.duration_sec = dur;
            snap.is_live = matches!(item.source, MediaSource::Radio { .. });
            if snap.is_live {
                snap.duration_sec = 0.0;
            }
            snap.last_error_kind = None;
            snap.retry.reset();
            snap.retry_at = None;
            snap.current_source = Some(item.source.clone());
            snap.latency.begin(&item.source, Instant::now());
            snap.awaiting_loadfile = true;
            snap.direct_stream = false;
            snap.reset_media();
        }
    }

    /// Silence what is still playing while a new item is loading (a radio host check takes time).
    pub fn silence(&self) {
        let _ = self.cmd_tx.send(ActorCmd::Stop);
    }

    /// Hand the source to the mpv actor.
    pub fn dispatch_play(&self, item: &PlayableItem) {
        let _ = self.cmd_tx.send(ActorCmd::Play {
            source: item.source.clone(),
        });
    }

    /// True while `source` is still the loading target (not stopped or replaced meanwhile).
    #[must_use]
    pub fn is_loading_source(&self, source: &MediaSource) -> bool {
        self.snapshot.lock().is_ok_and(|snap| {
            matches!(snap.state, PlayerState::Loading { .. })
                && snap.current_source.as_ref() == Some(source)
        })
    }

    /// Turn the loading state into an error (stream host rejected before mpv was started).
    pub fn fail_loading(&self, message: String) {
        if let Ok(mut snap) = self.snapshot.lock() {
            let kind = PlaybackErrorKind::Other(message);
            snap.state = PlayerState::Error(kind.user_message());
            snap.last_error_kind = Some(kind);
            snap.awaiting_loadfile = false;
        }
    }

    /// Re-issue the current source load (radio retry path, R6).
    pub fn reload(&self) {
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.retry_at = None;
        }
        let _ = self.cmd_tx.send(ActorCmd::Reload);
    }

    /// Resolve the stream URL of the queue item after this one.
    pub fn prefetch_next(&self, video_id: &str) {
        if !video_id.trim().is_empty() {
            let _ = self.cmd_tx.send(ActorCmd::PrefetchNext {
                video_id: video_id.to_string(),
            });
        }
    }

    /// Resolve the stream URL of a row the person is about to play.
    pub(crate) fn resolve_ahead(&self, video_id: &str, urgency: Urgency) {
        if !video_id.trim().is_empty() {
            let _ = self.cmd_tx.send(ActorCmd::ResolveAhead {
                video_id: video_id.to_string(),
                urgency,
            });
        }
    }

    pub fn toggle_pause(&self) {
        let state = {
            let mut snap = self.snapshot.lock().expect("lock");
            // Pausing or manually retrying ends the click being timed.
            snap.latency.clear();
            snap.wake(Instant::now());
            snap.state.clone()
        };
        let paused = matches!(state, PlayerState::Paused { .. });
        let _ = self.cmd_tx.send(ActorCmd::Ipc(
            json!({ "command": ["set_property", "pause", !paused] }),
        ));
    }

    /// Cleanly terminate the `mpv` actor and child process (used on explicit app quit).
    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(ActorCmd::Shutdown);
    }

    pub fn seek_absolute(&self, sec: f64) {
        let clamped = sec.max(0.0);
        if let Ok(mut snap) = self.snapshot.lock() {
            if snap.is_live {
                return;
            }
            snap.position_sec = clamped;
        }
        let _ = self.cmd_tx.send(ActorCmd::Ipc(
            json!({ "command": ["seek", clamped, "absolute"] }),
        ));
    }

    pub fn set_volume(&self, vol: f64) {
        let clamped = vol.clamp(0.0, 120.0);
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.volume = clamped;
        }
        let _ = self.cmd_tx.send(ActorCmd::Ipc(
            json!({ "command": ["set_property", "volume", clamped] }),
        ));
    }

    pub fn configure(&self, cookie_jar: Option<PathBuf>, quality: AudioQuality) {
        let _ = self.cmd_tx.send(ActorCmd::Configure {
            cookie_jar,
            quality,
        });
    }

    /// Immediately apply a deferred `Configure` by restarting `mpv` and resuming at saved position.
    pub fn apply_pending_configure(&self) {
        let _ = self.cmd_tx.send(ActorCmd::ApplyPendingConfigure);
    }

    /// Set the mpv audio filter chain (EQ, scaletempo, etc.).
    pub fn set_audio_filters(&self, filters: String) {
        let _ = self.cmd_tx.send(ActorCmd::SetAudioFilters(filters));
    }

    /// Set playback speed (0.75x to 1.5x, pitch-corrected).
    pub fn set_playback_speed(&self, speed: f64) {
        let _ = self.cmd_tx.send(ActorCmd::SetPlaybackSpeed(speed));
    }

    /// Toggle separate borderless mpv video window on the single mpv instance (Task 29.1/29.2).
    pub fn set_video_mode(&self, enabled: bool) {
        let _ = self.cmd_tx.send(ActorCmd::SetVideoMode(enabled));
    }

    /// Update live mpv `ytdl-format` property before loading a Watch URL so selected resolution applies.
    pub fn set_ytdl_format(&self, fmt: &str) {
        let _ = self.cmd_tx.send(ActorCmd::Ipc(
            json!({ "command": ["set_property", "ytdl-format", fmt] }),
        ));
    }

    pub fn stop(&self) {
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.halt();
        }
        let _ = self.cmd_tx.send(ActorCmd::Stop);
    }

    /// Track whether the window is focused/visible so background `time-pos` repaints throttle down.
    pub fn set_window_active(&self, active: bool) {
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.window_active = active;
        }
    }
}

impl Drop for PlayerController {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(ActorCmd::Shutdown);
    }
}

#[cfg(test)]
#[path = "player_state_tests.rs"]
mod state_tests;

#[cfg(test)]
#[path = "player_sleep_tests.rs"]
mod sleep_tests;
