use ytm_core::{MusicVideoType, TrackAvailability};

use super::*;

fn mk_track(video_id: &str, set_video_id: Option<&str>, position: usize) -> Track {
    Track {
        video_id: video_id.to_string(),
        set_video_id: set_video_id.map(str::to_string),
        position,
        title: format!("Title {video_id}"),
        artists: Vec::new(),
        album: None,
        duration_sec: Some(180),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

#[test]
fn duplicate_tracks_are_distinguished_by_set_video_id_even_after_reorder() {
    let t0 = mk_track("dup", Some("sv-1"), 0);
    let t1 = mk_track("other", Some("sv-2"), 1);
    let t2 = mk_track("dup", Some("sv-3"), 2);

    let key = EntryKey::from_track(&t2, 2);
    // Reordered list: sv-3 moved to index 0, sv-1 moved to index 2.
    let reordered = vec![&t2, &t1, &t0];
    assert_eq!(key.find_in_tracks(&reordered), Some(0));

    // If sv-3 is deleted while sv-1 remains, must return None (never jump to the wrong copy).
    let deleted = vec![&t0, &t1];
    assert_eq!(key.find_in_tracks(&deleted), None);
}

#[test]
fn duplicate_tracks_without_set_video_id_use_position_then_id_fallback() {
    let t0 = mk_track("dup", None, 0);
    let t1 = mk_track("other", None, 1);
    let t2 = mk_track("dup", None, 2);

    let key = EntryKey::from_track(&t2, 2);
    let exact = vec![&t0, &t1, &t2];
    assert_eq!(key.find_in_tracks(&exact), Some(2));

    // Filtered/sorted slice: index 2 no longer exists, but `t2.position == 2` identifies it.
    let filtered = vec![&t2, &t0];
    assert_eq!(key.find_in_tracks(&filtered), Some(0));

    // Position changed too (e.g. rebuilt list without positions): falls back to matching video_id.
    let moved = [mk_track("other", None, 0), mk_track("dup", None, 1)];
    let moved_refs: Vec<&Track> = moved.iter().collect();
    assert_eq!(key.find_in_tracks(&moved_refs), Some(1));
}

#[test]
fn origins_for_tracks_keeps_true_playlist_position_for_filtered_views() {
    let filtered = vec![mk_track("a", Some("sv-a"), 5), mk_track("b", None, 9)];
    let origins = origins_for_tracks(
        &filtered,
        &ListOrigin::YouTubePlaylist {
            playlist_id: "PL1".to_string(),
        },
    );
    assert_eq!(origins[0].entry.position, 5);
    assert_eq!(origins[1].entry.position, 9);
}

#[test]
fn origins_for_tracks_falls_back_to_slice_index_when_positions_are_all_zero() {
    let tracks = vec![mk_track("dup", None, 0), mk_track("dup", None, 0)];
    let origins = origins_for_tracks(
        &tracks,
        &ListOrigin::YouTubePlaylist {
            playlist_id: "PL1".to_string(),
        },
    );
    assert_eq!(origins[0].entry.position, 0);
    assert_eq!(origins[1].entry.position, 1);
}

#[test]
fn play_origin_serde_roundtrip_covers_all_variants() {
    let variants = vec![
        ListOrigin::YouTubePlaylist {
            playlist_id: "PL123".into(),
        },
        ListOrigin::Browse {
            browse_id: "MPRE123".into(),
            params: Some("p1".into()),
        },
        ListOrigin::Search {
            query: "daft punk".into(),
        },
        ListOrigin::LocalSongs,
        ListOrigin::LocalFavorites,
        ListOrigin::LocalPlaylist { id: "lp-1".into() },
        ListOrigin::LocalAlbum {
            album: "Discovery".into(),
            artist: "Daft Punk".into(),
        },
        ListOrigin::LocalArtist {
            artist: "Daft Punk".into(),
        },
        ListOrigin::RadioStations {
            country_code: "TR".into(),
        },
        ListOrigin::RadioFavorites,
        ListOrigin::RadioRecent,
        ListOrigin::None,
    ];
    for list in variants {
        let origin = PlayOrigin {
            list,
            entry: EntryKey {
                set_video_id: Some("sv-9".into()),
                item_id: "vid-9".into(),
                position: 4,
            },
        };
        let json = serde_json::to_string(&origin).expect("serialize");
        let parsed: PlayOrigin = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, origin);
    }
}

#[test]
fn entry_key_find_in_ids_prefers_position_for_duplicates_and_falls_back_when_moved() {
    let key = EntryKey {
        set_video_id: None,
        item_id: "/a.flac".into(),
        position: 2,
    };
    assert_eq!(key.find_in_ids(&["/a.flac", "/b.flac", "/a.flac"]), Some(2));
    assert_eq!(key.find_in_ids(&["/b.flac", "/a.flac"]), Some(1));
    assert_eq!(key.find_in_ids(&["/b.flac", "/c.flac"]), None);
}
