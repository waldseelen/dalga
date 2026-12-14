//! LRC (`[mm:ss.xx]`) and Enhanced LRC (`<mm:ss.xx>` word timing) parser. Tolerant by design:
//! lines without a valid timestamp are skipped, repeated stamps (`[t1][t2]text`) expand to one
//! line each, `[offset:+ms]` is honoured, and out-of-order input is sorted.

use super::model::{LineKind, LyricsProvider, RichLine, RichLyrics, TimedWord};
use super::normalize::{
    DEFAULT_LAST_LINE_MS, LyricsParseError, MAX_LINES, MAX_TIMESTAMP_MS, check_size, sanitize,
};

struct Entry {
    start_ms: u64,
    text: String,
    /// `(start_ms, text)` per word from `<..>` tags; empty for plain LRC.
    words: Vec<(u64, String)>,
}

/// Parse a clock stamp body: `mm:ss`, `mm:ss.xx`, legacy `mm:ss:xx` (two colons, no dot) or
/// `hh:mm:ss.xx`. A fraction is 1-3 digits (`.5` = 500 ms, `.50` = 500 ms, `.500` = 500 ms).
#[must_use]
pub fn parse_clock(body: &str) -> Option<u64> {
    let body = body.trim();
    let (main, dot_frac) = match body.split_once('.') {
        Some((m, f)) => (m, Some(f)),
        None => (body, None),
    };
    let groups: Vec<&str> = main.split(':').collect();
    let (groups, frac) = match (dot_frac, groups.len()) {
        (None, 3) => (&groups[..2], Some(groups[2])),
        _ => (&groups[..], dot_frac),
    };
    if groups.len() < 2 || groups.len() > 3 {
        return None;
    }
    let mut seconds = 0u64;
    for g in groups {
        if g.is_empty() || g.len() > 4 || !g.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        seconds = seconds
            .checked_mul(60)?
            .checked_add(g.parse::<u64>().ok()?)?;
    }
    let mut ms = seconds.checked_mul(1000)?;
    if let Some(f) = frac {
        if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let f = &f[..f.len().min(3)];
        ms = ms.checked_add(f.parse::<u64>().ok()? * 10u64.pow(3 - f.len() as u32))?;
    }
    (ms <= MAX_TIMESTAMP_MS).then_some(ms)
}

/// Leading `[..]` tags -> (time stamps, metadata `offset`, remainder).
fn take_tags(line: &str) -> (Vec<u64>, Option<i64>, &str) {
    let mut times = Vec::new();
    let mut offset = None;
    let mut rest = line.trim_start();
    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(end) = stripped.find(']') else { break };
        let body = &stripped[..end];
        if let Some(ms) = parse_clock(body) {
            times.push(ms);
        } else if let Some(v) = body.strip_prefix("offset:") {
            offset = v.trim().parse::<i64>().ok();
        } else if !body.contains(':') || body.len() > 64 {
            break; // not a tag at all (e.g. "[Chorus] la la")
        }
        rest = stripped[end + 1..].trim_start();
    }
    (times, offset, rest)
}

/// Split `text<00:01.00>word<00:01.50>word` into words. Text before the first tag is the
/// leading word of the line (stamped with the line start).
fn split_words(line_start: u64, rest: &str) -> (String, Vec<(u64, String)>) {
    if !rest.contains('<') {
        return (rest.to_string(), Vec::new());
    }
    let mut words: Vec<(u64, String)> = Vec::new();
    let mut plain = String::new();
    let mut cur_start = line_start;
    let mut cur = String::new();
    let mut i = 0;
    while i < rest.len() {
        if rest.as_bytes()[i] == b'<'
            && let Some(close) = rest[i..].find('>')
            && let Some(ms) = parse_clock(&rest[i + 1..i + close])
        {
            if !cur.is_empty() {
                words.push((cur_start, std::mem::take(&mut cur)));
            }
            cur_start = ms;
            i += close + 1;
            continue;
        }
        let ch = rest[i..].chars().next().unwrap_or(' ');
        cur.push(ch);
        plain.push(ch);
        i += ch.len_utf8();
    }
    if !cur.is_empty() {
        words.push((cur_start, cur));
    }
    (plain, words)
}

/// Parse an LRC / Enhanced LRC document. `duration_ms` bounds the last line when known.
pub fn parse_lrc(input: &str, duration_ms: Option<u64>) -> Result<RichLyrics, LyricsParseError> {
    check_size(input)?;
    let mut entries: Vec<Entry> = Vec::new();
    let mut offset: i64 = 0;
    for raw in input.trim_start_matches('\u{feff}').lines() {
        let (times, meta_offset, rest) = take_tags(raw);
        if let Some(o) = meta_offset {
            offset = o.clamp(-3_600_000, 3_600_000);
        }
        if times.is_empty() {
            continue;
        }
        for &t in times.iter().take(16) {
            let (text, words) = split_words(t, rest);
            entries.push(Entry {
                start_ms: t,
                text,
                words,
            });
        }
        if entries.len() > MAX_LINES * 2 {
            break;
        }
    }
    if entries.is_empty() {
        return Err(LyricsParseError::NoTimedLines);
    }
    // LRC `offset`: positive values show lyrics earlier.
    let shift = |t: u64| u64::try_from((t as i64).saturating_sub(offset).max(0)).unwrap_or(0);
    entries.sort_by_key(|e| e.start_ms);
    let lines = build_lines(&entries, shift, duration_ms);
    Ok(sanitize(RichLyrics {
        lines,
        is_instrumental: false,
        source_provider: None,
    }))
}

fn build_lines(
    entries: &[Entry],
    shift: impl Fn(u64) -> u64,
    duration_ms: Option<u64>,
) -> Vec<RichLine> {
    let mut out = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let start = shift(e.start_ms);
        let next = entries[i + 1..]
            .iter()
            .map(|n| shift(n.start_ms))
            .find(|&s| s > start);
        let end = next.unwrap_or_else(|| {
            duration_ms
                .filter(|&d| d > start)
                .unwrap_or(start + DEFAULT_LAST_LINE_MS)
        });
        let mut words = Vec::with_capacity(e.words.len());
        for (j, (ws, wt)) in e.words.iter().enumerate() {
            let wstart = shift(*ws);
            let wend = e.words.get(j + 1).map_or(end, |(n, _)| shift(*n));
            words.push(TimedWord {
                start_ms: wstart,
                end_ms: wend,
                text: wt.clone(),
            });
        }
        out.push(RichLine {
            start_ms: start,
            end_ms: end,
            text: e.text.clone(),
            words,
            kind: LineKind::Lyric,
        });
    }
    out
}

/// Tag a parsed document with its provider.
#[must_use]
pub fn with_provider(mut lyrics: RichLyrics, provider: LyricsProvider) -> RichLyrics {
    lyrics.source_provider = Some(provider);
    lyrics
}
