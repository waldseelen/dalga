//! Single-flight scheduling of the dependency probe (`mpv`, `yt-dlp`, `ffmpeg`, `deno`).
//!
//! A cold `yt-dlp --version` takes seconds, so only one probe runs at a time. A request that
//! arrives during a probe is queued as exactly one follow-up run instead of being dropped.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;

use eframe::egui;

use crate::dep_check::{
    DepKind, DepStatus, DepUpdate, detect_all_dependencies, install_command_for,
};
use crate::state::WorkerEvent;

const IDLE: u8 = 0;
const RUNNING: u8 = 1;
const RUNNING_RERUN_QUEUED: u8 = 2;

/// Lock-free probe state machine (`IDLE -> RUNNING -> [RERUN_QUEUED] -> IDLE`).
pub(crate) struct ProbeGate {
    state: AtomicU8,
    requested: AtomicBool,
}

impl ProbeGate {
    pub(crate) const fn new() -> Self {
        Self {
            state: AtomicU8::new(IDLE),
            requested: AtomicBool::new(false),
        }
    }

    /// `true`: the caller owns the probe slot and must run it. `false`: a probe is running and a
    /// single follow-up run has been queued.
    pub(crate) fn try_begin(&self) -> bool {
        let mut cur = self.state.load(Ordering::Acquire);
        loop {
            let (next, owns) = match cur {
                IDLE => (RUNNING, true),
                _ => (RUNNING_RERUN_QUEUED, false),
            };
            match self
                .state
                .compare_exchange(cur, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => return owns,
                Err(actual) => cur = actual,
            }
        }
    }

    /// Call after the result has been *sent*. `true`: a request arrived meanwhile, run once more
    /// (the slot stays owned). `false`: the slot is released.
    pub(crate) fn finish(&self) -> bool {
        if self
            .state
            .compare_exchange(
                RUNNING_RERUN_QUEUED,
                RUNNING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
        {
            return true;
        }
        self.state.store(IDLE, Ordering::Release);
        self.requested.store(false, Ordering::Release);
        false
    }

    /// `true` once per probe cycle, so an empty System Check modal asks the worker exactly once.
    pub(crate) fn request_once(&self) -> bool {
        !self.requested.swap(true, Ordering::AcqRel)
    }
}

static GATE: ProbeGate = ProbeGate::new();

/// UI-side: ask for a probe only once per cycle while the result list is empty.
pub(crate) fn request_probe_once() -> bool {
    GATE.request_once()
}

/// Explicit failure state: every tool reported as not found (never an empty list, which the
/// modal would treat as "not probed yet" and re-request forever).
fn failed_statuses() -> Vec<DepStatus> {
    let is_windows = cfg!(windows);
    DepKind::ALL
        .into_iter()
        .map(|kind| DepStatus {
            kind,
            found: false,
            path: None,
            from_system: false,
            version: None,
            update: DepUpdate::Unavailable,
            install_cmd: install_command_for(kind, is_windows),
        })
        .collect()
}

/// Run (or queue) a dependency probe; results are sent before the slot is released.
pub(crate) fn spawn_probe(tx: Sender<WorkerEvent>, ctx: egui::Context) {
    if !GATE.try_begin() {
        return;
    }
    tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .user_agent(concat!("dalga/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(5))
            .build();
        loop {
            let statuses = match tokio::task::spawn_blocking(detect_all_dependencies).await {
                Ok(statuses) => statuses,
                Err(err) => {
                    tracing::error!(error = %err, "dependency probe task failed");
                    let _ = tx.send(WorkerEvent::StatusToast {
                        ok: false,
                        message: format!(
                            "System check failed ({err}); showing tools as not found."
                        ),
                    });
                    failed_statuses()
                }
            };
            let _ = tx.send(WorkerEvent::DepStatuses(statuses.clone()));
            ctx.request_repaint();
            let mut statuses = statuses;
            let mut checks = tokio::task::JoinSet::new();
            for (index, status) in statuses.iter_mut().enumerate() {
                status.update = DepUpdate::Unavailable;
                if let (Ok(client), Some(version)) = (&client, &status.version)
                    && let Some(installed) = version_parts(version)
                {
                    let (client, kind) = (client.clone(), status.kind);
                    checks.spawn(
                        async move { (index, check_release(&client, kind, installed).await) },
                    );
                }
            }
            while let Some(result) = checks.join_next().await {
                if let Ok((index, update)) = result {
                    statuses[index].update = update.unwrap_or(DepUpdate::Unavailable);
                }
            }
            let _ = tx.send(WorkerEvent::DepStatuses(statuses));
            ctx.request_repaint();
            if !GATE.finish() {
                break;
            }
        }
    });
}

fn version_parts(version: &str) -> Option<[u32; 3]> {
    let version = version.trim();
    let version = version
        .strip_suffix("-essentials_build-www.gyan.dev")
        .or_else(|| version.strip_suffix("-full_build-www.gyan.dev"))
        .unwrap_or(version);
    let version = version.trim_start_matches(['v', 'n']);
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().map(str::parse).transpose().ok()?.unwrap_or(0);
    parts.next().is_none().then_some([major, minor, patch])
}

async fn check_release(
    client: &reqwest::Client,
    kind: DepKind,
    installed: [u32; 3],
) -> Option<DepUpdate> {
    const FFMPEG_VERSION_URL: &str =
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.ver";
    const MAX_METADATA_BYTES: usize = 256 * 1024;

    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }

    let repo = match kind {
        DepKind::Mpv => Some("mpv-player/mpv"),
        DepKind::YtDlp => Some("yt-dlp/yt-dlp"),
        DepKind::Deno => Some("denoland/deno"),
        DepKind::Aria2c => Some("aria2/aria2"),
        DepKind::Ffmpeg => None,
    };
    let url = repo.map_or_else(
        || FFMPEG_VERSION_URL.to_owned(),
        |repo| format!("https://api.github.com/repos/{repo}/releases/latest"),
    );
    let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_METADATA_BYTES - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    let latest = if repo.is_some() {
        serde_json::from_slice::<Release>(&body).ok()?.tag_name
    } else {
        String::from_utf8(body).ok()?
    };
    let latest = latest.trim().trim_start_matches("release-");
    let update = if version_parts(latest)? > installed {
        DepUpdate::Available(latest.to_owned())
    } else {
        DepUpdate::Current
    };
    Some(update)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_probe_runs_and_requests_during_flight_queue_one_rerun() {
        let gate = ProbeGate::new();
        assert!(gate.try_begin(), "first request owns the slot");
        assert!(!gate.try_begin(), "second request is queued, not run");
        assert!(
            !gate.try_begin(),
            "further requests coalesce into the same single rerun"
        );
        assert!(gate.finish(), "exactly one rerun is owed");
        assert!(!gate.finish(), "then the slot is released");
        assert!(gate.try_begin(), "slot is free again");
    }

    #[test]
    fn modal_requests_once_per_cycle_and_again_after_release() {
        let gate = ProbeGate::new();
        assert!(gate.request_once());
        assert!(!gate.request_once());
        assert!(gate.try_begin());
        assert!(!gate.finish());
        assert!(gate.request_once(), "a new cycle may ask again");
    }

    #[test]
    fn compares_release_versions_numerically_and_skips_nightly_builds() {
        assert!(version_parts("v0.10.0") > version_parts("0.9.0"));
        assert_eq!(version_parts("2026.12.02"), Some([2026, 12, 2]));
        assert_eq!(
            version_parts("9.1-essentials_build-www.gyan.dev"),
            Some([9, 1, 0])
        );
        assert_eq!(version_parts("0.42.0-123-gabcd"), None);
    }

    #[test]
    fn failure_state_is_never_empty() {
        let failed = failed_statuses();
        assert_eq!(failed.len(), DepKind::ALL.len());
        assert!(failed.iter().all(|s| !s.found));
    }
}
