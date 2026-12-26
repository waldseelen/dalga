//! Which tracks an Inspector row drags or hands to its menu; copied only when that happens.

use std::collections::HashSet;

use ytm_core::{Playlist, Track};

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
