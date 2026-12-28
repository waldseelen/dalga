use std::collections::HashSet;

use ytm_core::{Playlist, PlaylistPrivacy, Track};
use ytm_enrich::{GenreBucket, GenreSplitPlan};

use crate::state::GenreSplitForm;
use crate::sync_queue::StagedOp;

/// Zero-clone counter returning `(active_buckets, unique_tracks)` for per-frame UI display.
#[must_use]
pub fn count_genre_split_ops(plan: &GenreSplitPlan, form: &GenreSplitForm) -> (usize, usize) {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut active_buckets = 0usize;
    let buckets = plan
        .buckets
        .iter()
        .chain(plan.skipped_buckets.iter().filter(|_| form.include_skipped));
    for bucket in buckets {
        if form.excluded_buckets.contains(&bucket.genre) {
            continue;
        }
        let mut any = false;
        for t in &bucket.tracks_to_add {
            if !form.excluded_video_ids.contains(&t.video_id) {
                any = true;
                seen.insert(t.video_id.as_str());
            }
        }
        if any {
            active_buckets += 1;
        }
    }
    (active_buckets, seen.len())
}

/// Pure planner converting inspected/edited `GenreSplitPlan` into ordered `StagedOp` actions.
#[must_use]
pub fn build_genre_split_ops(
    source_pl: &Playlist,
    plan: &GenreSplitPlan,
    form: &GenreSplitForm,
) -> (Vec<StagedOp>, usize, usize) {
    let moves = form.move_mode && source_pl.owned && !source_pl.id.eq_ignore_ascii_case("LM");
    let mut ops = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut active_buckets = 0usize;

    let mut candidate_buckets: Vec<&GenreBucket> = plan.buckets.iter().collect();
    if form.include_skipped {
        candidate_buckets.extend(plan.skipped_buckets.iter());
    }

    for bucket in candidate_buckets {
        if form.excluded_buckets.contains(&bucket.genre) {
            continue;
        }
        let tracks: Vec<Track> = bucket
            .tracks_to_add
            .iter()
            .filter(|t| !form.excluded_video_ids.contains(&t.video_id))
            .cloned()
            .collect();
        if tracks.is_empty() {
            continue;
        }
        active_buckets += 1;
        seen.extend(
            bucket
                .tracks_to_add
                .iter()
                .map(|t| t.video_id.as_str())
                .filter(|id| !form.excluded_video_ids.contains(*id)),
        );
        let title = bucket.target_playlist_title.clone();
        let description = format!("Dalga: {}", source_pl.title);
        let privacy = PlaylistPrivacy::Private;
        ops.push(match (&bucket.existing_playlist_id, moves) {
            (Some(target_id), true) => StagedOp::MoveTracks {
                source_playlist_id: source_pl.id.clone(),
                source_playlist_title: source_pl.title.clone(),
                target_playlist_id: target_id.clone(),
                target_playlist_title: title,
                tracks,
            },
            (Some(target_id), false) => StagedOp::AddTracks {
                playlist_id: target_id.clone(),
                playlist_title: title,
                tracks,
                allow_duplicates: false,
            },
            (None, true) => StagedOp::MoveToNewPlaylist {
                source_playlist_id: source_pl.id.clone(),
                source_playlist_title: source_pl.title.clone(),
                title,
                description,
                privacy,
                tracks,
            },
            (None, false) => StagedOp::CreatePlaylist {
                title,
                description,
                privacy,
                tracks,
            },
        });
    }

    (ops, active_buckets, seen.len())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use ytm_core::{MusicVideoType, TrackAvailability};

    use super::*;

    fn mk_track(id: &str, title: &str) -> Track {
        Track {
            video_id: id.into(),
            set_video_id: Some(format!("S_{id}")),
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

    #[test]
    fn build_genre_split_ops_supports_copy_and_move_and_exclusions() {
        let src = Playlist {
            id: "PL_SRC".into(),
            title: "Mix".into(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 3,
            tracks: vec![
                mk_track("V1", "A"),
                mk_track("V2", "B"),
                mk_track("V3", "C"),
            ],
        };
        let plan = GenreSplitPlan {
            source_playlist_id: "PL_SRC".into(),
            source_playlist_title: "Mix".into(),
            buckets: vec![
                GenreBucket {
                    genre: "Electronic".into(),
                    target_playlist_title: "Mix - Electronic".into(),
                    existing_playlist_id: None,
                    tracks_to_add: vec![mk_track("V1", "A"), mk_track("V2", "B")],
                    already_present_count: 0,
                },
                GenreBucket {
                    genre: "Rock".into(),
                    target_playlist_title: "Mix - Rock".into(),
                    existing_playlist_id: Some("PL_R".into()),
                    tracks_to_add: vec![mk_track("V3", "C")],
                    already_present_count: 0,
                },
            ],
            skipped_small_buckets: 0,
            skipped_buckets: Vec::new(),
            track_details: HashMap::new(),
        };

        let mut form = GenreSplitForm {
            move_mode: true,
            ..Default::default()
        };
        form.excluded_buckets.insert("Rock".into());
        form.excluded_video_ids.insert("V2".into());

        let (ops, buckets, tracks) = build_genre_split_ops(&src, &plan, &form);
        assert_eq!(buckets, 1);
        assert_eq!(tracks, 1);
        assert!(matches!(ops[..], [StagedOp::MoveToNewPlaylist { .. }]));

        // Each genre is one change; none is a removal that could be applied on its own.
        form.excluded_buckets.clear();
        let (ops, _, _) = build_genre_split_ops(&src, &plan, &form);
        assert!(matches!(
            ops[..],
            [
                StagedOp::MoveToNewPlaylist { .. },
                StagedOp::MoveTracks { .. }
            ]
        ));

        form.move_mode = false;
        let (ops, _, _) = build_genre_split_ops(&src, &plan, &form);
        assert!(matches!(
            ops[..],
            [StagedOp::CreatePlaylist { .. }, StagedOp::AddTracks { .. }]
        ));
    }
}
