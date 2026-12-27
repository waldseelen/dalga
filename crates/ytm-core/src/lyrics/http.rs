//! Minimal GET transport for the lyrics services (LRCLIB, YouTube captions, translation).
//! One `reqwest::Client` per service instance, a hard timeout and a response-size cap; tests
//! inject a fake so no network is needed.

use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

/// Largest response body any lyrics service may return.
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
/// Per-request transport timeout.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LyricsHttpError {
    #[error("request timed out")]
    Timeout,
    #[error("network error: {0}")]
    Network(String),
    #[error("response larger than {MAX_RESPONSE_BYTES} bytes")]
    TooLarge,
}

/// Status plus (bounded) body; non-2xx statuses are data, not errors, so callers can branch on 404.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub body: String,
}

#[async_trait]
pub trait LyricsTransport: Send + Sync {
    async fn get(&self, url: &str) -> Result<HttpReply, LyricsHttpError>;
}

/// Production transport (`rustls`, no system OpenSSL).
pub struct ReqwestLyricsTransport {
    client: reqwest::Client,
}

impl ReqwestLyricsTransport {
    /// Build the single client for one service with its own User-Agent (up to 3 redirects).
    pub fn new(user_agent: &str) -> Result<Self, LyricsHttpError> {
        Self::with_redirect(user_agent, reqwest::redirect::Policy::limited(3))
    }

    /// Build a client that refuses HTTP redirects (used for host-validated caption URLs).
    pub fn new_no_redirect(user_agent: &str) -> Result<Self, LyricsHttpError> {
        Self::with_redirect(user_agent, reqwest::redirect::Policy::none())
    }

    fn with_redirect(
        user_agent: &str,
        policy: reqwest::redirect::Policy,
    ) -> Result<Self, LyricsHttpError> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(REQUEST_TIMEOUT)
            .redirect(policy)
            .build()
            .map_err(|e| LyricsHttpError::Network(e.to_string()))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl LyricsTransport for ReqwestLyricsTransport {
    async fn get(&self, url: &str) -> Result<HttpReply, LyricsHttpError> {
        let map = |e: reqwest::Error| {
            if e.is_timeout() {
                LyricsHttpError::Timeout
            } else {
                LyricsHttpError::Network(e.without_url().to_string())
            }
        };
        let mut resp = self.client.get(url).send().await.map_err(map)?;
        let status = resp.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(map)? {
            if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err(LyricsHttpError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(HttpReply {
            status,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}

/// Test double: replays canned replies in order and counts every call.
#[derive(Default)]
pub struct MockLyricsTransport {
    replies: std::sync::Mutex<std::collections::VecDeque<Result<HttpReply, LyricsHttpError>>>,
    calls: std::sync::Mutex<Vec<String>>,
}

impl MockLyricsTransport {
    #[must_use]
    pub fn new(replies: Vec<Result<HttpReply, LyricsHttpError>>) -> Self {
        Self {
            replies: std::sync::Mutex::new(replies.into()),
            calls: std::sync::Mutex::default(),
        }
    }

    /// Every URL requested so far.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl LyricsTransport for MockLyricsTransport {
    async fn get(&self, url: &str) -> Result<HttpReply, LyricsHttpError> {
        if let Ok(mut c) = self.calls.lock() {
            c.push(url.to_string());
        }
        self.replies
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front())
            .unwrap_or_else(|| Err(LyricsHttpError::Network("no canned reply".into())))
    }
}
