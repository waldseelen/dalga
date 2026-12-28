//! Move between playlists: add to the target first, then remove only what really arrived there.

use std::collections::HashSet;

use ytm_core::{InnerTubeClientTrait, Playlist, Track};

use super::ops;
use crate::i18n::{ResolvedLang, txt};
use crate::state::WorkerEvent;

/// A track leaves `source` only when `target` already had it or the add accepted it. Tracks that
/// cannot be added (deleted, private, refused) stay where they are.
pub(super) async fn execute_move_tracks<C: InnerTubeClientTrait>(
    client: &C,
    (source_id, source): (&str, &Playlist),
    (target_id, target): (&str, &Playlist),
    tracks: &[Track],
    (tx, lang): super::Reporter<'_>,
) -> Result<(usize, usize), (usize, usize, String)> {
    let add_ids = ops::collect_add_ids(tracks, target, false);
    let mut arrived: HashSet<&str> = target.tracks.iter().map(|t| t.video_id.as_str()).collect();
    let mut chunks = 0usize;
    let mut confirmed = 0usize;
    if !add_ids.is_empty() {
        let added =
            ops::add_tracks_resilient(client, target_id, &add_ids, false, (tx, lang)).await?;
        if added.items == 0 {
            return Err((
                added.chunks,
                added.chunks.max(1),
                txt(
                    lang,
                    "Hedef listeye hiçbir şarkı eklenemedi. Eski listeden bir şey silinmedi.",
                    "No song could be added to the target playlist. Nothing was removed.",
                )
                .to_string(),
            ));
        }
        chunks += added.chunks;
        confirmed += added.items;
        arrived.extend(
            add_ids
                .iter()
                .filter(|id| !added.rejected.contains(id))
                .map(String::as_str),
        );
    }
    remove_arrived(
        client,
        (source_id, source),
        tracks,
        &arrived,
        (chunks, confirmed),
        (tx, lang),
    )
    .await
}

/// Take the songs in `arrived` out of the source and say how many had to stay.
pub(super) async fn remove_arrived<C: InnerTubeClientTrait>(
    client: &C,
    (source_id, source): (&str, &Playlist),
    tracks: &[Track],
    arrived: &HashSet<&str>,
    (mut chunks, confirmed): (usize, usize),
    (tx, lang): super::Reporter<'_>,
) -> Result<(usize, usize), (usize, usize, String)> {
    let leaving: Vec<Track> = tracks
        .iter()
        .filter(|t| arrived.contains(t.video_id.as_str()))
        .cloned()
        .collect();
    let staying = tracks.len() - leaving.len();
    if staying > 0 {
        let _ = tx.send(WorkerEvent::StatusToast {
            ok: false,
            message: match lang {
                ResolvedLang::Tr => format!("{staying} şarkı taşınamadı, eski listesinde kaldı."),
                ResolvedLang::En => {
                    format!("{staying} song(s) could not be moved and stay in the old playlist.")
                }
            },
        });
    }
    let remove_pairs = ops::resolve_remove_pairs(&leaving, source);
    if !remove_pairs.is_empty() {
        let report = client
            .remove_playlist_items_report(source_id, &remove_pairs)
            .await
            .map_err(|e| (chunks, chunks + 1, e.to_string()))?;
        if !report.is_complete_success() {
            return Err((
                chunks + report.succeeded_chunks(),
                chunks + report.total_chunks.max(1),
                report
                    .first_error()
                    .unwrap_or("Remove phase failed")
                    .to_string(),
            ));
        }
        chunks += report.succeeded_chunks();
    }
    Ok((chunks, confirmed))
}

#[cfg(test)]
#[path = "worker_sync_move_tests.rs"]
mod tests;
