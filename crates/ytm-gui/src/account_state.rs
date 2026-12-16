//! Typed account outcomes: why a session check failed and how far a connect got.
//!
//! Errors are classified here, before they are turned into text, so the UI never has to match
//! strings to tell "sign in again" apart from "YouTube is unreachable".

use std::sync::mpsc::Sender;

use ytm_core::CoreError;

use crate::i18n::Key;
use crate::state::WorkerEvent;

/// Why the saved session could not be verified. Each variant carries secret-free detail text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// YouTube rejected the sign-in (401/403 or a logged-out payload): reconnect.
    Expired(String),
    /// Network, DNS, timeout, rate limit or 5xx: nothing to do with the sign-in.
    Unreachable(String),
    /// Anything else (unexpected payload, bad stored input).
    Other(String),
}

impl SessionError {
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::Expired(d) | Self::Unreachable(d) | Self::Other(d) => d,
        }
    }

    /// Localized headline for this failure.
    #[must_use]
    pub fn key(&self) -> Key {
        match self {
            Self::Expired(_) => Key::AuthBannerExpired,
            Self::Unreachable(_) => Key::AuthUnreachable,
            Self::Other(_) => Key::AuthCheckFailed,
        }
    }

    /// The same verdict with `more` appended to its detail.
    #[must_use]
    pub fn with_detail(mut self, more: &str) -> Self {
        let (Self::Expired(d) | Self::Unreachable(d) | Self::Other(d)) = &mut self;
        d.push_str("; ");
        d.push_str(&ytm_core::redact_secrets(more));
        self
    }

    #[must_use]
    pub fn is_expired(&self) -> bool {
        matches!(self, Self::Expired(_))
    }
}

/// Why a connect or credential import failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectFailure {
    /// The loopback listener could not be opened.
    LocalPort,
    /// The browser could not be opened.
    Browser,
    /// The delivered sign-in was rejected.
    Rejected,
    /// YouTube could not be reached while verifying.
    Unreachable,
    Other,
}

impl From<&SessionError> for ConnectFailure {
    fn from(err: &SessionError) -> Self {
        match err {
            SessionError::Expired(_) => Self::Rejected,
            SessionError::Unreachable(_) => Self::Unreachable,
            SessionError::Other(_) => Self::Other,
        }
    }
}

/// Progress of a connect. The extension flow emits `Listening` → `WaitingForBrowser` →
/// (`NoExtensionAnswer`) → (`ExtensionSeen` → `WaitingForSignIn`) → `Received`; every credential import then emits `Verifying` → `Done` or `Failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectStage {
    Listening,
    WaitingForBrowser,
    /// Nothing from the extension a few seconds after the browser opened; still listening.
    NoExtensionAnswer,
    /// The extension has the connect and is asking for consent.
    ExtensionSeen,
    /// Consent given; the user still has to sign in to YouTube Music.
    WaitingForSignIn,
    Received,
    Verifying,
    Done,
    Failed(ConnectFailure),
    Cancelled,
    TimedOut,
}

/// HTTP status from the `HTTP <code> on <endpoint>: <body>` text of `CoreError::HttpError`.
/// Only the leading prefix is read; the body that follows is never searched.
fn http_status(message: &str) -> Option<u16> {
    message
        .strip_prefix("HTTP ")?
        .split(' ')
        .next()?
        .parse()
        .ok()
}

fn by_status(status: u16, detail: String) -> SessionError {
    match status {
        401 | 403 => SessionError::Expired(detail),
        408 | 429 | 500..=599 => SessionError::Unreachable(detail),
        _ => SessionError::Other(detail),
    }
}

/// Classify a core error from a session check.
#[must_use]
pub fn classify(err: &CoreError) -> SessionError {
    let detail = ytm_core::redact_secrets(&err.to_string());
    match err {
        CoreError::AuthExpired | CoreError::MissingCookie => SessionError::Expired(detail),
        CoreError::RateLimited { .. } => SessionError::Unreachable(detail),
        // No status prefix means the request never got an answer (connect, DNS, timeout).
        CoreError::HttpError(message) => match http_status(message) {
            Some(status) => by_status(status, detail),
            None => SessionError::Unreachable(detail),
        },
        CoreError::ApiError { code, .. } => match code.parse() {
            Ok(status) => by_status(status, detail),
            Err(_) => SessionError::Other(detail),
        },
        _ => SessionError::Other(detail),
    }
}

/// Classify an import error, which reaches the GUI wrapped in `anyhow`.
#[must_use]
pub fn classify_import(err: &anyhow::Error) -> SessionError {
    err.downcast_ref::<CoreError>().map_or_else(
        || SessionError::Other(ytm_core::redact_secrets(&err.to_string())),
        classify,
    )
}

/// The error for a session check that answered "not signed in".
#[must_use]
pub fn signed_out() -> SessionError {
    SessionError::Expired("Saved session is unauthenticated or expired.".to_string())
}

pub(crate) fn send_stage(tx: &Sender<WorkerEvent>, stage: ConnectStage) {
    let _ = tx.send(WorkerEvent::ConnectProgress(stage));
}

/// A connect/import message for the Status Ribbon, grouped under `StatusCategory::Auth`.
pub(crate) fn send_notice(tx: &Sender<WorkerEvent>, ok: bool, message: impl Into<String>) {
    let _ = tx.send(WorkerEvent::AuthNotice {
        ok,
        message: message.into(),
    });
}

#[cfg(test)]
#[path = "account_state_tests.rs"]
mod tests;
