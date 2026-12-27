use std::sync::mpsc;

use serde_json::json;
use ytm_core::lyrics::http::{HttpReply, LyricsHttpError, MockLyricsTransport};
use ytm_core::lyrics::lrclib::TrackQuery;
use ytm_core::lyrics::{LineKind, Segment, SegmentMap};
use ytm_core::{
    AuthCredentials, ClientConfig, InnerTubeClient, MockTransport, RichLine, RichLyrics,
};

use super::local::{
    LocalFileLookup, MAX_LOCAL_LYRICS_BYTES, parse_embedded_lyrics, read_local_lyrics,
    run_local_file_lookup,
};
use super::remote::{CaptionLookup, run_captions_lookup};
use super::state::{MAX_CACHED_TRACKS, MAX_SEGMENT_MAPS};
use super::*;

fn synced() -> LyricsPayload {
    LyricsPayload::Rich(RichLyrics {
        lines: vec![RichLine::new(0, 1_000, "la")],
        is_instrumental: false,
        source_provider: None,
    })
}

fn test_client(player_json: serde_json::Value) -> InnerTubeClient<MockTransport> {
    let mock = MockTransport::with_responses(vec![Ok(player_json)]);
    InnerTubeClient::new(
        mock,
        AuthCredentials {
            cookie: "SAPISID=test_sapisid".into(),
            user_agent: "Dalga-Test/1.0".into(),
            x_goog_authuser: None,
            x_goog_page_id: None,
            x_goog_visitor_id: None,
        },
        ClientConfig::default(),
    )
}

fn query() -> TrackQuery {
    TrackQuery {
        title: "Midnight Harbor".into(),
        artist: "Nora Solis".into(),
        album: Some("Tides".into()),
        duration_sec: Some(200),
        segmented: false,
    }
}

fn make_id3v24_uslt_mp3(lyrics: &str) -> Vec<u8> {
    // Minimal ID3v2.4 tag with a single UTF-8 USLT frame so lofty reads ItemKey::Lyrics.
    let mut frame_body = vec![3, b'e', b'n', b'g', 0]; // encoding=UTF-8, lang="eng", empty desc
    frame_body.extend_from_slice(lyrics.as_bytes());
    let synchsafe = |n: u32| {
        [
            ((n >> 21) & 0x7F) as u8,
            ((n >> 14) & 0x7F) as u8,
            ((n >> 7) & 0x7F) as u8,
            (n & 0x7F) as u8,
        ]
    };
    let mut tag = Vec::new();
    tag.extend_from_slice(b"USLT");
    tag.extend_from_slice(&synchsafe(frame_body.len() as u32));
    tag.extend_from_slice(&[0, 0]); // flags
    tag.extend_from_slice(&frame_body);
    let mut file = Vec::new();
    file.extend_from_slice(b"ID3\x04\x00\x00");
    file.extend_from_slice(&synchsafe(tag.len() as u32));
    file.extend_from_slice(&tag);
    // Three valid 417-byte MPEG-1 Layer III frames (128 kbps, 44.1 kHz) so lofty parses it.
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    for _ in 0..3 {
        file.extend_from_slice(&frame);
    }
    file
}

#[test]
fn only_a_strictly_better_payload_replaces_the_cached_one() {
    let plain = LyricsPayload::Plain("la".into());
    assert!(is_upgrade(None, &plain));
    assert!(is_upgrade(Some(&plain), &synced()));
    assert!(!is_upgrade(Some(&synced()), &plain));
    assert!(!is_upgrade(Some(&synced()), &synced()));
}

#[test]
fn cache_keeps_synced_lyrics_when_a_plain_payload_arrives_later() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = SqliteStore::open(&dir.path().join("t.sqlite"), None).expect("store");
    save_if_better(&store, "vid", None, &synced());
    save_if_better(
        &store,
        "vid",
        Some("MPLY"),
        &LyricsPayload::Plain("la".into()),
    );
    assert_eq!(
        store.load_cached_lyrics("vid").expect("load"),
        Some(synced())
    );
}

#[test]
fn untagged_payloads_count_as_youtube_music() {
    assert_eq!(provider_of(&synced()), LyricsProvider::YouTubeMusic);
    assert_eq!(
        provider_of(&LyricsPayload::Plain("x".into())),
        LyricsProvider::YouTubeMusic
    );
}

#[test]
fn local_file_is_read_by_video_id_and_tagged_as_local() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(
        dir.path().join("abcDEF12345.lrc"),
        "[00:01.00]first\n[00:03.50]second\n",
    )
    .expect("write");
    let payload = read_local_lyrics(dir.path(), "abcDEF12345", Some(10_000))
        .expect("read")
        .expect("found");
    let LyricsPayload::Rich(rich) = payload else {
        panic!("local lyrics must be rich");
    };
    assert_eq!(rich.source_provider, Some(LyricsProvider::LocalFile));
    assert_eq!(rich.lines.len(), 2);
    assert_eq!(rich.lines[1].start_ms, 3_500);
}

#[test]
fn missing_file_is_none_and_unsafe_ids_never_touch_the_disk() {
    let dir = tempfile::tempdir().expect("tmp");
    assert_eq!(read_local_lyrics(dir.path(), "abcDEF12345", None), Ok(None));
    std::fs::write(dir.path().join("secret.lrc"), "[00:01.00]x\n").expect("write");
    assert_eq!(read_local_lyrics(dir.path(), "../secret", None), Ok(None));
    assert_eq!(read_local_lyrics(dir.path(), "secret", None), Ok(None));
}

#[test]
fn oversized_or_malformed_files_are_errors_not_silence() {
    let dir = tempfile::tempdir().expect("tmp");
    let big = "x".repeat(usize::try_from(MAX_LOCAL_LYRICS_BYTES).expect("fits") + 1);
    std::fs::write(dir.path().join("abcDEF12345.lrc"), big).expect("write");
    assert!(read_local_lyrics(dir.path(), "abcDEF12345", None).is_err());
    std::fs::write(dir.path().join("zzzDEF12345.ttml"), "<tt><body><p begin=").expect("write");
    assert!(read_local_lyrics(dir.path(), "zzzDEF12345", None).is_err());
}

#[tokio::test]
async fn captions_worker_emits_manual_and_ignores_asr_and_timeout() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = SqliteStore::open(&dir.path().join("c.sqlite"), None).expect("store");
    let player: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/player_captions_live_shape.json"
    ))
    .expect("fixture");
    let json3 = include_str!("../../../tests/fixtures/captions_manual_live_shape.json3");

    let coord = LyricsCoordinator::default();
    let req_gen = coord.begin_track("vid1", Some(120_000), false);
    let (tx, rx) = mpsc::channel();
    let http = MockLyricsTransport::new(vec![Ok(HttpReply {
        status: 200,
        body: json3.into(),
    })]);
    let client = test_client(player.clone());
    let lctx = CaptionLookup {
        coord: &coord,
        store: &store,
        video_id: "vid1",
        req_gen,
        ui_lang: "tr",
        tx: &tx,
    };
    assert!(run_captions_lookup(lctx, &client, &http).await);
    let events: Vec<_> = rx.try_iter().collect();
    assert!(matches!(
        &events[0],
        WorkerEvent::LyricsPayloadLoaded {
            video_id,
            provider: LyricsProvider::YouTubeCaptions,
            result: Ok(Some(LyricsPayload::Rich(r))),
        } if video_id == "vid1" && r.source_provider == Some(LyricsProvider::YouTubeCaptions)
    ));

    // Timeout must NOT emit an error event that would hide LRCLIB / YouTube Music.
    let (tx2, rx2) = mpsc::channel();
    let timeout_http = MockLyricsTransport::new(vec![Err(LyricsHttpError::Timeout)]);
    let client2 = test_client(player);
    let lctx2 = CaptionLookup {
        coord: &coord,
        store: &store,
        video_id: "vid1",
        req_gen,
        ui_lang: "en",
        tx: &tx2,
    };
    assert!(!run_captions_lookup(lctx2, &client2, &timeout_http).await);
    assert!(rx2.try_iter().next().is_none());

    // ASR-only emits nothing and performs no timedtext HTTP request.
    let asr = json!({"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[
        {"baseUrl":"https://www.youtube.com/api/timedtext?v=x&lang=en&kind=asr","name":{"runs":[{"text":"English (auto-generated)"}]},"vssId":"a.en","languageCode":"en","kind":"asr"}
    ]}}});
    let (tx3, rx3) = mpsc::channel();
    let noop_http = MockLyricsTransport::new(vec![]);
    let client3 = test_client(asr);
    let lctx3 = CaptionLookup {
        coord: &coord,
        store: &store,
        video_id: "vid1",
        req_gen,
        ui_lang: "en",
        tx: &tx3,
    };
    assert!(!run_captions_lookup(lctx3, &client3, &noop_http).await);
    assert!(noop_http.calls().is_empty());
    assert!(rx3.try_iter().next().is_none());
}

#[test]
fn segment_map_retimes_display_copy_and_leaves_raw_unchanged() {
    let coord = LyricsCoordinator::default();
    let _gen = coord.begin_track("omv1", Some(200_000), false);
    let raw = LyricsPayload::Rich(RichLyrics {
        lines: vec![
            RichLine::new(2_000, 4_000, "a"),
            RichLine::new(15_000, 17_000, "b"),
        ],
        is_instrumental: false,
        source_provider: Some(LyricsProvider::YouTubeMusic),
    });
    let map = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: 12_000,
            counterpart_start_ms: 0,
            duration_ms: 180_000,
        }],
    };
    let _ = coord.store_segment_map("omv1", Some(map));
    let (shown, retimed) = coord.display_copy("omv1", LyricsProvider::YouTubeMusic, &raw);
    assert!(retimed);
    assert_eq!(
        coord.raw_candidate("omv1", LyricsProvider::YouTubeMusic),
        Some(raw)
    );
    let LyricsPayload::Rich(r) = shown else {
        panic!("expected rich");
    };
    assert_eq!(r.lines[0].kind, LineKind::Interlude);
    assert_eq!(r.lines[1].start_ms, 14_000);

    // Implausible map does not shift and reports retimed = false.
    let bad = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: 900_000,
            counterpart_start_ms: 0,
            duration_ms: 1_000,
        }],
    };
    let coord2 = LyricsCoordinator::default();
    let _ = coord2.begin_track("omv2", Some(120_000), false);
    let _ = coord2.store_segment_map("omv2", Some(bad));
    let raw2 = synced();
    let (shown2, retimed2) = coord2.display_copy("omv2", LyricsProvider::Lrclib, &raw2);
    assert!(!retimed2);
    let LyricsPayload::Rich(r2) = shown2 else {
        panic!("expected rich");
    };
    assert_eq!(r2.lines[0].start_ms, 0);
}

#[test]
fn coordinator_caches_stay_bounded() {
    let coord = LyricsCoordinator::default();
    let map = SegmentMap {
        segments: vec![Segment {
            primary_start_ms: 1_000,
            counterpart_start_ms: 0,
            duration_ms: 1_000,
        }],
    };
    for i in 0..(MAX_SEGMENT_MAPS + 20) {
        let id = format!("v{i}");
        let _ = coord.begin_track(&id, None, false);
        let _ = coord.store_segment_map(&id, Some(map.clone()));
        let _ = coord.display_copy(&id, LyricsProvider::Lrclib, &synced());
    }
    let (maps, tracks) = coord.cached_counts();
    assert_eq!(maps, MAX_SEGMENT_MAPS);
    assert_eq!(tracks, MAX_CACHED_TRACKS);
}

#[tokio::test]
async fn local_file_pipeline_checks_sidecar_then_embedded_then_lrclib_and_drops_stale() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = SqliteStore::open(&dir.path().join("l.sqlite"), None).expect("store");
    let audio = dir.path().join("song.mp3");
    std::fs::write(&audio, make_id3v24_uslt_mp3("[00:05.00]from tag\n")).expect("write mp3");
    let sidecar = dir.path().join("song.lrc");
    std::fs::write(&sidecar, "[00:02.00]from sidecar\n").expect("write lrc");

    let coord = LyricsCoordinator::default();
    let http = MockLyricsTransport::new(vec![]);
    let key = format!("file:{}", audio.display());

    let req_gen = coord.begin_track(&key, Some(60_000), false);
    let (tx, rx) = mpsc::channel();
    let ctx1 = LocalFileLookup {
        coord: &coord,
        store: &store,
        track_key: &key,
        req_gen,
        tx: &tx,
    };
    assert!(run_local_file_lookup(ctx1, audio.clone(), query(), Some(&http)).await);
    assert!(http.calls().is_empty());
    let has = |evs: &[WorkerEvent], p: LyricsProvider, needle: &str| {
        evs.iter().any(|e| matches!(e, WorkerEvent::LyricsPayloadLoaded { provider, result: Ok(Some(LyricsPayload::Rich(r))), .. } if *provider == p && r.lines.iter().any(|l| l.text == needle)))
    };
    assert!(has(
        &rx.try_iter().collect::<Vec<_>>(),
        LyricsProvider::LocalFile,
        "from sidecar"
    ));
    std::fs::remove_file(&sidecar).expect("rm sidecar");
    let gen2 = coord.begin_track(&key, Some(60_000), true);
    let (tx2, rx2) = mpsc::channel();
    let ctx2 = LocalFileLookup {
        coord: &coord,
        store: &store,
        track_key: &key,
        req_gen: gen2,
        tx: &tx2,
    };
    assert!(run_local_file_lookup(ctx2, audio, query(), Some(&http)).await);
    assert!(http.calls().is_empty());
    assert!(has(
        &rx2.try_iter().collect::<Vec<_>>(),
        LyricsProvider::LocalFile,
        "from tag"
    ));
    let plain_mp3 = dir.path().join("notag.mp3");
    std::fs::write(&plain_mp3, make_id3v24_uslt_mp3("")).expect("write plain");
    let rec = r#"{"trackName":"Midnight Harbor","artistName":"Nora Solis","duration":200.0,"instrumental":false,"syncedLyrics":"[00:01.00]from lrclib"}"#;
    let lrc_http = MockLyricsTransport::new(vec![Ok(HttpReply {
        status: 200,
        body: rec.into(),
    })]);
    let key3 = format!("file:{}", plain_mp3.display());
    let gen3 = coord.begin_track(&key3, Some(200_000), false);
    let (tx3, rx3) = mpsc::channel();
    let ctx3 = LocalFileLookup {
        coord: &coord,
        store: &store,
        track_key: &key3,
        req_gen: gen3,
        tx: &tx3,
    };
    assert!(run_local_file_lookup(ctx3, plain_mp3, query(), Some(&lrc_http)).await);
    assert_eq!(lrc_http.calls().len(), 1);
    assert!(has(
        &rx3.try_iter().collect::<Vec<_>>(),
        LyricsProvider::Lrclib,
        "from lrclib"
    ));
    coord.cancel_active();
    let (tx4, rx4) = mpsc::channel();
    assert!(!emit_if_current(
        &coord,
        &tx4,
        &key3,
        gen3,
        LyricsProvider::Lrclib,
        Ok(Some(synced()))
    ));
    assert!(rx4.try_iter().next().is_none());
    assert!(
        matches!(parse_embedded_lyrics("line one\nline two", None), Some(LyricsPayload::Plain(t)) if t == "line one\nline two")
    );
    // Corrupt TTML sidecar must not block a valid LRC sidecar beside it.
    let audio2 = dir.path().join("fallback.mp3");
    std::fs::write(&audio2, b"").expect("mp3");
    std::fs::write(dir.path().join("fallback.ttml"), "<tt>broken").expect("ttml");
    std::fs::write(dir.path().join("fallback.lrc"), "[00:01.00]lrc ok\n").expect("lrc");
    let fb = super::local::read_sidecar_lyrics(&audio2, Some(10_000))
        .expect("fallback")
        .expect("found");
    assert!(matches!(fb, LyricsPayload::Rich(r) if r.lines.iter().any(|l| l.text == "lrc ok")));
}
