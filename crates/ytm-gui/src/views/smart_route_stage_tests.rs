use ytm_core::{MusicVideoType, TrackAvailability};
use ytm_ops::{RouteCandidate, RouteTrackMatch};

use super::*;
use crate::views::smart_route_bulk::collect_requests;

fn track(id: &str, pos: usize) -> Track {
    Track {
        video_id: id.into(),
        title: format!("Song {id}"),
        artists: Vec::new(),
        album: None,
        duration_sec: None,
        release_year: None,
        set_video_id: Some(format!("sv_{id}")),
        position: pos,
        availability: TrackAvailability::Available,
        music_video_type: MusicVideoType::Unknown,
        thumbnail_url: None,
    }
}

/// `already`: the target holds the song, as the same video when the id is "b".
fn entry(index: usize, track: Track, already: Option<bool>) -> RouteTrackMatch {
    let candidates = already
        .map(|already_in_target| RouteCandidate {
            target_playlist_id: "P1".into(),
            target_playlist_title: "Rock".into(),
            matched_tracks: 3,
            artist_matches: 3,
            album_matches: 0,
            title_matches: 0,
            already_in_target,
            same_video_in_target: already_in_target && track.video_id == "b",
            sample_evidence: "Artist".into(),
        })
        .into_iter()
        .collect();
    RouteTrackMatch {
        source_index: index,
        track,
        candidates,
    }
}

fn plan() -> SmartRoutePlan {
    let mut dead = track("dead", 3);
    dead.availability = TrackAvailability::Deleted;
    SmartRoutePlan {
        source_playlist_id: "SRC".into(),
        source_playlist_title: "Pool".into(),
        target_playlists_scanned: 1,
        matched_track_count: 3,
        multi_target_track_count: 0,
        already_in_target_track_count: 1,
        tracks: vec![
            entry(0, track("a", 0), Some(false)),
            entry(1, track("b", 1), Some(true)),
            entry(2, track("c", 2), None),
            entry(3, dead, Some(false)),
            entry(4, track("live version", 4), Some(true)),
        ],
    }
}

fn stage(action: RouteActionKind) -> (SyncQueue, ToastState) {
    let plan = plan();
    let requests = collect_requests(&plan, &[0, 1, 2, 3, 4]);
    assert_eq!(requests.len(), 1, "unmatched songs go nowhere");
    let (mut queue, mut toast) = (SyncQueue::default(), None);
    // The target is not loaded, so only the scan knows that "b" is already in it.
    let cache = HashMap::new();
    let lang = ResolvedLang::En;
    stage_routes(
        Some(&plan),
        &cache,
        &requests,
        action,
        &mut queue,
        &mut toast,
        lang,
    );
    (queue, toast.expect("toast"))
}

fn ids(tracks: &[Track]) -> Vec<&str> {
    tracks.iter().map(|t| t.video_id.as_str()).collect()
}

#[test]
fn a_move_is_one_entry_and_never_a_lone_removal_of_an_absent_song() {
    let (queue, toast) = stage(RouteActionKind::Move);
    let ops: Vec<&StagedOp> = queue.entries().iter().map(|e| &e.op).collect();
    assert_eq!(ops.len(), 2);
    let StagedOp::RemoveTracks { tracks, .. } = ops[0] else {
        panic!("expected RemoveTracks, got {:?}", ops[0]);
    };
    assert_eq!(
        ids(tracks),
        ["live version"],
        "only a song the target has as another version"
    );
    let StagedOp::MoveTracks {
        source_playlist_id,
        target_playlist_id,
        tracks,
        ..
    } = ops[1]
    else {
        panic!("expected MoveTracks, got {:?}", ops[1]);
    };
    assert_eq!(
        (source_playlist_id.as_str(), target_playlist_id.as_str()),
        ("SRC", "P1")
    );
    assert_eq!(
        ids(tracks),
        ["b", "a"],
        "the move checks the same video live; a deleted one stays"
    );
    assert!(
        toast.message.contains("1 cannot be moved"),
        "{}",
        toast.message
    );
}

#[test]
fn a_copy_adds_only_songs_the_target_lacks() {
    let (queue, _) = stage(RouteActionKind::Copy);
    assert_eq!(queue.entries().len(), 1);
    let StagedOp::AddTracks { tracks, .. } = &queue.entries()[0].op else {
        panic!("expected AddTracks");
    };
    assert!(!ids(tracks).contains(&"b") && !ids(tracks).contains(&"live version"));
}
