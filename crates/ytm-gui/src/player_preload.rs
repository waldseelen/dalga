//! Background next-track stream URL pre-resolution (`PreloadCache`) for instant track transitions.
//!
//! When track `N` enters `Playing`, Dalga resolves `queue[N + 1]` in the background via
//! `yt-dlp --no-playlist -g` (with `<data_dir>/bin` prepended to `PATH` so `deno.exe` solves
//! YouTube EJS challenges) and caches `(video_id -> resolved_url)` with a bounded TTL.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::auth_store::AudioQuality;
use crate::dep_check::{DepKind, managed_bin_dir, resolve_tool_binary};
use crate::process_util::{BoundedRunError, run_bounded, silent_std_command};

const PRELOAD_CACHE_CAP: usize = 6;
const PRELOAD_TTL: Duration = Duration::from_secs(20 * 60);
/// Anonymous audio asks `yt-dlp`'s own default clients, visionOS first. Its URLs play at once,
/// while the TV client's answer 403 until `available_at`, about 5 s that mpv's hook sits out.
/// The TV client still serves what visionOS cannot (measured, see PROGRESS).
pub(crate) const ANON_AUDIO_CLIENTS: &str = "youtube:player_client=visionos,default";
/// A background `yt-dlp -g` that has not answered by now is killed (cold start takes ~2.4 s).
const PRELOAD_TIMEOUT: Duration = Duration::from_secs(30);

struct CachedStream {
    url: String,
    expires_at: Instant,
}

#[derive(Default)]
struct PreloadInner {
    entries: HashMap<String, CachedStream>,
    in_flight: HashSet<String>,
    /// Shared by every running resolution; flipped to cancel them (skip / config change).
    cancel: Arc<AtomicBool>,
}

/// Thread-safe, bounded lookahead cache for pre-resolved YouTube direct audio stream URLs.
#[derive(Clone, Default)]
pub(crate) struct PreloadCache {
    inner: Arc<Mutex<PreloadInner>>,
}

impl PreloadCache {
    /// Return a fresh pre-resolved direct stream URL for `video_id`, evicting expired entries.
    #[must_use]
    pub(crate) fn get(&self, video_id: &str) -> Option<String> {
        self.get_at(video_id, Instant::now())
    }

    pub(crate) fn get_at(&self, video_id: &str, now: Instant) -> Option<String> {
        let mut guard = self.inner.lock().ok()?;
        guard.entries.retain(|_, v| v.expires_at > now);
        guard.entries.get(video_id).map(|e| e.url.clone())
    }

    /// Clear all cached URLs (e.g. when cookie jar or audio quality changes).
    pub(crate) fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.entries.clear();
        }
        self.cancel_in_flight();
    }

    /// Kill every running `yt-dlp -g` (the user skipped or the audio config changed).
    pub(crate) fn cancel_in_flight(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.cancel.store(true, Ordering::Relaxed);
            guard.cancel = Arc::new(AtomicBool::new(false));
        }
    }

    /// Insert a resolved URL into the bounded cache, evicting the soonest-expiring item if full.
    pub(crate) fn insert_at(&self, video_id: String, url: String, now: Instant, ttl: Duration) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        guard.entries.retain(|_, v| v.expires_at > now);
        if guard.entries.len() >= PRELOAD_CACHE_CAP && !guard.entries.contains_key(&video_id) {
            if let Some(oldest_key) = guard
                .entries
                .iter()
                .min_by_key(|(_, v)| v.expires_at)
                .map(|(k, _)| k.clone())
            {
                guard.entries.remove(&oldest_key);
            }
        }
        guard.entries.insert(
            video_id,
            CachedStream {
                url,
                expires_at: now + ttl,
            },
        );
    }

    /// Spawn a background `yt-dlp -g` resolution for `video_id` if not already cached or in-flight.
    pub(crate) fn prefetch(
        &self,
        video_id: String,
        cookie_jar: Option<PathBuf>,
        quality: AudioQuality,
    ) {
        if video_id.trim().is_empty() {
            return;
        }
        let now = Instant::now();
        {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.entries.retain(|_, v| v.expires_at > now);
            if guard.entries.contains_key(&video_id) || guard.in_flight.contains(&video_id) {
                return;
            }
            guard.in_flight.insert(video_id.clone());
        }
        let cancel = self.inner.lock().map_or_else(
            |_| Arc::new(AtomicBool::new(false)),
            |g| Arc::clone(&g.cancel),
        );

        let cache = self.clone();
        let _ = std::thread::Builder::new()
            .name("dalga-preload".into())
            .spawn(move || {
                let resolved =
                    resolve_direct_audio_url(&video_id, cookie_jar.as_deref(), quality, &cancel);
                if let Some(url) = resolved {
                    tracing::debug!(video_id = %video_id, "Pre-resolved next track stream URL");
                    cache.insert_at(video_id.clone(), url, Instant::now(), PRELOAD_TTL);
                }
                if let Ok(mut guard) = cache.inner.lock() {
                    guard.in_flight.remove(&video_id);
                }
            });
    }
}

/// Build the `yt-dlp` arguments for resolving a direct audio stream URL.
pub(crate) fn build_preload_args(
    video_id: &str,
    cookie_jar: Option<&std::path::Path>,
    quality: AudioQuality,
) -> Vec<String> {
    let mut args = vec![
        "--no-playlist".to_string(),
        "--no-warnings".to_string(),
        "-g".to_string(),
        "-f".to_string(),
        quality.ytdl_format().to_string(),
    ];
    if let Some(jar) = cookie_jar {
        args.push("--cookies".to_string());
        args.push(jar.display().to_string());
    } else {
        args.push("--extractor-args".to_string());
        args.push(ANON_AUDIO_CLIENTS.to_string());
    }
    args.push(format!("https://www.youtube.com/watch?v={video_id}"));
    args
}

/// Resolve a direct stream URL via `yt-dlp` with `<data_dir>/bin` prepended to `PATH`.
fn resolve_direct_audio_url(
    video_id: &str,
    cookie_jar: Option<&std::path::Path>,
    quality: AudioQuality,
    cancel: &AtomicBool,
) -> Option<String> {
    let ytdlp_bin = resolve_tool_binary(DepKind::YtDlp).unwrap_or_else(|| "yt-dlp".to_string());
    let args = build_preload_args(video_id, cookie_jar, quality);
    let mut cmd = silent_std_command(&ytdlp_bin);
    cmd.args(&args);
    if let Some(bin_dir) = managed_bin_dir()
        && bin_dir.is_dir()
    {
        let mut paths = vec![bin_dir];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    let output = match run_bounded(cmd, PRELOAD_TIMEOUT, cancel) {
        Ok(output) => output,
        Err(BoundedRunError::TimedOut) => {
            tracing::debug!(video_id = %video_id, "Background next-track preload timed out");
            return None;
        }
        Err(BoundedRunError::Cancelled) => {
            tracing::debug!(video_id = %video_id, "Background next-track preload cancelled");
            return None;
        }
        Err(BoundedRunError::Spawn(_)) => return None,
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        tracing::debug!(
            video_id = %video_id,
            stderr = %stderr.trim(),
            "Background next-track preload skipped"
        );
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("http://") || line.starts_with("https://"))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_returns_fresh_url_and_evicts_expired_and_overflow() {
        let cache = PreloadCache::default();
        let t0 = Instant::now();
        cache.insert_at(
            "vid1".into(),
            "https://cdn.example/1".into(),
            t0,
            Duration::from_secs(60),
        );
        assert_eq!(
            cache
                .get_at("vid1", t0 + Duration::from_secs(30))
                .as_deref(),
            Some("https://cdn.example/1")
        );
        assert_eq!(cache.get_at("vid1", t0 + Duration::from_secs(61)), None);

        for i in 0..8 {
            cache.insert_at(
                format!("v{i}"),
                format!("https://cdn.example/{i}"),
                t0,
                Duration::from_secs(60 + i as u64),
            );
        }
        assert!(cache.get_at("v0", t0).is_none());
        assert!(cache.get_at("v7", t0).is_some());
    }

    #[test]
    fn build_preload_args_includes_cookies_when_present() {
        let jar = PathBuf::from("/tmp/cookies.txt");
        let args = build_preload_args("abc123", Some(&jar), AudioQuality::AutoPremium);
        assert!(args.iter().any(|a| a == "--no-playlist"));
        assert!(args.iter().any(|a| a == "-g"));
        assert!(args.iter().any(|a| a == "--cookies"));
        assert!(args.iter().any(|a| a.contains("abc123")));
        assert!(!args.iter().any(|a| a == ANON_AUDIO_CLIENTS));
        let anon = build_preload_args("abc123", None, AudioQuality::AutoPremium);
        assert!(anon.iter().any(|a| a == ANON_AUDIO_CLIENTS));
    }
}
