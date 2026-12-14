//! Netscape `cookies.txt` -> `Cookie:` header conversion (browser extensions, `yt-dlp`, curl jars).

use crate::auth::extract_sapisid;
use crate::error::CoreError;

/// Google-domain cookies that mirror the YouTube session; used only when `.youtube.com` lacks them.
const GOOGLE_FALLBACK_NAMES: [&str; 12] = [
    "SID",
    "HSID",
    "SSID",
    "APISID",
    "SAPISID",
    "__Secure-1PSID",
    "__Secure-3PSID",
    "__Secure-1PAPISID",
    "__Secure-3PAPISID",
    "__Secure-1PSIDTS",
    "__Secure-3PSIDTS",
    "SIDCC",
];

/// `true` when `text` is (or looks like) a Netscape cookie jar rather than HTTP headers.
#[must_use]
pub fn looks_like_netscape(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim();
        l.contains("Netscape HTTP Cookie File")
            || (!l.starts_with(':') && parse_row(l).is_some_and(|r| r.tab_separated))
    })
}

struct Row {
    domain: String,
    expires: i64,
    name: String,
    value: String,
    tab_separated: bool,
}

fn parse_row(raw: &str) -> Option<Row> {
    let trimmed = raw.trim();
    let line = match trimmed.strip_prefix("#HttpOnly_") {
        Some(rest) => rest,
        None if trimmed.starts_with('#') || trimmed.is_empty() => return None,
        None => trimmed,
    };
    let tabs: Vec<&str> = line.split('\t').collect();
    let (parts, tab_separated) = if tabs.len() >= 7 {
        (tabs, true)
    } else {
        // Some copy/paste paths turn tabs into runs of spaces; cookie values never contain spaces.
        let ws: Vec<&str> = line.split_whitespace().collect();
        (ws, false)
    };
    if parts.len() < 7 {
        return None;
    }
    let expires = parts[4].trim().parse::<i64>().ok()?;
    if !matches!(parts[1].trim(), "TRUE" | "FALSE") || !matches!(parts[3].trim(), "TRUE" | "FALSE")
    {
        return None;
    }
    Some(Row {
        domain: parts[0].trim().trim_start_matches('.').to_ascii_lowercase(),
        expires,
        name: parts[5].trim().to_string(),
        value: parts[6..].join(" ").trim().to_string(),
        tab_separated,
    })
}

fn is_youtube(domain: &str) -> bool {
    domain == "youtube.com" || domain.ends_with(".youtube.com")
}

fn is_google(domain: &str) -> bool {
    domain == "google.com" || domain.ends_with(".google.com")
}

/// Convert Netscape `cookies.txt` (including `#HttpOnly_` lines) into a `Cookie:` header.
///
/// Expired rows (`expires` in the past; `0` means session cookie) are skipped.
pub fn netscape_cookies_to_header(netscape_txt: &str) -> Result<String, CoreError> {
    netscape_cookies_to_header_at(netscape_txt, crate::auth::current_unix_timestamp())
}

/// Same as [`netscape_cookies_to_header`] with an injectable clock.
pub fn netscape_cookies_to_header_at(
    netscape_txt: &str,
    now_secs: u64,
) -> Result<String, CoreError> {
    let now = i64::try_from(now_secs).unwrap_or(i64::MAX);
    let mut yt: Vec<(String, String)> = Vec::new();
    let mut google: Vec<(String, String)> = Vec::new();
    let mut expired_auth = false;
    for row in netscape_txt.lines().filter_map(parse_row) {
        if row.name.is_empty() || row.value.is_empty() {
            continue;
        }
        let youtube = is_youtube(&row.domain);
        let fallback = is_google(&row.domain) && GOOGLE_FALLBACK_NAMES.contains(&row.name.as_str());
        if !youtube && !fallback {
            continue;
        }
        if row.expires > 0 && row.expires < now {
            expired_auth |= row.name == "SAPISID" || row.name == "__Secure-3PAPISID";
            continue;
        }
        let bucket = if youtube { &mut yt } else { &mut google };
        upsert(bucket, row.name, row.value);
    }
    for (name, value) in google {
        if !yt.iter().any(|(k, _)| *k == name) {
            yt.push((name, value));
        }
    }
    if yt.is_empty() {
        return Err(CoreError::InvalidAuthInput(
            "cookies.txt has no usable youtube.com or google.com cookies (all missing or expired); \
             export it again while signed in to music.youtube.com"
                .to_string(),
        ));
    }
    let header = yt
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    if extract_sapisid(&header).is_err() {
        let why = if expired_auth {
            "its SAPISID / __Secure-3PAPISID cookie has expired; sign in again and re-export"
        } else {
            "it has no SAPISID or __Secure-3PAPISID cookie; export it while signed in to music.youtube.com"
        };
        return Err(CoreError::InvalidAuthInput(format!(
            "cookies.txt rejected: {why}"
        )));
    }
    Ok(format!("Cookie: {header}"))
}

fn upsert(bucket: &mut Vec<(String, String)>, name: String, value: String) {
    if let Some(existing) = bucket.iter_mut().find(|(k, _)| *k == name) {
        existing.1 = value;
    } else {
        bucket.push((name, value));
    }
}
