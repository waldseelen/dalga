//! Tests for manual YouTube captions (live-shape fixtures, language priority, ASR filtering,
//! timeout isolation) and `segmentMap` plausibility + copy-on-shift retiming + interludes.

use serde_json::json;
use ytm_core::lyrics::captions::{
    default_caption_language, fetch_captions_from_player, manual_caption_tracks_for_ui, parse_json3,
};
use ytm_core::lyrics::http::{HttpReply, LyricsHttpError, MockLyricsTransport};
use ytm_core::lyrics::segment_map::{
    MAX_SEGMENT_SHIFT_MS, Segment, SegmentMap, parse_segment_map_for_video, prepare_for_display,
};
use ytm_core::{
    LineKind, LyricsPayload, LyricsProvider, RichLine, RichLyrics, TimedLyricLine, TimedWord,
};

fn ok(body: &str) -> Result<HttpReply, LyricsHttpError> {
    Ok(HttpReply {
        status: 200,
        body: body.to_string(),
    })
}

#[tokio::test]
async fn live_shape_manual_captions_prefer_original_then_ui_language() {
    let player: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/player_captions_live_shape.json"
    ))
    .expect("player fixture");
    let json3 = include_str!("../../../tests/fixtures/captions_manual_live_shape.json3");

    assert_eq!(default_caption_language(&player).as_deref(), Some("en"));
    let tracks = manual_caption_tracks_for_ui(&player, "tr");
    let langs: Vec<&str> = tracks.iter().map(|t| t.language.as_str()).collect();
    assert_eq!(
        langs,
        vec!["en", "tr", "de-DE"],
        "ASR excluded; original (en) before UI (tr)"
    );

    // Base-language match: when original is absent, UI `de` matches `de-DE`.
    let no_orig = json!({"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[
        {"baseUrl":"https://www.youtube.com/api/timedtext?v=x&lang=fr","name":{"runs":[{"text":"French"}]},"vssId":".fr","languageCode":"fr"},
        {"baseUrl":"https://www.youtube.com/api/timedtext?v=x&lang=de-DE","name":{"runs":[{"text":"German"}]},"vssId":".de-DE","languageCode":"de-DE"}
    ]}}});
    let ui_de = manual_caption_tracks_for_ui(&no_orig, "de");
    assert_eq!(ui_de[0].language, "de-DE");

    // Fetch hits the original-language URL forced to fmt=json3.
    let http = MockLyricsTransport::new(vec![ok(json3)]);
    let payload = fetch_captions_from_player(&player, &http, "tr")
        .await
        .expect("ok")
        .expect("found");
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains("lang=en") && calls[0].contains("fmt=json3"));
    let LyricsPayload::Rich(rich) = payload else {
        panic!("expected rich captions");
    };
    assert_eq!(rich.source_provider, Some(LyricsProvider::YouTubeCaptions));
    assert!(
        rich.lines
            .iter()
            .any(|l| l.text == "First line of the song")
    );
}

#[tokio::test]
async fn only_asr_and_no_captions_make_zero_timedtext_requests() {
    let only_asr = json!({"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[
        {"baseUrl":"https://www.youtube.com/api/timedtext?v=x&lang=en&kind=asr","name":{"runs":[{"text":"English (auto-generated)"}]},"vssId":"a.en","languageCode":"en","kind":"asr"}
    ]}}});
    let http = MockLyricsTransport::new(vec![]);
    assert!(
        fetch_captions_from_player(&only_asr, &http, "en")
            .await
            .expect("ok")
            .is_none()
    );
    assert!(http.calls().is_empty());

    let empty = json!({"playabilityStatus":{"status":"OK"}});
    assert!(
        fetch_captions_from_player(&empty, &http, "en")
            .await
            .expect("ok")
            .is_none()
    );
    assert!(http.calls().is_empty());
}

#[tokio::test]
async fn captions_timeout_surfaces_error() {
    let player: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/player_captions_live_shape.json"
    ))
    .expect("fixture");
    let http = MockLyricsTransport::new(vec![Err(LyricsHttpError::Timeout)]);
    let err = fetch_captions_from_player(&player, &http, "en")
        .await
        .expect_err("timeout should error");
    assert!(err.to_string().contains("timed out"), "{err}");
}

#[test]
fn live_shape_json3_trims_music_notes_and_bracketed_cues() {
    let raw = include_str!("../../../tests/fixtures/captions_manual_live_shape.json3");
    let parsed = parse_json3(raw).expect("parse");
    assert_eq!(parsed.lines[0].kind, LineKind::Interlude);
    assert_eq!(parsed.lines[1].text, "First line of the song");
    assert_eq!(parsed.lines[2].text, "Second line across two rows");
}

#[test]
fn segment_map_for_video_never_steals_another_tracks_map() {
    let raw: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/next_segment_map.json"
    ))
    .expect("fixture");
    assert!(parse_segment_map_for_video(&raw, "omv_vid_1").is_some());
    assert!(
        parse_segment_map_for_video(&raw, "atv_vid_1").is_none(),
        "playing the counterpart must not apply the OMV map"
    );
    assert!(parse_segment_map_for_video(&raw, "other_vid").is_none());
}

#[test]
fn segment_map_plausibility_rejects_broken_maps() {
    let good = SegmentMap {
        segments: vec![
            Segment {
                primary_start_ms: 0,
                counterpart_start_ms: 0,
                duration_ms: 1_000,
            },
            Segment {
                primary_start_ms: 13_000,
                counterpart_start_ms: 1_000,
                duration_ms: 200_000,
            },
        ],
    };
    assert!(good.is_plausible(Some(220_000)));
    assert!(!SegmentMap::default().is_plausible(None));
    assert!(
        !good.is_plausible(Some(5_000)),
        "primary start past track duration is implausible"
    );
    let huge_shift = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: MAX_SEGMENT_SHIFT_MS + 1,
            counterpart_start_ms: 0,
            duration_ms: 1_000,
        }],
    };
    assert!(!huge_shift.is_plausible(None));
    let backwards = SegmentMap {
        segments: vec![
            Segment {
                primary_start_ms: 20_000,
                counterpart_start_ms: 0,
                duration_ms: 1_000,
            },
            Segment {
                primary_start_ms: 10_000,
                counterpart_start_ms: 10_000,
                duration_ms: 1_000,
            },
        ],
    };
    assert!(!backwards.is_plausible(None));
}

#[test]
fn prepare_for_display_retimes_copy_injects_interludes_and_ignores_implausible_map() {
    let map = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: 12_000,
            counterpart_start_ms: 0,
            duration_ms: 180_000,
        }],
    };
    let original = LyricsPayload::Rich(RichLyrics {
        lines: vec![
            RichLine::new(2_000, 4_000, "first"),
            RichLine::new(15_000, 17_000, "second"),
        ],
        is_instrumental: false,
        source_provider: Some(LyricsProvider::YouTubeMusic),
    });
    let snapshot = original.clone();

    let shifted = prepare_for_display(&original, Some(&map), Some(200_000), true);
    assert_eq!(original, snapshot, "original payload is never mutated");
    let LyricsPayload::Rich(r) = shifted else {
        panic!("expected rich");
    };
    assert_eq!(r.lines[0].kind, LineKind::Interlude, "intro > 5s inserted");
    assert_eq!(r.lines[1].start_ms, 14_000, "2s + 12s shift");
    assert_eq!(
        r.lines[2].kind,
        LineKind::Interlude,
        "mid gap > 5s inserted"
    );
    assert_eq!(r.lines[3].start_ms, 27_000, "15s + 12s shift");

    // Captions/local (`apply_segment_map = false`) keep original times but still get interludes.
    let unshifted = prepare_for_display(&original, Some(&map), Some(200_000), false);
    let LyricsPayload::Rich(u) = unshifted else {
        panic!("expected rich");
    };
    assert_eq!(u.lines[0].start_ms, 2_000);

    // Implausible map leaves timing unchanged.
    let bad = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: MAX_SEGMENT_SHIFT_MS + 5_000,
            counterpart_start_ms: 0,
            duration_ms: 1_000,
        }],
    };
    let fallback = prepare_for_display(&original, Some(&bad), Some(200_000), true);
    let LyricsPayload::Rich(f) = fallback else {
        panic!("expected rich");
    };
    assert_eq!(f.lines[0].start_ms, 2_000);

    // Legacy Synced payload upgrades on copy when shifted or interludes exist.
    let synced = LyricsPayload::Synced(vec![TimedLyricLine {
        start_ms: 1_000,
        end_ms: 3_000,
        text: "hello".into(),
    }]);
    let synced_out = prepare_for_display(&synced, Some(&map), None, true);
    assert!(
        matches!(synced_out, LyricsPayload::Rich(ref r) if r.lines.iter().any(|l| l.text == "hello" && l.start_ms == 13_000))
    );
}

#[test]
fn caption_url_validator_rejects_smuggling_userinfo_and_ports() {
    use ytm_core::lyrics::captions::json3_url;
    assert!(json3_url("https://www.youtube.com/api/timedtext?v=abc&fmt=srv3").is_some());
    assert!(json3_url("https://evil.com\\@www.youtube.com/api/timedtext?v=abc").is_none());
    assert!(json3_url("https://user:pass@www.youtube.com/api/timedtext?v=abc").is_none());
    assert!(json3_url("https://www.youtube.com:8443/api/timedtext?v=abc").is_none());
    assert!(json3_url("http://www.youtube.com/api/timedtext?v=abc").is_none());
}

#[test]
fn parse_segment_map_rejects_corrupt_unsorted_and_oversized_raw_arrays() {
    use ytm_core::lyrics::parse_segment_map;
    let corrupt = json!({"segmentMap":{"segment":[
        {"primaryVideoStartTimeMilliseconds":"0","counterpartVideoStartTimeMilliseconds":"0"},
        {"bad":"entry"}
    ]}});
    assert!(parse_segment_map(&corrupt).is_none());
    let unsorted = json!({"segmentMap":{"segment":[
        {"primaryVideoStartTimeMilliseconds":"10000","counterpartVideoStartTimeMilliseconds":"5000"},
        {"primaryVideoStartTimeMilliseconds":"0","counterpartVideoStartTimeMilliseconds":"0"}
    ]}});
    assert!(parse_segment_map(&unsorted).is_none());
    let too_many: Vec<_> = (0..260u64)
        .map(|i| json!({"primaryVideoStartTimeMilliseconds": i * 1000, "counterpartVideoStartTimeMilliseconds": i * 1000}))
        .collect();
    assert!(parse_segment_map(&json!({"segmentMap":{"segment": too_many}})).is_none());
}

#[test]
fn a_part_cut_from_the_video_keeps_line_times_in_order_and_drops_its_lines() {
    // The video leaves out seconds 30 to 40 of the album version.
    let segment = |primary_start_ms, counterpart_start_ms, duration_ms| Segment {
        primary_start_ms,
        counterpart_start_ms,
        duration_ms,
    };
    let map = SegmentMap {
        segments: vec![segment(0, 0, 30_000), segment(30_000, 40_000, 90_000)],
    };
    let raw = LyricsPayload::Synced(vec![
        TimedLyricLine {
            start_ms: 27_000,
            end_ms: 29_000,
            text: "before the cut".into(),
        },
        TimedLyricLine {
            start_ms: 38_000,
            end_ms: 40_000,
            text: "cut out".into(),
        },
        TimedLyricLine {
            start_ms: 40_000,
            end_ms: 43_000,
            text: "after the cut".into(),
        },
    ]);
    let LyricsPayload::Rich(shown) = prepare_for_display(&raw, Some(&map), Some(120_000), true)
    else {
        panic!("a shifted payload is rich");
    };
    let time = |text: &str| {
        let line = shown.lines.iter().find(|l| l.text == text);
        line.map(|l| (l.start_ms, l.end_ms))
    };
    assert_eq!(time("before the cut"), Some((27_000, 29_000)));
    assert_eq!(time("cut out"), None);
    assert_eq!(time("after the cut"), Some((30_000, 33_000)));
    assert!(
        shown
            .lines
            .windows(2)
            .all(|w| w[0].start_ms <= w[1].start_ms)
    );
}

#[test]
fn a_line_cut_from_the_video_does_not_split_a_silence() {
    let segment = |primary_start_ms, counterpart_start_ms, duration_ms| Segment {
        primary_start_ms,
        counterpart_start_ms,
        duration_ms,
    };
    let map = SegmentMap {
        segments: vec![segment(0, 0, 30_000), segment(30_000, 40_000, 90_000)],
    };
    let line = |start_ms, end_ms, text: &str| RichLine {
        words: vec![TimedWord {
            start_ms,
            end_ms,
            text: text.into(),
        }],
        ..RichLine::new(start_ms, end_ms, text.to_string())
    };
    let raw = LyricsPayload::Rich(RichLyrics {
        lines: vec![
            line(25_000, 26_000, "before"),
            line(34_000, 35_000, "cut out"),
            line(44_000, 46_000, "after"),
        ],
        is_instrumental: false,
        source_provider: None,
    });
    let LyricsPayload::Rich(shown) = prepare_for_display(&raw, Some(&map), Some(120_000), true)
    else {
        panic!("a rich payload stays rich");
    };
    assert!(
        shown
            .lines
            .iter()
            .any(|l| l.kind == LineKind::Interlude && l.start_ms == 26_000 && l.end_ms == 34_000),
        "{:?}",
        shown.lines
    );
}
