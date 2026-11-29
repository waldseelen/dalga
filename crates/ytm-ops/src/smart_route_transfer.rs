use std::collections::{HashMap, HashSet};

use ytm_core::{Playlist, Track};

use crate::normalize::{normalize_plain_text, normalize_track};
use crate::smart_route::TargetIndex;
use crate::smart_route_models::{
    RouteActionKind, RouteGroupBy, RouteGroupSummary, RouteTransferPlan, SmartRoutePlan,
};

/// Groups Smart Route matches by Artist or Album for bulk triage.
#[must_use]
pub fn group_route_tracks(plan: &SmartRoutePlan, group_by: RouteGroupBy) -> Vec<RouteGroupSummary> {
    let mut grouped: HashMap<String, (String, Vec<usize>)> = HashMap::new();
    for entry in &plan.tracks {
        let raw_label = match group_by {
            RouteGroupBy::Artist => entry
                .track
                .primary_artist_name()
                .unwrap_or("Unknown Artist")
                .trim(),
            RouteGroupBy::Album => entry
                .track
                .album
                .as_ref()
                .map(|a| a.name.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Unknown Album"),
        };
        let key = normalize_plain_text(raw_label);
        let key = if key.is_empty() {
            "unknown".to_string()
        } else {
            key
        };
        grouped
            .entry(key)
            .or_insert_with(|| (raw_label.to_string(), Vec::new()))
            .1
            .push(entry.source_index);
    }

    let mut summaries: Vec<RouteGroupSummary> = grouped
        .into_iter()
        .map(|(key, (label, source_indices))| {
            let mut target_votes: HashMap<&str, (&str, usize, usize)> = HashMap::new();
            for &idx in &source_indices {
                if let Some(m) = plan.tracks.get(idx) {
                    for c in &m.candidates {
                        let entry = target_votes
                            .entry(c.target_playlist_id.as_str())
                            .or_insert((c.target_playlist_title.as_str(), 0, 0));
                        entry.1 = entry.1.max(c.matched_tracks);
                        if c.already_in_target {
                            entry.2 += 1;
                        }
                    }
                }
            }
            let best = target_votes
                .into_iter()
                .max_by(|a, b| a.1.1.cmp(&b.1.1).then_with(|| b.1.0.cmp(a.1.0)));
            let (top_target_id, top_target_title, top_target_match_count, already_count) =
                match best {
                    Some((id, (title, score, already))) => (
                        Some(id.to_string()),
                        Some(title.to_string()),
                        score,
                        already,
                    ),
                    None => (None, None, 0, 0),
                };
            RouteGroupSummary {
                key,
                label,
                source_indices,
                top_target_id,
                top_target_title,
                top_target_match_count,
                already_in_top_target_count: already_count,
            }
        })
        .collect();

    summaries.sort_by(|a, b| {
        b.top_target_match_count
            .cmp(&a.top_target_match_count)
            .then_with(|| b.source_indices.len().cmp(&a.source_indices.len()))
            .then_with(|| a.label.cmp(&b.label))
    });
    summaries
}

/// Computes a safe Move or Copy transfer plan with Dedupe-on-Move semantics.
#[must_use]
pub fn plan_route_transfer(
    source_playlist_id: &str,
    source_playlist_title: &str,
    target_playlist: &Playlist,
    selected_tracks: &[Track],
    action: RouteActionKind,
) -> RouteTransferPlan {
    let target_index = TargetIndex::build(target_playlist);
    let mut tracks_to_add = Vec::new();
    let mut tracks_to_remove_from_source = Vec::new();
    let mut already_in_target_removed = Vec::new();
    let mut skipped_without_set_id = 0usize;
    let mut seen_add_video_ids: HashSet<String> = HashSet::new();

    for track in selected_tracks {
        let norm = normalize_track(track);
        let canonical = if norm.title_norm.is_empty() {
            String::new()
        } else {
            norm.canonical_key()
        };
        let already = target_index.contains_track(track, &canonical);

        if !already && seen_add_video_ids.insert(track.video_id.clone()) {
            tracks_to_add.push(track.clone());
        }

        if action == RouteActionKind::Move {
            if track.set_video_id.is_some() {
                tracks_to_remove_from_source.push(track.clone());
                if already {
                    already_in_target_removed.push(track.clone());
                }
            } else {
                skipped_without_set_id += 1;
            }
        }
    }

    RouteTransferPlan {
        source_playlist_id: source_playlist_id.to_string(),
        source_playlist_title: source_playlist_title.to_string(),
        target_playlist_id: target_playlist.id.clone(),
        target_playlist_title: target_playlist.title.clone(),
        action,
        tracks_to_add,
        tracks_to_remove_from_source,
        already_in_target_removed,
        skipped_without_set_id,
    }
}
