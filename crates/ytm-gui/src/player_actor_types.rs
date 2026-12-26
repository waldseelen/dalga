//! The actor's vocabulary: its commands, the mpv it drives, and the settings it keeps.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use super::fx;
use crate::auth_store::AudioQuality;
use crate::media_source::MediaSource;
use crate::playback_retry::SpawnGate;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};
use crate::player_preload::{PreloadCache, ResolveRequest, Urgency};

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
    /// Resolve the row a person is about to play.
    ResolveAhead {
        video_id: String,
        urgency: Urgency,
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

#[derive(Default)]
pub(super) struct ActorCfg {
    pub(super) cookie_jar: Option<PathBuf>,
    pub(super) quality: AudioQuality,
    pub(super) pending: Option<(Option<PathBuf>, AudioQuality)>,
    pub(super) prefetched_video_id: Option<String>,
    pub(super) preload_cache: PreloadCache,
    pub(super) spawn_gate: SpawnGate,
    pub(super) effects: fx::Effects,
}

impl ActorCfg {
    pub(super) fn request(&self, video_id: String) -> ResolveRequest {
        ResolveRequest {
            video_id,
            cookie_jar: self.cookie_jar.clone(),
            quality: self.quality,
        }
    }

    pub(super) fn apply_pending<R: MpvRuntime>(
        &mut self,
        runtime: &mut R,
        snap: &Arc<Mutex<PlayerSnapshot>>,
    ) {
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
