//! Bounded, tolerant TTML reader (`<p begin end><span begin end>`). No XML crate: a small
//! tokenizer handles tags, quoted attributes, comments, CDATA and character entities, ignores
//! namespaces, and refuses documents past the size / element / depth caps.

use super::lrc::parse_clock;
use super::model::{LineKind, RichLine, RichLyrics, TimedWord};
use super::normalize::{
    DEFAULT_LAST_LINE_MS, LyricsParseError, MAX_LINES, MAX_TIMESTAMP_MS, check_size, sanitize,
};

const MAX_ELEMENTS: usize = 60_000;
const MAX_DEPTH: usize = 64;

/// Parse a TTML time expression: clock (`00:01:02.500`, `01:02.5`) or offset (`1.5s`, `1500ms`,
/// `2m`, `1h`). Frame/tick metrics are unsupported and yield `None`.
#[must_use]
pub fn parse_ttml_time(raw: &str) -> Option<u64> {
    let t = raw.trim();
    if t.contains(':') {
        return parse_clock(t);
    }
    let split = t.find(|c: char| c.is_ascii_alphabetic())?;
    let (num, unit) = t.split_at(split);
    let value: f64 = num.parse().ok()?;
    let ms = match unit {
        "ms" => value,
        "s" => value * 1000.0,
        "m" => value * 60_000.0,
        "h" => value * 3_600_000.0,
        _ => return None,
    };
    (ms.is_finite() && (0.0..=MAX_TIMESTAMP_MS as f64).contains(&ms)).then_some(ms as u64)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let decoded = tail.find(';').filter(|&e| e <= 10).and_then(|e| {
            let name = &tail[1..e];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name.strip_prefix('#').and_then(|n| {
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)
                }),
            };
            ch.map(|c| (c, e + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &tail[len..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

enum Tok {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
        empty: bool,
    },
    End(String),
    Text(String),
}

fn local_name(raw: &str) -> String {
    raw.rsplit(':').next().unwrap_or(raw).to_ascii_lowercase()
}

fn parse_tag(body: &str) -> Option<Tok> {
    let body = body.trim();
    if let Some(name) = body.strip_prefix('/') {
        return Some(Tok::End(local_name(name.trim())));
    }
    let (body, empty) = match body.strip_suffix('/') {
        Some(b) => (b, true),
        None => (body, false),
    };
    let name_end = body.find(|c: char| c.is_whitespace()).unwrap_or(body.len());
    let name = local_name(&body[..name_end]);
    if name.is_empty() {
        return None;
    }
    let mut attrs = Vec::new();
    let mut rest = body[name_end..].trim_start();
    while let Some(eq) = rest.find('=') {
        let key = local_name(rest[..eq].trim());
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(close) = after[1..].find(q) else {
            break;
        };
        attrs.push((key, decode_entities(&after[1..1 + close])));
        rest = after[close + 2..].trim_start();
        if attrs.len() > 32 {
            break;
        }
    }
    Some(Tok::Start { name, attrs, empty })
}

fn tokenize(input: &str) -> Result<Vec<Tok>, LyricsParseError> {
    let mut toks = Vec::new();
    let mut i = 0;
    while i < input.len() {
        if toks.len() > MAX_ELEMENTS {
            return Err(LyricsParseError::TooLarge(input.len()));
        }
        let rest = &input[i..];
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body
                .find("]]>")
                .ok_or_else(|| LyricsParseError::Malformed("unterminated CDATA".into()))?;
            toks.push(Tok::Text(body[..end].to_string()));
            i += 9 + end + 3;
        } else if rest.starts_with("<!--") {
            let end = rest
                .find("-->")
                .ok_or_else(|| LyricsParseError::Malformed("unterminated comment".into()))?;
            i += end + 3;
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            i += rest.find('>').map_or(rest.len(), |e| e + 1);
        } else if rest.starts_with('<') {
            let end = rest
                .find('>')
                .ok_or_else(|| LyricsParseError::Malformed("unterminated tag".into()))?;
            if let Some(t) = parse_tag(&rest[1..end]) {
                toks.push(t);
            }
            i += end + 1;
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            toks.push(Tok::Text(decode_entities(&rest[..end])));
            i += end;
        }
    }
    Ok(toks)
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

#[derive(Default)]
struct OpenLine {
    start: Option<u64>,
    end: Option<u64>,
    text: String,
    words: Vec<TimedWord>,
    span_start: Option<(u64, u64)>,
    span_text: String,
    span_depth: usize,
}

/// Parse a TTML document into timed lines (word-level when spans carry timing).
pub fn parse_ttml(input: &str) -> Result<RichLyrics, LyricsParseError> {
    check_size(input)?;
    let toks = tokenize(input)?;
    let mut lines: Vec<RichLine> = Vec::new();
    let mut cur: Option<OpenLine> = None;
    let mut depth = 0usize;
    for tok in toks {
        match tok {
            Tok::Start { name, attrs, empty } => {
                depth += usize::from(!empty);
                if depth > MAX_DEPTH {
                    return Err(LyricsParseError::TooLarge(input.len()));
                }
                match (name.as_str(), cur.as_mut()) {
                    ("p", None) => {
                        cur = Some(OpenLine {
                            start: attr(&attrs, "begin").and_then(parse_ttml_time),
                            end: attr(&attrs, "end").and_then(parse_ttml_time),
                            ..OpenLine::default()
                        });
                        if empty {
                            cur = None;
                        }
                    }
                    ("br", Some(l)) => push_text(l, " "),
                    ("span", Some(l)) if !empty => {
                        l.span_depth += 1;
                        if l.span_depth == 1 {
                            let s = attr(&attrs, "begin").and_then(parse_ttml_time);
                            let e = attr(&attrs, "end").and_then(parse_ttml_time);
                            l.span_start = s.zip(e);
                            l.span_text.clear();
                        }
                    }
                    _ => {}
                }
            }
            Tok::End(name) => {
                depth = depth.saturating_sub(1);
                match (name.as_str(), cur.as_mut()) {
                    ("span", Some(l)) if l.span_depth > 0 => {
                        l.span_depth -= 1;
                        if l.span_depth == 0 {
                            close_span(l);
                        }
                    }
                    ("p", Some(_)) => {
                        if let Some(l) = cur.take()
                            && let Some(line) = finish_line(l)
                        {
                            lines.push(line);
                        }
                    }
                    _ => {}
                }
            }
            Tok::Text(t) => {
                if let Some(l) = cur.as_mut() {
                    push_text(l, &t);
                }
            }
        }
        if lines.len() > MAX_LINES * 2 {
            break;
        }
    }
    if lines.is_empty() {
        return Err(LyricsParseError::NoTimedLines);
    }
    Ok(sanitize(RichLyrics {
        lines,
        is_instrumental: false,
        source_provider: None,
    }))
}

fn push_text(l: &mut OpenLine, t: &str) {
    let t = t.replace(['\n', '\r'], " ");
    if l.span_depth > 0 {
        l.span_text.push_str(&t);
    } else if t.trim().is_empty() {
        // Whitespace between spans belongs to the preceding word as its trailing space.
        if let Some(w) = l.words.last_mut()
            && !w.text.ends_with(' ')
        {
            w.text.push(' ');
        }
        if !l.text.ends_with(' ') && !l.text.is_empty() {
            l.text.push(' ');
        }
    } else {
        l.text.push_str(&t);
    }
}

fn close_span(l: &mut OpenLine) {
    let text = std::mem::take(&mut l.span_text);
    l.text.push_str(&text);
    if let Some((s, e)) = l.span_start.take()
        && !text.trim().is_empty()
    {
        l.words.push(TimedWord {
            start_ms: s,
            end_ms: e,
            text,
        });
    }
}

fn finish_line(l: OpenLine) -> Option<RichLine> {
    let words_start = l.words.first().map(|w| w.start_ms);
    let words_end = l.words.iter().map(|w| w.end_ms).max();
    let start = l.start.or(words_start)?;
    let end = l.end.or(words_end).unwrap_or(start + DEFAULT_LAST_LINE_MS);
    let text = l.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut words = l.words;
    if let Some(last) = words.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    Some(RichLine {
        start_ms: start,
        end_ms: end,
        text,
        words,
        kind: LineKind::Lyric,
    })
}
