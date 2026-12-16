//! Click-to-audio timing: one log line per play request, emitted when that item starts playing.
//! Privacy: only the source kind, the duration and the spawn flag are ever logged.

use std::time::Instant;

use crate::media_source::MediaSource;
use crate::player::PlayerSnapshot;

/// Play request waiting for its first `Playing` transition.
#[derive(Debug, Clone, Default)]
pub struct PlayLatency {
    pending: Option<Pending>,
    /// Set on end-of-file so the automatic advance that follows is not timed as a click.
    skip_next: bool,
}

#[derive(Debug, Clone)]
struct Pending {
    source: MediaSource,
    requested_at: Instant,
    spawned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LatencySample {
    pub(crate) kind: &'static str,
    pub(crate) elapsed_ms: u64,
    pub(crate) spawned: bool,
}

/// Privacy-safe name of a source for logs.
#[must_use]
pub(crate) const fn source_kind(source: &MediaSource) -> &'static str {
    match source {
        MediaSource::YouTube { .. } => "youtube",
        MediaSource::Radio { .. } => "radio",
        MediaSource::LocalFile { .. } => "local",
        MediaSource::Video { .. } => "video",
    }
}

impl PlayLatency {
    /// Start timing `source`, replacing any earlier request.
    pub(crate) fn begin(&mut self, source: &MediaSource, now: Instant) {
        self.pending = (!std::mem::take(&mut self.skip_next)).then(|| Pending {
            source: source.clone(),
            requested_at: now,
            spawned: false,
        });
    }

    pub(crate) fn skip_next(&mut self) {
        self.skip_next = true;
    }

    pub(crate) fn mark_spawned(&mut self) {
        if let Some(pending) = self.pending.as_mut() {
            pending.spawned = true;
        }
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Consume the request. Returns a sample only when `current` is the item that was requested.
    pub(crate) fn on_playing(
        &mut self,
        current: Option<&MediaSource>,
        now: Instant,
    ) -> Option<LatencySample> {
        let pending = self.pending.take()?;
        (current == Some(&pending.source)).then(|| LatencySample {
            kind: source_kind(&pending.source),
            elapsed_ms: u64::try_from(
                now.saturating_duration_since(pending.requested_at)
                    .as_millis(),
            )
            .unwrap_or(u64::MAX),
            spawned: pending.spawned,
        })
    }
}

impl PlayerSnapshot {
    /// Call on the transition into `Playing`.
    pub(crate) fn log_play_latency(&mut self, now: Instant) {
        if let Some(sample) = self.latency.on_playing(self.current_source.as_ref(), now) {
            tracing::info!(
                source_kind = sample.kind,
                elapsed_ms = sample.elapsed_ms,
                mpv_spawned = sample.spawned,
                "click to audio"
            );
        }
    }
}

#[cfg(test)]
#[path = "play_latency_tests.rs"]
mod tests;
