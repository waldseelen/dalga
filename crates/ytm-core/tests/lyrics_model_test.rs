//! Contract tests for the rich lyrics model and backward compatibility with `lyrics_cache` rows
//! written before `schema v8` (only `Plain` / `Synced` existed).

use serde_json::Value;
use ytm_core::{LineKind, LyricsPayload, LyricsProvider, RichLine, RichLyrics, TimedWord};

const LEGACY_PLAIN: &str = include_str!("../../../tests/fixtures/lyrics_cache_v4_plain.json");
const LEGACY_SYNCED: &str = include_str!("../../../tests/fixtures/lyrics_cache_v4_synced.json");

#[test]
fn legacy_v4_rows_deserialize_and_serialize_back_unchanged() {
    for raw in [LEGACY_PLAIN, LEGACY_SYNCED] {
        let payload: LyricsPayload = serde_json::from_str(raw).expect("legacy row parses");
        let again = serde_json::to_value(&payload).expect("serializes");
        let original: Value = serde_json::from_str(raw).expect("fixture is json");
        assert_eq!(again, original, "enum wire shape must not change");
    }
    match serde_json::from_str::<LyricsPayload>(LEGACY_SYNCED).expect("synced") {
        LyricsPayload::Synced(lines) => {
            assert_eq!(lines.len(), 3);
            assert_eq!(lines[1].start_ms, 4100);
        }
        other => panic!("expected Synced, got {other:?}"),
    }
}

#[test]
fn rich_round_trips_with_word_timing_and_provider() {
    let rich = RichLyrics {
        lines: vec![RichLine {
            start_ms: 1000,
            end_ms: 3000,
            text: "hello world".into(),
            words: vec![
                TimedWord {
                    start_ms: 1000,
                    end_ms: 1800,
                    text: "hello ".into(),
                },
                TimedWord {
                    start_ms: 1800,
                    end_ms: 3000,
                    text: "world".into(),
                },
            ],
            kind: LineKind::Lyric,
        }],
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    };
    let json = serde_json::to_string(&LyricsPayload::Rich(rich.clone())).expect("serialize");
    let back: LyricsPayload = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, LyricsPayload::Rich(rich.clone()));
    assert!(rich.has_word_timing());
}

#[test]
fn rich_fields_added_later_default_when_missing() {
    let minimal: LyricsPayload = serde_json::from_str(r#"{"Rich":{}}"#).expect("empty rich");
    let LyricsPayload::Rich(rich) = minimal else {
        panic!("expected Rich");
    };
    assert!(rich.lines.is_empty() && !rich.is_instrumental && rich.source_provider.is_none());
    assert!(rich.is_empty());

    let line: RichLine =
        serde_json::from_str(r#"{"start_ms":1,"end_ms":2,"text":"x"}"#).expect("old line shape");
    assert!(line.words.is_empty());
    assert_eq!(line.kind, LineKind::Lyric);
}

#[test]
fn instrumental_marker_is_not_empty_and_provider_ids_round_trip() {
    let inst = RichLyrics::instrumental(LyricsProvider::Lrclib);
    assert!(inst.is_instrumental && !inst.is_empty());
    for p in LyricsProvider::ALL {
        assert_eq!(LyricsProvider::from_id(p.id()), Some(p));
    }
    assert_eq!(LyricsProvider::from_id("nope"), None);
    let ranks: Vec<u8> = LyricsProvider::ALL.iter().map(|p| p.rank()).collect();
    assert!(ranks.windows(2).all(|w| w[0] < w[1]), "ALL is lowest-first");
    assert!(LyricsProvider::LocalFile > LyricsProvider::Lrclib);
}
