use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use eframe::egui;
use notify::{RecursiveMode, Watcher};
use ytm_store::export_local_playlist_m3u8;

use crate::state::{WorkerCmd, WorkerEvent};
use crate::worker::BackendState;

/// Dispatch Local Library worker commands (Tasks 28.1–28.4). Returns `Some(cmd)` if unrelated.
pub(crate) fn handle_local_cmd(
    state: &mut BackendState,
    cmd: WorkerCmd,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Option<WorkerCmd> {
    match cmd {
        WorkerCmd::LocalLoadIndex => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let tracks = store.load_local_tracks().unwrap_or_default();
                let playlists = store.load_local_playlists().unwrap_or_default();
                let _ = tx.send(WorkerEvent::LocalLibraryLoaded { tracks, playlists });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::LocalPickFolder => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                if let Some(handle) = rfd::AsyncFileDialog::new().pick_folder().await {
                    let _ = tx.send(WorkerEvent::LocalFolderPicked(handle.path().to_path_buf()));
                    ctx.request_repaint();
                }
            });
            None
        }
        WorkerCmd::ExpandDrop { seq, paths } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::task::spawn_blocking(move || {
                let items = ytm_store::expand_drop_paths(&paths)
                    .iter()
                    .map(|p| crate::media_source::PlayableItem::from_local_path(p))
                    .collect();
                let _ = tx.send(WorkerEvent::DropExpanded { seq, items });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::LocalScanFolders(folders) => {
            state.config.watched_folders = folders
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            crate::worker_config::save_config(&state.paths, &state.config, tx);
            let artwork_dir = state.paths.data_dir().join("artwork");
            spawn_local_scan(
                Arc::clone(&state.store),
                folders.clone(),
                Some(artwork_dir.clone()),
                tx.clone(),
                ctx.clone(),
            );
            if let Some(prev) = state.folder_watcher_stop.take() {
                prev.store(true, Ordering::Relaxed);
            }
            state.folder_watcher_stop = spawn_folder_watcher(
                folders,
                Arc::clone(&state.store),
                Some(artwork_dir),
                tx.clone(),
                ctx.clone(),
            );
            None
        }
        WorkerCmd::LocalSavePlaylist(playlist) => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let _ = store.save_local_playlist(&playlist);
                let tracks = store.load_local_tracks().unwrap_or_default();
                let playlists = store.load_local_playlists().unwrap_or_default();
                let _ = tx.send(WorkerEvent::LocalLibraryLoaded { tracks, playlists });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::LocalExportPlaylistM3u8 { path, track_paths } => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let index = store.load_local_tracks().unwrap_or_default();
                let body = export_local_playlist_m3u8(&track_paths, &index);
                let (ok, message) = match tokio::fs::write(&path, body).await {
                    Ok(()) => (
                        true,
                        format!(
                            "Exported local playlist ({} tracks) to {}.",
                            track_paths.len(),
                            path.display()
                        ),
                    ),
                    Err(e) => (false, format!("Local M3U8 export failed: {e}")),
                };
                let _ = tx.send(WorkerEvent::StatusToast { ok, message });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::LocalLoadFavorites => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let favs = store.load_local_favorites().unwrap_or_default();
                let _ = tx.send(WorkerEvent::LocalFavoritesLoaded(favs));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::LocalToggleFavorite { path } => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let now = chrono::Utc::now().timestamp();
                let _ = store.toggle_local_favorite(&path, now);
                let favs = store.load_local_favorites().unwrap_or_default();
                let _ = tx.send(WorkerEvent::LocalFavoritesLoaded(favs));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::InstallDependency(kind) => {
            let bin_dir = state.paths.bin_dir();
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = crate::dep_installer::install_dependency(kind, &bin_dir)
                    .await
                    .map(|p| p.to_string_lossy().to_string());
                let _ = tx.send(WorkerEvent::DependencyInstalled { kind, result: res });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::DetectDeps => {
            crate::dep_probe::spawn_probe(tx.clone(), ctx.clone());
            None
        }
        WorkerCmd::ExportMaintenanceLog { target_dir } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    crate::logging::export_maintenance_bundle(&target_dir)
                })
                .await;
                let (ok, message) = match res {
                    Ok(Ok(path)) => (
                        true,
                        format!("Exported maintenance log: {}", path.display()),
                    ),
                    Ok(Err(e)) => (false, format!("Maintenance log export failed: {e}")),
                    Err(e) => (false, format!("Maintenance log task failed: {e}")),
                };
                let _ = tx.send(WorkerEvent::StatusToast { ok, message });
                ctx.request_repaint();
            });
            None
        }
        other => crate::worker_media_dl::handle_media_dl_cmd(state, other, tx, ctx),
    }
}

fn spawn_local_scan(
    store: Arc<ytm_store::SqliteStore>,
    folders: Vec<PathBuf>,
    artwork_dir: Option<PathBuf>,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    tokio::spawn(async move {
        let store_bg = Arc::clone(&store);
        let res = tokio::task::spawn_blocking(move || {
            store_bg.sync_local_folders(&folders, artwork_dir.as_deref())
        })
        .await;
        match res {
            Ok(Ok(report)) => {
                let tracks = store.load_local_tracks().unwrap_or_default();
                let playlists = store.load_local_playlists().unwrap_or_default();
                let summary = format!(
                    "Scanned {} files ({} updated, {} pruned, {} errors).",
                    report.scanned,
                    report.updated,
                    report.pruned,
                    report.errors.len()
                );
                let _ = tx.send(WorkerEvent::LocalLibraryLoaded { tracks, playlists });
                let _ = tx.send(WorkerEvent::LocalScanFinished(summary));
            }
            Ok(Err(e)) => {
                let _ = tx.send(WorkerEvent::StatusToast {
                    ok: false,
                    message: format!("Local scan failed: {e}"),
                });
            }
            Err(e) => {
                let _ = tx.send(WorkerEvent::StatusToast {
                    ok: false,
                    message: format!("Local scan task failed: {e}"),
                });
            }
        }
        ctx.request_repaint();
    });
}

/// Start a debounced `notify` file-system watcher thread for watched local folders (Task 28.2).
fn spawn_folder_watcher(
    folders: Vec<PathBuf>,
    store: Arc<ytm_store::SqliteStore>,
    artwork_dir: Option<PathBuf>,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) -> Option<Arc<AtomicBool>> {
    if folders.is_empty() {
        return None;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    std::thread::spawn(move || {
        let (ev_tx, ev_rx) = std::sync::mpsc::channel();
        let Ok(mut watcher) = notify::recommended_watcher(move |res| {
            let _ = ev_tx.send(res);
        }) else {
            return;
        };
        for folder in &folders {
            if folder.exists() {
                let _ = watcher.watch(folder, RecursiveMode::Recursive);
            }
        }
        let mut last_sync = Instant::now()
            .checked_sub(Duration::from_secs(10))
            .unwrap_or_else(Instant::now);
        while !stop_bg.load(Ordering::Relaxed) {
            match ev_rx.recv_timeout(Duration::from_secs(1)) {
                Ok(ev) if ev.is_ok() && last_sync.elapsed() >= Duration::from_secs(2) => {
                    last_sync = Instant::now();
                    if store
                        .sync_local_folders(&folders, artwork_dir.as_deref())
                        .is_ok()
                    {
                        let tracks = store.load_local_tracks().unwrap_or_default();
                        let playlists = store.load_local_playlists().unwrap_or_default();
                        let _ = tx.send(WorkerEvent::LocalLibraryLoaded { tracks, playlists });
                        ctx.request_repaint();
                    }
                }
                Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    Some(stop)
}
