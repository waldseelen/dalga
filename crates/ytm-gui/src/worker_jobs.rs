use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_enrich::{EnrichmentService, MetadataProvider, ReqwestEnrichmentHttp};
use ytm_ops::{SortField, plan_dedupe, plan_set_op, plan_smart_route, plan_sort};

use ytm_store::SnapshotStore;

use crate::i18n::{resolve_lang, txt};
use crate::state::{ConfirmedMutation, WorkerCmd, WorkerEvent};
use crate::worker::BackendState;
use crate::worker_exec::{emit_progress, load_playlist, run_confirmed_mutation};
use crate::worker_media::NOT_SIGNED_IN;
use crate::worker_plans::{
    GenreSplitJobEnv, build_matcher, plan_genre_split_inner, scan_health_inner,
};

/// Dispatches Lane 2 cancellable background planning jobs (`Dedupe`, `Sort`, `SetOp`, `Health`, `GenreSplit`).
pub(crate) async fn handle_background_job(
    state: &mut BackendState,
    cmd: WorkerCmd,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Option<WorkerCmd> {
    let lang = resolve_lang(state.config.ui_lang);
    match cmd {
        WorkerCmd::PlanDedupe {
            playlist_id,
            config,
        } => {
            let Some(client) = state.client.as_ref().map(Arc::clone) else {
                let _ = tx.send(WorkerEvent::DedupePlanned(
                    playlist_id,
                    Err(NOT_SIGNED_IN.to_string()),
                ));
                return None;
            };
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = async {
                    let pl = load_playlist(client.as_ref(), &playlist_id).await?;
                    Ok::<_, anyhow::Error>(plan_dedupe(&pl, &config)?)
                }
                .await
                .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::DedupePlanned(playlist_id, res));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::PlanSmartRoute {
            playlist_id,
            source,
            config,
        } => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
                    let targets = store.load_all_cached_playlists()?;
                    Ok(plan_smart_route(&source, &targets, &config)?)
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|inner| inner.map_err(|e| e.to_string()));
                let _ = tx.send(WorkerEvent::SmartRoutePlanned(playlist_id, res));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::PlanSort { playlist_id, spec } => {
            let Some(client) = state.client.as_ref().map(Arc::clone) else {
                let _ = tx.send(WorkerEvent::SortPlanned(
                    playlist_id,
                    Err(NOT_SIGNED_IN.to_string()),
                ));
                return None;
            };
            let (job_id, cancel) = state.allocate_job();
            let store = Arc::clone(&state.store);
            let paths = state.paths.clone();
            let enrich_cfg = state.config.enrichment.clone();
            let tx = tx.clone();
            let ctx = ctx.clone();
            let _ = tx.send(WorkerEvent::JobStarted {
                job_id,
                label: txt(lang, "Sıra hazırlanıyor", "Preparing order").to_string(),
            });
            tokio::spawn(async move {
                let res = async {
                    let pl = load_playlist(client.as_ref(), &playlist_id).await?;
                    let genre_map = if spec.keys.iter().any(|k| k.field == SortField::Genre) {
                        let matcher = build_matcher(None, &paths)?;
                        let svc = EnrichmentService::new(
                            store,
                            ReqwestEnrichmentHttp::new()?,
                            enrich_cfg,
                            matcher,
                        );
                        let mut map = HashMap::new();
                        let total = pl.tracks.len().max(1);
                        for (idx, t) in pl.tracks.iter().enumerate() {
                            if cancel.load(Ordering::Relaxed) {
                                anyhow::bail!("{}", txt(lang, "Durduruldu.", "Stopped."));
                            }
                            if idx % 5 == 0 {
                                emit_progress(
                                    &tx,
                                    &ctx,
                                    idx,
                                    total,
                                    format!(
                                        "{} {}/{total}",
                                        txt(lang, "Tür aranıyor", "Looking up genre"),
                                        idx + 1
                                    ),
                                );
                            }
                            let meta = svc.enrich_track(t).await?;
                            map.insert(t.video_id.clone(), meta.primary_genre);
                        }
                        Some(map)
                    } else {
                        None
                    };
                    Ok::<_, anyhow::Error>(plan_sort(&pl, &spec, genre_map.as_ref())?)
                }
                .await
                .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::SortPlanned(playlist_id, res));
                let _ = tx.send(WorkerEvent::JobEnded(job_id));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::PlanSetOp {
            op,
            mode,
            playlist_a,
            playlist_b,
            target,
        } => {
            let Some(client) = state.client.as_ref().map(Arc::clone) else {
                let _ = tx.send(WorkerEvent::SetOpPlanned(Err(NOT_SIGNED_IN.to_string())));
                return None;
            };
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = async {
                    let a = load_playlist(client.as_ref(), &playlist_a).await?;
                    let b = load_playlist(client.as_ref(), &playlist_b).await?;
                    Ok::<_, anyhow::Error>(plan_set_op(op, mode, &a, &b, target, 0.90)?)
                }
                .await
                .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::SetOpPlanned(res));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::ScanHealth {
            playlist_id,
            find_official,
        } => {
            let Some(client) = state.client.as_ref().map(Arc::clone) else {
                let _ = tx.send(WorkerEvent::HealthScanned(
                    playlist_id,
                    Err(NOT_SIGNED_IN.to_string()),
                ));
                return None;
            };
            let (job_id, _cancel) = state.allocate_job();
            let tx = tx.clone();
            let ctx = ctx.clone();
            let _ = tx.send(WorkerEvent::JobStarted {
                job_id,
                label: txt(lang, "Liste kontrol ediliyor", "Checking playlist").to_string(),
            });
            tokio::spawn(async move {
                let res = scan_health_inner(
                    client.as_ref(),
                    &playlist_id,
                    find_official,
                    lang,
                    &tx,
                    &ctx,
                )
                .await
                .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::HealthScanned(playlist_id, res));
                let _ = tx.send(WorkerEvent::JobEnded(job_id));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::PlanGenreSplit {
            playlist_id,
            min_tracks,
            custom_genres_path,
        } => {
            let Some(client) = state.client.as_ref().map(Arc::clone) else {
                let _ = tx.send(WorkerEvent::GenreSplitPlanned(
                    playlist_id,
                    Err(NOT_SIGNED_IN.to_string()),
                ));
                return None;
            };
            let (job_id, cancel) = state.allocate_job();
            let env = GenreSplitJobEnv {
                store: Arc::clone(&state.store),
                paths: state.paths.clone(),
                enrich_cfg: state.config.enrichment.clone(),
                tx: tx.clone(),
                ctx: ctx.clone(),
                lang,
            };
            let tx = tx.clone();
            let ctx = ctx.clone();
            let _ = tx.send(WorkerEvent::JobStarted {
                job_id,
                label: txt(lang, "Türler aranıyor", "Looking up genres").to_string(),
            });
            tokio::spawn(async move {
                let res = plan_genre_split_inner(
                    client.as_ref(),
                    env,
                    &playlist_id,
                    min_tracks,
                    custom_genres_path.as_deref(),
                    &cancel,
                )
                .await
                .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::GenreSplitPlanned(playlist_id, res));
                let _ = tx.send(WorkerEvent::JobEnded(job_id));
                ctx.request_repaint();
            });
            None
        }
        other => Some(other),
    }
}

/// Spawns Lane 3 serialized remote mutation execution.
pub(crate) fn spawn_execute_mutation(
    state: &BackendState,
    mutation: ConfirmedMutation,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let Some(client) = state.client.as_ref().map(Arc::clone) else {
        let _ = tx.send(WorkerEvent::MutationFinished {
            ok: false,
            message: NOT_SIGNED_IN.to_string(),
            reload_ids: Vec::new(),
        });
        return;
    };
    let lang = resolve_lang(state.config.ui_lang);
    let store = Arc::clone(&state.store);
    let mlock = Arc::clone(&state.mutation_lock);
    let tx = tx.clone();
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let _guard = mlock.lock().await;
        let event = match run_confirmed_mutation(client.as_ref(), &store, mutation, &tx, &ctx, lang)
            .await
        {
            Ok((message, reload_ids)) => WorkerEvent::MutationFinished {
                ok: true,
                message,
                reload_ids,
            },
            Err(e) => WorkerEvent::MutationFinished {
                ok: false,
                message: format!("{}: {e}", txt(lang, "Gönderilemedi", "Could not send")),
                reload_ids: Vec::new(),
            },
        };
        let _ = tx.send(event);
        if let Ok(snaps) = store.list_snapshots(None).await {
            let _ = tx.send(WorkerEvent::SnapshotsLoaded(Ok(snaps)));
        }
        ctx.request_repaint();
    });
}
