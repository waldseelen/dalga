use std::time::{Duration, Instant};

use eframe::egui;

use crate::interaction::poll_global_input;
use crate::state::{ConfirmedMutation, GuiTab, PendingMutation};
use crate::sync_queue::SyncQueue;

pub use crate::nav_history::{
    NavEntry, NavHistory, apply_nav_entry, record_current_view, snapshot_nav_entry,
};

const TOAST_TTL: Duration = Duration::from_secs(6);

/// User notification toast supporting auto-expiry, one-click undo, and Sync navigation.
#[derive(Debug, Clone)]
pub struct ToastState {
    pub ok: bool,
    pub message: String,
    pub expires_at: Instant,
    pub undo_entry_id: Option<u64>,
    pub offer_sync_link: bool,
}

impl ToastState {
    #[must_use]
    pub fn info(ok: bool, message: impl Into<String>) -> Self {
        Self::info_at(ok, message, Instant::now())
    }

    #[must_use]
    pub fn info_at(ok: bool, message: impl Into<String>, now: Instant) -> Self {
        Self {
            ok,
            message: message.into(),
            expires_at: now + TOAST_TTL,
            undo_entry_id: None,
            offer_sync_link: false,
        }
    }

    #[must_use]
    pub fn staged(message: impl Into<String>, undo_entry_id: Option<u64>) -> Self {
        Self::staged_at(message, undo_entry_id, Instant::now())
    }

    #[must_use]
    pub fn staged_at(message: impl Into<String>, undo_entry_id: Option<u64>, now: Instant) -> Self {
        Self {
            ok: true,
            message: message.into(),
            expires_at: now + TOAST_TTL,
            undo_entry_id,
            offer_sync_link: true,
        }
    }

    #[must_use]
    pub fn is_expired(&self, now: Instant) -> bool {
        now >= self.expires_at
    }
}

/// Render active background job progress bar + Cancel button when a job is running.
pub fn show_status_bar(
    ui: &mut egui::Ui,
    batch_progress: Option<&(usize, usize, String)>,
    active_job_id: Option<crate::state::JobId>,
    cmd_tx: &std::sync::mpsc::Sender<crate::state::WorkerCmd>,
) {
    let Some((done, total, msg)) = batch_progress else {
        return;
    };
    ui.horizontal(|ui| {
        let frac = (*done as f32 / (*total).max(1) as f32).clamp(0.0, 1.0);
        ui.add(egui::ProgressBar::new(frac).text(msg).desired_width(260.0));
        if let Some(jid) = active_job_id
            && ui
                .small_button("Cancel")
                .on_hover_text("Cancel running background job")
                .clicked()
        {
            let _ = cmd_tx.send(crate::state::WorkerCmd::CancelJob(jid));
        }
    });
}

/// Outcome flags returned by `apply_global_input` for `YtmGuiApp` orchestration.
#[derive(Debug, Default, Clone)]
pub struct GlobalInputOutcome {
    pub navigated_via_history: bool,
    pub nav_entry: Option<NavEntry>,
    pub toggle_palette: bool,
    pub toggle_sync_drawer: bool,
    pub trigger_sync: bool,
    pub toggle_play_pause: bool,
    pub toggle_mute: bool,
    pub toggle_mini_player: bool,
    pub open_ytm: bool,
    pub open_ytm_at_time: bool,
}

/// Applies global keyboard shortcuts, zoom, Undo/Redo, and Back/Forward navigation.
#[allow(clippy::too_many_arguments)]
pub fn apply_global_input(
    ctx: &egui::Context,
    base_ppp: f32,
    ui_scale: &mut f32,
    active_tab: &mut GuiTab,
    selected_playlist_id: &mut Option<String>,
    focus_search_once: &mut bool,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    _pending_modal: &mut Option<PendingMutation>,
    nav_history: &mut NavHistory,
) -> GlobalInputOutcome {
    let g = poll_global_input(ctx);
    let mut out = GlobalInputOutcome {
        navigated_via_history: false,
        nav_entry: None,
        toggle_palette: g.toggle_palette,
        toggle_sync_drawer: g.toggle_sync_drawer,
        trigger_sync: g.trigger_sync,
        toggle_play_pause: g.toggle_play_pause,
        toggle_mute: g.toggle_mute,
        toggle_mini_player: g.toggle_mini_player,
        open_ytm: g.open_ytm,
        open_ytm_at_time: g.open_ytm_at_time,
    };
    if g.undo_last && sync_queue.undo_last().is_some() {
        *toast = Some(ToastState::info(true, "Undid last staged action (Ctrl+Z)."));
    } else if g.redo_last && sync_queue.redo_last().is_some() {
        *toast = Some(ToastState::info(
            true,
            "Redid staged action (Ctrl+Shift+Z).",
        ));
    }
    if let Some(delta) = g.zoom_delta {
        *ui_scale = (*ui_scale + delta).clamp(
            crate::gui_config::UI_SCALE_MIN,
            crate::gui_config::UI_SCALE_MAX,
        );
    } else if g.reset_zoom {
        *ui_scale = 1.0;
    }
    let target_ppp = (base_ppp * *ui_scale).clamp(0.75, 3.0);
    if (ctx.pixels_per_point() - target_ppp).abs() > 0.01 {
        ctx.set_pixels_per_point(target_ppp);
    }
    if g.focus_search {
        *focus_search_once = true;
    }
    if let Some(tab) = g.switch_tab {
        *active_tab = tab;
    }
    if g.nav_delta < 0
        && let Some(entry) = nav_history.go_back()
    {
        *active_tab = entry.tab;
        *selected_playlist_id = entry.playlist_id.clone();
        out.nav_entry = Some(entry);
        out.navigated_via_history = true;
    } else if g.nav_delta > 0
        && let Some(entry) = nav_history.go_forward()
    {
        *active_tab = entry.tab;
        *selected_playlist_id = entry.playlist_id.clone();
        out.nav_entry = Some(entry);
        out.navigated_via_history = true;
    }
    out
}

/// Two-step `Ctrl+Enter` sync shortcut: ignored when a modal, menu, popup or dropdown is open
/// or when nothing is staged. Opens the review drawer if neither the drawer nor the Changes
/// (`GuiTab::Sync`) page is visible; otherwise opens the confirmation modal. Never executes directly.
pub(crate) fn apply_sync_shortcut(
    overlay_blocking: bool,
    active_tab: GuiTab,
    sync_drawer_open: &mut bool,
    sync_queue: &SyncQueue,
    pending_modal: &mut Option<PendingMutation>,
) -> bool {
    if overlay_blocking || sync_queue.is_empty() || pending_modal.is_some() {
        return false;
    }
    let review_visible = *sync_drawer_open || active_tab == GuiTab::Sync;
    if !review_visible {
        *sync_drawer_open = true;
        return true;
    }
    let entries = sync_queue.selected_entries();
    if entries.is_empty() {
        return false;
    }
    let affected = sync_queue.affected_playlist_ids();
    *pending_modal = Some(PendingMutation {
        title: "Confirm Sync to YouTube Music".to_string(),
        summary: format!(
            "Save pre-sync SQLite snapshots for {} playlist(s) and execute {} queued action(s)?",
            affected.len(),
            entries.len()
        ),
        action: ConfirmedMutation::ExecuteSync { entries },
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_state_expires_after_ttl() {
        let t0 = Instant::now();
        let toast = ToastState::staged_at("Added", Some(7), t0);
        assert!(!toast.is_expired(t0 + Duration::from_secs(3)));
        assert!(toast.is_expired(t0 + Duration::from_secs(6)));
        assert_eq!(toast.undo_entry_id, Some(7));
    }

    #[test]
    fn sync_shortcut_opens_review_first_then_confirmation_and_respects_overlays() {
        let mut queue = SyncQueue::default();
        queue.push(crate::sync_queue::StagedOp::DeletePlaylist {
            playlist_id: "PL1".into(),
            playlist_title: "Mix".into(),
        });
        let mut drawer = false;
        let mut modal = None;

        // Ignored while modal/menu/dropdown blocks input.
        assert!(!apply_sync_shortcut(
            true,
            GuiTab::Browse,
            &mut drawer,
            &queue,
            &mut modal
        ));
        assert!(!drawer);
        assert!(modal.is_none());

        // Review closed -> opens review drawer only.
        assert!(apply_sync_shortcut(
            false,
            GuiTab::Browse,
            &mut drawer,
            &queue,
            &mut modal
        ));
        assert!(drawer);
        assert!(modal.is_none());

        // Review visible via drawer -> opens confirmation modal.
        assert!(apply_sync_shortcut(
            false,
            GuiTab::Browse,
            &mut drawer,
            &queue,
            &mut modal
        ));
        assert!(modal.is_some());

        // Review visible via Changes/Sync tab -> opens confirmation modal directly.
        drawer = false;
        modal = None;
        assert!(apply_sync_shortcut(
            false,
            GuiTab::Sync,
            &mut drawer,
            &queue,
            &mut modal
        ));
        assert!(!drawer);
        assert!(modal.is_some());

        // Empty queue -> ignored.
        let empty = SyncQueue::default();
        modal = None;
        assert!(!apply_sync_shortcut(
            false,
            GuiTab::Sync,
            &mut drawer,
            &empty,
            &mut modal
        ));
        assert!(modal.is_none());
    }
}
