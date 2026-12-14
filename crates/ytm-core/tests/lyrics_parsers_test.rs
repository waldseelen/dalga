//! Table-driven parser tests: LRC, Enhanced LRC, TTML and YouTube `json3` captions, including
//! normalization (all-caps, music notes) and malformed / hostile input.

use ytm_core::lyrics::captions::{json3_url, manual_caption_tracks, parse_json3};
use ytm_core::lyrics::lrc::{parse_clock, parse_lrc};
use ytm_core::lyrics::normalize::{
    LyricsParseError, MAX_INPUT_BYTES, MAX_LINES, clean_text, sanitize,
};
use ytm_core::lyrics::ttml::{parse_ttml, parse_ttml_time};
use ytm_core::{LineKind, RichLine, RichLyrics};

const LRC: &str = include_str!("../../../tests/fixtures/lyrics_sample.lrc");
const ENHANCED: &str = include_str!("../../../tests/fixtures/lyrics_sample_enhanced.lrc");
const TTML: &str = include_str!("../../../tests/fixtures/lyrics_sample.ttml");
const CAPS_OK: &str = include_str!("../../../tests/fixtures/captions_manual.json3");
const CAPS_ASR: &str = include_str!("../../../tests/fixtures/captions_asr.json3");
const PLAYER: &str = include_str!("../../../tests/fixtures/player_captions.json");

fn texts(l: &RichLyrics) -> Vec<&str> {
    l.lines.iter().map(|l| l.text.as_str()).collect()
}

#[test]
fn clock_stamps_table() {
    let cases: &[(&str, Option<u64>)] = &[
        ("00:12.50", Some(12_500)),
        ("1:02", Some(62_000)),
        ("01:23.4", Some(83_400)),
        ("01:23.456", Some(83_456)),
        ("01:23.4567", Some(83_456)),
        ("01:23:45", Some(83_450)), // legacy mm:ss:xx
        ("1:02:03.5", Some(3_723_500)),
        ("99:99:99", Some(99 * 60_000 + 99_000 + 990)),
        ("ar:Artist", None),
        ("", None),
        ("12", None),
        ("aa:bb", None),
        ("00:-5", None),
        ("00:05.", None),
        ("99999:00", None),
    ];
    for (input, want) in cases {
        assert_eq!(parse_clock(input), *want, "{input:?}");
    }
}

#[test]
fn lrc_fixture_parses_sorts_repeats_and_skips_malformed_lines() {
    let lyrics = parse_lrc(LRC, Some(100_000)).expect("parses");
    let timed: Vec<(u64, &str)> = lyrics
        .lines
        .iter()
        .map(|l| (l.start_ms, l.text.as_str()))
        .collect();
    assert_eq!(
        timed,
        vec![
            (12_500, "Lights drift across the bay"),
            (16_800, "Static fades before the dawn"),
            (21_000, ""),
            (25_200, "Every signal finds its wave"),
            (30_000, "Hum along"),
            (65_200, "Every signal finds its wave"),
        ]
    );
    assert_eq!(
        lyrics.lines[2].kind,
        LineKind::Interlude,
        "empty text is a break"
    );
    assert_eq!(lyrics.lines[0].end_ms, 16_800, "end = next start");
    assert_eq!(
        lyrics.lines[5].end_ms, 100_000,
        "last line ends at the duration"
    );
    assert!(
        lyrics
            .lines
            .windows(2)
            .all(|w| w[0].start_ms <= w[1].start_ms)
    );
}

#[test]
fn lrc_offset_tag_and_missing_timestamps() {
    let shifted = parse_lrc("[offset:500]\n[00:10.00]late line\n", None).expect("parses");
    assert_eq!(
        shifted.lines[0].start_ms, 9_500,
        "positive offset shows lyrics earlier"
    );
    assert_eq!(
        parse_lrc("just words\nno stamps", None),
        Err(LyricsParseError::NoTimedLines)
    );
    assert_eq!(parse_lrc("", None), Err(LyricsParseError::NoTimedLines));
    let last = parse_lrc("[00:01.00]solo", None).expect("parses");
    assert_eq!(last.lines[0].end_ms, 6_000, "default last-line length");
}

#[test]
fn lrc_out_of_order_and_overlapping_input_is_made_monotonic() {
    let l = parse_lrc(
        "[00:20.00]c\n[00:05.00]a\n[00:10.00]b\n[00:10.00]b2\n",
        None,
    )
    .expect("parses");
    assert_eq!(texts(&l), vec!["a", "b", "b2", "c"]);
    for w in l.lines.windows(2) {
        assert!(
            w[0].end_ms <= w[1].start_ms || w[0].start_ms == w[1].start_ms,
            "{w:?}"
        );
        assert!(w[0].end_ms >= w[0].start_ms);
    }
}

#[test]
fn enhanced_lrc_yields_word_timing() {
    let l = parse_lrc(ENHANCED, None).expect("parses");
    assert_eq!(l.lines.len(), 2);
    let first = &l.lines[0];
    assert_eq!(first.text, "Lights drift across the bay");
    let words: Vec<(u64, u64, &str)> = first
        .words
        .iter()
        .map(|w| (w.start_ms, w.end_ms, w.text.as_str()))
        .collect();
    assert_eq!(words[0], (10_000, 10_600, "Lights "));
    assert_eq!(words[4], (12_300, 14_000, "bay"));
    assert!(l.has_word_timing());
}

#[test]
fn text_cleanup_table() {
    let cases: &[(&str, &str)] = &[
        ("  \u{266A} hello \u{266B} ", "hello"),
        ("\u{266A}\u{266A}", ""),
        ("[Music]", ""),
        ("[Chorus]", ""),
        ("(ooh) la la", "(ooh) la la"),
        ("a\u{0}b\u{7}c", "abc"),
        ("\u{202E}reversed\u{202C}", "reversed"),
        ("tab\there", "tab here"),
        (
            "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
            "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
        ),
        (
            "\u{6771}\u{4EAC}\u{306E}\u{591C}",
            "\u{6771}\u{4EAC}\u{306E}\u{591C}",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(clean_text(input), *want, "{input:?}");
    }
    assert_eq!(clean_text(&"x".repeat(5_000)).chars().count(), 400);
}

#[test]
fn all_caps_documents_are_sentence_cased_but_mixed_ones_are_left_alone() {
    let shouted = parse_lrc("[00:01.00]I LOVE THE SEA\n[00:05.00]WE'LL SAIL TONIGHT. I'M READY\n[00:09.00]OH OH OH OH\n", None).expect("parses");
    assert_eq!(
        texts(&shouted),
        vec![
            "I love the sea",
            "We'll sail tonight. I'm ready",
            "Oh oh oh oh"
        ]
    );
    let mixed = parse_lrc(
        "[00:01.00]I LOVE THE SEA\n[00:05.00]we sail tonight\n[00:09.00]Home again\n",
        None,
    )
    .expect("parses");
    assert_eq!(texts(&mixed)[0], "I LOVE THE SEA");
    let turkish = parse_lrc(
        "[00:01.00]ISIK VE G\u{00D6}LGE\n[00:05.00]\u{0130}ST\u{0130}KLAL MAR\u{015E}I\n",
        None,
    )
    .expect("parses");
    assert_eq!(
        texts(&turkish)[0],
        "ISIK VE G\u{00D6}LGE",
        "dotted/dotless I is ambiguous, skip"
    );
}

#[test]
fn ttml_fixture_words_entities_and_time_forms() {
    let l = parse_ttml(TTML).expect("parses");
    assert_eq!(l.lines.len(), 3, "line without any timing is dropped");
    let first = &l.lines[0];
    assert_eq!(first.text, "Lights drift away & home");
    assert_eq!(first.words.len(), 3);
    assert_eq!(
        (first.words[1].start_ms, first.words[1].end_ms),
        (11_200, 12_500)
    );
    assert_eq!(
        first.words[0].text, "Lights ",
        "inter-span space stays with the word"
    );
    assert_eq!((l.lines[1].start_ms, l.lines[1].end_ms), (14_500, 18_000));
    assert_eq!(l.lines[2].start_ms, 20_000);
    assert!(l.lines[2].end_ms > 20_000);
    let cases: &[(&str, Option<u64>)] = &[
        ("00:00:01.500", Some(1_500)),
        ("01:02.5", Some(62_500)),
        ("1.5s", Some(1_500)),
        ("1500ms", Some(1_500)),
        ("2m", Some(120_000)),
        ("10f", None),
        ("abc", None),
        ("", None),
        ("-3s", None),
        ("9999999h", None),
    ];
    for (input, want) in cases {
        assert_eq!(parse_ttml_time(input), *want, "{input:?}");
    }
}

#[test]
fn ttml_rejects_hostile_or_broken_documents_without_panicking() {
    let unclosed = parse_ttml("<tt><body><p begin=\"0s\">x</p>").expect("p closed, wrappers not");
    assert_eq!(unclosed.lines.len(), 1);
    assert!(matches!(
        parse_ttml("<tt><p begin=\"0s\" end=\"1s\">x"),
        Err(LyricsParseError::NoTimedLines)
    ));
    assert!(matches!(
        parse_ttml("<tt><!-- never closed"),
        Err(LyricsParseError::Malformed(_))
    ));
    assert!(matches!(
        parse_ttml("<tt <p"),
        Err(LyricsParseError::Malformed(_))
    ));
    assert!(matches!(
        parse_ttml(&"x".repeat(MAX_INPUT_BYTES + 1)),
        Err(LyricsParseError::TooLarge(_))
    ));
    let deep = "<a>".repeat(200);
    assert!(matches!(
        parse_ttml(&deep),
        Err(LyricsParseError::TooLarge(_))
    ));
    let many = "<p begin=\"1s\" end=\"2s\">x</p>".repeat(10_000);
    let l = parse_ttml(&many).expect("bounded");
    assert!(l.lines.len() <= MAX_LINES);
    let ents = parse_ttml("<p begin=\"1s\" end=\"2s\">a &#x41; &#66; &bogus; &amp;amp; &#xZZ;</p>")
        .expect("entities");
    assert_eq!(l.lines[0].text, "x");
    assert_eq!(ents.lines[0].text, "a A B &bogus; &amp; &#xZZ;");
}

#[test]
fn json3_manual_captions_parse_and_auto_generated_ones_are_refused() {
    let l = parse_json3(CAPS_OK).expect("manual captions");
    assert_eq!(
        texts(&l),
        vec!["Lights drift away", "", "Static fades"],
        "{l:?}"
    );
    assert_eq!(l.lines[0].words.len(), 3);
    assert_eq!(l.lines[0].words[1].start_ms, 11_200);
    assert_eq!(
        l.lines[1].kind,
        LineKind::Interlude,
        "[Music] cue is a break"
    );
    assert_eq!(parse_json3(CAPS_ASR), Err(LyricsParseError::AutoGenerated));
    assert!(matches!(
        parse_json3("not json"),
        Err(LyricsParseError::Malformed(_))
    ));
    assert!(matches!(
        parse_json3("{}"),
        Err(LyricsParseError::Malformed(_))
    ));
    assert_eq!(
        parse_json3(r#"{"events":[]}"#),
        Err(LyricsParseError::NoTimedLines)
    );
}

#[test]
fn caption_track_selection_skips_asr_and_foreign_hosts() {
    let player: serde_json::Value = serde_json::from_str(PLAYER).expect("fixture");
    let tracks = manual_caption_tracks(&player, &["en"]);
    let langs: Vec<&str> = tracks.iter().map(|t| t.language.as_str()).collect();
    assert_eq!(
        langs,
        vec!["en", "tr", "de"],
        "asr dropped, preferred language first"
    );
    assert_eq!(tracks[0].name, "English");
    let url = json3_url(&tracks[0].base_url).expect("youtube host");
    assert_eq!(
        url,
        "https://www.youtube.com/api/timedtext?v=d_vid_1&lang=en&fmt=json3"
    );
    assert!(
        json3_url(&tracks[2].base_url).is_none(),
        "foreign host refused"
    );
    for bad in [
        "http://www.youtube.com/a?x=1",
        "https://youtube.com.evil.com/a",
        "https://user@www.youtube.com/a",
        "ftp://x",
    ] {
        assert!(json3_url(bad).is_none(), "{bad}");
    }
}

#[test]
fn sanitize_repairs_hostile_timing() {
    let hostile = RichLyrics {
        lines: vec![
            RichLine::new(5_000, 1_000, "backwards end"),
            RichLine::new(u64::MAX, u64::MAX, "absurd"),
            RichLine::new(2_000, 9_000_000, "overlaps everything"),
            RichLine::new(3_000, 3_500, "\u{266A}"),
        ],
        ..RichLyrics::default()
    };
    let clean = sanitize(hostile);
    assert_eq!(clean.lines.len(), 3, "absurd timestamp dropped");
    assert_eq!(clean.lines[0].text, "overlaps everything");
    assert_eq!(clean.lines[0].end_ms, 3_000, "cut at next start");
    assert_eq!(clean.lines[1].kind, LineKind::Interlude);
    assert!(clean.lines[2].end_ms >= clean.lines[2].start_ms);
}
