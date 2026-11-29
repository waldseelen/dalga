use std::sync::RwLock;
use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

use crate::radio_models::{RadioCountry, RadioStation, RadioTag};

pub const RADIO_REQUEST_TIMEOUT_SECS: u64 = 8;
pub const RADIO_MAX_MIRROR_ATTEMPTS: usize = 2;
pub const RADIO_COUNTRY_LIMIT: usize = 500;
pub const RADIO_SEARCH_LIMIT: usize = 50;
pub const RADIO_TOP_TAGS_LIMIT: usize = 100;
pub const RADIO_USER_AGENT: &str = concat!(
    "Dalga/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/waldseelen/YTMUSICFY)"
);

const DEFAULT_MIRRORS: &[&str] = &[
    "https://de1.api.radio-browser.info",
    "https://fi1.api.radio-browser.info",
    "https://at1.api.radio-browser.info",
];

/// Structured error for Radio Browser API operations.
#[derive(Debug, Error)]
pub enum RadioClientError {
    #[error("radio transport timeout: {0}")]
    Timeout(String),
    #[error("radio HTTP {status}: {message}")]
    HttpStatus { status: u16, message: String },
    #[error("radio network error: {0}")]
    Network(String),
    #[error("radio response parse error: {0}")]
    Parse(String),
}

impl RadioClientError {
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        match self {
            Self::Timeout(_) | Self::Network(_) => true,
            Self::HttpStatus { status, .. } => *status == 429 || *status >= 500,
            Self::Parse(_) => false,
        }
    }
}

/// Abstract HTTP transport for Radio Browser so tests run deterministically with fakes.
#[async_trait]
pub trait RadioTransport: Send + Sync {
    async fn get_text(&self, url: &str) -> Result<String, RadioClientError>;
}

/// Production `reqwest` transport using `rustls-tls`, 8 s timeout, and Dalga User-Agent.
pub struct ReqwestRadioTransport {
    client: reqwest::Client,
}

impl ReqwestRadioTransport {
    pub fn new() -> Result<Self, RadioClientError> {
        let client = reqwest::Client::builder()
            .user_agent(RADIO_USER_AGENT)
            .timeout(Duration::from_secs(RADIO_REQUEST_TIMEOUT_SECS))
            .build()
            .map_err(|e| RadioClientError::Network(e.to_string()))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl RadioTransport for ReqwestRadioTransport {
    async fn get_text(&self, url: &str) -> Result<String, RadioClientError> {
        let resp = self.client.get(url).send().await.map_err(|e| {
            if e.is_timeout() {
                RadioClientError::Timeout(e.to_string())
            } else {
                RadioClientError::Network(e.to_string())
            }
        })?;
        let status = resp.status().as_u16();
        if !resp.status().is_success() {
            return Err(RadioClientError::HttpStatus {
                status,
                message: resp.status().to_string(),
            });
        }
        resp.text()
            .await
            .map_err(|e| RadioClientError::Network(e.to_string()))
    }
}

/// Radio Browser API client with mirror discovery, bounded failover, and strict request budgets (R7).
pub struct RadioBrowserClient<T: RadioTransport = ReqwestRadioTransport> {
    transport: T,
    mirrors: RwLock<Vec<String>>,
    next_idx: RwLock<usize>,
    backoff_base_ms: u64,
}

impl RadioBrowserClient<ReqwestRadioTransport> {
    pub fn new_live() -> Result<Self, RadioClientError> {
        Ok(Self::with_mirrors(
            ReqwestRadioTransport::new()?,
            default_shuffled_mirrors(current_seed()),
        ))
    }

    /// Discover mirrors via DNS on `all.api.radio-browser.info`, falling back to shuffled defaults.
    pub async fn discover_mirrors(&self) {
        let Ok(addrs) = tokio::net::lookup_host("all.api.radio-browser.info:443").await else {
            return;
        };
        let mut discovered: Vec<String> = addrs
            .map(|sa| match sa.ip() {
                std::net::IpAddr::V4(v4) => format!("https://{v4}"),
                std::net::IpAddr::V6(v6) => format!("https://[{v6}]"),
            })
            .collect();
        if discovered.is_empty() {
            return;
        }
        // Keep named TLS mirrors ahead of raw IP literals so TLS SNI stays valid on strict hosts.
        let mut combined = default_shuffled_mirrors(current_seed());
        discovered.retain(|m| !combined.contains(m));
        combined.extend(discovered.into_iter().take(2));
        if let Ok(mut guard) = self.mirrors.write() {
            *guard = combined;
        }
    }
}

impl<T: RadioTransport> RadioBrowserClient<T> {
    #[must_use]
    pub fn with_mirrors(transport: T, mirrors: Vec<String>) -> Self {
        let list = if mirrors.is_empty() {
            DEFAULT_MIRRORS.iter().map(|s| (*s).to_string()).collect()
        } else {
            mirrors
        };
        Self {
            transport,
            mirrors: RwLock::new(list),
            next_idx: RwLock::new(0),
            backoff_base_ms: 250,
        }
    }

    /// Override retry backoff in tests so fake-transport tests stay instant.
    #[must_use]
    pub const fn with_backoff_ms(mut self, backoff_base_ms: u64) -> Self {
        self.backoff_base_ms = backoff_base_ms;
        self
    }

    pub async fn get_countries(&self) -> Result<Vec<RadioCountry>, RadioClientError> {
        let body = self
            .request_with_failover(
                "/json/countries?hidebroken=true&order=stationcount&reverse=true",
            )
            .await?;
        let mut countries: Vec<RadioCountry> =
            serde_json::from_str(&body).map_err(|e| RadioClientError::Parse(e.to_string()))?;
        countries.retain(|c| c.code.len() == 2 && c.station_count > 0);
        for c in &mut countries {
            c.code = c.code.to_ascii_uppercase();
        }
        Ok(countries)
    }

    pub async fn get_stations_by_country(
        &self,
        country_code: &str,
        limit: usize,
    ) -> Result<Vec<RadioStation>, RadioClientError> {
        let cc = country_code.trim().to_ascii_uppercase();
        let capped = limit.clamp(1, RADIO_COUNTRY_LIMIT);
        let path = format!(
            "/json/stations/bycountrycodeexact/{cc}?hidebroken=true&order=clickcount&reverse=true&limit={capped}"
        );
        let body = self.request_with_failover(&path).await?;
        serde_json::from_str(&body).map_err(|e| RadioClientError::Parse(e.to_string()))
    }

    pub async fn search_stations(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<RadioStation>, RadioClientError> {
        let capped = limit.clamp(1, RADIO_SEARCH_LIMIT);
        let encoded = url_encode_query(query.trim());
        let path = format!(
            "/json/stations/search?name={encoded}&hidebroken=true&order=clickcount&reverse=true&limit={capped}"
        );
        let body = self.request_with_failover(&path).await?;
        serde_json::from_str(&body).map_err(|e| RadioClientError::Parse(e.to_string()))
    }

    pub async fn get_top_tags(&self, limit: usize) -> Result<Vec<RadioTag>, RadioClientError> {
        let capped = limit.clamp(1, RADIO_TOP_TAGS_LIMIT);
        let path =
            format!("/json/tags?order=stationcount&reverse=true&hidebroken=true&limit={capped}");
        let body = self.request_with_failover(&path).await?;
        serde_json::from_str(&body).map_err(|e| RadioClientError::Parse(e.to_string()))
    }

    /// Fire-and-forget station click registration (`/json/url/{uuid}`), at most 1 attempt.
    pub async fn register_click(&self, stationuuid: &str) -> Result<(), RadioClientError> {
        let uuid = stationuuid.trim();
        if uuid.is_empty() {
            return Ok(());
        }
        let mirror = self.pick_mirror(0);
        let url = format!("{}/json/url/{uuid}", mirror.trim_end_matches('/'));
        let _ = self.transport.get_text(&url).await?;
        Ok(())
    }

    async fn request_with_failover(&self, path: &str) -> Result<String, RadioClientError> {
        let mut last_err = None;
        for attempt in 0..RADIO_MAX_MIRROR_ATTEMPTS {
            let mirror = self.pick_mirror(attempt);
            let url = format!("{}{path}", mirror.trim_end_matches('/'));
            match self.transport.get_text(&url).await {
                Ok(body) => return Ok(body),
                Err(err) => {
                    let retryable = err.is_retryable();
                    self.advance_mirror();
                    last_err = Some(err);
                    if !retryable || attempt + 1 >= RADIO_MAX_MIRROR_ATTEMPTS {
                        break;
                    }
                    if self.backoff_base_ms > 0 {
                        let delay = self.backoff_base_ms.saturating_mul((attempt as u64) + 1);
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| RadioClientError::Network("no mirrors".to_string())))
    }

    fn pick_mirror(&self, offset: usize) -> String {
        let mirrors = self.mirrors.read().expect("mirrors lock");
        let idx = *self.next_idx.read().expect("idx lock");
        mirrors[(idx + offset) % mirrors.len()].clone()
    }

    fn advance_mirror(&self) {
        let len = self.mirrors.read().expect("mirrors lock").len().max(1);
        if let Ok(mut idx) = self.next_idx.write() {
            *idx = (*idx + 1) % len;
        }
    }
}

fn default_shuffled_mirrors(seed: u64) -> Vec<String> {
    let mut list: Vec<String> = DEFAULT_MIRRORS.iter().map(|s| (*s).to_string()).collect();
    let len = list.len();
    if len > 1 {
        let rot = (seed as usize) % len;
        list.rotate_left(rot);
    }
    list
}

fn current_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_secs())
}

fn url_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push_str("%20"),
            b => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}
