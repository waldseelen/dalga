//! Finishing credential imports: swap the client, refresh the library, and the file-import path.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use ytm_core::{InnerTubeClient, InnerTubeClientTrait, ReqwestTransport};

use crate::account_state::{
    ConnectFailure, ConnectStage, classify_import, send_notice, send_stage,
};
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
            let signed_in = status.account_name.clone();
            let _ = tx.send(WorkerEvent::SessionLoaded(Ok(status)));
            send_stage(tx, ConnectStage::Done);
            send_notice(tx, true, signed_in_message(&ok_msg, signed_in.as_deref()));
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
            // Credentials are verified before they are written, so the saved session is untouched here.
            if let Some(b) = e.downcast_ref::<crate::cookie_errors::BrowserImportError>() {
                tracing::warn!(code = b.code.as_str(), "browser import failed");
            }
            let message = ytm_core::redact_secrets(&format!("{err_prefix}: {e}"));
            let reason = ConnectFailure::from(&classify_import(&e));
            send_stage(tx, ConnectStage::Failed(reason));
            let _ = tx.send(WorkerEvent::AuthImportFailed(message.clone()));
            send_notice(tx, false, message);
        }
    }
}

fn signed_in_message(ok_msg: &str, account: Option<&str>) -> String {
    match account.map(str::trim).filter(|a| !a.is_empty()) {
        Some(name) => format!("{ok_msg} Signed in as {name}."),
        None => ok_msg.to_string(),
    }
}

/// Open the native file picker off the UI thread; the chosen path comes back as `AuthFilePicked`.
pub(crate) fn spawn_auth_file_picker(tx: &Sender<WorkerEvent>, ctx: &eframe::egui::Context) {
    let tx = tx.clone();
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let picked = rfd::AsyncFileDialog::new()
            .add_filter("Cookies / headers", &["txt", "json"])
            .add_filter("All files", &["*"])
            .pick_file()
            .await;
        if let Some(handle) = picked {
            let _ = tx.send(WorkerEvent::AuthFilePicked(handle.path().to_path_buf()));
            ctx.request_repaint();
        }
    });
}

/// Read a headers/cookies file off the UI thread (size-capped) and import it.
pub(crate) async fn import_auth_file_cmd(
    state: &mut BackendState,
    path: String,
    tx: &Sender<WorkerEvent>,
) {
    send_stage(tx, ConnectStage::Verifying);
    let path = path.trim().to_string();
    let raw = match tokio::fs::metadata(&path).await {
        Ok(meta) if meta.len() > MAX_AUTH_FILE_BYTES => {
            Err(std::io::Error::other("file is larger than 1 MiB"))
        }
        Ok(_) => tokio::fs::read(&path)
            .await
            .map(|bytes| ytm_core::decode_text_bytes(&bytes)),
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
        "Credentials file verified and saved.".to_string(),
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
                WorkerEvent::AuthNotice { ok, message } => Some((ok, message)),
                _ => None,
            })
            .expect("a toast")
    }

    fn jar(with_auth: bool) -> String {
        let mut s = "# Netscape HTTP Cookie File\r\n".to_string();
        if with_auth {
            s += "#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t4102444800\t__Secure-3PAPISID\tfake3p\r\n";
        }
        s + ".youtube.com\tTRUE\t/\tTRUE\t4102444800\tSID\tfake_sid\r\n"
    }

    async fn events_for(path: String) -> Vec<WorkerEvent> {
        let dir = tempfile::tempdir().expect("tmp");
        let mut state = state_in(&dir);
        let (tx, rx) = std::sync::mpsc::channel();
        import_auth_file_cmd(&mut state, path, &tx).await;
        drop(tx);
        rx.into_iter().collect()
    }

    #[tokio::test]
    async fn cookies_txt_without_auth_cookies_reports_the_reason_and_the_cookie_names_only() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("cookies.txt");
        // UTF-16 LE with BOM, as produced by a PowerShell redirect.
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(jar(false).encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&file, bytes).expect("write");
        let events = events_for(file.display().to_string()).await;
        let failed = events
            .iter()
            .find_map(|e| match e {
                WorkerEvent::AuthImportFailed(m) => Some(m.clone()),
                _ => None,
            })
            .expect("AuthImportFailed event");
        assert!(
            failed.contains("SAPISID") && failed.contains("SID"),
            "{failed}"
        );
        assert!(!failed.contains("fake_sid"), "{failed}");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, WorkerEvent::AuthNotice { ok: false, .. }))
        );
        let stages: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::ConnectProgress(s) => Some(*s),
                _ => None,
            })
            .collect();
        assert_eq!(
            stages,
            [
                ConnectStage::Verifying,
                ConnectStage::Failed(ConnectFailure::Other)
            ]
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, WorkerEvent::SessionLoaded(_)))
        );
    }

    #[test]
    fn success_message_names_the_signed_in_account() {
        assert_eq!(
            signed_in_message("Saved.", Some(" Ada ")),
            "Saved. Signed in as Ada."
        );
        assert_eq!(signed_in_message("Saved.", None), "Saved.");
        assert_eq!(signed_in_message("Saved.", Some("  ")), "Saved.");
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
