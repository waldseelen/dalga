//! Sticky bottom Staged Action Bar rendered directly above the Player Bar whenever
//! `SyncQueue` has pending changes. Applying routes through the same review drawer and
//! confirmation modal used by the Sync view so nothing reaches `ExecuteSync` unconfirmed.

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{ResolvedLang, txt};
use crate::state::PendingMutation;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::sync::build_sync_confirmation;

/// Outcome of the Staged Action Bar (purely for testability and clarity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedBarAction {
    None,
    ApplyNow,
    ToggleReview,
    UndoLast,
}

/// Apply a Staged Action Bar interaction without dispatching any remote mutation directly.
pub fn apply_action(
    action: StagedBarAction,
    sync_queue: &mut SyncQueue,
    sync_drawer_open: &mut bool,
    pending_modal: &mut Option<PendingMutation>,
) {
    match action {
        StagedBarAction::None => {}
        StagedBarAction::ToggleReview => {
            *sync_drawer_open = !*sync_drawer_open;
        }
        StagedBarAction::UndoLast => {
            if let Some(last) = sync_queue.entries().last().map(|e| e.id) {
                sync_queue.remove_entry(last);
            }
        }
        StagedBarAction::ApplyNow => {
            if let Some(modal) = build_sync_confirmation(sync_queue) {
                *sync_drawer_open = true;
                if pending_modal.is_none() {
                    *pending_modal = Some(modal);
                }
            }
        }
    }
}

/// Render the thin sticky Staged Action Bar above the player bar when `sync_queue` is non-empty.
pub fn show_panel(
    ctx: &egui::Context,
    lang: ResolvedLang,
    pal: &Palette,
    sync_queue: &mut SyncQueue,
    sync_drawer_open: &mut bool,
    pending_modal: &mut Option<PendingMutation>,
) {
    if sync_queue.is_empty() {
        return;
    }
    let count = sync_queue.len();
    let preview = sync_queue
        .entries()
        .last()
        .map(|e| e.op.summary())
        .unwrap_or_default();

    let mut action = StagedBarAction::None;
    let frame = egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .inner_margin(Margin::symmetric(14, 6));

    egui::TopBottomPanel::bottom("staged_action_bar")
        .frame(frame)
        .show(ctx, |ui| {
            // Buttons take their space first; the summary truncates into what is left.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(txt(lang, "Şimdi Uygula", "Apply Now"))
                                    .color(pal.accent_text)
                                    .strong(),
                            )
                            .fill(pal.accent_primary)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text(txt(
                            lang,
                            "İncele ve onayla (Ctrl+Enter)",
                            "Review & confirm (Ctrl+Enter)",
                        ))
                        .clicked()
                    {
                        action = StagedBarAction::ApplyNow;
                    }
                    let review_label = if *sync_drawer_open {
                        txt(lang, "İncelemeyi Kapat", "Hide Review")
                    } else {
                        txt(lang, "İncele", "Review")
                    };
                    if ui.button(review_label).clicked() {
                        action = StagedBarAction::ToggleReview;
                    }
                    if ui.button(txt(lang, "Geri Al", "Undo")).clicked() {
                        action = StagedBarAction::UndoLast;
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // Live dynamic accent status dot.
                        let (dot_rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot_rect.center(), 4.0, pal.accent_primary);

                        let pending = txt(lang, "bekleyen değişiklik", "pending change(s)");
                        ui.label(
                            RichText::new(format!("{count} {pending}"))
                                .strong()
                                .color(pal.text_primary),
                        );
                        if !preview.is_empty() {
                            let summary = RichText::new(format!("· {preview}"))
                                .small()
                                .color(pal.text_muted);
                            ui.add(egui::Label::new(summary).truncate());
                        }
                    });
                });
            });
        });

    apply_action(action, sync_queue, sync_drawer_open, pending_modal);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ConfirmedMutation;
    use crate::sync_queue::StagedOp;

    #[test]
    fn apply_now_routes_delete_playlist_through_review_and_confirmation_modal() {
        let mut queue = SyncQueue::default();
        queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL_TEST".to_string(),
            playlist_title: "Old Mix".to_string(),
        });
        let mut drawer_open = false;
        let mut modal = None;

        apply_action(
            StagedBarAction::ApplyNow,
            &mut queue,
            &mut drawer_open,
            &mut modal,
        );

        assert!(drawer_open, "review drawer must open on Apply Now");
        let pending = modal.expect("confirmation modal must be populated");
        assert!(
            pending.title.contains("Deletion"),
            "unexpected modal title: {}",
            pending.title
        );
        assert!(matches!(
            pending.action,
            ConfirmedMutation::ExecuteSync { ref entries } if entries.len() == 1
        ));
        assert_eq!(queue.len(), 1, "staged entry stays queued until confirmed");
    }

    #[test]
    fn apply_now_with_no_selected_entries_does_not_open_modal_or_drawer() {
        let mut queue = SyncQueue::default();
        let id = queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL_TEST".to_string(),
            playlist_title: "Old Mix".to_string(),
        });
        queue.toggle_selected(id);
        let mut drawer_open = false;
        let mut modal = None;

        apply_action(
            StagedBarAction::ApplyNow,
            &mut queue,
            &mut drawer_open,
            &mut modal,
        );

        assert!(!drawer_open);
        assert!(modal.is_none());
    }
}
