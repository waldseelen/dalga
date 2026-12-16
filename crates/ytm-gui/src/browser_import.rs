//! One-click browser cookie import: stage a private copy of the profile, classify it, then let
//! `yt-dlp` decrypt the copy. The live browser files are only ever read, and a failed import never
//! touches the saved session (credentials are verified before they are written).

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt};
use ytm_core::{InnerTubeClient, ReqwestTransport, SessionStatus, netscape_cookies_to_header};
use ytm_store::AppPaths;
use ytm_store::browser_stage::{StageError, StageRoots, StageTarget, stage_browser};
use ytm_store::cookie_stage::ChromiumAuthEncryption;

use crate::auth_store::ensure_runtime_cookie_dir;
use crate::cookie_errors::{
    BrowserImportCode, BrowserImportError, FailureCollector, app_bound_error,
    explain_cookie_failure, not_signed_in_error, stage_failure, timed_out_error,
};
use crate::state::GuiAppConfig;
use crate::worker_auth::{BrowserKind, allow_gnome_keyring, import_auth_inner};

type Imported = (InnerTubeClient<ReqwestTransport>, SessionStatus);

// Long enough for a person to type a Linux keyring unlock password, short enough to end a hung run.
const EXTRACTION_TIMEOUT: Duration = Duration::from_secs(90);
/// Kept bytes per output pipe; anything beyond is drained and discarded.
const PIPE_CAP: u64 = 1 << 20;

const fn stage_target(browser: BrowserKind) -> StageTarget {
    match browser {
        BrowserKind::Brave => StageTarget::Brave,
        BrowserKind::Chrome => StageTarget::Chrome,
        BrowserKind::Edge => StageTarget::Edge,
        BrowserKind::Chromium => StageTarget::Chromium,
        BrowserKind::Firefox => StageTarget::Firefox,
    }
}

/// Reject a staged profile that cannot possibly yield a session, with a specific reason.
pub(crate) fn judge_staged(
    browser_label: &str,
    profile: &str,
    encryption: Option<ChromiumAuthEncryption>,
) -> Result<(), BrowserImportError> {
    match encryption {
        Some(enc) if enc.only_app_bound() => Err(app_bound_error(browser_label, profile)),
        Some(enc) if enc.total() == 0 => Err(not_signed_in_error(browser_label, profile)),
        _ => Ok(()),
    }
}

#[derive(Debug)]
enum TreeRunError {
    Spawn(std::io::Error),
    Wait(std::io::Error),
    TimedOut,
}

async fn drain_capped<R: AsyncRead + Unpin>(pipe: Option<R>) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    if let Some(mut pipe) = pipe {
        (&mut pipe).take(PIPE_CAP).read_to_end(&mut buf).await?;
        tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await?;
    }
    Ok(buf)
}

/// Run `cmd` to completion; kill its process tree after `timeout` or when this future is dropped.
async fn run_tree_bounded(
    mut cmd: tokio::process::Command,
    timeout: Duration,
) -> std::result::Result<Output, TreeRunError> {
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(TreeRunError::Spawn)?;
    // The PyInstaller `yt-dlp.exe` starts a second process, which only a job object takes down too.
    // The job is attached after spawn, so a grandchild started before that is not covered; the
    // bootloader unpacks first, so in practice it is attached in time.
    #[cfg(windows)]
    let job = crate::process_util::WinJobObject::attach_tokio_child(&child);
    #[cfg(windows)]
    if job.is_none() {
        tracing::warn!("no job object for yt-dlp; only its parent process can be killed");
    }
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let finished = tokio::time::timeout(timeout, async {
        tokio::try_join!(child.wait(), drain_capped(stdout), drain_capped(stderr))
    })
    .await;
    match finished {
        Ok(Ok((status, stdout, stderr))) => Ok(Output {
            status,
            stdout,
            stderr,
        }),
        Ok(Err(e)) => Err(TreeRunError::Wait(e)),
        Err(_) => {
            // Closing the job ends the whole tree; `kill` then reaps the direct child.
            #[cfg(windows)]
            drop(job);
            if let Err(e) = child.kill().await {
                tracing::debug!(error = %e, "yt-dlp had already exited when killed");
            }
            Err(TreeRunError::TimedOut)
        }
    }
}

/// Run `yt-dlp --cookies-from-browser <spec>` into a private temp jar.
/// `Ok(Ok(header))` on success, `Ok(Err(stderr))` when yt-dlp ran but produced no usable cookies.
async fn extract_cookie_header(
    browser_label: &str,
    ytdlp_bin: &str,
    spec: &str,
    runtime_dir: &Path,
) -> Result<std::result::Result<String, String>, BrowserImportError> {
    let temp_dir = tempfile::Builder::new()
        .prefix("ytm-cookie-")
        .tempdir_in(runtime_dir)
        .map_err(|e| {
            BrowserImportError::new(
                BrowserImportCode::ExtractionFailed,
                "could not create a private runtime directory for cookie extraction".to_string(),
            )
            .with_cause(e)
        })?;
    // A non-existent path inside the private dir: yt-dlp must not parse a 0-byte file as a jar.
    let jar = temp_dir.path().join("cookies.txt");
    tracing::info!(bin = %ytdlp_bin, spec = %spec_label(spec), "Extracting browser cookies via yt-dlp");
    let mut cmd = crate::process_util::silent_tokio_command(ytdlp_bin);
    cmd.args([
        "--ignore-config",
        "--no-warnings",
        "--cookies-from-browser",
        spec,
        "--cookies",
        &jar.to_string_lossy(),
        "--skip-download",
        "--quiet",
        "about:blank",
    ]);
    let output = run_tree_bounded(cmd, EXTRACTION_TIMEOUT)
        .await
        .map_err(|e| match e {
            TreeRunError::Spawn(e) => BrowserImportError::new(
                BrowserImportCode::ToolMissing,
                "could not run yt-dlp; install it (Settings -> Dependencies) or use the manual \
                 import (paste headers or choose cookies.txt)"
                    .to_string(),
            )
            .with_cause(e),
            TreeRunError::Wait(e) => BrowserImportError::new(
                BrowserImportCode::ExtractionFailed,
                "lost contact with yt-dlp while it was reading browser cookies".to_string(),
            )
            .with_cause(e),
            TreeRunError::TimedOut => {
                tracing::warn!(spec = %spec_label(spec), "yt-dlp cookie extraction timed out");
                timed_out_error(browser_label)
            }
        })?;
    let jar_text = std::fs::read_to_string(&jar);
    drop(temp_dir);
    if let Ok(raw) = jar_text
        && let Ok(header) = netscape_cookies_to_header(&raw)
    {
        return Ok(Ok(header));
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !stderr.is_empty() {
        tracing::warn!(
            spec = %spec_label(spec),
            stderr = %ytm_core::redact_secrets(&stderr),
            "yt-dlp cookie extraction failed"
        );
    }
    Ok(Err(stderr))
}

/// Log-safe label for a yt-dlp browser spec (drops the staged profile path).
fn spec_label(spec: &str) -> &str {
    spec.split_once(':').map_or(spec, |(b, _)| b)
}

pub async fn import_browser_auth_inner(
    paths: &AppPaths,
    cfg: &GuiAppConfig,
    browser: BrowserKind,
) -> Result<Imported> {
    paths.ensure_dirs()?;
    let runtime_dir = ensure_runtime_cookie_dir()?;
    let label = browser.label();
    let ytdlp_bin = crate::dep_check::resolve_tool_binary(crate::dep_check::DepKind::YtDlp)
        .unwrap_or_else(|| "yt-dlp".to_string());

    let stage_dir = runtime_dir.clone();
    let staged = tokio::task::spawn_blocking(move || {
        stage_browser(stage_target(browser), &StageRoots::from_env(), &stage_dir)
    })
    .await
    .context("browser profile staging task failed")?;

    let mut pending_stage_error: Option<BrowserImportError> = None;
    match staged {
        Ok(staged) => {
            judge_staged(label, &staged.profile_name, staged.encryption)?;
            let spec = format!("{}:{}", browser.ytdlp_arg(), staged.profile_path.display());
            let outcome = extract_cookie_header(label, &ytdlp_bin, &spec, &runtime_dir).await?;
            drop(staged);
            return match outcome {
                Ok(header) => import_auth_inner(paths, cfg, &header).await,
                Err(stderr) => anyhow::bail!(explain_cookie_failure(label, &stderr)),
            };
        }
        Err(err) => {
            if let Some(e) = stage_failure(label, &err) {
                if matches!(err, StageError::NoProfile { .. }) {
                    // A portable/non-default install may still be found by yt-dlp itself.
                    pending_stage_error = Some(e);
                } else {
                    return Err(e.into());
                }
            }
        }
    }

    let gnome_ok = allow_gnome_keyring(
        std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
        std::env::var("DESKTOP_SESSION").ok().as_deref(),
        std::env::var("DALGA_USE_SECRET_SERVICE")
            .or_else(|_| std::env::var("YTM_USE_SECRET_SERVICE"))
            .ok()
            .as_deref(),
    );
    let mut failures = FailureCollector::default();
    for spec in browser.ytdlp_candidates() {
        if spec.ends_with("+gnomekeyring") && !gnome_ok {
            continue;
        }
        match extract_cookie_header(label, &ytdlp_bin, &spec, &runtime_dir).await? {
            Ok(header) => return import_auth_inner(paths, cfg, &header).await,
            Err(stderr) if !stderr.is_empty() => failures.record(stderr),
            Err(_) => {}
        }
    }
    if let Some(e) = pending_stage_error
        && !failures.has_known_cause()
    {
        return Err(e.into());
    }
    anyhow::bail!(explain_cookie_failure(label, failures.best()));
}

#[cfg(test)]
#[path = "browser_import_tests.rs"]
mod tests;
