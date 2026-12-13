//! Worker side of radio stream vetting (see `radio_vet.rs` for the UI side).

use std::sync::mpsc::Sender;

use eframe::egui;

use crate::state::WorkerEvent;

/// Static URL rules, then a lookup of the host: every resolved address must pass the policy.
async fn vet_stream_host(url: &str, policy: ytm_core::StreamPolicy) -> Result<(), String> {
    let parsed = ytm_core::validate_stream_url_with(url, policy)?;
    ytm_core::check_resolved_host(&parsed, policy).await
}

/// Vet `url` off the UI thread and report the verdict for `token`.
pub(crate) fn spawn_vet(
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
    token: u64,
    url: String,
    allow_lan: bool,
) {
    let tx = tx.clone();
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let result = vet_stream_host(&url, ytm_core::StreamPolicy { allow_lan }).await;
        let _ = tx.send(WorkerEvent::RadioStreamVetted { token, result });
        ctx.request_repaint();
    });
}
