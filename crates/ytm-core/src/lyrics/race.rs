//! Runs the provider race for one track: every provider is its own task under a hard timeout (a
//! hung provider cannot delay or block the others), outcomes are reported as they arrive and a
//! single `QuietWindowElapsed` event is raised once the first usable answer has aged
//! [`super::selection::QUIET_WINDOW_MS`]. The arbitration itself stays in the pure
//! [`super::selection::LyricsSelection`]; this module only supplies the timing.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout};

use super::model::LyricsProvider;
use super::selection::{ProviderOutcome, is_usable};

/// Hard per-provider budget (also bounds the whole race).
pub const PROVIDER_TIMEOUT: Duration = Duration::from_secs(10);

pub type ProviderFuture = Pin<Box<dyn Future<Output = ProviderOutcome> + Send + 'static>>;

/// Progress of one race, in arrival order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaceEvent {
    Outcome(LyricsProvider, ProviderOutcome),
    QuietWindowElapsed,
}

/// Drive `providers` to completion, calling `emit` for each event. Dropping this future (the
/// caller aborts the task when the track changes) aborts every provider task.
pub async fn run_race(
    providers: Vec<(LyricsProvider, ProviderFuture)>,
    per_provider: Duration,
    quiet: Duration,
    mut emit: impl FnMut(RaceEvent),
) {
    let mut set: JoinSet<(LyricsProvider, ProviderOutcome)> = JoinSet::new();
    let mut ids = Vec::with_capacity(providers.len());
    for (provider, fut) in providers {
        let handle = set.spawn(async move {
            let outcome = timeout(per_provider, fut)
                .await
                .unwrap_or(ProviderOutcome::Failed);
            (provider, outcome)
        });
        ids.push((handle.id(), provider));
    }
    let mut quiet_deadline: Option<Instant> = None;
    let mut quiet_done = false;
    loop {
        tokio::select! {
            joined = set.join_next() => {
                let (provider, outcome) = match joined {
                    None => break,
                    Some(Ok(done)) => done,
                    // A panicking provider counts as failed; its id still names it.
                    Some(Err(e)) => {
                        let Some(&(_, p)) = ids.iter().find(|(id, _)| *id == e.id()) else {
                            continue;
                        };
                        (p, ProviderOutcome::Failed)
                    }
                };
                let usable = matches!(&outcome, ProviderOutcome::Found(p) if is_usable(p));
                emit(RaceEvent::Outcome(provider, outcome));
                if usable && !quiet_done && quiet_deadline.is_none() {
                    quiet_deadline = Some(Instant::now() + quiet);
                }
            }
            () = async {
                match quiet_deadline {
                    Some(d) => sleep_until(d).await,
                    None => std::future::pending().await,
                }
            } => {
                quiet_deadline = None;
                quiet_done = true;
                emit(RaceEvent::QuietWindowElapsed);
            }
        }
    }
}
