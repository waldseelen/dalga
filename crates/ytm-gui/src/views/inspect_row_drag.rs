//! Which tracks an Inspector row drags or hands to its menu; copied only when that happens.

use std::collections::HashSet;

use eframe::egui;
use ytm_core::{Playlist, Track};

use crate::state::DragTrackPayload;

/// `track` alone, or every selected track in playlist order.
pub(super) fn picked_tracks(
    pl: &Playlist,
    track: &Track,
    whole_selection: bool,
    selected: &HashSet<usize>,
) -> Vec<Track> {
    if !whole_selection {
        return vec![track.clone()];
    }
    pl.tracks
        .iter()
        .filter(|item| selected.contains(&item.position))
        .cloned()
        .collect()
}

/// The payload for drag source `id`; empty (and free) unless that source is being dragged, which
/// is the only time egui stores it.
pub(super) fn drag_payload(
    ctx: &egui::Context,
    id: egui::Id,
    pl: &Playlist,
    track: &Track,
    whole_selection: bool,
    selected: &HashSet<usize>,
) -> DragTrackPayload {
    if !ctx.is_being_dragged(id) {
        return DragTrackPayload {
            source_playlist_id: String::new(),
            tracks: Vec::new(),
        };
    }
    DragTrackPayload {
        source_playlist_id: pl.id.clone(),
        tracks: picked_tracks(pl, track, whole_selection, selected),
    }
}
