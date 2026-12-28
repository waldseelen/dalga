use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use anyhow::Result;
use eframe::egui;
use ytm_core::{InnerTubeClientTrait, PlaylistFetchResult};
use ytm_ops::compute_minimal_moves;
use ytm_store::{SnapshotStore, SqliteStore};

use crate::i18n::{ResolvedLang, txt};
use crate::state::{DispatchEntryOutcome, WorkerEvent};
use crate::sync_queue::{StagedEntry, StagedOp};
use crate::worker_exec::{
    cache_fetched_playlist, emit_progress, execute_restore_snapshot, load_playlist_with_manifest,
    persist_staged_entries,
};

#[path = "worker_sync_create.rs"]
mod create;
#[path = "worker_sync_move.rs"]
mod moves;

/// Where progress and notices go, and in which language.
type Reporter<'a> = (&'a Sender<WorkerEvent>, ResolvedLang);
#[path = "worker_sync_ops.rs"]
pub(super) mod ops;

pub(crate) async fn execute_sync_queue<C: InnerTubeClientTrait>(
    client: &C,
    store: &SqliteStore,
    entries: &[StagedEntry],
    (tx, lang): Reporter<'_>,
    ctx: &egui::Context,
) -> Result<(String, Vec<String>)> {
    let total = entries.len().max(1);
    let mut snapshotted: HashSet<String> = HashSet::new();
    let mut touched_ids: Vec<String> = Vec::new();
    let mut completed_ids: HashSet<u64> = HashSet::new();
    let mut created_any = false;

    for (idx, entry) in entries.iter().enumerate() {
        emit_progress(
            tx,
            ctx,
            idx,
            total,
            format!(
                "{}/{total} · {}: {}",
                idx + 1,
                entry.op.target_label(),
                entry.op.summary(lang)
            ),
        );
        let outcome = execute_single_entry(
            client,
            store,
            entry,
            &mut snapshotted,
            &mut touched_ids,
            &mut created_any,
            (tx, lang),
        )
        .await;
        let _ = tx.send(WorkerEvent::SyncEntryFinished {
            entry_id: entry.id,
            outcome: outcome.clone(),
        });

        match outcome {
            DispatchEntryOutcome::Succeeded { .. } => {
                completed_ids.insert(entry.id);
                let remaining: Vec<StagedEntry> = entries
                    .iter()
                    .filter(|e| !completed_ids.contains(&e.id))
                    .cloned()
                    .collect();
                let _ = persist_staged_entries(store, &remaining);
            }
            DispatchEntryOutcome::AbortedDrift { reason, .. } => {
                anyhow::bail!("{reason}");
            }
            DispatchEntryOutcome::Failed { error, .. } => {
                anyhow::bail!("{error}");
            }
        }
    }

    if created_any && !touched_ids.iter().any(|id| id == "__LIBRARY__") {
        touched_ids.push("__LIBRARY__".to_string());
    }
    emit_progress(
        tx,
        ctx,
        total,
        total,
        txt(lang, "Tamamlandı", "Done").to_string(),
    );
    Ok((
        format!(
            "YouTube Music: {} {}",
            completed_ids.len(),
            txt(lang, "değişiklik uygulandı.", "change(s) applied.")
        ),
        touched_ids,
    ))
}

async fn execute_single_entry<C: InnerTubeClientTrait>(
    client: &C,
    store: &SqliteStore,
    entry: &StagedEntry,
    snapshotted: &mut HashSet<String>,
    touched_ids: &mut Vec<String>,
    created_any: &mut bool,
    (tx, lang): Reporter<'_>,
) -> DispatchEntryOutcome {
    let pids = ops::preflight_pids(&entry.op);
    let mut live_by_id: HashMap<String, PlaylistFetchResult> = HashMap::new();

    for pid in &pids {
        let fetched = match load_playlist_with_manifest(client, pid).await {
            Ok(f) => f,
            Err(e) => {
                return ops::failed_outcome(
                    entry.id,
                    0,
                    1,
                    format!("Pre-flight fetch '{pid}': {e}"),
                );
            }
        };
        if fetched.manifest.completeness.is_mutation_locked() {
            return DispatchEntryOutcome::AbortedDrift {
                entry_id: entry.id,
                reason: format!(
                    "Playlist '{pid}' fetch is incomplete ({:?}); mutation locked.",
                    fetched.manifest.completeness
                ),
            };
        }
        if pid.eq_ignore_ascii_case("LM") || !fetched.playlist.owned {
            return DispatchEntryOutcome::AbortedDrift {
                entry_id: entry.id,
                reason: format!(
                    "Playlist '{}' is read-only (Liked Songs or non-owned) and cannot be edited remotely.",
                    fetched.playlist.title
                ),
            };
        }
        if !snapshotted.contains(*pid) {
            if let Err(e) = store.save_snapshot(&fetched.playlist, "pre-sync").await {
                return ops::failed_outcome(
                    entry.id,
                    0,
                    1,
                    format!("Mandatory pre-sync snapshot failed for '{pid}': {e}"),
                );
            }
            snapshotted.insert((*pid).to_string());
        }
        if !touched_ids.iter().any(|id| id == pid) {
            touched_ids.push((*pid).to_string());
        }
        live_by_id.insert((*pid).to_string(), fetched);
    }

    let exec_res = dispatch_op(
        client,
        store,
        &entry.op,
        &live_by_id,
        touched_ids,
        created_any,
        (tx, lang),
    )
    .await;
    let (chunks_sent, confirmed_items) = match exec_res {
        Ok(counts) => counts,
        Err(DispatchStop::Drift(reason)) => {
            return DispatchEntryOutcome::AbortedDrift {
                entry_id: entry.id,
                reason,
            };
        }
        Err(DispatchStop::Fail(completed_chunks, total_chunks, error)) => {
            return DispatchEntryOutcome::Failed {
                entry_id: entry.id,
                completed_chunks,
                total_chunks,
                error,
            };
        }
    };

    let mut readback_verified = true;
    if !matches!(entry.op, StagedOp::DeletePlaylist { .. }) {
        for pid in &pids {
            match load_playlist_with_manifest(client, pid).await {
                Ok(after) => {
                    cache_fetched_playlist(store, &after, tx);
                    let _ = tx.send(WorkerEvent::PlaylistLoaded {
                        playlist_id: (*pid).to_string(),
                        result: Ok(after.playlist),
                    });
                }
                Err(_) => readback_verified = false,
            }
        }
    }

    DispatchEntryOutcome::Succeeded {
        entry_id: entry.id,
        chunks_sent,
        confirmed_items,
        readback_verified,
    }
}

enum DispatchStop {
    Drift(String),
    Fail(usize, usize, String),
}

async fn dispatch_op<C: InnerTubeClientTrait>(
    client: &C,
    store: &SqliteStore,
    op: &StagedOp,
    live_by_id: &HashMap<String, PlaylistFetchResult>,
    touched_ids: &mut Vec<String>,
    created_any: &mut bool,
    (tx, lang): Reporter<'_>,
) -> Result<(usize, usize), DispatchStop> {
    match op {
        StagedOp::Reorder {
            playlist_id,
            target_set_video_ids,
            ..
        } => {
            let live = &live_by_id[playlist_id].playlist;
            let live_sids: Vec<String> = live
                .tracks
                .iter()
                .filter_map(|t| t.set_video_id.clone())
                .collect();
            if !ops::same_multiset(&live_sids, target_set_video_ids)
                || live_sids.len() != live.tracks.len()
            {
                return Err(DispatchStop::Drift(format!(
                    "Playlist '{playlist_id}' changed remotely since staging; re-stage Sort."
                )));
            }
            let (_, moves) = compute_minimal_moves(&live_sids, target_set_video_ids);
            if moves.is_empty() {
                Ok((0, 0))
            } else {
                ops::report_result(client.move_playlist_items_report(playlist_id, &moves).await)
                    .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
            }
        }
        StagedOp::AddTracks {
            playlist_id,
            tracks,
            allow_duplicates,
            ..
        } => {
            let ids =
                ops::collect_add_ids(tracks, &live_by_id[playlist_id].playlist, *allow_duplicates);
            ops::add_tracks_resilient(client, playlist_id, &ids, *allow_duplicates, (tx, lang))
                .await
                .map(|added| (added.chunks, added.items))
                .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
        }
        StagedOp::RemoveTracks {
            playlist_id,
            tracks,
            ..
        } => {
            let pairs = ops::resolve_remove_pairs(tracks, &live_by_id[playlist_id].playlist);
            if pairs.is_empty() {
                Ok((0, 0))
            } else {
                ops::report_result(
                    client
                        .remove_playlist_items_report(playlist_id, &pairs)
                        .await,
                )
                .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
            }
        }
        StagedOp::MoveTracks {
            source_playlist_id,
            target_playlist_id,
            tracks,
            ..
        } => {
            let source = &live_by_id[source_playlist_id].playlist;
            let target = &live_by_id[target_playlist_id].playlist;
            moves::execute_move_tracks(
                client,
                (source_playlist_id, source),
                (target_playlist_id, target),
                tracks,
                (tx, lang),
            )
            .await
            .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
        }
        StagedOp::CreatePlaylist {
            title,
            description,
            privacy,
            tracks,
        } => {
            let new = (title.as_str(), description.as_str(), *privacy);
            create::create_playlist(client, new, tracks, (touched_ids, created_any))
                .await
                .map(|(_, count)| (1, count))
                .map_err(|e| DispatchStop::Fail(0, 1, e.to_string()))
        }
        StagedOp::MoveToNewPlaylist {
            source_playlist_id,
            title,
            description,
            privacy,
            tracks,
            ..
        } => {
            let new = (title.as_str(), description.as_str(), *privacy);
            let created = create::create_playlist(client, new, tracks, (touched_ids, created_any))
                .await
                .map_err(|e| DispatchStop::Fail(0, 1, e.to_string()))?;
            let live = &live_by_id[source_playlist_id].playlist;
            let source = (source_playlist_id.as_str(), live);
            create::empty_into_new(client, source, created, tracks, (tx, lang))
                .await
                .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
        }
        StagedOp::UpdatePlaylistMeta {
            playlist_id,
            title,
            description,
            privacy,
            ..
        } => client
            .update_playlist_metadata(
                playlist_id,
                title.as_deref(),
                description.as_deref(),
                *privacy,
            )
            .await
            .map(|()| {
                *created_any = true;
                (1, 1)
            })
            .map_err(|e| DispatchStop::Fail(0, 1, e.to_string())),
        StagedOp::DeletePlaylist { playlist_id, .. } => client
            .delete_playlist(playlist_id)
            .await
            .map(|()| {
                let _ = store.delete_cached_playlist(playlist_id);
                *created_any = true;
                (1, 1)
            })
            .map_err(|e| DispatchStop::Fail(0, 1, e.to_string())),
        StagedOp::RestoreSnapshot { snapshot_id, .. } => {
            execute_restore_snapshot(client, store, snapshot_id)
                .await
                .map(|_| (1, 1))
                .map_err(|e| DispatchStop::Fail(0, 1, e.to_string()))
        }
        StagedOp::SetLikeStatus {
            video_id, liked, ..
        } => {
            let one = std::slice::from_ref(video_id);
            ops::execute_set_like_status_batch(client, one, *liked, touched_ids)
                .await
                .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e))
        }
        StagedOp::SetLikeStatusBatch {
            video_ids, liked, ..
        } => ops::execute_set_like_status_batch(client, video_ids, *liked, touched_ids)
            .await
            .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e)),
        StagedOp::UpgradeTracks {
            playlist_id,
            upgrades,
            preserve_position,
            ..
        } => ops::execute_upgrade_tracks(
            client,
            playlist_id,
            upgrades,
            *preserve_position,
            &live_by_id[playlist_id].playlist,
        )
        .await
        .map_err(|(c, t, e)| DispatchStop::Fail(c, t, e)),
    }
}
