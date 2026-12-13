//! Single-flight bookkeeping for InnerTube API-key discovery.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a failed discovery suppresses further attempts.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Serializes discovery and remembers a recent failure so N waiting requests do not each redo a
/// 10 s fetch while offline.
pub(crate) struct DiscoveryState {
    pub(crate) gate: tokio::sync::Mutex<()>,
    failed_until: Mutex<Option<Instant>>,
    retry_after: Duration,
}

impl DiscoveryState {
    pub(crate) fn new(retry_after: Option<Duration>) -> Self {
        Self {
            gate: tokio::sync::Mutex::new(()),
            failed_until: Mutex::new(None),
            retry_after: retry_after.unwrap_or(RETRY_AFTER),
        }
    }

    pub(crate) fn recently_failed(&self) -> bool {
        self.failed_until
            .lock()
            .ok()
            .and_then(|g| *g)
            .is_some_and(|until| Instant::now() < until)
    }

    pub(crate) fn mark_failed(&self) {
        if let Ok(mut failed) = self.failed_until.lock() {
            *failed = Some(Instant::now() + self.retry_after);
        }
    }
}
