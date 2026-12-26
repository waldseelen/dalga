//! Resolving YouTube stream URLs before they are needed (`PreloadCache`), so a click starts from
//! a ready URL.
//!
//! `yt-dlp --no-playlist -g` (with `<data_dir>/bin` prepended to `PATH` so `deno.exe` solves
//! YouTube EJS challenges) runs in two lanes: the next queue item, and the row a person shows
//! intent for. A click joins a running resolve instead of starting a second one. Results are
//! cached `(video_id -> url)` with a bounded size and TTL.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::auth_store::AudioQuality;
use crate::player_resolve::resolve_direct_audio_url;

const PRELOAD_CACHE_CAP: usize = 6;
const FAILED_CAP: usize = 16;
/// Far inside the lifetime of a resolved URL (its `expire` parameter is about 6 h ahead).
const PRELOAD_TTL: Duration = Duration::from_secs(20 * 60);
/// A video that did not resolve is not tried again ahead of a click for this long.
const FAILED_TTL: Duration = Duration::from_secs(5 * 60);
/// Anonymous audio asks `yt-dlp`'s own default clients, visionOS first. Its URLs play at once,
/// while the TV client's answer 403 until `available_at`, about 5 s that mpv's hook sits out.
/// The TV client still serves what visionOS cannot (measured, see PROGRESS).
pub(crate) const ANON_AUDIO_CLIENTS: &str = "youtube:player_client=visionos,default";
/// Signed-in clients, the same for mpv's own hook and for a resolve ahead of it, so both choose
/// the same audio format.
pub(crate) const SIGNED_IN_CLIENTS: &str = "youtube:player_client=web_music,tv,android";

/// What one `yt-dlp` run needs.
pub(crate) struct ResolveRequest {
    pub(crate) video_id: String,
    pub(crate) cookie_jar: Option<PathBuf>,
    pub(crate) quality: AudioQuality,
}

/// Returns the stream URL, or `None` on failure and when the flag turns true.
pub(crate) type Resolver =
    Arc<dyn Fn(&ResolveRequest, &AtomicBool) -> Option<String> + Send + Sync>;

/// How sure the person seems to be about the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Urgency {
    /// The pointer or keyboard focus rests on it.
    Dwell,
    /// They clicked it, or it is the restored track.
    Click,
}

/// The answer to "is there a URL for this video".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Resolution {
    Ready(String),
    /// A resolve is running since this moment.
    Running(Instant),
    /// Neither cached nor running.
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lane {
    Next = 0,
    Intent = 1,
}

struct Flight {
    video_id: String,
    /// Kills this run, and tells a finished one that its answer is no longer wanted.
    cancel: Arc<AtomicBool>,
    started: Instant,
    urgency: Urgency,
}

impl Drop for Flight {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

struct CachedStream {
    url: String,
    expires_at: Instant,
}

#[derive(Default)]
struct PreloadInner {
    entries: HashMap<String, CachedStream>,
    /// Video id to the moment it may be tried again.
    failed: HashMap<String, Instant>,
    lanes: [Option<Flight>; 2],
    /// The next queue item; its URL is not the one evicted.
    next_id: Option<String>,
}

impl PreloadInner {
    fn prune(&mut self, now: Instant) {
        self.entries.retain(|_, v| v.expires_at > now);
        self.failed.retain(|_, until| *until > now);
    }

    fn lane_of(&self, video_id: &str) -> Option<usize> {
        self.lanes
            .iter()
            .position(|f| f.as_ref().is_some_and(|f| f.video_id == video_id))
    }

    fn insert(&mut self, video_id: String, url: String, now: Instant, ttl: Duration) {
        self.entries.retain(|_, v| v.expires_at > now);
        if self.entries.len() >= PRELOAD_CACHE_CAP && !self.entries.contains_key(&video_id) {
            let oldest = self
                .entries
                .iter()
                .filter(|(k, _)| Some(k.as_str()) != self.next_id.as_deref())
                .min_by_key(|(_, v)| v.expires_at)
                .map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                self.entries.remove(&oldest);
            }
        }
        let expires_at = now + ttl;
        self.entries
            .insert(video_id, CachedStream { url, expires_at });
    }

    fn mark_failed(&mut self, video_id: String, now: Instant) {
        if self.failed.len() >= FAILED_CAP
            && let Some(first) = self
                .failed
                .iter()
                .min_by_key(|(_, until)| **until)
                .map(|(k, _)| k.clone())
        {
            self.failed.remove(&first);
        }
        self.failed.insert(video_id, now + FAILED_TTL);
    }

    /// Take the answer of the run that owns `cancel`, unless it was cancelled or replaced.
    fn land(&mut self, cancel: &Arc<AtomicBool>, url: Option<String>, now: Instant) {
        let slot = self.lanes.iter_mut().find(|slot| {
            slot.as_ref()
                .is_some_and(|f| Arc::ptr_eq(&f.cancel, cancel))
        });
        let Some(flight) = slot.and_then(Option::take) else {
            return;
        };
        match url {
            Some(url) => self.insert(flight.video_id.clone(), url, now, PRELOAD_TTL),
            None => self.mark_failed(flight.video_id.clone(), now),
        }
    }
}

/// Thread-safe, bounded lookahead cache for pre-resolved YouTube direct audio stream URLs.
#[derive(Clone)]
pub(crate) struct PreloadCache {
    inner: Arc<Mutex<PreloadInner>>,
    resolver: Resolver,
}

impl Default for PreloadCache {
    fn default() -> Self {
        Self::with_resolver(Arc::new(resolve_direct_audio_url))
    }
}

impl PreloadCache {
    pub(crate) fn with_resolver(resolver: Resolver) -> Self {
        Self {
            inner: Arc::default(),
            resolver,
        }
    }

    pub(crate) fn lookup(&self, video_id: &str) -> Resolution {
        self.lookup_at(video_id, Instant::now())
    }

    pub(crate) fn lookup_at(&self, video_id: &str, now: Instant) -> Resolution {
        let Ok(mut guard) = self.inner.lock() else {
            return Resolution::Missing;
        };
        guard.prune(now);
        if let Some(entry) = guard.entries.get(video_id) {
            return Resolution::Ready(entry.url.clone());
        }
        guard
            .lane_of(video_id)
            .and_then(|i| guard.lanes[i].as_ref())
            .map_or(Resolution::Missing, |f| Resolution::Running(f.started))
    }

    /// Resolve the next queue item.
    pub(crate) fn prefetch_next(&self, request: ResolveRequest) {
        self.start(Lane::Next, request, Urgency::Click);
    }

    /// Resolve the row a person is about to play. One at a time; a passing pointer does not
    /// replace a resolve started by a click.
    pub(crate) fn prefetch_intent(&self, request: ResolveRequest, urgency: Urgency) {
        self.start(Lane::Intent, request, urgency);
    }

    /// A click waits for this run: a later intent for another row must not kill it.
    pub(crate) fn claim(&self, video_id: &str) {
        if let Ok(mut guard) = self.inner.lock()
            && guard.lane_of(video_id) == Some(Lane::Intent as usize)
        {
            guard.lanes[Lane::Next as usize] = guard.lanes[Lane::Intent as usize].take();
        }
    }

    /// Kill the run for `video_id`, if any.
    pub(crate) fn cancel(&self, video_id: &str) {
        if let Ok(mut guard) = self.inner.lock()
            && let Some(lane) = guard.lane_of(video_id)
        {
            guard.lanes[lane] = None;
        }
    }

    /// Kill every run but the one for `keep` (a click made the others wasted work).
    pub(crate) fn cancel_except(&self, keep: Option<&str>) {
        if let Ok(mut guard) = self.inner.lock() {
            for slot in &mut guard.lanes {
                if slot.as_ref().is_some_and(|f| Some(&*f.video_id) != keep) {
                    *slot = None;
                }
            }
        }
    }

    /// The URL for `video_id` did not play: drop it and do not resolve it ahead again soon.
    pub(crate) fn reject(&self, video_id: &str) {
        self.cancel(video_id);
        if let Ok(mut guard) = self.inner.lock() {
            guard.entries.remove(video_id);
            guard.mark_failed(video_id.to_string(), Instant::now());
        }
    }

    /// Forget everything and kill every run (cookie jar or audio quality changed).
    pub(crate) fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.entries.clear();
            guard.failed.clear();
            guard.lanes = [None, None];
            guard.next_id = None;
        }
    }

    /// Insert a resolved URL into the bounded cache, evicting the soonest-expiring item if full.
    #[cfg(test)]
    pub(crate) fn insert_at(&self, video_id: String, url: String, now: Instant, ttl: Duration) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.insert(video_id, url, now, ttl);
        }
    }

    /// Start a run for `request` in `lane`, unless the video is cached, running or just failed.
    fn start(&self, lane: Lane, request: ResolveRequest, urgency: Urgency) {
        if request.video_id.trim().is_empty() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.prune(Instant::now());
            if lane == Lane::Next {
                guard.next_id = Some(request.video_id.clone());
            }
            if guard.entries.contains_key(&request.video_id)
                || guard.failed.contains_key(&request.video_id)
            {
                return;
            }
            if let Some(running) = guard.lane_of(&request.video_id) {
                if lane == Lane::Next && running == Lane::Intent as usize {
                    // Now the next item as well: move it where intent cannot replace it.
                    guard.lanes[Lane::Next as usize] = guard.lanes[running].take();
                } else if urgency == Urgency::Click
                    && let Some(flight) = guard.lanes[running].as_mut()
                {
                    flight.urgency = Urgency::Click;
                }
                return;
            }
            let held = guard.lanes[lane as usize]
                .as_ref()
                .is_some_and(|f| f.urgency == Urgency::Click);
            if lane == Lane::Intent && urgency == Urgency::Dwell && held {
                return;
            }
            guard.lanes[lane as usize] = Some(Flight {
                video_id: request.video_id.clone(),
                cancel: Arc::clone(&cancel),
                started: Instant::now(),
                urgency,
            });
        }

        let cache = self.clone();
        let run = Arc::clone(&cancel);
        let spawned = std::thread::Builder::new()
            .name("dalga-preload".into())
            .spawn(move || {
                let url = (cache.resolver)(&request, &run);
                if let Ok(mut guard) = cache.inner.lock() {
                    guard.land(&run, url, Instant::now());
                }
            });
        if spawned.is_err()
            && let Ok(mut guard) = self.inner.lock()
        {
            guard.land(&cancel, None, Instant::now());
        }
    }
}

#[cfg(test)]
#[path = "player_preload_tests.rs"]
mod tests;
