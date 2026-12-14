use std::collections::HashMap;

use chrono::Utc;
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::auth_curl::command_to_header_text;
use crate::auth_netscape::looks_like_netscape;
use crate::auth_text::normalize_auth_text;
use crate::error::CoreError;
use crate::models::AuthCredentials;

pub use crate::auth_netscape::{netscape_cookies_to_header, netscape_cookies_to_header_at};

pub const YTM_ORIGIN: &str = "https://music.youtube.com";
const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:132.0) Gecko/20100101 Firefox/132.0";

/// Returns current UNIX epoch timestamp in seconds.
#[must_use]
pub fn current_unix_timestamp() -> u64 {
    u64::try_from(Utc::now().timestamp()).unwrap_or(0)
}

/// Parse credentials from native `AuthCredentials` JSON, `ytmusicapi` `browser.json`,
/// raw browser DevTools HTTP headers, "Copy as cURL / PowerShell" output, a Netscape `cookies.txt`,
/// or a bare `Cookie:` string.
///
/// Errors never contain cookie or header values; they name what is missing.
pub fn parse_auth_input(raw: &str) -> Result<AuthCredentials, CoreError> {
    let text = normalize_auth_text(raw);
    if text.is_empty() {
        return Err(CoreError::InvalidAuthInput("empty auth input".to_string()));
    }

    let creds = if text.starts_with('{') {
        parse_json_auth(&text)?
    } else if looks_like_netscape(&text) {
        let header = netscape_cookies_to_header(&text)?;
        parse_header_text_auth(&header)?
    } else if let Some(headers) = command_to_header_text(&text) {
        parse_header_text_auth(&headers)?
    } else {
        parse_header_text_auth(&text)?
    };

    // Validate immediately so broken cookies fail at import time rather than silently later.
    if extract_sapisid(&creds.cookie).is_err() {
        return Err(missing_auth_cookie_error(&creds.cookie));
    }
    Ok(creds)
}

/// Name the missing cookie and list the cookie *names* (never values) that were present.
fn missing_auth_cookie_error(cookie: &str) -> CoreError {
    let names = cookie_names(cookie);
    let seen = if names.is_empty() {
        "no cookies were found in the input".to_string()
    } else {
        format!("cookie names seen: {}", names.join(", "))
    };
    CoreError::InvalidAuthInput(format!(
        "missing __Secure-3PAPISID / SAPISID cookie ({seen}). Copy a request to music.youtube.com \
         while signed in, or export cookies.txt from a signed-in browser"
    ))
}

fn cookie_names(cookie: &str) -> Vec<String> {
    cookie
        .split(';')
        .filter_map(|p| p.split_once('=').map(|(n, _)| n.trim()))
        .filter(|n| {
            !n.is_empty()
                && n.len() <= 48
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .take(24)
        .map(str::to_string)
        .collect()
}

fn parse_json_auth(trimmed: &str) -> Result<AuthCredentials, CoreError> {
    if let Ok(mut native) = serde_json::from_str::<AuthCredentials>(trimmed) {
        if !native.cookie.trim().is_empty() {
            if native.user_agent.trim().is_empty() {
                native.user_agent = DEFAULT_USER_AGENT.to_string();
            }
            if native.x_goog_authuser.is_none() {
                native.x_goog_authuser = Some("0".to_string());
            }
            return Ok(native);
        }
    }

    let val: Value = serde_json::from_str(trimmed)
        .map_err(|e| CoreError::InvalidAuthInput(format!("invalid JSON: {e}")))?;
    let obj = val
        .as_object()
        .ok_or_else(|| CoreError::InvalidAuthInput("JSON auth must be an object".to_string()))?;

    let mut map = HashMap::with_capacity(obj.len());
    for (k, v) in obj {
        if let Some(s) = v.as_str() {
            map.insert(k.to_ascii_lowercase(), s.trim().to_string());
        }
    }
    credentials_from_header_map(map)
}

fn is_header_token(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn is_http_request_line(line: &str) -> bool {
    line.contains("HTTP/")
        && [
            "GET ", "POST ", "PUT ", "HEAD ", "OPTIONS ", "PATCH ", "DELETE ",
        ]
        .iter()
        .any(|m| line.starts_with(m))
}

fn parse_header_text_auth(trimmed: &str) -> Result<AuthCredentials, CoreError> {
    let mut map: HashMap<String, String> = HashMap::new();
    let mut cookie_fragments: Vec<String> = Vec::new();
    let lines: Vec<&str> = trimmed.lines().map(str::trim).collect();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.is_empty() || is_http_request_line(line) {
            continue;
        }
        if let Some(pseudo) = line.strip_prefix(':') {
            // `:authority: host` (one line) or the alternating `:authority` + value line.
            if !pseudo.contains(':') {
                i += 1;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':')
            && is_header_token(k.trim())
        {
            let val = v.trim();
            if !val.is_empty() {
                map.insert(k.trim().to_ascii_lowercase(), val.to_string());
            } else if let Some(next) = lines.get(i).copied().filter(|n| !n.is_empty()) {
                // `cookie:` with its value on the following line.
                map.insert(k.trim().to_ascii_lowercase(), next.to_string());
                i += 1;
            }
        } else if is_header_token(line) && !line.contains('=') {
            // Chrome DevTools alternating `header-name\nheader-value` copy format.
            if let Some(val) = lines.get(i).copied().filter(|v| !v.is_empty()) {
                map.insert(line.to_ascii_lowercase(), val.to_string());
                i += 1;
            }
        } else if line.contains('=') {
            // Bare cookie string (values may legitimately contain ':').
            cookie_fragments.push(line.trim_end_matches(';').to_string());
        }
    }

    if !map.contains_key("cookie") && !cookie_fragments.is_empty() {
        map.insert("cookie".to_string(), cookie_fragments.join("; "));
    }

    credentials_from_header_map(map)
}

fn credentials_from_header_map(
    mut map: HashMap<String, String>,
) -> Result<AuthCredentials, CoreError> {
    let Some(cookie) = map.remove("cookie").filter(|s| !s.trim().is_empty()) else {
        let mut names: Vec<&str> = map
            .keys()
            .map(String::as_str)
            .filter(|k| is_header_token(k))
            .collect();
        names.sort_unstable();
        names.truncate(24);
        let seen = if names.is_empty() {
            "no header lines were recognised".to_string()
        } else {
            format!("header names seen: {}", names.join(", "))
        };
        return Err(CoreError::InvalidAuthInput(format!(
            "missing Cookie header ({seen}). Copy a request to music.youtube.com with its Cookie \
             header, or export cookies.txt from a signed-in browser"
        )));
    };
    let cookie = cookie.trim().trim_end_matches(';').trim().to_string();

    let user_agent = map
        .remove("user-agent")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_USER_AGENT.to_string());

    let x_goog_authuser = map
        .remove("x-goog-authuser")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| Some("0".to_string()));

    let x_goog_page_id = map.remove("x-goog-pageid").filter(|s| !s.trim().is_empty());

    let x_goog_visitor_id = map
        .remove("x-goog-visitor-id")
        .filter(|s| !s.trim().is_empty());

    Ok(AuthCredentials {
        cookie,
        user_agent,
        x_goog_authuser,
        x_goog_page_id,
        x_goog_visitor_id,
    })
}

/// Extract `__Secure-3PAPISID` (preferred) or `SAPISID` from a Cookie header, stripping quotes.
pub fn extract_sapisid(cookie: &str) -> Result<String, CoreError> {
    let mut fallback_sapisid: Option<String> = None;

    for pair in cookie.split(';') {
        let Some((name, raw_val)) = pair.trim().split_once('=') else {
            continue;
        };
        let key = name.trim();
        let val = raw_val.trim().trim_matches('"').trim();
        if val.is_empty() {
            continue;
        }
        if key == "__Secure-3PAPISID" {
            return Ok(val.to_string());
        }
        if key == "SAPISID" && fallback_sapisid.is_none() {
            fallback_sapisid = Some(val.to_string());
        }
    }

    fallback_sapisid.ok_or(CoreError::MissingCookie)
}

/// Compute `SAPISIDHASH <ts>_<sha1_hex>` using injectable UNIX timestamp.
#[must_use]
pub fn compute_sapisidhash(sapisid: &str, origin: &str, timestamp_secs: u64) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{timestamp_secs} {sapisid} {origin}").as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("SAPISIDHASH {timestamp_secs}_{digest}")
}

/// Build full InnerTube authentication headers from persisted credentials.
pub fn build_auth_headers(
    creds: &AuthCredentials,
    timestamp_secs: u64,
) -> Result<Vec<(String, String)>, CoreError> {
    let sapisid = extract_sapisid(&creds.cookie)?;
    let authorization = compute_sapisidhash(&sapisid, YTM_ORIGIN, timestamp_secs);

    let has_socs = creds
        .cookie
        .split(';')
        .any(|part| part.trim().starts_with("SOCS="));
    let cookie_header = if has_socs {
        creds.cookie.clone()
    } else {
        format!("{}; SOCS=CAI", creds.cookie.trim_end_matches(';').trim())
    };

    let ua = if creds.user_agent.trim().is_empty() {
        DEFAULT_USER_AGENT.to_string()
    } else {
        creds.user_agent.clone()
    };

    let mut headers = vec![
        ("Authorization".to_string(), authorization),
        ("Cookie".to_string(), cookie_header),
        ("User-Agent".to_string(), ua),
        ("Origin".to_string(), YTM_ORIGIN.to_string()),
        ("X-Origin".to_string(), YTM_ORIGIN.to_string()),
        ("Content-Type".to_string(), "application/json".to_string()),
        ("Accept".to_string(), "*/*".to_string()),
        (
            "X-Goog-AuthUser".to_string(),
            creds
                .x_goog_authuser
                .clone()
                .unwrap_or_else(|| "0".to_string()),
        ),
    ];

    if let Some(page_id) = &creds.x_goog_page_id {
        if !page_id.trim().is_empty() {
            headers.push(("X-Goog-PageId".to_string(), page_id.clone()));
        }
    }

    if let Some(visitor_id) = &creds.x_goog_visitor_id {
        if !visitor_id.trim().is_empty() {
            headers.push(("X-Goog-Visitor-Id".to_string(), visitor_id.clone()));
        }
    }

    Ok(headers)
}

/// Refresh the `Authorization` (`SAPISIDHASH`) header in-place for retry attempts.
pub fn refresh_sapisidhash_in_headers(
    headers: &mut [(String, String)],
    timestamp_secs: u64,
) -> Result<(), CoreError> {
    let cookie = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        .map(|(_, v)| v.as_str())
        .ok_or(CoreError::MissingCookie)?;
    let sapisid = extract_sapisid(cookie)?;
    let fresh = compute_sapisidhash(&sapisid, YTM_ORIGIN, timestamp_secs);
    if let Some((_, val)) = headers
        .iter_mut()
        .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    {
        *val = fresh;
    }
    Ok(())
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
