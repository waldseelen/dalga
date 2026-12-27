//! Bulk selection grouping, right-drawer summary card, and 1-click multi-target Sync staging for Smart Route.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use ytm_core::{Playlist, Track};
use ytm_ops::{RouteActionKind, SmartRoutePlan, plan_route_transfer};

use crate::i18n::ResolvedLang;
use crate::navigation::ToastState;
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::views::smart_route_state::SmartRouteViewState;

/// Tracks grouped by their top suggested target playlist for 1-click bulk routing.
#[derive(Debug, Clone)]
pub struct BulkTargetBucket {
    pub target_id: String,
    pub target_title: String,
    pub tracks: Vec<Track>,
    /// `video_id`s already confirmed present in target during SQLite Smart Route scan.
    pub known_in_target_ids: HashSet<String>,
    pub already_in_target_count: usize,
}

fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    match lang {
        ResolvedLang::Tr => tr_s,
        ResolvedLang::En => en_s,
    }
}

/// Group matched tracks from `source_indices` by their top candidate playlist.
#[must_use]
pub fn collect_bulk_buckets(
    plan: &SmartRoutePlan,
    source_indices: &[usize],
) -> Vec<BulkTargetBucket> {
    let mut by_target: HashMap<String, BulkTargetBucket> = HashMap::new();
    for &idx in source_indices {
        let Some(entry) = plan.tracks.get(idx) else {
            continue;
        };
        let Some(top) = entry.candidates.first() else {
            continue;
        };
        let bucket = by_target
            .entry(top.target_playlist_id.clone())
            .or_insert_with(|| BulkTargetBucket {
                target_id: top.target_playlist_id.clone(),
                target_title: top.target_playlist_title.clone(),
                tracks: Vec::new(),
                known_in_target_ids: HashSet::new(),
                already_in_target_count: 0,
            });
        bucket.tracks.push(entry.track.clone());
        if top.already_in_target {
            bucket
                .known_in_target_ids
                .insert(entry.track.video_id.clone());
            bucket.already_in_target_count += 1;
        }
    }
    let mut out: Vec<BulkTargetBucket> = by_target.into_values().collect();
    out.sort_by(|a, b| {
        b.tracks
            .len()
            .cmp(&a.tracks.len())
            .then_with(|| a.target_title.cmp(&b.target_title))
    });
    out
}

/// Render the top bulk-routing summary & 1-click Move/Copy card inside the right drawer.
pub fn show_bulk_route_card(
    ui: &mut egui::Ui,
    state: &mut SmartRouteViewState,
    source_editable: bool,
    lang: ResolvedLang,
    pending_bulk: &mut Option<(Vec<BulkTargetBucket>, RouteActionKind)>,
) {
    let Some(plan) = state.plan_state.data() else {
        return;
    };

    let using_checked = !state.checked_source_indices.is_empty();
    let active_indices: Vec<usize> = if using_checked {
        state
            .cached_filtered_track_indices
            .iter()
            .copied()
            .filter(|i| state.checked_source_indices.contains(i))
            .collect()
    } else {
        state
            .cached_filtered_track_indices
            .iter()
            .copied()
            .filter(|&i| plan.tracks.get(i).is_some_and(|t| !t.candidates.is_empty()))
            .collect()
    };

    let mut by_target: HashMap<&str, (&str, usize, usize)> = HashMap::new();
    let mut total_tracks = 0usize;
    let mut total_already = 0usize;
    for &idx in &active_indices {
        let Some(top) = plan.tracks.get(idx).and_then(|e| e.candidates.first()) else {
            continue;
        };
        let slot = by_target.entry(top.target_playlist_id.as_str()).or_insert((
            top.target_playlist_title.as_str(),
            0,
            0,
        ));
        slot.1 += 1;
        total_tracks += 1;
        if top.already_in_target {
            slot.2 += 1;
            total_already += 1;
        }
    }
    let mut summary: Vec<(&str, usize, usize)> = by_target.into_values().collect();
    summary.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            let lbl = if using_checked {
                txt(lang, "Toplu İşlem (Seçili)", "Bulk Route (Selected)")
            } else {
                txt(lang, "Toplu İşlem (Eşleşen)", "Bulk Route (Matched)")
            };
            ui.strong(format!("{lbl}: {total_tracks}"));
            if using_checked && ui.small_button(txt(lang, "Temizle", "Clear")).clicked() {
                state.checked_source_indices.clear();
            }
        });

        if total_tracks == 0 {
            ui.weak(txt(
                lang,
                "Toplu yönlendirilecek eşleşme yok.",
                "No matched tracks in current filter.",
            ));
            return;
        }

        ui.small(format!(
            "{} {} • {} {}",
            summary.len(),
            txt(lang, "hedef liste", "target playlists"),
            total_already,
            txt(lang, "zaten hedefte", "already in target")
        ));
        for &(title, count, already) in summary.iter().take(5) {
            ui.small(format!(
                "• {title} ({count}{})",
                if already > 0 {
                    format!(", {already}*")
                } else {
                    String::new()
                }
            ));
        }
        if summary.len() > 5 {
            ui.weak(format!(
                "+{} {}",
                summary.len() - 5,
                txt(lang, "diğer liste", "more playlists")
            ));
        }

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let move_lbl = if using_checked {
                format!(
                    "{} ({total_tracks})",
                    txt(lang, "Seçilenleri Taşı", "Move Selected")
                )
            } else {
                format!(
                    "{} ({total_tracks})",
                    txt(lang, "Tümünü Taşı", "Move All Matched")
                )
            };
            let copy_lbl = if using_checked {
                format!("{} ({total_tracks})", txt(lang, "Kopyala", "Copy Selected"))
            } else {
                format!(
                    "{} ({total_tracks})",
                    txt(lang, "Tümünü Kopyala", "Copy All")
                )
            };
            let pal = crate::views::tool_frame::current_palette(ui);
            if crate::views::buttons::secondary(ui, &pal, None, &move_lbl, source_editable)
                .clicked()
            {
                let buckets = collect_bulk_buckets(plan, &active_indices);
                *pending_bulk = Some((buckets, RouteActionKind::Move));
            }
            if crate::views::buttons::quiet(ui, &pal, None, &copy_lbl, true).clicked() {
                let buckets = collect_bulk_buckets(plan, &active_indices);
                *pending_bulk = Some((buckets, RouteActionKind::Copy));
            }
        });
    });
    ui.add_space(6.0);
}

/// Stage all bulk target buckets into `SyncQueue` with deduplication and a combined toast summary.
pub fn stage_bulk_transfers(
    plan: Option<&SmartRoutePlan>,
    playlist_cache: &HashMap<String, Playlist>,
    buckets: Vec<BulkTargetBucket>,
    action: RouteActionKind,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    lang: ResolvedLang,
) {
    let Some(plan) = plan else {
        return;
    };
    let mut total_added = 0usize;
    let mut total_removed = 0usize;
    let mut total_already = 0usize;
    let mut touched_targets = 0usize;
    let mut last_eid = None;

    for bucket in buckets {
        let empty_target = Playlist {
            id: bucket.target_id.clone(),
            title: bucket.target_title.clone(),
            description: None,
            privacy: ytm_core::PlaylistPrivacy::Private,
            track_count: 0,
            owned: true,
            tracks: Vec::new(),
        };
        let target_pl = playlist_cache
            .get(&bucket.target_id)
            .unwrap_or(&empty_target);
        let transfer = plan_route_transfer(
            &plan.source_playlist_id,
            &plan.source_playlist_title,
            target_pl,
            &bucket.tracks,
            action,
        );
        // Layer 2 guard: also filter out tracks already confirmed in target by SQLite scan
        // (even when `target_pl` wasn't hydrated in RAM `playlist_cache`) + batch-dedupe `video_id`.
        let mut seen_add_ids = HashSet::new();
        let mut filtered_add = Vec::with_capacity(transfer.tracks_to_add.len());
        let mut extra_already = 0usize;
        for t in transfer.tracks_to_add {
            if bucket.known_in_target_ids.contains(&t.video_id) {
                extra_already += 1;
            } else if seen_add_ids.insert(t.video_id.clone()) {
                filtered_add.push(t);
            }
        }
        let mut touched = false;
        if !filtered_add.is_empty() {
            total_added += filtered_add.len();
            touched = true;
            last_eid = Some(sync_queue.push(StagedOp::AddTracks {
                playlist_id: transfer.target_playlist_id.clone(),
                playlist_title: transfer.target_playlist_title.clone(),
                tracks: filtered_add,
                allow_duplicates: false,
            }));
        }
        if !transfer.tracks_to_remove_from_source.is_empty() {
            total_removed += transfer.tracks_to_remove_from_source.len();
            touched = true;
            last_eid = Some(sync_queue.push(StagedOp::RemoveTracks {
                playlist_id: transfer.source_playlist_id.clone(),
                playlist_title: transfer.source_playlist_title.clone(),
                tracks: transfer.tracks_to_remove_from_source,
            }));
        }
        total_already += transfer.already_in_target_removed.len() + extra_already;
        if touched {
            touched_targets += 1;
        }
    }

    let msg = match (lang, action) {
        (ResolvedLang::Tr, RouteActionKind::Move) => format!(
            "Toplu taşıma Sync'e eklendi: {touched_targets} hedef liste, {total_added} eklenecek, {total_removed} kaynaktan silinecek ({total_already} zaten hedefteydi)."
        ),
        (ResolvedLang::Tr, RouteActionKind::Copy) => format!(
            "Toplu kopyalama Sync'e eklendi: {touched_targets} hedef liste, {total_added} şarkı."
        ),
        (ResolvedLang::En, RouteActionKind::Move) => format!(
            "Staged bulk move across {touched_targets} playlists: {total_added} to add, {total_removed} to remove from source ({total_already} already in target)."
        ),
        (ResolvedLang::En, RouteActionKind::Copy) => {
            format!("Staged bulk copy across {touched_targets} playlists: {total_added} tracks.")
        }
    };
    *toast = Some(ToastState::staged(msg, last_eid));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ytm_ops::{RouteCandidate, RouteTrackMatch};

    fn dummy_track(id: &str, pos: usize) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: Vec::new(),
            album: None,
            duration_sec: None,
            release_year: None,
            set_video_id: Some(format!("sv_{id}")),
            position: pos,
            availability: ytm_core::TrackAvailability::Available,
            music_video_type: ytm_core::MusicVideoType::Unknown,
            thumbnail_url: None,
        }
    }

    fn cand(id: &str, title: &str, already: bool) -> RouteCandidate {
        RouteCandidate {
            target_playlist_id: id.into(),
            target_playlist_title: title.into(),
            matched_tracks: 3,
            artist_matches: 3,
            album_matches: 0,
            title_matches: 0,
            already_in_target: already,
            sample_evidence: "Artist".into(),
        }
    }

    #[test]
    fn collect_bulk_buckets_groups_by_top_target_and_skips_unmatched() {
        let plan = SmartRoutePlan {
            source_playlist_id: "SRC".into(),
            source_playlist_title: "Pool".into(),
            target_playlists_scanned: 2,
            matched_track_count: 2,
            multi_target_track_count: 0,
            already_in_target_track_count: 1,
            tracks: vec![
                RouteTrackMatch {
                    source_index: 0,
                    track: dummy_track("a", 0),
                    candidates: vec![cand("P1", "Rock", false)],
                },
                RouteTrackMatch {
                    source_index: 1,
                    track: dummy_track("b", 1),
                    candidates: vec![cand("P1", "Rock", true)],
                },
                RouteTrackMatch {
                    source_index: 2,
                    track: dummy_track("c", 2),
                    candidates: Vec::new(),
                },
            ],
        };
        let buckets = collect_bulk_buckets(&plan, &[0, 1, 2]);
        assert_eq!(buckets.len(), 1);
        assert_eq!(buckets[0].target_id, "P1");
        assert_eq!(buckets[0].tracks.len(), 2);
        assert_eq!(buckets[0].already_in_target_count, 1);

        // Even with an empty RAM playlist_cache, already_in_target track "b" must NOT be staged into AddTracks!
        let mut sq = SyncQueue::default();
        let mut toast = None;
        stage_bulk_transfers(
            Some(&plan),
            &HashMap::new(),
            buckets,
            RouteActionKind::Move,
            &mut sq,
            &mut toast,
            ResolvedLang::En,
        );
        let added_ids: Vec<String> = sq
            .entries()
            .iter()
            .filter_map(|e| match &e.op {
                StagedOp::AddTracks { tracks, .. } => Some(tracks),
                _ => None,
            })
            .flatten()
            .map(|t| t.video_id.clone())
            .collect();
        assert_eq!(added_ids, vec!["a".to_string()]);
    }
}
