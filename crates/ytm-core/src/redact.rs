//! Secret redaction for logs, diagnostics bundles, and error text (cookies, auth headers, tokens).
//!
//! Pure string scanning (no `regex`), linear in the input, so it is cheap enough to run on every
//! log write. Rules are structural first (any Netscape cookie row, any `__Secure-*` / `__Host-*`
//! cookie, any `Cookie:` / `Authorization:` header occurrence); the explicit name list is a floor.

use crate::redact_tables::{
    AUTH_SCHEMES, REDACTED, SENSITIVE_COOKIES, SENSITIVE_JSON_KEYS, SENSITIVE_QUERY_PARAMS,
    SENSITIVE_SUFFIXES, is_name_char, is_token_char, is_value_end,
};

/// Replace secret material in `input` with `[REDACTED]`, preserving line structure.
#[must_use]
pub fn redact_secrets(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, line) in input.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&redact_line(line));
    }
    out
}

fn redact_line(line: &str) -> String {
    if let Some(netscape) = redact_netscape_row(line) {
        return netscape;
    }
    let s = redact_json_keys(line);
    let s = redact_headers(&s);
    let s = redact_hash_tokens(&s);
    let s = redact_bearer_tokens(&s);
    redact_pairs(&s)
}

/// Any 7+ field tab-separated row is a Netscape cookie jar row: redact the value column.
fn redact_netscape_row(line: &str) -> Option<String> {
    let (prefix, body) = match line.strip_prefix("#HttpOnly_") {
        Some(rest) => ("#HttpOnly_", rest),
        None => ("", line),
    };
    let mut fields = body.split('\t');
    let first_six: Vec<&str> = fields.by_ref().take(6).collect();
    if first_six.len() < 6 || fields.next().is_none() {
        return None;
    }
    Some(format!("{prefix}{}\t{REDACTED}", first_six.join("\t")))
}

/// Byte offset of the end of the string literal that starts right after the opening quote.
fn json_string_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => break,
            _ => i += 1,
        }
    }
    i.min(bytes.len())
}

/// Redact the string value of every sensitive JSON key on the line (all occurrences).
fn redact_json_keys(line: &str) -> String {
    if !line.contains('"') {
        return line.to_string();
    }
    let lower = line.to_ascii_lowercase();
    let mut hits: Vec<usize> = Vec::new();
    for key in SENSITIVE_JSON_KEYS {
        let quoted = format!("\"{key}\"");
        for (pos, _) in lower.match_indices(&quoted) {
            let after = &line[pos + quoted.len()..];
            let Some(value) = after
                .trim_start()
                .strip_prefix(':')
                .and_then(|v| v.trim_start().strip_prefix('"'))
            else {
                continue;
            };
            hits.push(line.len() - value.len());
        }
    }
    hits.sort_unstable();
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut copied = 0usize;
    for value_start in hits {
        if value_start < copied {
            continue;
        }
        out.push_str(&line[copied..value_start]);
        out.push_str(REDACTED);
        copied = json_string_end(bytes, value_start);
    }
    out.push_str(&line[copied..]);
    out
}

fn header_candidates(lower: &str) -> Vec<(usize, &'static str)> {
    const NAMES: &[&str] = &[
        "cookie",
        "set-cookie",
        "authorization",
        "proxy-authorization",
        "x-goog-visitor-id",
    ];
    let mut found = Vec::new();
    for name in NAMES {
        for (pos, _) in lower.match_indices(name) {
            let before_ok = !lower[..pos].chars().next_back().is_some_and(is_name_char);
            let after = lower[pos + name.len()..].trim_start_matches(' ');
            if before_ok && after.starts_with(':') {
                found.push((pos, *name));
            }
        }
    }
    found.sort_unstable();
    found
}

/// Redact every sensitive header occurrence from its own position (earliest first).
fn redact_headers(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let candidates = header_candidates(&lower);
    if candidates.is_empty() {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len());
    let mut copied = 0usize;
    for (pos, name) in candidates {
        if pos < copied {
            continue;
        }
        let colon = pos + lower[pos..].find(':').unwrap_or(name.len());
        let after = &line[colon + 1..];
        let value_start = colon + 1 + (after.len() - after.trim_start_matches(' ').len());
        let Some(end) = header_value_end(name, &line[value_start..]).map(|n| value_start + n)
        else {
            continue;
        };
        out.push_str(&line[copied..value_start]);
        out.push_str(REDACTED);
        copied = end;
    }
    out.push_str(&line[copied..]);
    out
}

/// Length of the secret part of a header value, or `None` when it looks like plain prose.
fn header_value_end(name: &str, value: &str) -> Option<usize> {
    match name {
        "cookie" | "set-cookie" => {
            let first = value.split_whitespace().next()?;
            first.contains('=').then_some(value.len())
        }
        "x-goog-visitor-id" => {
            let tok = value.split(is_value_end).next()?;
            (!tok.is_empty()).then_some(tok.len())
        }
        _ => {
            let first = value.split_whitespace().next()?;
            if AUTH_SCHEMES.contains(&first.to_ascii_lowercase().as_str()) {
                Some(auth_credentials_len(value))
            } else {
                (first.len() >= 16 && first.chars().all(is_token_char)).then_some(first.len())
            }
        }
    }
}

/// `SCHEME token [SCHEME token ...]` (Google sends several schemes in one header).
fn auth_credentials_len(value: &str) -> usize {
    let mut end = 0usize;
    let mut rest = value;
    loop {
        let trimmed = rest.trim_start_matches(' ');
        let skipped = rest.len() - trimmed.len();
        let word_len = trimmed.find(is_value_end).unwrap_or(trimmed.len());
        let word = &trimmed[..word_len];
        if !AUTH_SCHEMES.contains(&word.to_ascii_lowercase().as_str()) {
            return end;
        }
        let after_scheme = &trimmed[word_len..];
        let tok_ws = after_scheme.len() - after_scheme.trim_start_matches(' ').len();
        let tok = after_scheme.trim_start_matches(' ');
        let tok_len = tok.find(is_value_end).unwrap_or(tok.len());
        if tok_len == 0 {
            return end;
        }
        end += skipped + word_len + tok_ws + tok_len;
        rest = &tok[tok_len..];
    }
}

/// `SAPISIDHASH tok`, `SAPISID1PHASH tok`, `SAPISID3PHASH tok` anywhere, every occurrence.
fn redact_hash_tokens(line: &str) -> String {
    redact_following(
        line,
        &["SAPISIDHASH ", "SAPISID1PHASH ", "SAPISID3PHASH "],
        1,
    )
}

/// Inline `Bearer <token>` and bare Google OAuth tokens (`ya29....`).
fn redact_bearer_tokens(line: &str) -> String {
    // Real bearer tokens are long; the length floor keeps prose like "bearer of bad news".
    let s = redact_following(line, &["Bearer ", "bearer "], 16);
    redact_prefixed(&s, "ya29.")
}

/// All `(position, needle_len)` matches of `needles`, in position order (linear-ish, no rescans).
fn needle_hits(line: &str, needles: &[&str]) -> Vec<(usize, usize)> {
    let mut hits: Vec<(usize, usize)> = needles
        .iter()
        .flat_map(|n| line.match_indices(n).map(|(p, _)| (p, n.len())))
        .collect();
    hits.sort_unstable();
    hits
}

/// Replace the token (at least `min_len` chars) that follows each needle; the needle is kept.
fn redact_following(line: &str, needles: &[&str], min_len: usize) -> String {
    let mut out = String::with_capacity(line.len());
    let mut copied = 0usize;
    for (pos, nlen) in needle_hits(line, needles) {
        let tok_start = pos + nlen;
        if pos < copied {
            continue;
        }
        let tail = &line[tok_start..];
        let len = tail.find(is_value_end).unwrap_or(tail.len());
        if len < min_len {
            continue;
        }
        out.push_str(&line[copied..tok_start]);
        out.push_str(REDACTED);
        copied = tok_start + len;
    }
    out.push_str(&line[copied..]);
    out
}

/// Replace whole tokens that start with `prefix` (at least 10 chars long, to skip prose).
fn redact_prefixed(line: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut copied = 0usize;
    for (pos, _) in needle_hits(line, &[prefix]) {
        if pos < copied {
            continue;
        }
        let tail = &line[pos..];
        let len = tail.find(is_value_end).unwrap_or(tail.len());
        if len < 10 {
            continue;
        }
        out.push_str(&line[copied..pos]);
        out.push_str(REDACTED);
        copied = pos + len;
    }
    out.push_str(&line[copied..]);
    out
}

fn is_sensitive_cookie_name(name: &str) -> bool {
    SENSITIVE_COOKIES.contains(&name)
        || name.starts_with("__Secure-")
        || name.starts_with("__Host-")
        || SENSITIVE_SUFFIXES.iter().any(|s| {
            name.ends_with(s)
                && name[..name.len() - s.len()]
                    .chars()
                    .all(|c| c.is_ascii_digit())
        })
}

/// `name=value` (also `name = value`, `name%3Dvalue`) for sensitive cookie names and query params.
fn redact_pairs(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut copied = 0usize;
    let mut i = 0usize;
    let mut prev: Option<char> = None;
    while i < line.len() {
        let Some(c) = line[i..].chars().next() else {
            break;
        };
        // A `%XX` escape (e.g. `%20`, `%3B`) is a token boundary, not part of the next name.
        if c == '%'
            && b.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && b.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            i += 3;
            prev = None;
            continue;
        }
        if !is_name_char(c) {
            prev = Some(c);
            i += c.len_utf8();
            continue;
        }
        let name_end = line[i..]
            .find(|ch: char| !is_name_char(ch))
            .map_or(line.len(), |n| i + n);
        let name = &line[i..name_end];
        let sensitive = is_sensitive_cookie_name(name)
            || (matches!(prev, Some('?' | '&')) && SENSITIVE_QUERY_PARAMS.contains(&name));
        i = name_end;
        prev = name.chars().next_back();
        if !sensitive {
            continue;
        }
        let Some(eq) = eq_len(&line[name_end..]) else {
            continue;
        };
        let value_start = name_end + eq;
        let vlen = value_len(&line[value_start..]);
        if vlen == 0 {
            continue;
        }
        out.push_str(&line[copied..value_start]);
        out.push_str(REDACTED);
        copied = value_start + vlen;
        i = copied;
        prev = line[..copied].chars().next_back();
    }
    out.push_str(&line[copied..]);
    out
}

/// Length of `=`, ` = `, or `%3D` (plus surrounding spaces) following a name, if present.
fn eq_len(after: &str) -> Option<usize> {
    let spaces = after.len() - after.trim_start_matches(' ').len();
    let rest = &after[spaces..];
    let eq = if rest.starts_with('=') {
        1
    } else if rest.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("%3d")) {
        3
    } else {
        return None;
    };
    let tail = &rest[eq..];
    let trailing = tail.len() - tail.trim_start_matches(' ').len();
    Some(spaces + eq + trailing)
}

fn value_len(value: &str) -> usize {
    match value.chars().next() {
        Some(q @ ('"' | '\'')) => value[1..].find(q).map_or(value.len(), |close| close + 2),
        _ => {
            let b = value.as_bytes();
            for (i, c) in value.char_indices() {
                let encoded_semicolon = c == '%'
                    && b.get(i + 1) == Some(&b'3')
                    && b.get(i + 2).is_some_and(|x| x.eq_ignore_ascii_case(&b'b'));
                if is_value_end(c) || encoded_semicolon {
                    return i;
                }
            }
            value.len()
        }
    }
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
