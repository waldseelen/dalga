use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::Utc;
use reqwest::header::{CONNECTION, HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;
use tokio::sync::RwLock;

use crate::auth::{current_unix_timestamp, refresh_sapisidhash_in_headers};
use crate::error::CoreError;
use crate::http_discovery::DiscoveryState;
use crate::traits::HttpTransport;

#[path = "http_mock.rs"]
mod mock;
#[path = "http_policy.rs"]
mod policy;
pub use mock::{MockTransport, RecordedRequest};
pub use policy::RequestTimeouts;
use policy::{
    build_http_client, can_retry_within_deadline, discovery_budget, format_reqwest_error,
    is_interactive_read, next_attempt_timeout, strip_query,
};

pub const YTM_BASE_API: &str = "https://music.youtube.com/youtubei/v1/";
pub const YTM_PARAMS_BASE: &str = "?alt=json&prettyPrint=false";
const YTM_HOME_URL: &str = "https://music.youtube.com/";
const WEB_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Retry safety classification for outbound InnerTube HTTP calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RetryPolicy {
    /// Safe to retry on transient transport errors, timeouts, `429`, and `503`.
    #[default]
    IdempotentRead,
    /// Non-idempotent mutation: retry only explicit pre-execution rejections (`429`),
    /// never blind-retry ambiguous timeouts, transport errors, or `503`.
    MutationSafe,
}

fn env_innertube_key() -> Option<String> {
    if let Ok(key) =
        std::env::var("DALGA_INNERTUBE_KEY").or_else(|_| std::env::var("YTM_INNERTUBE_KEY"))
    {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(key) = option_env!("DALGA_INNERTUBE_KEY").or(option_env!("YTM_INNERTUBE_KEY")) {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn extract_innertube_api_key(html: &str) -> Option<String> {
    let marker = "\"INNERTUBE_API_KEY\":\"";
    let start = html.find(marker)? + marker.len();
    let rest = &html[start..];
    let end = rest.find('"')?;
    let key = rest[..end].trim();
    (!key.is_empty()).then(|| key.to_string())
}

/// Apply `±25%` jitter to `base_ms` using sub-second clock entropy and retry attempt.
#[must_use]
pub fn jittered_delay_ms(base_ms: u64, attempt: usize) -> u64 {
    if base_ms == 0 {
        return 0;
    }
    let nanos = u64::from(Utc::now().timestamp_subsec_nanos());
    let mixed = nanos
        .wrapping_add((attempt as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let factor_milli = 750 + (mixed % 501);
    base_ms.saturating_mul(factor_milli) / 1000
}

/// Production `reqwest` (`rustls-tls`) transport with HTTP/1.1 fallback, endpoint timeouts, and backoff.
#[derive(Clone)]
pub struct ReqwestTransport {
    client: Arc<RwLock<Arc<reqwest::Client>>>,
    timeouts: RequestTimeouts,
    base_url: String,
    key_discovery_url: Option<String>,
    max_retries: usize,
    api_key: Arc<RwLock<Option<String>>>,
    /// Single-flight API-key discovery plus a short negative cache for failures.
    discovery: Arc<DiscoveryState>,
}

impl ReqwestTransport {
    /// Construct a `rustls-tls` HTTP client configured for YouTube Music.
    pub fn new(max_retries: usize) -> Result<Self, CoreError> {
        Self::with_timeouts(max_retries, RequestTimeouts::default())
    }

    /// Construct a transport with explicit timeouts (used by tests and tuning).
    pub fn with_timeouts(max_retries: usize, timeouts: RequestTimeouts) -> Result<Self, CoreError> {
        let client = Arc::new(build_http_client(timeouts)?);
        Ok(Self {
            client: Arc::new(RwLock::new(client)),
            timeouts,
            base_url: YTM_BASE_API.to_string(),
            key_discovery_url: Some(YTM_HOME_URL.to_string()),
            max_retries,
            api_key: Arc::new(RwLock::new(None)),
            discovery: Arc::new(DiscoveryState::new(None)),
        })
    }

    async fn current_client(&self) -> Arc<reqwest::Client> {
        Arc::clone(&*self.client.read().await)
    }

    /// Discard the pooled client after a stalled/broken attempt so the retry opens a fresh socket.
    async fn replace_client_if_same(&self, stale: &Arc<reqwest::Client>) {
        let mut guard = self.client.write().await;
        if Arc::ptr_eq(&*guard, stale)
            && let Ok(fresh) = build_http_client(self.timeouts)
        {
            *guard = Arc::new(fresh);
        }
    }

    #[cfg(test)]
    pub(crate) fn with_test_urls(
        base_url: String,
        key_discovery_url: Option<String>,
        max_retries: usize,
    ) -> Result<Self, CoreError> {
        let mut transport = Self::new(max_retries)?;
        transport.base_url = base_url;
        transport.key_discovery_url = key_discovery_url;
        transport.discovery = Arc::new(DiscoveryState::new(Some(Duration::ZERO)));
        Ok(transport)
    }

    #[cfg(test)]
    pub(crate) fn with_test_timeouts(
        mut self,
        timeouts: RequestTimeouts,
    ) -> Result<Self, CoreError> {
        self.timeouts = timeouts;
        self.client = Arc::new(RwLock::new(Arc::new(build_http_client(timeouts)?)));
        Ok(self)
    }

    #[cfg(test)]
    pub(crate) fn with_discovery_retry_after(mut self, after: Duration) -> Self {
        self.discovery = Arc::new(DiscoveryState::new(Some(after)));
        self
    }

    async fn resolve_params(&self, deadline: Option<Instant>) -> String {
        if let Some(key) = env_innertube_key() {
            return format!("{YTM_PARAMS_BASE}&key={key}");
        }
        let Some(discovery_url) = &self.key_discovery_url else {
            return YTM_PARAMS_BASE.to_string();
        };
        if let Some(key) = self.api_key.read().await.as_deref() {
            return format!("{YTM_PARAMS_BASE}&key={key}");
        }

        if self.discovery.recently_failed() {
            return YTM_PARAMS_BASE.to_string();
        }
        let Some(disc_timeout) = discovery_budget(self.timeouts, deadline) else {
            return YTM_PARAMS_BASE.to_string();
        };

        let Ok(_gate) = tokio::time::timeout(disc_timeout, self.discovery.gate.lock()).await else {
            return YTM_PARAMS_BASE.to_string();
        };
        // Another caller may have finished (or failed) discovery while this one waited.
        if let Some(key) = self.api_key.read().await.as_deref() {
            return format!("{YTM_PARAMS_BASE}&key={key}");
        }
        if self.discovery.recently_failed() {
            return YTM_PARAMS_BASE.to_string();
        }
        let Some(disc_timeout) = discovery_budget(self.timeouts, deadline) else {
            return YTM_PARAMS_BASE.to_string();
        };

        let client = self.current_client().await;
        let fetched = match client
            .get(discovery_url)
            .header("User-Agent", WEB_UA)
            .timeout(disc_timeout)
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => resp
                .text()
                .await
                .ok()
                .and_then(|html| extract_innertube_api_key(&html)),
            Ok(_) => None,
            Err(_) => {
                self.replace_client_if_same(&client).await;
                None
            }
        };

        // A missing key is never cached as a value; only a short retry delay is, so offline
        // waiters return immediately and discovery recovers once the delay has passed.
        if let Some(key) = fetched {
            *self.api_key.write().await = Some(key.clone());
            format!("{YTM_PARAMS_BASE}&key={key}")
        } else {
            self.discovery.mark_failed();
            YTM_PARAMS_BASE.to_string()
        }
    }

    fn build_header_map(headers: &[(String, String)]) -> Result<HeaderMap, CoreError> {
        let mut map = HeaderMap::new();
        for (k, v) in headers {
            let name = HeaderName::from_bytes(k.as_bytes()).map_err(|e| {
                CoreError::InvalidAuthInput(format!("invalid header name '{k}': {e}"))
            })?;
            let val = HeaderValue::from_str(v).map_err(|e| {
                CoreError::InvalidAuthInput(format!("invalid header value for '{k}': {e}"))
            })?;
            map.insert(name, val);
        }
        Ok(map)
    }

    fn retry_delay_ms(attempt: usize, retry_after_header: Option<&HeaderValue>) -> u64 {
        if let Some(secs) = retry_after_header
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
        {
            return secs.saturating_mul(1000).max(500);
        }
        let exp = 2u64.saturating_pow(u32::try_from(attempt).unwrap_or(4));
        let base = 500u64.saturating_mul(exp).min(16_000);
        jittered_delay_ms(base, attempt)
    }
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn post_json(
        &self,
        endpoint: &str,
        body: &Value,
        headers: &[(String, String)],
    ) -> Result<Value, CoreError> {
        self.post_json_with_policy(endpoint, body, headers, RetryPolicy::IdempotentRead)
            .await
    }

    async fn post_json_with_policy(
        &self,
        endpoint: &str,
        body: &Value,
        headers: &[(String, String)],
        policy: RetryPolicy,
    ) -> Result<Value, CoreError> {
        let clean_ep = endpoint.trim_start_matches('/');
        let interactive = policy == RetryPolicy::IdempotentRead && is_interactive_read(clean_ep);
        let deadline = interactive.then(|| Instant::now() + self.timeouts.interactive_total);
        let params = self.resolve_params(deadline).await;
        let url = format!("{}{clean_ep}{params}", self.base_url);
        let mut req_headers = headers.to_vec();

        let mut attempt = 0usize;
        let mut force_close = false;
        loop {
            let Some(timeout) = next_attempt_timeout(self.timeouts, interactive, deadline) else {
                return Err(CoreError::HttpError(format!(
                    "request timed out on {clean_ep}: exceeded interactive deadline"
                )));
            };
            if attempt > 0 {
                let _ = refresh_sapisidhash_in_headers(&mut req_headers, current_unix_timestamp());
            }
            let header_map = Self::build_header_map(&req_headers)?;
            let client = self.current_client().await;
            let mut req = client
                .post(&url)
                .headers(header_map)
                .timeout(timeout)
                .json(body);
            if force_close {
                req = req.header(CONNECTION, "close");
            }
            let send_res = req.send().await;

            let resp = match send_res {
                Ok(r) => r,
                Err(e) => {
                    self.replace_client_if_same(&client).await;
                    let delay = Self::retry_delay_ms(attempt, None);
                    let err_msg = format_reqwest_error(clean_ep, e);
                    if policy == RetryPolicy::IdempotentRead
                        && attempt < self.max_retries
                        && can_retry_within_deadline(self.timeouts, delay, deadline)
                    {
                        tracing::warn!(
                            endpoint = clean_ep,
                            error = %err_msg,
                            delay_ms = delay,
                            "idempotent read retry"
                        );
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                        attempt += 1;
                        force_close = true;
                        continue;
                    }
                    return Err(CoreError::HttpError(err_msg));
                }
            };

            let status = resp.status();
            let status_code = status.as_u16();
            if status_code == 429 || status_code == 503 {
                let retry_allowed = status_code == 429 || policy == RetryPolicy::IdempotentRead;
                let delay = Self::retry_delay_ms(attempt, resp.headers().get("retry-after"));
                if !retry_allowed
                    || attempt >= self.max_retries
                    || !can_retry_within_deadline(self.timeouts, delay, deadline)
                {
                    return Err(CoreError::RateLimited {
                        status: status_code,
                        retry_after_ms: Some(delay),
                    });
                }
                tracing::warn!(
                    endpoint = clean_ep,
                    status = status_code,
                    delay_ms = delay,
                    "InnerTube backoff"
                );
                tokio::time::sleep(Duration::from_millis(delay)).await;
                attempt += 1;
                continue;
            }

            if !status.is_success() {
                let body_txt = resp.text().await.unwrap_or_default();
                return Err(CoreError::HttpError(format!(
                    "HTTP {status_code} on {clean_ep}: {body_txt}"
                )));
            }

            let json: Value = resp.json().await.map_err(|e| CoreError::ParseError {
                context: clean_ep.to_string(),
                detail: e.without_url().to_string(),
            })?;
            return Ok(json);
        }
    }

    async fn get_text(&self, url: &str, headers: &[(String, String)]) -> Result<String, CoreError> {
        let safe_url = strip_query(url);
        let header_map = Self::build_header_map(headers)?;
        let client = self.current_client().await;
        let resp = match client.get(url).headers(header_map).send().await {
            Ok(r) => r,
            Err(e) => {
                self.replace_client_if_same(&client).await;
                return Err(CoreError::HttpError(format_reqwest_error(safe_url, e)));
            }
        };

        let status = resp.status();
        if !status.is_success() {
            return Err(CoreError::HttpError(format!(
                "GET {safe_url} returned HTTP {}",
                status.as_u16()
            )));
        }

        resp.text()
            .await
            .map_err(|e| CoreError::HttpError(format_reqwest_error(safe_url, e)))
    }
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "http_timeout_tests.rs"]
mod timeout_tests;
