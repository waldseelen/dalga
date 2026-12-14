//! Offset maths, active-line lookup, interlude injection and `segmentMap` retiming.

use ytm_core::lyrics::timeline::{
    OFFSET_STEPS_MS, active_line_index, active_word_index, countdown_secs, lyric_position_ms,
    ms_until_change, step_offset, word_progress,
};
use ytm_core::{
    INTERLUDE_MIN_GAP_MS, LineKind, RichLine, SegmentMap, TimedWord, insert_interludes,
    parse_segment_map, retime_to_segment_map,
};

fn line(start: u64, end: u64, text: &str) -> RichLine {
    RichLine::new(start, end, text)
}

#[test]
fn offset_maths_never_underflows_and_clamps() {
    assert_eq!(lyric_position_ms(10_000, 0), 10_000);
    assert_eq!(
        lyric_position_ms(10_000, 500),
        9_500,
        "positive delays the lyrics"
    );
    assert_eq!(lyric_position_ms(10_000, -500), 10_500);
    assert_eq!(lyric_position_ms(100, 5_000), 0);
    assert_eq!(lyric_position_ms(u64::MAX, -1), u64::MAX);
    assert_eq!(OFFSET_STEPS_MS, [-500, -100, 100, 500]);
    assert_eq!(step_offset(0, 500, 60_000), 500);
    assert_eq!(step_offset(59_900, 500, 60_000), 60_000);
    assert_eq!(step_offset(-59_900, -500, 60_000), -60_000);
    assert_eq!(step_offset(i64::MAX, 500, 60_000), 60_000);
}

#[test]
fn active_line_lookup_handles_before_between_after_and_empty() {
    let lines = vec![
        line(1_000, 2_000, "a"),
        line(3_000, 4_000, "b"),
        line(3_000, 5_000, "b2"),
    ];
    assert_eq!(active_line_index(&lines, 0), None);
    assert_eq!(active_line_index(&lines, 999), None);
    assert_eq!(active_line_index(&lines, 1_000), Some(0));
    assert_eq!(
        active_line_index(&lines, 2_500),
        Some(0),
        "stays until the next line starts"
    );
    assert_eq!(
        active_line_index(&lines, 3_000),
        Some(2),
        "equal starts: last wins"
    );
    assert_eq!(active_line_index(&lines, u64::MAX), Some(2));
    assert_eq!(active_line_index(&[], 5), None);
}

#[test]
fn word_lookup_progress_and_change_scheduling() {
    let words = vec![
        TimedWord {
            start_ms: 1_000,
            end_ms: 1_500,
            text: "a ".into(),
        },
        TimedWord {
            start_ms: 1_500,
            end_ms: 2_500,
            text: "b".into(),
        },
    ];
    assert_eq!(active_word_index(&words, 999), None);
    assert_eq!(active_word_index(&words, 1_600), Some(1));
    assert!((word_progress(&words, 1, 2_000) - 0.5).abs() < 1e-6);
    assert_eq!(word_progress(&words, 0, 9_999), 1.0);
    assert_eq!(word_progress(&words, 7, 0), 0.0);
    let mut l = line(1_000, 3_000, "a b");
    l.words = words;
    let lines = vec![l, line(4_000, 5_000, "next")];
    assert_eq!(ms_until_change(&lines, 1_100), Some(400), "next word");
    assert_eq!(ms_until_change(&lines, 2_600), Some(1_400), "next line");
    assert_eq!(
        ms_until_change(&lines, 4_100),
        None,
        "nothing scheduled after the last start"
    );
    assert_eq!(countdown_secs(1_000, 4_001), 4);
    assert_eq!(countdown_secs(5_000, 4_000), 0);
}

#[test]
fn gaps_longer_than_five_seconds_get_one_interlude_row_boundaries_exact() {
    assert_eq!(INTERLUDE_MIN_GAP_MS, 5_000);
    // Words end exactly where the gap starts, so the measured gap is exact.
    let mk = |start: u64, end: u64, t: &str| {
        let mut l = line(start, end, t);
        l.words = vec![TimedWord {
            start_ms: start,
            end_ms: end,
            text: t.into(),
        }];
        l
    };
    for (next_start, expect_gap) in [
        (8_000, false),
        (8_001, false),
        (14_999, false),
        (15_000, false),
        (15_001, true),
        (60_000, true),
    ] {
        let lines = vec![
            mk(1_000, 10_000, "a"),
            mk(next_start, next_start + 1_000, "b"),
        ];
        // Break at exactly `10_000`: gap == next_start - 10_000.
        let out = insert_interludes(&lines, None);
        let inter: Vec<_> = out
            .iter()
            .filter(|l| l.kind == LineKind::Interlude)
            .collect();
        assert_eq!(
            inter.len(),
            usize::from(expect_gap),
            "next_start={next_start} -> {out:?}"
        );
        if expect_gap {
            assert_eq!((inter[0].start_ms, inter[0].end_ms), (10_000, next_start));
        }
    }
}

#[test]
fn intro_outro_and_explicit_breaks_coalesce_without_duplicate_rows() {
    let lines = vec![
        line(12_000, 15_000, "first"),
        line(20_000, 20_000, ""), // explicit LRC break marking where the vocals stopped
        line(40_000, 43_000, "second"),
    ];
    let out = insert_interludes(&lines, Some(80_000));
    let kinds: Vec<(LineKind, u64, u64)> =
        out.iter().map(|l| (l.kind, l.start_ms, l.end_ms)).collect();
    assert_eq!(
        kinds,
        vec![
            (LineKind::Interlude, 0, 12_000),
            (LineKind::Lyric, 12_000, 15_000),
            (LineKind::Interlude, 20_000, 40_000),
            (LineKind::Lyric, 40_000, 43_000),
            // No word timing: the vocals are estimated to end 600 ms + 85 ms/char after the start.
            (LineKind::Interlude, 41_110, 80_000),
        ],
        "one intro, one coalesced middle break, one outro"
    );
    // A short explicit break is dropped, not turned into an empty row.
    let short = insert_interludes(
        &[
            line(1_000, 2_000, "a"),
            line(2_500, 2_500, ""),
            line(3_000, 4_000, "b"),
        ],
        None,
    );
    assert!(short.iter().all(|l| l.kind == LineKind::Lyric), "{short:?}");
    assert!(insert_interludes(&[], Some(1_000_000)).is_empty());
}

#[test]
fn segment_map_parses_from_a_sanitized_next_response() {
    let raw: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/next_segment_map.json"
    ))
    .expect("fixture");
    let map = parse_segment_map(&raw).expect("segment map present");
    assert_eq!(map.segments.len(), 2);
    assert_eq!(map.segments[1].primary_start_ms, 13_000);
    assert_eq!(map.segments[1].counterpart_start_ms, 1_000);
    assert!(parse_segment_map(&serde_json::json!({"a": {"segmentMap": {}}})).is_none());
    assert!(parse_segment_map(&serde_json::json!({})).is_none());
    let wn = ytm_core::parser::parse_watch_next(&raw).expect("watch next");
    assert_eq!(wn.lyrics_browse_id.as_deref(), Some("MPLYt_sanitized"));
    assert_eq!(wn.segment_map, Some(map));
}

#[test]
fn retiming_is_copy_on_shift_and_applies_the_right_delta_per_segment() {
    let map = SegmentMap {
        segments: vec![
            ytm_core::Segment {
                primary_start_ms: 0,
                counterpart_start_ms: 0,
                duration_ms: 1_000,
            },
            ytm_core::Segment {
                primary_start_ms: 13_000,
                counterpart_start_ms: 1_000,
                duration_ms: 200_000,
            },
        ],
    };
    assert_eq!(map.to_primary(0), 0);
    assert_eq!(map.to_primary(999), 999);
    assert_eq!(map.to_primary(1_000), 13_000);
    assert_eq!(map.to_primary(5_000), 17_000);
    assert_eq!(
        map.to_primary(500_000),
        512_000,
        "past the last segment keeps its delta"
    );

    let mut a = line(2_000, 4_000, "a");
    a.words = vec![TimedWord {
        start_ms: 2_000,
        end_ms: 3_000,
        text: "a".into(),
    }];
    let original = vec![a, line(6_000, 7_000, "b")];
    let snapshot = original.clone();
    let shifted = retime_to_segment_map(&original, &map);
    assert_eq!(original, snapshot, "input is never mutated");
    assert_eq!((shifted[0].start_ms, shifted[0].end_ms), (14_000, 16_000));
    assert_eq!(
        (shifted[0].words[0].start_ms, shifted[0].words[0].end_ms),
        (14_000, 15_000)
    );
    assert_eq!(shifted[1].start_ms, 18_000);
    assert_eq!(shifted[1].text, "b");

    // Negative delta (primary starts earlier) saturates at zero instead of wrapping.
    let early = SegmentMap {
        segments: vec![ytm_core::Segment {
            primary_start_ms: 0,
            counterpart_start_ms: 4_000,
            duration_ms: 0,
        }],
    };
    assert_eq!(early.to_primary(1_000), 0);
    assert_eq!(
        SegmentMap::default().to_primary(7),
        7,
        "empty map is the identity"
    );
}
