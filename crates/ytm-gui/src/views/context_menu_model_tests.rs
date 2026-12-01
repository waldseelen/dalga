use ytm_core::AlbumRef;

use super::*;

fn sample_track() -> Track {
    Track {
        video_id: "vid123".into(),
        set_video_id: None,
        position: 0,
        title: "Midnight Harbor".into(),
        artists: vec![ArtistRef {
            name: "Nora Solis".into(),
            browse_id: Some("UC_NORA".into()),
        }],
        album: Some(AlbumRef {
            name: "Coastal Echoes".into(),
            browse_id: Some("MPREb_COASTAL".into()),
        }),
        duration_sec: Some(240),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

#[test]
fn context_targets_yield_expected_action_sets() {
    let track = sample_track();
    let t_target = ContextTarget::Track {
        queue_list: Arc::from(vec![track.clone()]),
        track,
        row_idx: 0,
    };
    let t_spec = build_menu_spec(&t_target, true);
    let t_ids: Vec<ContextActionId> = t_spec.iter().map(|s| s.id).collect();
    assert_eq!(
        t_ids,
        vec![
            ContextActionId::PlayNow,
            ContextActionId::PlayNext,
            ContextActionId::AddQueue,
            ContextActionId::StartRadio,
            ContextActionId::ToggleLike,
            ContextActionId::AddToPlaylist,
            ContextActionId::GoToArtist,
            ContextActionId::AllOfArtist,
            ContextActionId::GoToAlbum,
            ContextActionId::OpenInYtm,
            ContextActionId::SearchOnYoutube,
            ContextActionId::CopyLink,
            ContextActionId::DownloadMedia,
        ]
    );
    assert!(
        t_spec
            .iter()
            .find(|s| s.id == ContextActionId::AllOfArtist)
            .unwrap()
            .enabled
    );

    let album_spec = build_menu_spec(
        &ContextTarget::Album {
            title: "Coastal Echoes".into(),
            subtitle: "Nora Solis".into(),
            browse_id: "MPREb_COASTAL".into(),
        },
        false,
    );
    assert_eq!(
        album_spec.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![
            ContextActionId::OpenBrowse,
            ContextActionId::AllOfArtist,
            ContextActionId::OpenInYtm,
            ContextActionId::SearchOnYoutube,
            ContextActionId::CopyLink,
        ]
    );

    let artist_spec = build_menu_spec(
        &ContextTarget::Artist {
            name: "Nora Solis".into(),
            browse_id: "UC_NORA".into(),
        },
        false,
    );
    assert_eq!(
        artist_spec.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![
            ContextActionId::OpenBrowse,
            ContextActionId::AllOfArtist,
            ContextActionId::OpenInYtm,
            ContextActionId::SearchOnYoutube,
            ContextActionId::CopyLink,
        ]
    );

    let pl_spec = build_menu_spec(
        &ContextTarget::Playlist {
            id: "VLPL1".into(),
            title: "Synth".into(),
            browse_id: Some("VLPL1".into()),
        },
        true,
    );
    assert_eq!(
        pl_spec.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![
            ContextActionId::OpenBrowse,
            ContextActionId::OpenInYtm,
            ContextActionId::SearchOnYoutube,
            ContextActionId::CopyLink,
        ]
    );
}

#[test]
fn non_youtube_track_omits_remote_sync_actions() {
    let mut track = sample_track();
    track.video_id.clear();
    let target = ContextTarget::Track {
        queue_list: Arc::from(vec![track.clone()]),
        track,
        row_idx: 0,
    };
    let ids: Vec<ContextActionId> = build_menu_spec(&target, true)
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert!(!ids.contains(&ContextActionId::ToggleLike));
    assert!(!ids.contains(&ContextActionId::AddToPlaylist));
    assert!(!ids.contains(&ContextActionId::StartRadio));
    assert!(!ids.contains(&ContextActionId::OpenInYtm));
    assert!(!ids.contains(&ContextActionId::CopyLink));
    assert!(ids.contains(&ContextActionId::PlayNow));
    assert!(ids.contains(&ContextActionId::SearchOnYoutube));
}
