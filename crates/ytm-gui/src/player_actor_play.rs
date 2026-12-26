//! Loading a YouTube item: from a ready URL, by joining a running resolve, or through mpv's own
//! `yt-dlp` hook. The actor never blocks on a resolve; it looks again every [`JOIN_POLL`].

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::json;

use super::respawn::load_file;
use super::{MpvRuntime, watch_url};
use crate::media_source::MediaSource;
use crate::player::{PlayerSnapshot, PlayerState};
use crate::player_preload::{PreloadCache, Resolution};

/// A resolve that has run this long is given up for mpv's own path. Signed-in runs take about 5 s.
pub(super) const JOIN_LIMIT: Duration = Duration::from_secs(10);
/// How often a waiting actor looks for the answer.
pub(super) const JOIN_POLL: Duration = Duration::from_millis(20);

/// A click waiting for a running resolve.
pub(super) struct Pending {
    source: MediaSource,
    video_id: String,
    clicked: Instant,
    give_up: Instant,
}

/// What the actor loads mpv through.
pub(super) struct Loader<'a, R: MpvRuntime> {
    pub(super) cache: &'a PreloadCache,
    pub(super) runtime: &'a mut R,
    pub(super) snapshot: &'a Arc<Mutex<PlayerSnapshot>>,
    pub(super) ctx: Option<&'a egui::Context>,
    pub(super) join_limit: Duration,
}

impl<R: MpvRuntime> Loader<'_, R> {
    /// Play the YouTube item `source`, or return what it is waiting for.
    pub(super) fn youtube(&mut self, source: MediaSource, video_id: String) -> Option<Pending> {
        let now = Instant::now();
        match self.cache.lookup(&video_id) {
            Resolution::Ready(url) => self.direct(&source, &url, "ready", Duration::ZERO),
            Resolution::Running(since) => {
                self.cache.claim(&video_id);
                // The previous item must not play on under the new title.
                let _ = self.runtime.send(&json!({ "command": ["stop"] }));
                return Some(Pending {
                    source,
                    video_id,
                    clicked: now,
                    give_up: since + self.join_limit,
                });
            }
            Resolution::Missing => self.watch_page(&source, &video_id, Duration::ZERO),
        }
        None
    }

    /// Load a waiting item once its resolve has answered, and never anything else: not after stop
    /// or the sleep timer, and not once another item has been asked for.
    pub(super) fn settle(&mut self, pending: &mut Option<Pending>) {
        let Some(waiting) = pending.as_ref() else {
            return;
        };
        let paused = {
            let Ok(mut snap) = self.snapshot.lock() else {
                return;
            };
            let wanted =
                snap.state.is_active() && snap.current_source.as_ref() == Some(&waiting.source);
            if wanted && snap.asleep {
                snap.halt();
            }
            if !wanted || snap.asleep {
                *pending = None;
                return;
            }
            matches!(snap.state, PlayerState::Paused { .. })
        };
        let answer = self.cache.lookup(&waiting.video_id);
        if matches!(answer, Resolution::Running(_)) && Instant::now() < waiting.give_up {
            return;
        }
        let Some(waiting) = pending.take() else {
            return;
        };
        let waited = waiting.clicked.elapsed();
        if let Resolution::Ready(url) = answer {
            self.direct(&waiting.source, &url, "joined", waited);
        } else {
            self.cache.cancel(&waiting.video_id);
            self.watch_page(&waiting.source, &waiting.video_id, waited);
        }
        if paused {
            let _ = self
                .runtime
                .send(&json!({ "command": ["set_property", "pause", true] }));
        }
    }

    fn direct(&mut self, source: &MediaSource, url: &str, resolve: &str, waited: Duration) {
        log_resolve(resolve, waited);
        self.load(source, url, true);
    }

    fn watch_page(&mut self, source: &MediaSource, video_id: &str, waited: Duration) {
        log_resolve("fresh", waited);
        self.load(source, &watch_url(video_id), false);
    }

    /// Write `loadfile` for `source`.
    pub(super) fn load(&mut self, source: &MediaSource, target: &str, direct: bool) {
        tracing::debug!(
            source_kind = crate::play_latency::source_kind(source),
            "mpv loadfile"
        );
        // Events from here on belong to the new file, unless a newer item was marked.
        if let Ok(mut snap) = self.snapshot.lock()
            && snap.current_source.as_ref() == Some(source)
        {
            snap.awaiting_loadfile = false;
            snap.direct_stream = direct;
        }
        load_file(target, self.runtime, self.snapshot, self.ctx);
    }
}

/// `ready`: the URL was there. `joined`: waited for a running resolve. `fresh`: mpv resolves.
fn log_resolve(resolve: &str, waited: Duration) {
    tracing::info!(
        resolve,
        wait_ms = u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
        "youtube stream"
    );
}
