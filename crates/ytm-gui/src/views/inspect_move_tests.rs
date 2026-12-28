//! Copy and move from the playlist page's track menu.

use std::collections::{HashMap, HashSet};

use ytm_core::{MusicVideoType, Playlist, PlaylistPrivacy, Track, TrackAvailability};

use crate::sync_queue::{StagedOp, SyncQueue};
use crate::views::inspect_actions::apply_row_outcome;
use crate::views::inspect_rows::RowRenderOutcome;

fn stage(remove_source: bool) -> (Vec<StagedOp>, String) {
    let track = Track {
        video_id: "V1".into(),
        set_video_id: Some("S1".into()),
        position: 0,
        title: "Song".into(),
        artists: Vec::new(),
        album: None,
        duration_sec: Some(180),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    };
    let source = Playlist {
        id: "PL1".into(),
        title: "Day".into(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 1,
        tracks: vec![track.clone()],
    };
    let mut queue = SyncQueue::default();
    let mut toast = None;
    apply_row_outcome(
        &source,
        RowRenderOutcome {
            intra_reorder: None,
            batch_copy_move: Some(("PL2".into(), "Night".into(), vec![track], remove_source)),
            remove_single: None,
            filter_artist: None,
            play_actions: Vec::new(),
        },
        &HashMap::new(),
        &mut queue,
        &mut HashSet::new(),
        &mut String::new(),
        &mut toast,
    );
    let ops = queue.entries().iter().map(|e| e.op.clone()).collect();
    (ops, toast.expect("notice").message)
}

/// Two entries (add, remove) would delete songs that the target refused.
#[test]
fn a_move_is_one_change_that_knows_both_playlists() {
    let (ops, notice) = stage(true);
    assert!(
        matches!(
            ops.as_slice(),
            [StagedOp::MoveTracks { source_playlist_id, target_playlist_id, tracks, .. }]
                if source_playlist_id == "PL1" && target_playlist_id == "PL2" && tracks.len() == 1
        ),
        "{ops:?}"
    );
    assert_eq!(
        crate::notices::localize(crate::i18n::ResolvedLang::Tr, &notice),
        "1 şarkının 'Night' listesine taşınması Değişiklikler'e eklendi."
    );
}

#[test]
fn a_copy_removes_nothing() {
    let (ops, _) = stage(false);
    assert!(
        matches!(ops.as_slice(), [StagedOp::AddTracks { .. }]),
        "{ops:?}"
    );
}
