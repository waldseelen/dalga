use std::time::Duration;

/// Max automatic reload attempts before a radio source is marked `Offline` (R6).
pub const MAX_RADIO_RETRIES: u8 = 2;

/// Per-attempt reload backoff delays (`2s`, `5s`) per R6.
const RETRY_DELAYS: [Duration; MAX_RADIO_RETRIES as usize] =
    [Duration::from_secs(2), Duration::from_secs(5)];

/// Explicit stream retry state machine (no parallel boolean flags).
///
/// `Playing -> Retrying(1) -> Retrying(2) -> Offline`. The station stays
/// selected throughout; the machine never auto-switches to another source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RetryState {
    #[default]
    Playing,
    Retrying {
        attempt: u8,
    },
    Offline,
}

/// Outcome of a stream error under the current [`RetryState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDecision {
    /// Reload the stream after `delay`, advancing to `attempt`.
    Retry { attempt: u8, delay: Duration },
    /// Retries exhausted; surface an Offline badge and never auto-switch.
    Offline,
}

impl RetryState {
    /// A fresh load resets the machine to `Playing`.
    pub const fn reset(&mut self) {
        *self = Self::Playing;
    }

    /// Apply a stream error, returning the reload decision (or `Offline`).
    pub fn on_error(&mut self) -> RetryDecision {
        let next_attempt = match *self {
            Self::Playing => 1,
            Self::Retrying { attempt } => attempt.saturating_add(1),
            Self::Offline => return RetryDecision::Offline,
        };
        if next_attempt > MAX_RADIO_RETRIES {
            *self = Self::Offline;
            return RetryDecision::Offline;
        }
        let delay = RETRY_DELAYS[usize::from(next_attempt - 1)];
        *self = Self::Retrying {
            attempt: next_attempt,
        };
        RetryDecision::Retry {
            attempt: next_attempt,
            delay,
        }
    }
}

/// Bounded spawn/respawn backoff for `mpv.exe` (`500ms -> 1500ms -> 3000ms`, max 3 attempts)
/// preventing tight respawn loops if `mpv.exe` is missing or crashes immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpawnBackoff {
    attempts: u8,
}

impl SpawnBackoff {
    pub const MAX_ATTEMPTS: u8 = 3;
    const DELAYS_MS: [u64; 3] = [500, 1500, 3000];

    pub const fn reset(&mut self) {
        self.attempts = 0;
    }

    pub fn next_delay(&mut self) -> Option<Duration> {
        let idx = usize::from(self.attempts);
        let ms = *Self::DELAYS_MS.get(idx)?;
        self.attempts = self.attempts.saturating_add(1);
        Some(Duration::from_millis(ms))
    }
}

#[cfg(test)]
#[path = "playback_retry_tests.rs"]
mod tests;
