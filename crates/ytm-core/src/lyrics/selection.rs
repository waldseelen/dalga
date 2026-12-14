//! Quiet-window selection arbiter and per-track source pinning.
//!
//! Providers race. A low-ranked provider that answers first is *not* shown at once: the arbiter
//! waits for the quiet window (`QUIET_WINDOW_MS`, driven by the caller as an explicit event, so
//! the reducer has no clock) so a slower, better source can win without a visible swap. After
//! something is displayed, only a higher-ranked candidate replaces it. A pinned provider outranks
//! everything and is displayed the moment it arrives.

use std::sync::Arc;

use super::model::LyricsProvider;
use crate::browse_models::LyricsPayload;

/// How long a non-decisive first answer waits for better sources before it is shown.
pub const QUIET_WINDOW_MS: u64 = 450;

/// Result of one provider's attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderOutcome {
    Found(Arc<LyricsPayload>),
    /// The provider answered and has nothing for this track.
    Empty,
    /// Network / parse failure; says nothing about whether lyrics exist.
    Failed,
}

/// Quality tier of a payload: word timing > line timing > plain text > instrumental marker.
#[must_use]
pub fn payload_quality(payload: &LyricsPayload) -> u8 {
    match payload {
        LyricsPayload::Rich(r) if r.is_instrumental && r.lines.is_empty() => 0,
        LyricsPayload::Rich(r) if r.has_word_timing() => 3,
        LyricsPayload::Rich(_) | LyricsPayload::Synced(_) => 2,
        LyricsPayload::Plain(_) => 1,
    }
}

/// `true` when the payload has something to display (text, or an instrumental marker).
#[must_use]
pub fn is_usable(payload: &LyricsPayload) -> bool {
    match payload {
        LyricsPayload::Plain(t) => !t.trim().is_empty(),
        LyricsPayload::Synced(l) => l.iter().any(|l| !l.text.trim().is_empty()),
        LyricsPayload::Rich(r) => !r.is_empty(),
    }
}

/// One usable answer kept by the arbiter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub provider: LyricsProvider,
    pub payload: Arc<LyricsPayload>,
    /// Seeded from `lyrics_cache` while the live race revalidates.
    pub from_cache: bool,
}

/// What the drawer should show right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionState {
    /// Still racing, nothing displayable yet.
    Pending,
    /// Every provider answered and none had lyrics.
    Rejected,
    Displayable(LyricsProvider),
}

/// Race state for one track.
#[derive(Debug, Clone)]
pub struct LyricsSelection {
    expected: Vec<LyricsProvider>,
    settled: Vec<LyricsProvider>,
    candidates: Vec<Candidate>,
    pinned: Option<LyricsProvider>,
    quiet_elapsed: bool,
}

impl LyricsSelection {
    /// Start a race over `expected` providers with an optional persisted pin.
    #[must_use]
    pub fn new(expected: Vec<LyricsProvider>, pinned: Option<LyricsProvider>) -> Self {
        Self {
            expected,
            settled: Vec::new(),
            candidates: Vec::new(),
            pinned,
            quiet_elapsed: false,
        }
    }

    /// Show a cached payload at once while the live race revalidates it.
    pub fn seed_cached(&mut self, provider: LyricsProvider, payload: Arc<LyricsPayload>) {
        if is_usable(&payload) {
            self.candidates.retain(|c| c.provider != provider);
            self.candidates.push(Candidate {
                provider,
                payload,
                from_cache: true,
            });
        }
    }

    /// Record a provider's final outcome. A provider answering twice keeps its latest answer.
    pub fn offer(&mut self, provider: LyricsProvider, outcome: ProviderOutcome) {
        if !self.settled.contains(&provider) {
            self.settled.push(provider);
        }
        match outcome {
            ProviderOutcome::Found(payload) if is_usable(&payload) => {
                self.candidates.retain(|c| c.provider != provider);
                self.candidates.push(Candidate {
                    provider,
                    payload,
                    from_cache: false,
                });
            }
            // An authoritative "nothing here" evicts a stale cached copy of that provider.
            ProviderOutcome::Empty | ProviderOutcome::Found(_) => {
                self.candidates.retain(|c| c.provider != provider);
            }
            ProviderOutcome::Failed => {}
        }
    }

    /// The quiet window after the first usable answer has elapsed.
    pub fn quiet_window_elapsed(&mut self) {
        self.quiet_elapsed = true;
    }

    /// Change the pin (user cycler); re-selection is immediate because every answer is kept.
    pub fn set_pin(&mut self, pin: Option<LyricsProvider>) {
        self.pinned = pin;
    }

    #[must_use]
    pub fn pin(&self) -> Option<LyricsProvider> {
        self.pinned
    }

    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.expected.iter().all(|p| self.settled.contains(p))
    }

    fn rank_key(&self, c: &Candidate) -> (bool, u8, u8) {
        (
            self.pinned == Some(c.provider),
            payload_quality(&c.payload),
            c.provider.rank(),
        )
    }

    fn best(&self) -> Option<&Candidate> {
        self.candidates.iter().max_by_key(|c| self.rank_key(c))
    }

    /// Would waiting any longer be pointless for `c`?
    fn decisive(&self, c: &Candidate) -> bool {
        if c.from_cache || self.pinned == Some(c.provider) {
            return true;
        }
        let pin_can_still_arrive = self
            .pinned
            .is_some_and(|p| self.expected.contains(&p) && !self.settled.contains(&p));
        if pin_can_still_arrive {
            return false;
        }
        let top_expected = self.expected.iter().map(|p| p.rank()).max();
        top_expected == Some(c.provider.rank()) && payload_quality(&c.payload) >= 2
    }

    /// Current display decision (pure function of the recorded events).
    #[must_use]
    pub fn state(&self) -> SelectionState {
        match self.best() {
            None if self.is_settled() => SelectionState::Rejected,
            None => SelectionState::Pending,
            Some(c) if self.decisive(c) || self.quiet_elapsed || self.is_settled() => {
                SelectionState::Displayable(c.provider)
            }
            Some(_) => SelectionState::Pending,
        }
    }

    /// The candidate to render, when `state()` is displayable.
    #[must_use]
    pub fn displayed(&self) -> Option<&Candidate> {
        match self.state() {
            SelectionState::Displayable(p) => self.candidates.iter().find(|c| c.provider == p),
            _ => None,
        }
    }

    /// Providers with usable lyrics, best first (the cycler's order).
    #[must_use]
    pub fn available(&self) -> Vec<LyricsProvider> {
        let mut v: Vec<&Candidate> = self.candidates.iter().collect();
        v.sort_by_key(|c| std::cmp::Reverse((payload_quality(&c.payload), c.provider.rank())));
        v.into_iter().map(|c| c.provider).collect()
    }

    /// `true` once a quiet window should start counting (first usable, non-decisive answer).
    #[must_use]
    pub fn wants_quiet_window(&self) -> bool {
        !self.quiet_elapsed && matches!(self.state(), SelectionState::Pending)
    }
}

/// One click on the source cycler: `Auto -> 2nd best -> 3rd best -> ... -> Auto`. The best
/// source is what `Auto` already shows, so it is never offered as a separate stop.
#[must_use]
pub fn cycle_pin(
    pin: Option<LyricsProvider>,
    displayed: Option<LyricsProvider>,
    available: &[LyricsProvider],
) -> Option<LyricsProvider> {
    if available.len() < 2 {
        return None;
    }
    let current = pin
        .or(displayed)
        .and_then(|c| available.iter().position(|p| *p == c));
    let next = (current.unwrap_or(0) + 1) % available.len();
    if next == 0 {
        None
    } else {
        Some(available[next])
    }
}
