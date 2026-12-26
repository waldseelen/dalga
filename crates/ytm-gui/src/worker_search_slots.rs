//! Abortable single-slot registry for interactive search commands.
//!
//! Starting a newer request in the same lane aborts the superseded task immediately so slow
//! retries or stalled reads never hold up newer typing or emit stale events.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::task::JoinHandle;

#[derive(Default)]
pub(crate) struct SearchSlot {
    generation: AtomicU64,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl SearchSlot {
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

    pub(crate) fn abort(&self) {
        if let Ok(mut slot) = self.handle.lock()
            && let Some(handle) = slot.take()
        {
            handle.abort();
        }
    }
}

pub(crate) static TRACKS_SLOT: SearchSlot = SearchSlot {
    generation: AtomicU64::new(0),
    handle: Mutex::new(None),
};
pub(crate) static SUGGESTIONS_SLOT: SearchSlot = SearchSlot {
    generation: AtomicU64::new(0),
    handle: Mutex::new(None),
};
pub(crate) static LIVE_SLOT: SearchSlot = SearchSlot {
    generation: AtomicU64::new(0),
    handle: Mutex::new(None),
};
pub(crate) static CATALOG_SLOT: SearchSlot = SearchSlot {
    generation: AtomicU64::new(0),
    handle: Mutex::new(None),
};

/// Run `fut` only while `generation` stays current for `slot`; drop immediately on supersede.
pub(crate) fn spawn_in_slot<F>(slot: &'static SearchSlot, generation: u64, fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let handle = tokio::spawn(async move {
        if !slot.is_current(generation) {
            return;
        }
        fut.await;
    });
    if slot.is_current(generation) {
        slot.register(handle);
    } else {
        handle.abort();
    }
}

/// Abort a previously running task in `slot` and return a fresh guard token.
pub(crate) fn begin_slot(slot: &'static SearchSlot) -> u64 {
    slot.begin()
}

/// Small test helper verifying supersede abort semantics without network I/O.
#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn superseded_slot_task_is_aborted_and_marked_stale() {
        let slot = Box::leak(Box::new(SearchSlot::default()));
        let first_finished = Arc::new(AtomicBool::new(false));
        let first_flag = Arc::clone(&first_finished);

        let g1 = slot.begin();
        let h1 = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            first_flag.store(true, Ordering::SeqCst);
        });
        slot.register(h1);

        let g2 = slot.begin();
        assert!(!slot.is_current(g1));
        assert!(slot.is_current(g2));

        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
        let h2 = tokio::spawn(async move {
            let _ = done_tx.send(g2);
        });
        slot.register(h2);

        let got = tokio::time::timeout(Duration::from_secs(1), done_rx)
            .await
            .expect("second task must not be blocked by first")
            .expect("sender alive");
        assert_eq!(got, g2);
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!first_finished.load(Ordering::SeqCst));
    }
}
