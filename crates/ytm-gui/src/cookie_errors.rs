//! Turn raw `yt-dlp --cookies-from-browser` stderr into an actionable, secret-free message.

/// Failure text gathered over several yt-dlp candidates: the first stderr that matches a known
/// hint class wins (it names the real cause); later generic candidate noise must not hide it.
#[derive(Default)]
pub(crate) struct FailureCollector {
    first_known: Option<String>,
    last: String,
}

impl FailureCollector {
    pub(crate) fn record(&mut self, stderr: String) {
        if self.first_known.is_none() && known_hint(&stderr.to_ascii_lowercase()).is_some() {
            self.first_known = Some(stderr.clone());
        }
        self.last = stderr;
    }

    /// `true` when some candidate's stderr matched a known cause (not just generic noise).
    pub(crate) fn has_known_cause(&self) -> bool {
        self.first_known.is_some()
    }

    pub(crate) fn best(&self) -> &str {
        self.first_known.as_deref().unwrap_or(&self.last)
    }
}

fn known_hint(lower: &str) -> Option<&'static str> {
    if lower.contains("secretstorage") {
        Some("yt-dlp needs Python `secretstorage` to decrypt keyring cookies")
    } else if lower.contains("dpapi")
        || lower.contains("failed to decrypt")
        || lower.contains("app-bound")
    {
        Some(
            "this Chromium build encrypts cookies with app-bound encryption that yt-dlp cannot read; \
         sign in with Firefox, or export cookies.txt from your browser and use Import from File",
        )
    } else if lower.contains("could not copy")
        || lower.contains("database is locked")
        || lower.contains("permission denied")
        || lower.contains("being used by another process")
    {
        Some(
            "the browser is holding its cookie database open; fully quit the browser (including \
         background processes) and retry, or use Import from File with an exported cookies.txt",
        )
    } else {
        None
    }
}

/// Machine-readable class of a failed browser cookie import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrowserImportCode {
    AppBoundEncryption,
    DatabaseLocked,
    NotSignedIn,
    ProfileNotFound,
    ToolMissing,
    ExtractionTimedOut,
    ExtractionFailed,
}

impl BrowserImportCode {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::AppBoundEncryption => "app_bound_encryption",
            Self::DatabaseLocked => "database_locked",
            Self::NotSignedIn => "not_signed_in",
            Self::ProfileNotFound => "profile_not_found",
            Self::ToolMissing => "tool_missing",
            Self::ExtractionTimedOut => "extraction_timed_out",
            Self::ExtractionFailed => "extraction_failed",
        }
    }
}

/// Structured browser-import failure: code + safe (secret-free) message + optional cause chain.
#[derive(Debug)]
pub(crate) struct BrowserImportError {
    pub(crate) code: BrowserImportCode,
    message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl BrowserImportError {
    pub(crate) fn new(code: BrowserImportCode, message: String) -> Self {
        Self {
            code,
            message,
            cause: None,
        }
    }

    pub(crate) fn with_cause(
        mut self,
        cause: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        self.cause = Some(Box::new(cause));
        self
    }
}

impl std::fmt::Display for BrowserImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BrowserImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

const MANUAL: &str =
    "Use the manual import instead: paste the request headers, or choose an exported cookies.txt";

/// The profile's YouTube auth cookies use app-bound (`v20`) encryption: only the browser can read them.
pub(crate) fn app_bound_error(browser_label: &str, profile: &str) -> BrowserImportError {
    BrowserImportError::new(
        BrowserImportCode::AppBoundEncryption,
        format!(
            "{browser_label} ({profile}): its YouTube login is protected by app-bound encryption \
             (v20 cookies), which only the browser itself can decrypt, so Dalga cannot import it \
             automatically. {MANUAL}. Firefox import is not affected."
        ),
    )
}

/// The profile holds no `SAPISID` / `__Secure-3PAPISID` cookie.
pub(crate) fn not_signed_in_error(browser_label: &str, profile: &str) -> BrowserImportError {
    BrowserImportError::new(
        BrowserImportCode::NotSignedIn,
        format!(
            "{browser_label} ({profile}): no signed-in YouTube cookies were found. Sign in at \
             music.youtube.com in that browser and retry, or {}.",
            MANUAL.to_ascii_lowercase()
        ),
    )
}

/// yt-dlp was killed because it did not finish in time (locked database, unanswered keyring prompt).
pub(crate) fn timed_out_error(browser_label: &str) -> BrowserImportError {
    BrowserImportError::new(
        BrowserImportCode::ExtractionTimedOut,
        format!(
            "{browser_label}: reading its cookies took too long and was stopped. Close the browser \
             (and answer any keyring prompt) and retry, or connect with the Dalga browser extension. \
             {MANUAL}."
        ),
    )
}

/// Even a share-mode copy of the cookie database failed.
pub(crate) fn locked_error(
    browser_label: &str,
    profile: &str,
    kind: std::io::ErrorKind,
) -> BrowserImportError {
    BrowserImportError::new(
        BrowserImportCode::DatabaseLocked,
        format!(
            "{browser_label} ({profile}): the cookie database could not be copied ({kind}). Fully \
             quit the browser, including background processes, and retry. {MANUAL}."
        ),
    )
}

/// No profile with a cookie database exists at the default location.
pub(crate) fn profile_not_found_error(
    browser_label: &str,
    searched: &std::path::Path,
) -> BrowserImportError {
    BrowserImportError::new(
        BrowserImportCode::ProfileNotFound,
        format!(
            "{browser_label}: no profile with a cookie database was found in '{}'. {MANUAL} if the \
             browser keeps its data elsewhere.",
            searched.display()
        ),
    )
}

/// Map a stager outcome that is already known to be unusable into a user-facing error.
pub(crate) fn stage_failure(
    browser_label: &str,
    err: &ytm_store::browser_stage::StageError,
) -> Option<BrowserImportError> {
    use ytm_store::browser_stage::StageError;
    match err {
        StageError::Unsupported => None,
        StageError::NoProfile { searched } => {
            Some(profile_not_found_error(browser_label, searched))
        }
        StageError::CopyFailed { profile, kind } => {
            Some(locked_error(browser_label, profile, *kind))
        }
        StageError::Workspace(e) => Some(BrowserImportError::new(
            BrowserImportCode::ExtractionFailed,
            format!(
                "{browser_label}: could not create a private staging directory: {}",
                e.kind()
            ),
        )),
    }
}

/// Explain why browser cookie import failed and name a supported fallback path.
#[must_use]
pub(crate) fn explain_cookie_failure(browser_label: &str, stderr: &str) -> String {
    let clean = ytm_core::redact_secrets(stderr);
    let lower = clean.to_ascii_lowercase();
    let hint = if let Some(known) = known_hint(&lower) {
        known
    } else if clean.trim().is_empty() {
        "no signed-in YouTube Music cookies were found; sign in to music.youtube.com in that \
         browser first"
    } else {
        "see the details below; you can always paste headers or use Import from File"
    };
    let detail = clean.trim();
    if detail.is_empty() {
        format!("{browser_label}: {hint}.")
    } else {
        let short: String = detail.chars().take(240).collect();
        format!("{browser_label}: {hint}. Details: {short}")
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserImportCode, FailureCollector, explain_cookie_failure, timed_out_error};

    #[test]
    fn timeout_error_has_its_own_code_names_the_browser_and_offers_fallbacks() {
        let err = timed_out_error("Brave");
        assert_eq!(err.code, BrowserImportCode::ExtractionTimedOut);
        assert_eq!(err.code.as_str(), "extraction_timed_out");
        let msg = err.to_string();
        for needle in [
            "Brave",
            "too long",
            "Close the browser",
            "extension",
            "cookies.txt",
        ] {
            assert!(msg.contains(needle), "missing {needle}: {msg}");
        }
        assert!(
            !msg.contains("SAPISID") && !msg.contains("Cookie:"),
            "{msg}"
        );
    }

    #[test]
    fn first_known_cause_beats_later_generic_candidate_noise() {
        let mut c = FailureCollector::default();
        c.record("ERROR: Failed to decrypt with DPAPI".to_string());
        c.record("ERROR: could not find chrome cookies database".to_string());
        c.record("ERROR: unrelated noise".to_string());
        let msg = explain_cookie_failure("Brave", c.best());
        assert!(msg.contains("app-bound"), "{msg}");

        let mut only_generic = FailureCollector::default();
        only_generic.record("first noise".to_string());
        only_generic.record("last noise".to_string());
        assert_eq!(only_generic.best(), "last noise");
    }

    #[test]
    fn app_bound_encryption_points_to_supported_paths() {
        let msg = explain_cookie_failure("Brave", "ERROR: Failed to decrypt with DPAPI");
        assert!(
            msg.contains("Firefox") && msg.contains("Import from File"),
            "{msg}"
        );
    }

    #[test]
    fn locked_database_says_to_quit_the_browser() {
        let msg = explain_cookie_failure("Chrome", "ERROR: Could not copy Chrome cookie database");
        assert!(msg.contains("fully quit"), "{msg}");
    }

    #[test]
    fn empty_stderr_asks_to_sign_in_and_secrets_never_leak() {
        assert!(explain_cookie_failure("Edge", "").contains("sign in"));
        let msg = explain_cookie_failure("Edge", "boom Cookie: SAPISID=topsecret123; x=1");
        assert!(!msg.contains("topsecret123"), "{msg}");
    }

    #[test]
    fn long_details_are_truncated() {
        let msg = explain_cookie_failure("Edge", &"x".repeat(5000));
        assert!(msg.len() < 600, "{}", msg.len());
    }
}
