//! Pure helpers for the `aria2c` torrent runner: readout parsing, bounded line splitting,
//! exit-code messages and small text utilities.

use crate::progress::Progress;

pub(crate) const MAX_LINE_BYTES: usize = 8192;

pub(crate) fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).replace(['\r', '\n'], " ")
}

pub(crate) fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Parse one `aria2c` readout such as `[#2089b0 409600/34603008(1%) CN:1 DL:117760 ETA:4m51s]`.
#[must_use]
pub fn parse_aria2_line(line: &str) -> Option<Progress> {
    let start = line.find("[#")?;
    let body = &line[start + 2..];
    let body = &body[..body.find(']')?];
    let mut tokens = body.split_whitespace();
    tokens.next()?; // gid
    let (done, total) = tokens.next()?.split_once('/')?;
    let downloaded = leading_u64(done)?;
    let total = leading_u64(total.split('(').next().unwrap_or(total)).filter(|t| *t > 0);
    let mut speed_bps = None;
    let mut eta_sec = None;
    for token in tokens {
        if let Some(v) = token.strip_prefix("DL:") {
            speed_bps = leading_u64(v).map(|s| s as f64);
        } else if let Some(v) = token.strip_prefix("ETA:") {
            eta_sec = parse_eta(v);
        }
    }
    Some(Progress {
        status: "downloading".to_string(),
        downloaded,
        total,
        speed_bps,
        eta_sec,
    })
}

fn leading_u64(text: &str) -> Option<u64> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn parse_eta(text: &str) -> Option<u64> {
    let mut total = 0_u64;
    let mut num = String::new();
    let mut any = false;
    for c in text.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let n: u64 = num.parse().ok()?;
        num.clear();
        total = total.checked_add(n.checked_mul(match c {
            'd' => 86_400,
            'h' => 3_600,
            'm' => 60,
            's' => 1,
            _ => return None,
        })?)?;
        any = true;
    }
    (any && num.is_empty()).then_some(total)
}

/// Splits a byte stream on `\r` and `\n` (aria2c rewrites its readout line with `\r`), bounded.
#[derive(Debug, Default)]
pub struct LineSplitter {
    buf: Vec<u8>,
    overflowed: bool,
}

impl LineSplitter {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        for &b in chunk {
            if b == b'\r' || b == b'\n' {
                if !self.buf.is_empty() && !self.overflowed {
                    lines.push(String::from_utf8_lossy(&self.buf).into_owned());
                }
                self.buf.clear();
                self.overflowed = false;
            } else if self.buf.len() < MAX_LINE_BYTES {
                self.buf.push(b);
            } else {
                self.overflowed = true;
            }
        }
        lines
    }
}

/// Human message for an `aria2c` exit code (see the aria2 manual, "EXIT STATUS").
#[must_use]
pub fn explain_aria2_exit(code: Option<i32>, stderr_tail: &str) -> String {
    let base = match code {
        Some(2) => "aria2c timed out.",
        Some(3) => "The torrent or a file in it was not found.",
        Some(5) => "Download speed was too slow; aria2c gave up.",
        Some(6) => "Network problem while downloading.",
        Some(7) => "aria2c was interrupted before the download finished.",
        Some(9) => "Not enough disk space in the download folder.",
        Some(10..=13) => "The torrent file or its data is invalid.",
        Some(19) => "Name resolution failed (check the network).",
        Some(24) => "aria2c rejected the credentials.",
        Some(28) => "aria2c was given an invalid option.",
        _ => "aria2c failed.",
    };
    let tail = stderr_tail.trim();
    if tail.is_empty() {
        base.to_string()
    } else {
        format!("{base} {}", clip(tail, 300))
    }
}
