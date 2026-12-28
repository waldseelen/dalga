use ytm_core::{MusicVideoType, TrackAvailability};

use super::*;

fn mk_track(id: &str, title: &str) -> Track {
    Track {
        video_id: id.into(),
        set_video_id: None,
        position: 0,
        title: title.into(),
        artists: Vec::new(),
        album: None,
        duration_sec: Some(180),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

fn mk_pl(id: &str) -> Playlist {
    Playlist {
        id: id.into(),
        title: id.into(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 1,
        tracks: Vec::new(),
    }
}

#[test]
fn unique_selected_tracks_deduplicates_across_playlists_preserving_order() {
    let p1 = mk_pl("PL1");
    let p2 = mk_pl("PL2");
    let t1 = mk_track("V1", "First");
    let t2 = mk_track("V2", "Second");
    let t1_dup = mk_track("V1", "First");
    let picked = vec![(&p1, vec![t1, t2]), (&p2, vec![t1_dup])];

    let out = unique_selected_tracks(&picked);
    let ids: Vec<&str> = out.iter().map(|t| t.video_id.as_str()).collect();
    assert_eq!(ids, vec!["V1", "V2"]);
}
