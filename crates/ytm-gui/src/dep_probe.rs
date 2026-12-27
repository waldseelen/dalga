//! Single-flight scheduling of the dependency probe (`mpv`, `yt-dlp`, `ffmpeg`, `deno`).
//!
//! A cold `yt-dlp --version` takes seconds, so only one probe runs at a time. A request that
//! arrives during a probe is queued as exactly one follow-up run instead of being dropped.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;

use eframe::egui;

use crate::dep_check::{DepKind, DepStatus, detect_all_dependencies, install_command_for};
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
            let _ = tx.send(WorkerEvent::DepStatuses(statuses));
            ctx.request_repaint();
            if !GATE.finish() {
                break;
            }
        }
    });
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
    fn failure_state_is_never_empty() {
        let failed = failed_statuses();
        assert_eq!(failed.len(), DepKind::ALL.len());
        assert!(failed.iter().all(|s| !s.found));
    }
}
