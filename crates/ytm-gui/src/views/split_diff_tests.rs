use super::*;
use crate::state::DraftRevision;
use std::sync::Arc;
use ytm_core::{ArtistRef, MusicVideoType, Playlist, PlaylistPrivacy, Track, TrackAvailability};

fn mk_track(vid: &str, artist: &str, title: &str) -> Track {
    Track {
        video_id: vid.to_string(),
        set_video_id: Some(format!("S_{vid}")),
        position: 0,
        title: title.to_string(),
        artists: vec![ArtistRef {
            name: artist.to_string(),
            browse_id: None,
        }],
        album: None,
        duration_sec: Some(200),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

#[test]
fn split_diff_memo_reuses_arc_sets_and_invalidates_on_fuzzy_or_revision() {
    let ctx = egui::Context::default();
    let pl_a = Playlist {
        id: "PLA".to_string(),
        title: "A".to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 2,
        tracks: vec![
            mk_track("V1", "Daft Punk", "Around the World"),
            mk_track("V2", "Muse", "Hysteria"),
        ],
    };
    let pl_b = Playlist {
        id: "PLB".to_string(),
        title: "B".to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 1,
        tracks: vec![mk_track("V3", "Daft Punk", "Around the World (Live)")],
    };

    let first = cached_split_diff(&ctx, &pl_a, &pl_b, DraftRevision(1), false);
    let second = cached_split_diff(&ctx, &pl_a, &pl_b, DraftRevision(1), false);
    assert!(Arc::ptr_eq(&first.keys_a, &second.keys_a));
    assert!(Arc::ptr_eq(&first.only_a_tracks, &second.only_a_tracks));
    assert_eq!(first.both_count, 0);

    let fuzzy = cached_split_diff(&ctx, &pl_a, &pl_b, DraftRevision(1), true);
    assert!(!Arc::ptr_eq(&first.keys_a, &fuzzy.keys_a));
    assert_eq!(fuzzy.both_count, 1);
    assert_eq!(fuzzy.only_a_tracks.len(), 1);
    assert_eq!(fuzzy.only_b_tracks.len(), 0);
}
