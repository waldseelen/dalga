//! When the UI has to wake itself up. egui sleeps until input or a `request_repaint`; everything
//! here is a known future moment at which something visible (or due) changes.

use std::time::Duration;

/// Poll interval while work is running, in a focused and in a background window.
const BUSY_TICK: Duration = Duration::from_millis(500);
const BUSY_TICK_BACKGROUND: Duration = Duration::from_millis(1500);

/// The pending reasons to draw another frame without user input.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WakeUps {
    /// Loading, a running job, or live playback.
    pub busy: bool,
    pub window_active: bool,
    /// Time until the next status message expires.
    pub status_expiry: Option<Duration>,
    /// Time until a failed stream is reloaded.
    pub stream_retry: Option<Duration>,
    /// Time until a debounced search has to be sent.
    pub search_due: Option<Duration>,
}

impl WakeUps {
    /// The earliest moment that needs a frame; `None` lets the app sleep.
    #[must_use]
    pub(crate) fn next(&self) -> Option<Duration> {
        let tick = self.busy.then_some(if self.window_active {
            BUSY_TICK
        } else {
            BUSY_TICK_BACKGROUND
        });
        [tick, self.status_expiry, self.stream_retry, self.search_due]
            .into_iter()
            .flatten()
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn an_idle_app_never_wakes_itself() {
        let idle = WakeUps {
            window_active: true,
            ..WakeUps::default()
        };
        assert_eq!(idle.next(), None);
    }

    #[test]
    fn the_earliest_reason_wins_and_background_work_polls_slower() {
        let mut wake = WakeUps {
            busy: true,
            window_active: true,
            status_expiry: Some(MS(4_000)),
            ..WakeUps::default()
        };
        assert_eq!(wake.next(), Some(MS(500)));
        wake.window_active = false;
        assert_eq!(wake.next(), Some(MS(1500)));
        wake.search_due = Some(MS(100));
        assert_eq!(wake.next(), Some(MS(100)));
        wake.busy = false;
        wake.search_due = None;
        assert_eq!(wake.next(), Some(MS(4_000)));
    }
}
