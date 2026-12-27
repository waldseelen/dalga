//! Cached diff computation helpers for `views::split_diff`.

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui;
use ytm_core::{Playlist, Track};

use crate::state::DraftRevision;
use crate::views::split_pane::track_key;

type SplitDiffKey = (String, String, DraftRevision, bool, usize, usize);

#[derive(Clone)]
pub(super) struct SplitDiffComputed {
    pub keys_a: Arc<HashSet<String>>,
    pub keys_b: Arc<HashSet<String>>,
    pub only_a_tracks: Arc<Vec<Track>>,
    pub only_b_tracks: Arc<Vec<Track>>,
    pub both_count: usize,
}

fn compute_split_diff(pl_a: &Playlist, pl_b: &Playlist, fuzzy: bool) -> SplitDiffComputed {
    let a_track_keys: Vec<String> = pl_a.tracks.iter().map(|t| track_key(t, fuzzy)).collect();
    let b_track_keys: Vec<String> = pl_b.tracks.iter().map(|t| track_key(t, fuzzy)).collect();
    let keys_a: HashSet<String> = a_track_keys.iter().cloned().collect();
    let keys_b: HashSet<String> = b_track_keys.iter().cloned().collect();

    let mut only_a_tracks = Vec::new();
    let mut both_count = 0usize;
    for (t, key) in pl_a.tracks.iter().zip(&a_track_keys) {
        if keys_b.contains(key) {
            both_count += 1;
        } else {
            only_a_tracks.push(t.clone());
        }
    }
    let only_b_tracks: Vec<Track> = pl_b
        .tracks
        .iter()
        .zip(&b_track_keys)
        .filter(|(_, key)| !keys_a.contains(*key))
        .map(|(t, _)| t.clone())
        .collect();

    SplitDiffComputed {
        keys_a: Arc::new(keys_a),
        keys_b: Arc::new(keys_b),
        only_a_tracks: Arc::new(only_a_tracks),
        only_b_tracks: Arc::new(only_b_tracks),
        both_count,
    }
}

pub(super) fn cached_split_diff(
    ctx: &egui::Context,
    pl_a: &Playlist,
    pl_b: &Playlist,
    revision: DraftRevision,
    fuzzy: bool,
) -> SplitDiffComputed {
    let key: SplitDiffKey = (
        pl_a.id.clone(),
        pl_b.id.clone(),
        revision,
        fuzzy,
        pl_a.tracks.len(),
        pl_b.tracks.len(),
    );
    let memo_id = egui::Id::new("split_diff_memo");
    ctx.data_mut(|data| {
        if let Some((cached_key, computed)) =
            data.get_temp::<(SplitDiffKey, SplitDiffComputed)>(memo_id)
            && cached_key == key
        {
            return computed;
        }
        let computed = compute_split_diff(pl_a, pl_b, fuzzy);
        data.insert_temp(memo_id, (key, computed.clone()));
        computed
    })
}
