//! Background Tokio worker lane for Phase 5.6 Watch & Download (`ytm-media` + SQLite `v7`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use ytm_media::{
    DownloadJob, DownloadSpec, JobId, JobQueue, JobState, percent, probe, run_download,
};
use ytm_store::{DownloadJobRow, SqliteStore};

use crate::dep_check::DepKind;
use crate::dep_paths::resolve_tool_binary;
use crate::media_source::{MediaSource, PlayableItem};
use crate::state::{WorkerCmd, WorkerEvent};
use crate::worker::BackendState;

/// Shared state for bounded concurrent downloads inside the worker runtime.
pub(crate) struct MediaDlManager {
    queue: Arc<Mutex<JobQueue>>,
    cancels: Arc<Mutex<HashMap<JobId, Arc<AtomicBool>>>>,
    hydrated: bool,
}

impl Default for MediaDlManager {
    fn default() -> Self {
        Self {
            queue: Arc::new(Mutex::new(JobQueue::default())),
            cancels: Arc::new(Mutex::new(HashMap::new())),
            hydrated: false,
        }
    }
}

/// Dispatch Watch & Download commands. Returns `Some(cmd)` if unrelated.
pub(crate) fn handle_media_dl_cmd(
    state: &mut BackendState,
    cmd: WorkerCmd,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Option<WorkerCmd> {
    match cmd {
        WorkerCmd::MediaLoadJobs => {
            ensure_hydrated(state);
            emit_jobs(&state.media_dl, tx, ctx);
            pump_queue(state, tx, ctx);
            None
        }
        WorkerCmd::MediaPickFolder => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                if let Some(handle) = rfd::AsyncFileDialog::new().pick_folder().await {
                    let _ = tx.send(WorkerEvent::MediaFolderPicked(handle.path().to_path_buf()));
                    ctx.request_repaint();
                }
            });
            None
        }
        WorkerCmd::MediaProbe { url } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let Some(yt_dlp) = resolve_tool_binary(DepKind::YtDlp) else {
                    let _ = tx.send(WorkerEvent::MediaProbed(
                        url,
                        Err(
                            "yt-dlp not found. Open Settings -> System Check to install it.".into(),
                        ),
                    ));
                    ctx.request_repaint();
                    return;
                };
                let res = probe(&PathBuf::from(yt_dlp), &url)
                    .await
                    .map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::MediaProbed(url, res));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::MediaEnqueue { title, spec } => {
            ensure_hydrated(state);
            let now = chrono::Utc::now().timestamp();
            let push_res = state
                .media_dl
                .queue
                .lock()
                .expect("dl queue lock")
                .push(title, spec, now);
            match push_res {
                Ok(id) => {
                    persist_job_by_id(&state.store, &state.media_dl, id);
                    emit_jobs(&state.media_dl, tx, ctx);
                    pump_queue(state, tx, ctx);
                }
                Err(err) => {
                    let _ = tx.send(WorkerEvent::StatusToast {
                        ok: false,
                        message: err.to_string(),
                    });
                    ctx.request_repaint();
                }
            }
            None
        }
        WorkerCmd::MediaEnqueueTorrent { input, out_dir } => {
            let aria2c = resolve_tool_binary(DepKind::Aria2c);
            match crate::worker_torrent::plan_enqueue(&input, &out_dir, aria2c.as_deref()) {
                Ok((title, spec)) => {
                    return handle_media_dl_cmd(
                        state,
                        WorkerCmd::MediaEnqueue { title, spec },
                        tx,
                        ctx,
                    );
                }
                Err(reason) => {
                    let _ = tx.send(WorkerEvent::MediaTorrentRejected(reason));
                    ctx.request_repaint();
                }
            }
            None
        }
        WorkerCmd::MediaCancel { id } => {
            let now = chrono::Utc::now().timestamp();
            if let Some(flag) = state.media_dl.cancels.lock().expect("cancels").get(&id) {
                flag.store(true, Ordering::Relaxed);
            }
            state
                .media_dl
                .queue
                .lock()
                .expect("dl queue lock")
                .cancel(id, now);
            persist_job_by_id(&state.store, &state.media_dl, id);
            emit_jobs(&state.media_dl, tx, ctx);
            pump_queue(state, tx, ctx);
            None
        }
        WorkerCmd::MediaRetry { id } => {
            let now = chrono::Utc::now().timestamp();
            if state
                .media_dl
                .queue
                .lock()
                .expect("dl queue lock")
                .retry(id, now)
            {
                persist_job_by_id(&state.store, &state.media_dl, id);
                emit_jobs(&state.media_dl, tx, ctx);
                pump_queue(state, tx, ctx);
            }
            None
        }
        WorkerCmd::WatchOpen { url, add_to_queue } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let title = match resolve_tool_binary(DepKind::YtDlp) {
                    Some(bin) => probe(&PathBuf::from(bin), &url)
                        .await
                        .map(|p| p.title)
                        .unwrap_or_else(|_| url.clone()),
                    None => url.clone(),
                };
                let item = PlayableItem {
                    title,
                    artists: Vec::new(),
                    album: None,
                    duration_sec: None,
                    artwork: None,
                    set_video_id: None,
                    source: MediaSource::Video {
                        source: url,
                        is_local: false,
                    },
                };
                let _ = tx.send(WorkerEvent::WatchResolved { item, add_to_queue });
                ctx.request_repaint();
            });
            None
        }
        other => Some(other),
    }
}

fn ensure_hydrated(state: &mut BackendState) {
    if state.media_dl.hydrated {
        return;
    }
    state.media_dl.hydrated = true;
    let rows = state.store.load_download_jobs().unwrap_or_default();
    let jobs: Vec<DownloadJob> = rows
        .into_iter()
        .filter_map(|r| {
            let spec: DownloadSpec = serde_json::from_str(&r.spec_json).ok()?;
            let job_state: JobState = serde_json::from_str(&r.state_json).ok()?;
            Some(DownloadJob {
                id: JobId(r.id.max(0) as u64),
                title: r.title,
                spec,
                state: job_state,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
        })
        .collect();
    state
        .media_dl
        .queue
        .lock()
        .expect("dl queue lock")
        .hydrate(jobs);
}

fn pump_queue(state: &BackendState, tx: &Sender<WorkerEvent>, ctx: &egui::Context) {
    loop {
        let now = chrono::Utc::now().timestamp();
        let next = state
            .media_dl
            .queue
            .lock()
            .expect("dl queue lock")
            .next_runnable(now);
        let Some((id, spec)) = next else {
            break;
        };
        persist_job_by_id(&state.store, &state.media_dl, id);
        emit_jobs(&state.media_dl, tx, ctx);

        let cancel = Arc::new(AtomicBool::new(false));
        state
            .media_dl
            .cancels
            .lock()
            .expect("cancels")
            .insert(id, Arc::clone(&cancel));

        let queue = Arc::clone(&state.media_dl.queue);
        let cancels = Arc::clone(&state.media_dl.cancels);
        let store = Arc::clone(&state.store);
        let tx = tx.clone();
        let ctx = ctx.clone();

        tokio::spawn(async move {
            let res = execute_one_job(id, &spec, cancel, &queue, &tx, &ctx).await;
            cancels.lock().expect("cancels").remove(&id);
            let done_now = chrono::Utc::now().timestamp();
            let mapped = res.map_err(|e| ("error".to_string(), e));
            let snapshot_jobs = {
                let mut q = queue.lock().expect("dl queue lock");
                q.finish(id, mapped, done_now);
                if let Some(job) = q.get(id) {
                    save_job(&store, job);
                }
                q.jobs().to_vec()
            };
            let _ = tx.send(WorkerEvent::MediaJobsUpdated(snapshot_jobs));
            ctx.request_repaint();
        });
    }
}

async fn execute_one_job(
    id: JobId,
    spec: &DownloadSpec,
    cancel: Arc<AtomicBool>,
    queue: &Arc<Mutex<JobQueue>>,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    if ytm_media::looks_like_torrent(&spec.url) {
        return crate::worker_torrent::execute(id, spec, cancel, queue, tx, ctx).await;
    }
    let yt_dlp = resolve_tool_binary(DepKind::YtDlp)
        .ok_or_else(|| "yt-dlp not found (open System Check)".to_string())?;
    let ffmpeg = resolve_tool_binary(DepKind::Ffmpeg)
        .ok_or_else(|| "ffmpeg not found (open System Check)".to_string())?;
    let mut last_emit = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);

    run_download(
        &PathBuf::from(yt_dlp),
        &PathBuf::from(ffmpeg),
        spec,
        cancel,
        |p| {
            if last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                let now = chrono::Utc::now().timestamp();
                let jobs = {
                    let mut q = queue.lock().expect("dl queue lock");
                    q.set_progress(id, percent(&p), p.speed_bps, p.eta_sec, now);
                    q.jobs().to_vec()
                };
                let _ = tx.send(WorkerEvent::MediaJobsUpdated(jobs));
                ctx.request_repaint();
            }
        },
    )
    .await
    .map_err(|e| e.to_string())
}

fn emit_jobs(mgr: &MediaDlManager, tx: &Sender<WorkerEvent>, ctx: &egui::Context) {
    let jobs = mgr.queue.lock().expect("dl queue lock").jobs().to_vec();
    let _ = tx.send(WorkerEvent::MediaJobsUpdated(jobs));
    ctx.request_repaint();
}

fn persist_job_by_id(store: &SqliteStore, mgr: &MediaDlManager, id: JobId) {
    if let Some(job) = mgr.queue.lock().expect("dl queue lock").get(id) {
        save_job(store, job);
    }
}

fn save_job(store: &SqliteStore, job: &DownloadJob) {
    if let (Ok(spec_json), Ok(state_json)) = (
        serde_json::to_string(&job.spec),
        serde_json::to_string(&job.state),
    ) {
        let _ = store.save_download_job(&DownloadJobRow {
            id: job.id.0 as i64,
            title: job.title.clone(),
            url: job.spec.url.clone(),
            spec_json,
            state_json,
            created_at: job.created_at,
            updated_at: job.updated_at,
        });
    }
}
