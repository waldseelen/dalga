use super::*;
use ytm_core::{RichLine, RichLyrics};

fn synced() -> LyricsPayload {
    LyricsPayload::Rich(RichLyrics {
        lines: vec![RichLine::new(0, 1_000, "la")],
        is_instrumental: false,
        source_provider: None,
    })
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
