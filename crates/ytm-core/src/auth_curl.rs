//! Turn "Copy as cURL" (bash / cmd) and "Copy as PowerShell" DevTools output into plain
//! `name: value` header lines that the header parser already understands.

/// `Some(header_text)` when `text` looks like a cURL or PowerShell web-request command.
#[must_use]
pub fn command_to_header_text(text: &str) -> Option<String> {
    let head = text
        .trim_start()
        .trim_start_matches(['$', '>'])
        .trim_start();
    let lower = head
        .get(..24.min(head.len()))
        .unwrap_or(head)
        .to_ascii_lowercase();
    if lower.starts_with("curl ") || lower.starts_with("curl.exe ") {
        Some(curl_headers(text))
    } else if lower.starts_with("invoke-webrequest") || lower.starts_with("invoke-restmethod") {
        Some(powershell_headers(text))
    } else {
        None
    }
}

/// Join shell line continuations and undo cmd.exe caret escaping.
fn unfold_continuations(text: &str) -> String {
    let is_cmd = text.contains("^\n") || text.contains("^\r\n") || text.contains("^\"");
    let mut s = text.replace("\r\n", "\n");
    if is_cmd {
        s = s.replace("^\n", " ");
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '^' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else {
                out.push(c);
            }
        }
        s = out;
    }
    s.replace("\\\n", " ")
        .replace("`\n", " ")
        .replace('\n', " ")
}

/// Split a command line into tokens, honouring `'...'`, `$'...'` and `"..."` quoting.
fn tokenize(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            '$' if chars.peek() == Some(&'\'') => {
                chars.next();
                in_token = true;
                read_quoted(&mut chars, '\'', true, &mut cur);
            }
            '\'' | '"' => {
                in_token = true;
                read_quoted(&mut chars, c, c == '"', &mut cur);
            }
            _ => {
                in_token = true;
                cur.push(c);
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    tokens
}

fn read_quoted(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    quote: char,
    backslash_escapes: bool,
    out: &mut String,
) {
    while let Some(c) = chars.next() {
        if c == quote {
            return;
        }
        if c == '\\' && backslash_escapes {
            match chars.peek().copied() {
                Some(n) if n == quote || n == '\\' => {
                    out.push(n);
                    chars.next();
                }
                _ => out.push(c),
            }
        } else {
            out.push(c);
        }
    }
}

fn curl_headers(text: &str) -> String {
    let tokens = tokenize(&unfold_continuations(text));
    let mut lines = Vec::new();
    let mut iter = tokens.iter();
    while let Some(tok) = iter.next() {
        match tok.as_str() {
            "-H" | "--header" => {
                if let Some(v) = iter.next() {
                    lines.push(v.clone());
                }
            }
            "-b" | "--cookie" => {
                if let Some(v) = iter.next().filter(|v| v.contains('=')) {
                    lines.push(format!("cookie: {v}"));
                }
            }
            "-A" | "--user-agent" => {
                if let Some(v) = iter.next() {
                    lines.push(format!("user-agent: {v}"));
                }
            }
            other => {
                if let Some(v) = other.strip_prefix("-H").filter(|v| v.contains(':')) {
                    lines.push(v.to_string());
                }
            }
        }
    }
    lines.join("\n")
}

/// Read the next PowerShell string literal (`"..."` or `'...'`) at or after `from`.
fn next_ps_string(s: &str, from: usize) -> Option<(String, usize)> {
    let bytes: Vec<(usize, char)> = s[from..]
        .char_indices()
        .map(|(i, c)| (i + from, c))
        .collect();
    let start = bytes.iter().position(|(_, c)| *c == '"' || *c == '\'')?;
    let quote = bytes[start].1;
    let mut out = String::new();
    let mut i = start + 1;
    while i < bytes.len() {
        let c = bytes[i].1;
        if c == '`' && quote == '"' {
            if let Some((_, n)) = bytes.get(i + 1) {
                out.push(*n);
                i += 2;
                continue;
            }
        }
        if c == quote {
            if bytes.get(i + 1).is_some_and(|(_, n)| *n == quote) {
                out.push(quote);
                i += 2;
                continue;
            }
            return Some((out, bytes[i].0 + c.len_utf8()));
        }
        out.push(c);
        i += 1;
    }
    None
}

fn powershell_headers(text: &str) -> String {
    let s = unfold_continuations(text);
    let mut lines = Vec::new();
    // `$session.Cookies.Add((New-Object System.Net.Cookie("name", "value", "/", ".domain")))`
    let mut pairs = Vec::new();
    let mut pos = 0;
    while let Some(found) = s[pos..].find("System.Net.Cookie(") {
        let after = pos + found + "System.Net.Cookie(".len();
        let Some((name, n1)) = next_ps_string(&s, after) else {
            break;
        };
        let Some((value, n2)) = next_ps_string(&s, n1) else {
            break;
        };
        pairs.push(format!("{name}={value}"));
        pos = n2;
    }
    if !pairs.is_empty() {
        lines.push(format!("cookie: {}", pairs.join("; ")));
    }
    if let Some(ua) = s
        .find("$session.UserAgent")
        .and_then(|i| next_ps_string(&s, i))
    {
        lines.push(format!("user-agent: {}", ua.0));
    }
    // `-Headers @{ "name"="value"; "name2"="value2" }`
    if let Some(h) = s.find("-Headers") {
        let block_start = s[h..].find("@{").map(|i| h + i + 2);
        let mut cursor = block_start;
        while let Some(from) = cursor {
            let close = s[from..].find('}').map_or(s.len(), |i| from + i);
            let Some((name, n1)) = next_ps_string(&s, from).filter(|(_, e)| *e <= close) else {
                break;
            };
            let Some((value, n2)) = next_ps_string(&s, n1).filter(|(_, e)| *e <= close) else {
                break;
            };
            lines.push(format!("{name}: {value}"));
            cursor = Some(n2);
        }
    }
    lines.join("\n")
}
