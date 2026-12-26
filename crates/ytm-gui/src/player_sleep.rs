//! What the sleep timer means on the UI side: after it fired nothing starts by itself, until a
//! person asks for playback. The actor owns the deadline and the pause (`player_actor_fx.rs`).

use std::time::{Duration, Instant};

use super::actor::ActorCmd;
use super::{PlayerController, PlayerSnapshot};

/// A track that would start this close to the deadline is not started. It also means an
/// automatic start can never count as a person waking the player.
const LAST_START_BEFORE_SLEEP: Duration = Duration::from_secs(1);

impl PlayerSnapshot {
    /// The timer has fired, or is about to: the end of a track must not start the next one.
    pub(crate) fn sleeping(&self, now: Instant) -> bool {
        self.asleep
            || self
                .sleep_deadline
                .is_some_and(|deadline| deadline <= now + LAST_START_BEFORE_SLEEP)
    }

    /// A person asked for playback: they are awake, and a timer that already ran out is over.
    /// Without this the actor would handle the overdue timer after their click and stop it.
    pub(super) fn wake(&mut self, now: Instant) {
        self.asleep = false;
        if self.sleep_deadline.is_some_and(|deadline| deadline <= now) {
            self.sleep_deadline = None;
        }
    }
}

impl PlayerController {
    /// Start sleep timer with given duration.
    pub fn set_sleep_timer(&self, duration: Duration) {
        let _ = self.cmd_tx.send(ActorCmd::SetSleepTimer(duration));
    }

    /// Cancel sleep timer.
    pub fn cancel_sleep_timer(&self) {
        let _ = self.cmd_tx.send(ActorCmd::CancelSleepTimer);
    }
}
