//! One background `yt-dlp -g` run: its arguments, its cookies and its answer.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::auth_store::{AudioQuality, runtime_cookie_dir};
use crate::dep_check::{DepKind, managed_bin_dir, resolve_tool_binary};
use crate::player_preload::{ANON_AUDIO_CLIENTS, ResolveRequest, SIGNED_IN_CLIENTS};
use crate::process_util::{BoundedRunError, run_bounded, silent_std_command};

/// A background `yt-dlp -g` that has not answered by now is killed.
const PRELOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// A private copy of the cookie jar, removed after the run. `yt-dlp` rewrites the jar it was
/// given when it ends; killed at that moment, or next to a second run, it could leave the real
/// one broken. The name is one that `sweep_stale_cookie_files` clears after a crash.
struct JarCopy(PathBuf);

impl JarCopy {
    fn of(jar: &Path, dir: &Path) -> Option<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let (pid, seq) = (std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed));
        let copy = Self(dir.join(format!("dalga-browser-cookies-ahead-{pid}-{seq}.txt")));
        let bytes = std::fs::read(jar).ok()?;
        ytm_store::write_secret_file(&copy.0, &bytes).ok()?;
        Some(copy)
    }
}

impl Drop for JarCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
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
    args.push("--extractor-args".to_string());
    if let Some(jar) = cookie_jar {
        args.push(SIGNED_IN_CLIENTS.to_string());
        args.push("--cookies".to_string());
        args.push(jar.display().to_string());
    } else {
        args.push(ANON_AUDIO_CLIENTS.to_string());
    }
    args.push(format!("https://www.youtube.com/watch?v={video_id}"));
    args
}

/// Resolve a direct stream URL via `yt-dlp` with `<data_dir>/bin` prepended to `PATH`.
pub(crate) fn resolve_direct_audio_url(
    request: &ResolveRequest,
    cancel: &AtomicBool,
) -> Option<String> {
    let video_id = request.video_id.as_str();
    let ytdlp_bin = resolve_tool_binary(DepKind::YtDlp).unwrap_or_else(|| "yt-dlp".to_string());
    let jar = match &request.cookie_jar {
        Some(jar) => Some(JarCopy::of(jar, &runtime_cookie_dir())?),
        None => None,
    };
    let jar_path = jar.as_ref().map(|copy| copy.0.as_path());
    let args = build_preload_args(video_id, jar_path, request.quality);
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
            tracing::debug!(video_id = %video_id, "Stream resolve timed out");
            return None;
        }
        Err(BoundedRunError::Cancelled) => {
            tracing::debug!(video_id = %video_id, "Stream resolve cancelled");
            return None;
        }
        Err(BoundedRunError::Spawn(_)) => return None,
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        tracing::debug!(
            video_id = %video_id,
            stderr = %stderr.trim(),
            "Stream resolve failed"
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
    fn a_run_gets_its_own_jar_that_is_gone_afterwards() {
        let dir = tempfile::tempdir().expect("temp dir");
        let jar = dir.path().join("cookies.txt");
        std::fs::write(&jar, "jar").expect("write jar");
        let first = JarCopy::of(&jar, dir.path()).expect("copy");
        let second = JarCopy::of(&jar, dir.path()).expect("copy");
        assert_ne!(first.0, second.0);
        std::fs::write(&first.0, "").expect("a killed yt-dlp");
        assert_eq!(std::fs::read_to_string(&jar).expect("jar"), "jar");
        assert_eq!(std::fs::read_to_string(&second.0).expect("copy"), "jar");
        let path = first.0.clone();
        drop(first);
        assert!(!path.exists());
    }
}
