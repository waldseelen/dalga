//! Static tables and character classes used by the redaction passes in `redact.rs`.

pub(crate) const REDACTED: &str = "[REDACTED]";

/// Cookie names whose values grant account access (matched case-sensitively as sent by Google).
pub(crate) const SENSITIVE_COOKIES: &[&str] = &[
    "SAPISID",
    "APISID",
    "SIDCC",
    "LOGIN_INFO",
    "HSID",
    "SSID",
    "SID",
    "LSID",
    "OSID",
    "NID",
    "VISITOR_INFO1_LIVE",
    "VISITOR_PRIVACY_METADATA",
    "SAPISID1PHASH",
    "SAPISID3PHASH",
];

/// Suffixes of the `1P`/`3P` SID family (`__Secure-1PSIDRTS`, `3PAPISID`, ...).
pub(crate) const SENSITIVE_SUFFIXES: &[&str] =
    &["PSID", "PAPISID", "PSIDTS", "PSIDCC", "PSIDRTS", "PLSID"];

/// URL query parameters (googlevideo / signed URLs) that carry signatures or client identity.
pub(crate) const SENSITIVE_QUERY_PARAMS: &[&str] = &["sig", "lsig", "signature", "pot", "ip"];

/// `Authorization` schemes that introduce a credential token.
pub(crate) const AUTH_SCHEMES: &[&str] = &[
    "bearer",
    "basic",
    "sapisidhash",
    "sapisid1phash",
    "sapisid3phash",
    "oauth",
    "digest",
    "negotiate",
    "token",
];

/// JSON keys whose string value is secret.
pub(crate) const SENSITIVE_JSON_KEYS: &[&str] = &[
    "cookie",
    "set-cookie",
    "authorization",
    "x-goog-visitor-id",
    "x_goog_visitor_id",
    "access_token",
    "refresh_token",
];

pub(crate) fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

pub(crate) fn is_value_end(c: char) -> bool {
    c == ';' || c == '"' || c == '\'' || c == ',' || c == '&' || c.is_whitespace()
}

pub(crate) fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '+' | '=' | '~' | '%' | ':')
}
