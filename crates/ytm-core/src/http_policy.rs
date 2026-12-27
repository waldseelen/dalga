//! Endpoint-aware HTTP timeouts, connection-pool hygiene, and URL-safe error formatting.

use std::time::{Duration, Instant};

use crate::error::CoreError;

/// Default connect timeout for all outbound InnerTube requests.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default per-attempt timeout for non-interactive reads (large playlists, browse, mutations).
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Default per-attempt timeout for interactive search / suggestion requests.
pub const DEFAULT_INTERACTIVE_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(6);
/// Default total wall-clock limit (including discovery, retries, and backoff) for interactive reads.
pub const DEFAULT_INTERACTIVE_TOTAL_TIMEOUT: Duration = Duration::from_secs(14);
/// Default timeout for API-key HTML discovery.
pub const DEFAULT_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(5);
/// Minimum time that must remain in an interactive budget after backoff to start another attempt.
pub const DEFAULT_MIN_RETRY_HEADROOM: Duration = Duration::from_secs(1);

/// Configurable timeouts for [`super::ReqwestTransport`].
#[derive(Debug, Clone, Copy)]
pub struct RequestTimeouts {
    pub connect: Duration,
    pub read: Duration,
    pub interactive_attempt: Duration,
    pub interactive_total: Duration,
    pub discovery: Duration,
    pub min_retry_headroom: Duration,
}

impl Default for RequestTimeouts {
    fn default() -> Self {
        Self {
            connect: DEFAULT_CONNECT_TIMEOUT,
            read: DEFAULT_READ_TIMEOUT,
            interactive_attempt: DEFAULT_INTERACTIVE_ATTEMPT_TIMEOUT,
            interactive_total: DEFAULT_INTERACTIVE_TOTAL_TIMEOUT,
            discovery: DEFAULT_DISCOVERY_TIMEOUT,
            min_retry_headroom: DEFAULT_MIN_RETRY_HEADROOM,
        }
    }
}

/// Interactive endpoints that must fail fast instead of hanging behind multi-retry 30 s timeouts.
#[must_use]
pub(crate) fn is_interactive_read(clean_ep: &str) -> bool {
    matches!(clean_ep, "search" | "music/get_search_suggestions")
}

/// Strip the query string (including API keys) from a URL before logging or returning errors.
#[must_use]
pub(crate) fn strip_query(url: &str) -> &str {
    url.split_once('?').map_or(url, |(base, _)| base)
}

/// Format a `reqwest::Error` without leaking full URLs, query strings, API keys, or bodies.
#[must_use]
pub(crate) fn format_reqwest_error(clean_ep: &str, err: reqwest::Error) -> String {
    let reason = if err.is_timeout() {
        "request timed out"
    } else if err.is_connect() {
        "connection failed"
    } else {
        "request failed"
    };
    let detail = err.without_url();
    format!("{reason} on {clean_ep}: {detail}")
}

/// Build an HTTP/1.1 `reqwest::Client` (`rustls-tls`) with bounded connect/read timeouts.
pub(crate) fn build_http_client(timeouts: RequestTimeouts) -> Result<reqwest::Client, CoreError> {
    reqwest::Client::builder()
        .connect_timeout(timeouts.connect)
        .timeout(timeouts.read)
        .pool_idle_timeout(Duration::from_secs(30))
        .tcp_keepalive(Duration::from_secs(30))
        // Workspace `reqwest` omits the `http2` feature; enforce HTTP/1.1 fallback (MEMORY.md Trap 10)
        // so response headers exceeding HTTP/2's 16 KiB header list limit never fail.
        .http1_only()
        .build()
        .map_err(|e| {
            CoreError::HttpError(format!("failed to build HTTP client: {}", e.without_url()))
        })
}

/// Return the timeout for the next attempt, or `None` if an interactive deadline has expired.
#[must_use]
pub(crate) fn next_attempt_timeout(
    timeouts: RequestTimeouts,
    is_interactive: bool,
    deadline: Option<Instant>,
) -> Option<Duration> {
    if !is_interactive {
        return Some(timeouts.read);
    }
    let remaining = deadline?.checked_duration_since(Instant::now())?;
    if remaining.is_zero() {
        return None;
    }
    Some(remaining.min(timeouts.interactive_attempt))
}

/// Return whether retrying after `delay_ms` fits within an interactive read's total budget.
#[must_use]
pub(crate) fn can_retry_within_deadline(
    timeouts: RequestTimeouts,
    delay_ms: u64,
    deadline: Option<Instant>,
) -> bool {
    let Some(deadline) = deadline else {
        return true;
    };
    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
        return false;
    };
    let needed = Duration::from_millis(delay_ms).saturating_add(timeouts.min_retry_headroom);
    remaining > needed
}

/// Return the remaining discovery timeout, capped by an interactive deadline when present.
#[must_use]
pub(crate) fn discovery_budget(
    timeouts: RequestTimeouts,
    deadline: Option<Instant>,
) -> Option<Duration> {
    match deadline {
        None => Some(timeouts.discovery),
        Some(d) => {
            let remaining = d.checked_duration_since(Instant::now())?;
            (!remaining.is_zero()).then(|| remaining.min(timeouts.discovery))
        }
    }
}
