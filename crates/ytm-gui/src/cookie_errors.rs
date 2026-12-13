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
    use super::{FailureCollector, explain_cookie_failure};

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
