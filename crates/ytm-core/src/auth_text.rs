//! Byte/text hygiene for pasted or piped credential text: BOM, UTF-16, CRLF, NULs, wrapping quotes.

/// Decode bytes read from a file or stdin into text.
///
/// Handles a UTF-8 BOM, UTF-16 LE/BE with a BOM, and BOM-less UTF-16 (what `Get-Clipboard | dalga-cli`
/// style PowerShell pipes emit). Anything else is decoded as lossy UTF-8.
#[must_use]
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, u16::from_be_bytes);
    }
    match bomless_utf16_endianness(bytes) {
        Some(true) => decode_utf16(bytes, u16::from_le_bytes),
        Some(false) => decode_utf16(bytes, u16::from_be_bytes),
        None => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `Some(true)` for UTF-16 LE, `Some(false)` for BE, judged by where NUL bytes sit in ASCII-heavy text.
fn bomless_utf16_endianness(bytes: &[u8]) -> Option<bool> {
    if bytes.len() < 4 {
        return None;
    }
    let pairs = bytes.len() / 2;
    let odd_nul = bytes.chunks_exact(2).filter(|p| p[1] == 0).count();
    let even_nul = bytes.chunks_exact(2).filter(|p| p[0] == 0).count();
    if odd_nul * 10 >= pairs * 4 && even_nul == 0 {
        Some(true)
    } else if even_nul * 10 >= pairs * 4 && odd_nul == 0 {
        Some(false)
    } else {
        None
    }
}

fn decode_utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let units = bytes.chunks_exact(2).map(|p| read([p[0], p[1]]));
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Normalise pasted credential text: strip BOM/NULs, unify line endings, trim, and drop one layer of
/// quotes wrapping the whole paste (or a whole line).
#[must_use]
pub fn normalize_auth_text(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| *c != '\u{feff}' && *c != '\0')
        .collect();
    let unified = cleaned.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = unified.trim();
    if trimmed.starts_with('{') {
        return trimmed.to_string();
    }
    let unwrapped = strip_wrapping_quotes(trimmed);
    unwrapped
        .lines()
        .map(|l| strip_wrapping_quotes(l.trim()).trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_wrapping_quotes(s: &str) -> &str {
    for q in ['"', '\''] {
        if s.len() >= 2 && s.starts_with(q) && s.ends_with(q) && !s[1..s.len() - 1].contains(q) {
            return s[1..s.len() - 1].trim();
        }
    }
    s
}
