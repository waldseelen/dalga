use super::*;

fn track(id: &str) -> Track {
    let s = format!(
        r#"{{"video_id":"{id}","set_video_id":null,"position":0,"title":"T {id}","artists":[{{"name":"Art {id}","browse_id":null}}],"album":null,"duration_sec":180,"release_year":null,"music_video_type":"AudioTrack","availability":"Available"}}"#
    );
    serde_json::from_str(&s).expect("valid track json")
}

#[test]
fn from_track_builds_youtube_playable_item() {
    let t = track("abc");
    let item = PlayableItem::from(&t);
    assert_eq!(item.title, "T abc");
    assert_eq!(item.primary_artist_name(), Some("Art abc"));
    assert_eq!(item.duration_sec, Some(180));
    assert_eq!(
        item.artwork.as_deref(),
        Some("https://i.ytimg.com/vi/abc/mqdefault.jpg")
    );
    assert_eq!(
        item.source,
        MediaSource::YouTube {
            video_id: "abc".to_string()
        }
    );
}

#[test]
fn playable_item_youtube_serde_roundtrip() {
    let item = PlayableItem::from(&track("xyz"));
    let json = serde_json::to_string(&item).expect("serialize");
    let back: PlayableItem = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, item);
}

#[test]
fn radio_source_carries_stationuuid_and_url_roundtrip() {
    let item = PlayableItem {
        title: "Station".to_string(),
        artists: Vec::new(),
        album: None,
        duration_sec: None,
        artwork: None,
        set_video_id: None,
        source: MediaSource::Radio {
            stationuuid: "uuid-1".to_string(),
            url: "https://stream.example/live.mp3".to_string(),
        },
    };
    let json = serde_json::to_string(&item).expect("serialize");
    let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
    assert_eq!(value["source"]["type"], "radio");
    assert_eq!(value["source"]["stationuuid"], "uuid-1");
    let back: PlayableItem = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, item);
}

#[test]
fn is_remote_account_only_true_for_youtube() {
    assert!(
        MediaSource::YouTube {
            video_id: "abc".to_string()
        }
        .is_remote_account()
    );
    assert!(
        !MediaSource::Radio {
            stationuuid: "u-1".to_string(),
            url: "https://stream.example/live.mp3".to_string()
        }
        .is_remote_account()
    );
    assert!(
        !MediaSource::LocalFile {
            path: "/music/a.flac".to_string()
        }
        .is_remote_account()
    );
    assert!(
        !MediaSource::Video {
            source: "/videos/a.mp4".to_string(),
            is_local: true
        }
        .is_remote_account()
    );
}

#[test]
fn play_to_track_to_play_is_lossless_for_youtube() {
    let original = PlayableItem::from(&track("q1"));
    let as_track = Track::from(&original);
    let round = PlayableItem::from(&as_track);
    assert_eq!(round, original);
}
