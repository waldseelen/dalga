use super::*;

fn track(id: &str) -> Track {
    let s = format!(
        r#"{{"video_id":"{id}","set_video_id":null,"position":0,"title":"T {id}","artists":[],"album":null,"duration_sec":180,"release_year":null,"music_video_type":"AudioTrack","availability":"Available"}}"#
    );
    serde_json::from_str(&s).expect("valid track json")
}

fn ids(items: &[PlayableItem]) -> Vec<&str> {
    items
        .iter()
        .map(|t| t.video_id().unwrap_or_default())
        .collect()
}

#[test]
fn queue_supports_play_next_repeat_shuffle_and_move() {
    let mut q = PlayQueue::default();
    q.start_with(vec![track("a"), track("b"), track("c")], 0, 42);
    assert!(!q.play_next(track("next1")));
    assert_eq!(ids(q.tracks()), vec!["a", "next1", "b", "c"]);
    q.move_item(2, 0);
    assert_eq!(q.current_index(), Some(1));
    q.cycle_repeat();
    assert_eq!(q.jump_to(3).and_then(PlayableItem::video_id), Some("c"));
    assert_eq!(q.advance().and_then(PlayableItem::video_id), Some("b"));
    q.toggle_shuffle(99);
    assert_eq!(
        q.current_track().and_then(PlayableItem::video_id),
        Some("b")
    );
    q.toggle_shuffle(99);
    assert_eq!(
        q.current_track().and_then(PlayableItem::video_id),
        Some("b")
    );
}

#[test]
fn snapshot_roundtrip_and_restore_preserve_queue_and_clamps_index() {
    let mut q = PlayQueue::default();
    q.start_with(vec![track("a"), track("b")], 1, 7);
    q.cycle_repeat();
    let snap = q.to_snapshot(72.5);
    let parsed: PlayQueueSnapshot =
        serde_json::from_str(&serde_json::to_string(&snap).unwrap()).unwrap();
    assert_eq!(
        (
            parsed.current_index,
            parsed.repeat,
            parsed.recently_played.len()
        ),
        (Some(1), RepeatMode::All, 1)
    );
    assert!((parsed.volume - 72.5).abs() < f64::EPSILON);

    let mut restored = PlayQueue::default();
    restored.restore_from_snapshot(&PlayQueueSnapshot {
        current_index: Some(99),
        ..parsed
    });
    assert_eq!(
        (restored.current_index(), restored.repeat_mode()),
        (Some(1), RepeatMode::All)
    );
    assert_eq!(restored.recently_played()[0].video_id(), Some("b"));
}

#[test]
fn pre_v050_session_json_fixture_restores_unchanged() {
    let legacy_json = r#"{
        "tracks": [
            {
                "video_id": "dQw4w9WgXcQ",
                "set_video_id": "sv-legacy-1",
                "position": 0,
                "title": "Legacy Song One",
                "artists": [{"name": "Legacy Artist", "browse_id": "UC123"}],
                "album": {"name": "Legacy Album", "browse_id": "MPRE123"},
                "duration_sec": 212,
                "release_year": 1987,
                "music_video_type": "AudioTrack",
                "availability": "Available",
                "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
            },
            {
                "video_id": "abc12345678",
                "set_video_id": null,
                "position": 1,
                "title": "Legacy Song Two",
                "artists": [{"name": "Other Artist", "browse_id": null}],
                "album": null,
                "duration_sec": 180,
                "release_year": null,
                "music_video_type": "OfficialMusicVideo",
                "availability": "Available"
            }
        ],
        "current_index": 1,
        "shuffle": true,
        "repeat": "One",
        "recently_played": [
            {
                "video_id": "dQw4w9WgXcQ",
                "set_video_id": "sv-legacy-1",
                "position": 0,
                "title": "Legacy Song One",
                "artists": [{"name": "Legacy Artist", "browse_id": "UC123"}],
                "album": {"name": "Legacy Album", "browse_id": "MPRE123"},
                "duration_sec": 212,
                "release_year": 1987,
                "music_video_type": "AudioTrack",
                "availability": "Available",
                "thumbnail_url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
            }
        ],
        "volume": 65.0
    }"#;

    let snap: PlayQueueSnapshot =
        serde_json::from_str(legacy_json).expect("pre-v0.5.0 session JSON must deserialize");
    assert_eq!(snap.tracks.len(), 2);
    assert_eq!(snap.tracks[0].video_id(), Some("dQw4w9WgXcQ"));
    assert_eq!(snap.tracks[0].set_video_id.as_deref(), Some("sv-legacy-1"));
    assert_eq!(
        snap.tracks[0].artwork.as_deref(),
        Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg")
    );
    assert_eq!(
        snap.tracks[1].artwork.as_deref(),
        Some("https://i.ytimg.com/vi/abc12345678/mqdefault.jpg")
    );

    let mut q = PlayQueue::default();
    q.restore_from_snapshot(&snap);
    assert_eq!(q.current_index(), Some(1));
    assert_eq!(
        q.current_track().and_then(PlayableItem::video_id),
        Some("abc12345678")
    );
    assert!(q.is_shuffle());
    assert_eq!(q.repeat_mode(), RepeatMode::One);
    assert_eq!(q.recently_played().len(), 1);
    assert_eq!(q.recently_played()[0].video_id(), Some("dQw4w9WgXcQ"));
}
