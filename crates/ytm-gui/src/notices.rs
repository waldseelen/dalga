//! Turkish for the notices, errors and progress lines that the app and its workers write in
//! English. `notices_tr.txt` holds one pair per entry: the English text as written in the source
//! (with its `{}` slots), then the Turkish one. Anything without an entry is shown as it came.

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::i18n::ResolvedLang;

/// Slots that hold another message, which may have an entry of its own.
const NESTED: [&str; 6] = ["err", "e", "reason", "why", "hint", "MANUAL"];
/// An error inside an error inside a notice; deeper nesting is left as it is.
const MAX_DEPTH: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Text(&'static str),
    Slot(&'static str),
}

struct Entry {
    en: Vec<Part>,
    tr: Vec<Part>,
    /// Length of the fixed English text; the most specific entry wins.
    weight: usize,
}

static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut entries: Vec<Entry> = pairs()
        .map(|(en, tr)| {
            let en = parts(en);
            let weight = en
                .iter()
                .map(|p| match p {
                    Part::Text(t) => t.len(),
                    Part::Slot(_) => 0,
                })
                .sum();
            Entry {
                en,
                tr: parts(tr),
                weight,
            }
        })
        .collect();
    entries.sort_by_key(|e| std::cmp::Reverse(e.weight));
    entries
});

fn pairs() -> impl Iterator<Item = (&'static str, &'static str)> {
    let mut lines = include_str!("notices_tr.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    std::iter::from_fn(move || Some((lines.next()?, lines.next()?)))
}

fn parts(template: &'static str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            break;
        };
        if open > 0 {
            out.push(Part::Text(&rest[..open]));
        }
        let slot = &rest[open + 1..open + len];
        out.push(Part::Slot(slot.split(':').next().unwrap_or_default()));
        rest = &rest[open + len + 1..];
    }
    if !rest.is_empty() {
        out.push(Part::Text(rest));
    }
    out
}

/// The slot values when `text` has the shape of `template`.
fn capture<'t>(template: &[Part], text: &'t str) -> Option<Vec<(&'static str, &'t str)>> {
    let mut values = Vec::new();
    let mut rest = text;
    let mut open: Option<&'static str> = None;
    for (i, part) in template.iter().enumerate() {
        match (part, open.take()) {
            (Part::Slot(name), _) => open = Some(name),
            (Part::Text(t), None) => rest = rest.strip_prefix(t)?,
            (Part::Text(t), Some(name)) => {
                let at = if i + 1 == template.len() {
                    rest.strip_suffix(t)?.len()
                } else {
                    rest.find(t)?
                };
                values.push((name, &rest[..at]));
                rest = &rest[at + t.len()..];
            }
        }
    }
    match open {
        Some(name) => values.push((name, rest)),
        None if !rest.is_empty() => return None,
        None => {}
    }
    Some(values)
}

/// `text` in the interface language.
#[must_use]
pub(crate) fn localize(lang: ResolvedLang, text: &str) -> Cow<'_, str> {
    localize_nested(lang, text, 0)
}

fn localize_nested(lang: ResolvedLang, text: &str, depth: usize) -> Cow<'_, str> {
    if lang == ResolvedLang::En || depth == MAX_DEPTH {
        return Cow::Borrowed(text);
    }
    let Some((entry, values)) = ENTRIES
        .iter()
        .find_map(|entry| Some((entry, capture(&entry.en, text)?)))
    else {
        return localize_joined(lang, text, depth);
    };
    let mut out = String::with_capacity(text.len() + 16);
    let mut unnamed = values.iter().filter(|(name, _)| name.is_empty());
    for part in &entry.tr {
        match part {
            Part::Text(t) => out.push_str(t),
            Part::Slot(name) => {
                let value = if name.is_empty() {
                    unnamed.next()
                } else if let Ok(index) = name.parse::<usize>() {
                    values.get(index)
                } else {
                    values.iter().find(|(n, _)| n == name)
                };
                let value = value.map_or("", |(_, v)| *v);
                if NESTED.contains(name) {
                    out.push_str(&localize_nested(lang, value, depth + 1));
                } else {
                    out.push_str(value);
                }
            }
        }
    }
    Cow::Owned(out)
}

/// `context: detail`, where either side may have an entry.
fn localize_joined(lang: ResolvedLang, text: &str, depth: usize) -> Cow<'_, str> {
    let Some((context, detail)) = text.split_once(": ") else {
        return Cow::Borrowed(text);
    };
    let (detail, end) = match detail.strip_suffix('.') {
        Some(short) if matches!(localize_nested(lang, detail, depth + 1), Cow::Borrowed(_)) => {
            (short, ".")
        }
        _ => (detail, ""),
    };
    let context = localize_nested(lang, context, depth + 1);
    let detail = localize_nested(lang, detail, depth + 1);
    if matches!((&context, &detail), (Cow::Borrowed(_), Cow::Borrowed(_))) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(format!("{context}: {detail}{end}"))
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
