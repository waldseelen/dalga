use std::collections::VecDeque;

use crate::contracts::{StatusCategory, StatusMessage, StatusPriority};
use crate::i18n::ResolvedLang;

pub const HISTORY_CAP: usize = 50;
pub const ACTION_RESULT_TTL_MS: u64 = 5_000;
pub const CONTEXT_HINT_TTL_MS: u64 = 8_000;
pub const GREETING_TTL_MS: u64 = 10_000;
pub const PASSING_ERROR_TTL_MS: u64 = 30_000;

/// Messages waiting for their turn; the oldest gives way.
const ACTIVE_CAP: usize = 20;
/// How long an unread error keeps the ribbon to itself. After that, newer results may show and
/// the error returns when they expire.
const ERROR_HOLD_MS: u64 = 10_000;
/// Longest message text; server answers can be whole pages.
const MAX_TEXT_CHARS: usize = 240;

/// One readable line without secrets.
fn presentable(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    let clean = ytm_core::redact::redact_secrets(line.unwrap_or_default());
    match clean.char_indices().nth(MAX_TEXT_CHARS) {
        Some((cut, _)) => format!("{}…", clean[..cut].trim_end()),
        None => clean,
    }
}

/// Priority-ordered status message bus with sticky errors and a 50-item history ring.
#[derive(Debug, Clone, Default)]
pub struct StatusBus {
    active: Vec<StatusMessage>,
    history: VecDeque<StatusMessage>,
    next_id: u64,
    lang: ResolvedLang,
}

impl StatusBus {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The language new messages are shown in.
    pub fn set_lang(&mut self, lang: ResolvedLang) {
        self.lang = lang;
    }

    fn push_spec(&mut self, mut spec: StatusMessage) -> u64 {
        spec.text = presentable(&crate::notices::localize(self.lang, &spec.text));
        let same = |m: &StatusMessage| {
            m.text == spec.text && m.is_error == spec.is_error && m.undo_entry_id.is_none()
        };
        // A repeat of the latest message counts up instead of filling the list.
        if spec.undo_entry_id.is_none()
            && let Some(last) = self.history.back_mut()
            && same(last)
        {
            last.repeats = last.repeats.saturating_add(1);
            last.created_at_ms = spec.created_at_ms;
            let merged = last.clone();
            match self.active.iter_mut().find(|m| m.id == merged.id) {
                Some(shown) => *shown = merged.clone(),
                None => self.active.push(merged.clone()),
            }
            return merged.id;
        }
        let id = spec.id;
        self.active.push(spec.clone());
        if self.active.len() > ACTIVE_CAP {
            self.active.remove(0);
        }
        self.history.push_back(spec);
        while self.history.len() > HISTORY_CAP {
            self.history.pop_front();
        }
        id
    }

    /// Classify a message into its functional domain so recovered states auto-clear stale errors.
    #[must_use]
    pub fn infer_category(text: &str) -> StatusCategory {
        let lower = text.to_ascii_lowercase();
        if lower.contains("mpv")
            || lower.contains("stream")
            || lower.contains("playback")
            || lower.contains("audio")
            || lower.contains("yt-dlp")
        {
            StatusCategory::Playback
        } else if lower.contains("cookie")
            || lower.contains("auth")
            || lower.contains("session")
            || lower.contains("sign in")
            || lower.contains("login")
        {
            StatusCategory::Auth
        } else if lower.contains("dependency")
            || lower.contains("ffmpeg")
            || lower.contains("deno")
            || lower.contains("install")
        {
            StatusCategory::Dependencies
        } else if lower.contains("radio") || lower.contains("station") {
            StatusCategory::Radio
        } else if lower.contains("sync") || lower.contains("staged") || lower.contains("playlist") {
            StatusCategory::Sync
        } else if lower.contains("network")
            || lower.contains("timeout")
            || lower.contains("connect")
            || lower.contains("http")
        {
            StatusCategory::Network
        } else {
            StatusCategory::General
        }
    }

    pub fn push_info(&mut self, ok: bool, text: impl Into<String>, now_ms: u64) -> u64 {
        let text = text.into();
        let category = Self::infer_category(&text);
        self.push_info_in(category, ok, text, now_ms)
    }

    /// `push_info` for callers that know the category (localized or unguessable text).
    pub fn push_info_in(
        &mut self,
        category: StatusCategory,
        ok: bool,
        text: impl Into<String>,
        now_ms: u64,
    ) -> u64 {
        let text = text.into();
        self.next_id = self.next_id.saturating_add(1);
        let id = self.next_id;
        let msg = if ok {
            StatusMessage {
                id,
                priority: StatusPriority::ActionResult,
                category,
                text,
                is_error: false,
                sticky: false,
                ttl_ms: Some(ACTION_RESULT_TTL_MS),
                created_at_ms: now_ms,
                undo_entry_id: None,
                offer_sync_link: false,
                repeats: 0,
            }
        } else {
            StatusMessage {
                id,
                priority: StatusPriority::ErrorWarning,
                category,
                text,
                is_error: true,
                sticky: true,
                ttl_ms: None,
                created_at_ms: now_ms,
                undo_entry_id: None,
                offer_sync_link: false,
                repeats: 0,
            }
        };
        self.push_spec(msg)
    }

    /// An error that expires by itself, for results the UI also shows as state elsewhere.
    pub fn push_passing_error(
        &mut self,
        category: StatusCategory,
        text: impl Into<String>,
        now_ms: u64,
    ) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        let msg = StatusMessage {
            id: self.next_id,
            priority: StatusPriority::ErrorWarning,
            category,
            text: text.into(),
            is_error: true,
            sticky: false,
            ttl_ms: Some(PASSING_ERROR_TTL_MS),
            created_at_ms: now_ms,
            undo_entry_id: None,
            offer_sync_link: false,
            repeats: 0,
        };
        self.push_spec(msg)
    }

    pub fn push_staged(
        &mut self,
        text: impl Into<String>,
        undo_entry_id: Option<u64>,
        now_ms: u64,
    ) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        let msg = StatusMessage {
            id: self.next_id,
            priority: StatusPriority::ActionResult,
            category: StatusCategory::Sync,
            text: text.into(),
            is_error: false,
            sticky: false,
            ttl_ms: Some(ACTION_RESULT_TTL_MS),
            created_at_ms: now_ms,
            undo_entry_id,
            offer_sync_link: true,
            repeats: 0,
        };
        self.push_spec(msg)
    }

    pub fn push_hint(&mut self, text: impl Into<String>, now_ms: u64) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        let msg = StatusMessage {
            id: self.next_id,
            priority: StatusPriority::ContextualHint,
            category: StatusCategory::General,
            text: text.into(),
            is_error: false,
            sticky: false,
            ttl_ms: Some(CONTEXT_HINT_TTL_MS),
            created_at_ms: now_ms,
            undo_entry_id: None,
            offer_sync_link: false,
            repeats: 0,
        };
        self.push_spec(msg)
    }

    pub fn push_greeting(&mut self, text: impl Into<String>, now_ms: u64) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        let msg = StatusMessage {
            id: self.next_id,
            priority: StatusPriority::Greeting,
            category: StatusCategory::General,
            text: text.into(),
            is_error: false,
            sticky: false,
            ttl_ms: Some(GREETING_TTL_MS),
            created_at_ms: now_ms,
            undo_entry_id: None,
            offer_sync_link: false,
            repeats: 0,
        };
        self.push_spec(msg)
    }

    pub fn prune_expired(&mut self, now_ms: u64) {
        self.active.retain(|m| !m.is_expired(now_ms));
    }

    /// Return the highest-priority active message (breaking ties by most recent).
    #[must_use]
    pub fn current(&self, now_ms: u64) -> Option<&StatusMessage> {
        self.active
            .iter()
            .filter(|m| !m.is_expired(now_ms))
            .max_by_key(|m| {
                let held = !m.sticky || now_ms.saturating_sub(m.created_at_ms) < ERROR_HOLD_MS;
                let priority = if held {
                    m.priority
                } else {
                    StatusPriority::ActionResult
                };
                (priority, m.created_at_ms, m.id)
            })
    }

    /// Time until the next active message expires; sticky messages never do.
    #[must_use]
    pub fn next_expiry_in(&self, now_ms: u64) -> Option<std::time::Duration> {
        self.active
            .iter()
            .filter(|m| !m.is_expired(now_ms))
            .filter_map(|m| {
                // An unread error also changes the view when its hold ends and others wait.
                let ends = if m.sticky {
                    (self.active.len() > 1).then_some(ERROR_HOLD_MS)
                } else {
                    m.ttl_ms
                };
                ends.map(|ms| m.created_at_ms.saturating_add(ms))
            })
            .filter(|at| *at > now_ms)
            .min()
            .map(|at| std::time::Duration::from_millis(at.saturating_sub(now_ms)))
    }

    pub fn dismiss(&mut self, id: u64) {
        self.active.retain(|m| m.id != id);
    }

    /// Clear all active error/warning notifications belonging to `category` (auto-reconciliation).
    pub fn clear_category(&mut self, category: StatusCategory) {
        self.active
            .retain(|m| !(m.is_error && m.category == category));
    }

    pub fn clear_active(&mut self) {
        self.active.clear();
    }

    #[must_use]
    pub fn history(&self) -> &VecDeque<StatusMessage> {
        &self.history
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

#[cfg(test)]
#[path = "status_bus_tests.rs"]
mod tests;
