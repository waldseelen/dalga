//! Finishing credential imports: swap the client, refresh the library, and the file-import path.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use ytm_core::{InnerTubeClient, InnerTubeClientTrait, ReqwestTransport};

use crate::state::WorkerEvent;
use crate::worker::BackendState;
use crate::worker_exec::sync_library_cache;

/// Largest credentials file the importer will read.
const MAX_AUTH_FILE_BYTES: u64 = 1024 * 1024;

pub(crate) async fn finish_auth_import(
    state: &mut BackendState,
    res: anyhow::Result<(InnerTubeClient<ReqwestTransport>, ytm_core::SessionStatus)>,
    preferred_browser: Option<crate::worker_auth::BrowserKind>,
    ok_msg: String,
    err_prefix: &str,
    tx: &Sender<WorkerEvent>,
) {
    match res {
        Ok((client, status)) => {
            let client = Arc::new(client);
            // New credentials supersede any startup check still running on the old session.
            crate::worker_bootstrap::supersede_pending();
            state.client = Some(Arc::clone(&client));
            if let Some(browser) = preferred_browser {
                state.config.preferred_browser = Some(browser);
                crate::worker_config::save_config(&state.paths, &state.config, tx);
            }
            crate::worker::emit_audio_config(state, tx);
            let _ = tx.send(WorkerEvent::SessionLoaded(Ok(status)));
            let _ = tx.send(WorkerEvent::StatusToast {
                ok: true,
                message: ok_msg,
            });
            let libs = client
                .get_library_playlists()
                .await
                .map_err(|e| e.to_string());
            if let Ok(list) = &libs {
                sync_library_cache(&state.store, list);
            }
            let _ = tx.send(WorkerEvent::LibraryLoaded(libs));
        }
        Err(e) => {
            let _ = tx.send(WorkerEvent::StatusToast {
                ok: false,
                message: format!("{err_prefix}: {e}"),
            });
        }
    }
}

/// Read a headers/cookies file off the UI thread (size-capped) and import it.
pub(crate) async fn import_auth_file_cmd(
    state: &mut BackendState,
    path: String,
    tx: &Sender<WorkerEvent>,
) {
    let path = path.trim().to_string();
    let raw = match tokio::fs::metadata(&path).await {
        Ok(meta) if meta.len() > MAX_AUTH_FILE_BYTES => {
            Err(std::io::Error::other("file is larger than 1 MiB"))
        }
        Ok(_) => tokio::fs::read_to_string(&path).await,
        Err(e) => Err(e),
    };
    let res = match raw {
        Ok(contents) => {
            crate::worker_auth::import_auth_inner(&state.paths, &state.config, &contents).await
        }
        Err(e) => Err(anyhow::anyhow!("failed to read '{path}': {e}")),
    };
    finish_auth_import(
        state,
        res,
        None,
        "Credentials verified and saved.".to_string(),
        "Auth import failed",
        tx,
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ytm_store::{AppPaths, SqliteStore};

    fn state_in(dir: &tempfile::TempDir) -> BackendState {
        let paths = AppPaths::from_root(dir.path());
        paths.ensure_dirs().expect("dirs");
        BackendState {
            paths,
            config: Default::default(),
            store: Arc::new(SqliteStore::open_in_memory(None).expect("store")),
            client: None,
            mutation_lock: Arc::new(tokio::sync::Mutex::new(())),
            active_jobs: std::collections::HashMap::new(),
            next_job_id: 0,
            folder_watcher_stop: None,
            media_dl: Default::default(),
        }
    }

    async fn toast_for(path: String) -> (bool, String) {
        let dir = tempfile::tempdir().expect("tmp");
        let mut state = state_in(&dir);
        let (tx, rx) = std::sync::mpsc::channel();
        import_auth_file_cmd(&mut state, path, &tx).await;
        drop(tx);
        rx.into_iter()
            .find_map(|e| match e {
                WorkerEvent::StatusToast { ok, message } => Some((ok, message)),
                _ => None,
            })
            .expect("a toast")
    }

    #[tokio::test]
    async fn missing_and_oversized_files_fail_on_the_worker_with_a_toast() {
        let (ok, msg) = toast_for("definitely/not/here.txt".to_string()).await;
        assert!(!ok && msg.contains("failed to read"), "{msg}");

        let dir = tempfile::tempdir().expect("tmp");
        let big = dir.path().join("huge.txt");
        std::fs::write(&big, vec![b'a'; (MAX_AUTH_FILE_BYTES + 1) as usize]).expect("write");
        let (ok, msg) = toast_for(big.display().to_string()).await;
        assert!(!ok && msg.contains("larger than 1 MiB"), "{msg}");
    }
}
