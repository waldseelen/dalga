//! Allocation-free ASCII case-insensitive text helpers for per-frame filters and sorts.

use std::cmp::Ordering;

/// Whether `haystack` contains `needle`, ignoring ASCII case.
#[must_use]
pub(crate) fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let (hay, needle) = (haystack.as_bytes(), needle.as_bytes());
    let Some((first, rest)) = needle.split_first() else {
        return true;
    };
    if hay.len() < needle.len() {
        return false;
    }
    let (lower, upper) = (first.to_ascii_lowercase(), first.to_ascii_uppercase());
    (0..=hay.len() - needle.len()).any(|i| {
        (hay[i] == lower || hay[i] == upper)
            && hay[i + 1..i + needle.len()].eq_ignore_ascii_case(rest)
    })
}

/// Same order as comparing both strings after `to_ascii_lowercase`.
#[must_use]
pub(crate) fn cmp_ignore_ascii_case(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 9] = [
        "",
        "a",
        "Ab",
        "aB",
        "abc",
        "Zebra",
        "İstanbul",
        "çay",
        "Track 10",
    ];

    #[test]
    fn matches_the_lowercase_versions_they_replace() {
        for a in WORDS {
            for b in WORDS {
                let (la, lb) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
                assert_eq!(
                    contains_ignore_ascii_case(a, b),
                    la.contains(&lb),
                    "{a:?} {b:?}"
                );
                assert_eq!(cmp_ignore_ascii_case(a, b), la.cmp(&lb), "{a:?} {b:?}");
            }
        }
        assert!(contains_ignore_ascii_case("The Midnight Harbor", "NIGHT h"));
        assert!(!contains_ignore_ascii_case("night", "nightfall"));
    }
}
