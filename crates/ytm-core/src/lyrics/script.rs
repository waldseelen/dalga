//! Writing-system detection: decides whether a "Romanize" action makes sense and whether a line
//! should be right-aligned. Pure, table-driven on Unicode ranges (no dependency).

/// Coarse script classes that matter for romanization and layout direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Script {
    Latin,
    Cyrillic,
    Greek,
    Arabic,
    Hebrew,
    Devanagari,
    Thai,
    Han,
    Kana,
    Hangul,
    Other,
}

impl Script {
    /// Right-to-left scripts.
    #[must_use]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Arabic | Self::Hebrew)
    }
}

/// Script of one alphabetic character (`None` for digits, punctuation, spaces).
#[must_use]
pub fn script_of(c: char) -> Option<Script> {
    if !c.is_alphabetic() {
        return None;
    }
    Some(match c as u32 {
        0x0041..=0x024F | 0x1E00..=0x1EFF => Script::Latin,
        0x0370..=0x03FF | 0x1F00..=0x1FFF => Script::Greek,
        0x0400..=0x052F => Script::Cyrillic,
        0x0590..=0x05FF => Script::Hebrew,
        0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => Script::Arabic,
        0x0900..=0x097F => Script::Devanagari,
        0x0E00..=0x0E7F => Script::Thai,
        0x3040..=0x30FF => Script::Kana,
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => Script::Hangul,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF => Script::Han,
        _ => Script::Other,
    })
}

/// Most common non-Latin script when at least 40 % of the letters are non-Latin, else `None`.
#[must_use]
pub fn dominant_non_latin<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<Script> {
    let mut counts: Vec<(Script, usize)> = Vec::new();
    let (mut total, mut non_latin) = (0usize, 0usize);
    for c in lines.into_iter().flat_map(str::chars) {
        let Some(s) = script_of(c) else { continue };
        total += 1;
        if s != Script::Latin {
            non_latin += 1;
            match counts.iter_mut().find(|(k, _)| *k == s) {
                Some((_, n)) => *n += 1,
                None => counts.push((s, 1)),
            }
        }
    }
    if total == 0 || non_latin * 5 < total * 2 {
        return None;
    }
    counts.into_iter().max_by_key(|&(_, n)| n).map(|(s, _)| s)
}

/// First strong letter decides the direction of a line.
#[must_use]
pub fn is_rtl_line(line: &str) -> bool {
    line.chars().find_map(script_of).is_some_and(Script::is_rtl)
}
