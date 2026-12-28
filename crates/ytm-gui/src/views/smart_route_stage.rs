//! Turns Smart Route choices into pending changes. A move is one entry, so its two halves can
//! never be applied or undone separately.

use std::collections::{HashMap, HashSet};

use ytm_core::{Playlist, PlaylistPrivacy, Track};
use ytm_ops::{RouteActionKind, SmartRoutePlan, plan_route_transfer};

use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::sync_queue::{StagedOp, SyncQueue};

/// Songs to send to one playlist.
#[derive(Debug, Clone)]
pub struct RouteRequest {
    pub target_id: String,
    pub target_title: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Staged {
    sent: usize,
    /// Already in the target; a move only takes them out of the source.
    already: usize,
    /// Cannot be moved: unavailable, or the source entry has no id to remove it by.
    skipped: usize,
}

/// Queue every request and report the result in one toast.
pub fn stage_routes(
    plan: Option<&SmartRoutePlan>,
    playlist_cache: &HashMap<String, Playlist>,
    requests: &[RouteRequest],
    action: RouteActionKind,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    lang: ResolvedLang,
) {
    let Some(plan) = plan else {
        return;
    };
    let mut total = Staged::default();
    let mut last_id = None;
    for request in requests {
        let staged = stage_one(
            plan,
            playlist_cache,
            request,
            action,
            sync_queue,
            &mut last_id,
        );
        total.sent += staged.sent;
        total.already += staged.already;
        total.skipped += staged.skipped;
    }
    let target = match requests {
        [only] => format!("'{}'", only.target_title),
        many => format!("{} {}", many.len(), txt(lang, "liste", "playlists")),
    };
    let message = summary(lang, action, &target, &total);
    *toast = Some(if last_id.is_some() {
        ToastState::staged(message, last_id)
    } else {
        ToastState::info(false, message)
    });
}

fn stage_one(
    plan: &SmartRoutePlan,
    playlist_cache: &HashMap<String, Playlist>,
    request: &RouteRequest,
    action: RouteActionKind,
    sync_queue: &mut SyncQueue,
    last_id: &mut Option<u64>,
) -> Staged {
    let unloaded = Playlist {
        id: request.target_id.clone(),
        title: request.target_title.clone(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        track_count: 0,
        owned: true,
        tracks: Vec::new(),
    };
    let target = playlist_cache.get(&request.target_id).unwrap_or(&unloaded);
    // The scan read the stored copy of the target, which may not be loaded here. A song it holds as
    // the same video still goes through the move, which checks the live playlist before removing.
    let (mut same_video, mut other_version) = (HashSet::new(), HashSet::new());
    for entry in &plan.tracks {
        for c in &entry.candidates {
            if c.already_in_target && c.target_playlist_id == request.target_id {
                let ids = if c.same_video_in_target {
                    &mut same_video
                } else {
                    &mut other_version
                };
                ids.insert(entry.track.video_id.as_str());
            }
        }
    }
    same_video.extend(target.tracks.iter().map(|t| t.video_id.as_str()));
    let (present, absent): (Vec<Track>, Vec<Track>) =
        request.tracks.iter().cloned().partition(|t| {
            let id = t.video_id.as_str();
            same_video.contains(id) || other_version.contains(id)
        });
    let transfer = plan_route_transfer(
        &plan.source_playlist_id,
        &plan.source_playlist_title,
        target,
        &absent,
        action,
    );

    if action == RouteActionKind::Copy {
        let staged = Staged {
            sent: transfer.tracks_to_add.len(),
            already: request.tracks.len() - transfer.tracks_to_add.len(),
            skipped: 0,
        };
        if staged.sent > 0 {
            *last_id = Some(sync_queue.push(StagedOp::AddTracks {
                playlist_id: request.target_id.clone(),
                playlist_title: request.target_title.clone(),
                tracks: transfer.tracks_to_add,
                allow_duplicates: false,
            }));
        }
        return staged;
    }

    let (mut moving, mut redundant): (Vec<Track>, Vec<Track>) = present
        .into_iter()
        .filter(|t| t.set_video_id.is_some())
        .partition(|t| same_video.contains(t.video_id.as_str()));
    let same = moving.len();
    let in_loaded_target: HashSet<Option<&str>> = transfer
        .already_in_target_removed
        .iter()
        .map(|t| t.set_video_id.as_deref())
        .collect();
    for track in &transfer.tracks_to_remove_from_source {
        if in_loaded_target.contains(&track.set_video_id.as_deref()) {
            redundant.push(track.clone());
        } else if track.availability.is_available() {
            moving.push(track.clone());
        }
    }
    let staged = Staged {
        sent: moving.len() - same,
        already: redundant.len() + same,
        skipped: request.tracks.len() - moving.len() - redundant.len(),
    };
    if !redundant.is_empty() {
        *last_id = Some(sync_queue.push(StagedOp::RemoveTracks {
            playlist_id: plan.source_playlist_id.clone(),
            playlist_title: plan.source_playlist_title.clone(),
            tracks: redundant,
        }));
    }
    if !moving.is_empty() {
        *last_id = Some(sync_queue.push(StagedOp::MoveTracks {
            source_playlist_id: plan.source_playlist_id.clone(),
            source_playlist_title: plan.source_playlist_title.clone(),
            target_playlist_id: request.target_id.clone(),
            target_playlist_title: request.target_title.clone(),
            tracks: moving,
        }));
    }
    staged
}

fn summary(lang: ResolvedLang, action: RouteActionKind, target: &str, staged: &Staged) -> String {
    let Staged {
        sent,
        already,
        skipped,
    } = *staged;
    let moves = action == RouteActionKind::Move;
    let mut parts = Vec::new();
    if sent > 0 {
        parts.push(match (lang, moves) {
            (ResolvedLang::Tr, true) => {
                format!("{sent} şarkının {target} hedefine taşınması Değişiklikler'e eklendi.")
            }
            (ResolvedLang::Tr, false) => {
                format!("{sent} şarkının {target} hedefine kopyalanması Değişiklikler'e eklendi.")
            }
            (ResolvedLang::En, true) => {
                format!("Added a move of {sent} song(s) to {target} to Changes.")
            }
            (ResolvedLang::En, false) => {
                format!("Added a copy of {sent} song(s) to {target} to Changes.")
            }
        });
    }
    if already > 0 {
        parts.push(match (lang, moves) {
            (ResolvedLang::Tr, true) => {
                format!("{already} şarkı hedefte zaten var, yalnızca bu listeden silinecek.")
            }
            (ResolvedLang::Tr, false) => format!("{already} şarkı hedefte zaten var."),
            (ResolvedLang::En, true) => {
                format!("{already} already there, so only removed from this playlist.")
            }
            (ResolvedLang::En, false) => format!("{already} already there."),
        });
    }
    if skipped > 0 {
        parts.push(match lang {
            ResolvedLang::Tr => format!("{skipped} şarkı taşınamıyor, yerinde kalacak."),
            ResolvedLang::En => format!("{skipped} cannot be moved and will stay."),
        });
    }
    if parts.is_empty() {
        parts.push(txt(lang, "Gönderilecek şarkı yok.", "No songs to send.").to_string());
    }
    parts.join(" ")
}

#[cfg(test)]
#[path = "smart_route_stage_tests.rs"]
mod tests;
