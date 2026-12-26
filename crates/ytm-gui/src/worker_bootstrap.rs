//! Non-blocking startup session check + library fetch.
//!
//! `verify_session` and `get_library_playlists` are independent reads, so they run concurrently on
//! a spawned task. The worker command loop is released immediately, which lets the Home feed
//! (`LoadBrowse`) start in parallel instead of queueing behind two serial round trips.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use eframe::egui;
use tokio::task::JoinHandle;
use ytm_core::{InnerTubeClient, InnerTubeClientTrait, ReqwestTransport};
use ytm_store::SqliteStore;

use crate::account_state::{SessionError, classify, signed_out};
use crate::state::WorkerEvent;

/// Tracks the one in-flight bootstrap task. Starting a new one (fresh credentials imported)
/// aborts the previous task and bumps the generation, so a slow `Err(expired)` from the old
/// session can never overwrite the state of the new one.
#[derive(Default)]
pub(crate) struct BootstrapSlot {
    generation: AtomicU64,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl BootstrapSlot {
    /// Abort whatever is running and return the generation the next task must carry.
    pub(crate) fn begin(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.abort();
        generation
    }

    pub(crate) fn register(&self, handle: JoinHandle<()>) {
        if let Ok(mut slot) = self.handle.lock() {
            *slot = Some(handle);
        }
    }

    pub(crate) fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    /// Abort the in-flight task (also used when the worker shuts down).
    pub(crate) fn abort(&self) {
        if let Ok(mut slot) = self.handle.lock()
            && let Some(handle) = slot.take()
        {
            handle.abort();
        }
    }
}

static SLOT: BootstrapSlot = BootstrapSlot {
    generation: AtomicU64::new(0),
    handle: Mutex::new(None),
};

/// Invalidate and abort the startup fetch because fresh credentials replaced its session.
pub(crate) fn supersede_pending() {
    SLOT.begin();
}

/// Abort the startup fetch; called when the worker loop ends.
pub(crate) fn abort_pending() {
    SLOT.abort();
}

/// Outcome of racing the session check against the library fetch.
enum Raced<L> {
    Unauthenticated(Result<ytm_core::SessionStatus, SessionError>),
    Done(Result<ytm_core::SessionStatus, SessionError>, L),
}

/// Await `session` and `libs` together. `on_session` runs as soon as the session is known to be
/// good, so the account and Home do not wait for the library. Stop (dropping the library request) as soon as the
/// session turns out to be unauthenticated, so no library response is fetched only to be thrown
/// away.
async fn race_session<L>(
    session: impl Future<Output = Result<ytm_core::SessionStatus, SessionError>>,
    libs: impl Future<Output = L>,
    on_session: impl FnOnce(&ytm_core::SessionStatus),
) -> Raced<L> {
    let mut session = pin!(session);
    let mut libs = pin!(libs);
    tokio::select! {
        s = &mut session => match s {
            Ok(status) if status.authenticated => {
                on_session(&status);
                Raced::Done(Ok(status), libs.await)
            }
            other => Raced::Unauthenticated(other),
        },
        l = &mut libs => {
            let checked = session.await;
            if let Ok(status) = &checked && status.authenticated {
                on_session(status);
            }
            Raced::Done(checked, l)
        }
    }
}

pub(crate) fn spawn_session_and_library(
    client: Arc<InnerTubeClient<ReqwestTransport>>,
    store: Arc<SqliteStore>,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    let generation = SLOT.begin();
    let handle = tokio::spawn(async move {
        let started = std::time::Instant::now();
        let raced = race_session(
            async { client.verify_session().await.map_err(|e| classify(&e)) },
            async {
                client
                    .get_library_playlists()
                    .await
                    .map_err(|e| e.to_string())
            },
            |status| {
                if SLOT.is_current(generation) {
                    let _ = tx.send(WorkerEvent::SessionLoaded(Ok(status.clone())));
                    ctx.request_repaint();
                    tracing::info!(
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        "Startup session verified"
                    );
                }
            },
        )
        .await;
        if !SLOT.is_current(generation) {
            return;
        }
        match raced {
            Raced::Done(Ok(status), libs) if status.authenticated => {
                if let Ok(list) = &libs {
                    crate::worker_exec::sync_library_cache(&store, list);
                }
                let _ = tx.send(WorkerEvent::LibraryLoaded(libs));
            }
            Raced::Done(Ok(_), _) | Raced::Unauthenticated(Ok(_)) => {
                let _ = tx.send(WorkerEvent::SessionLoaded(Err(signed_out())));
            }
            Raced::Done(Err(e), _) | Raced::Unauthenticated(Err(e)) => {
                let _ = tx.send(WorkerEvent::SessionLoaded(Err(e)));
            }
        }
        tracing::info!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            "Startup session + library fetch finished"
        );
        ctx.request_repaint();
    });
    SLOT.register(handle);
}

#[cfg(test)]
#[path = "worker_bootstrap_tests.rs"]
mod tests;
