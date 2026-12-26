//! Sticky bottom Staged Action Bar rendered directly above the Player Bar whenever
//! `SyncQueue` has pending changes, eliminating the 3-hop `Stage -> Drawer -> Confirm` travel.

use std::sync::mpsc::Sender;

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::i18n::{ResolvedLang, txt};
use crate::state::{ConfirmedMutation, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;

/// Outcome of the Staged Action Bar (purely for testability and clarity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedBarAction {
    None,
    ApplyNow,
    ToggleReview,
    UndoLast,
}

/// Render the thin sticky Staged Action Bar above the player bar when `sync_queue` is non-empty.
pub fn show_panel(
    ctx: &egui::Context,
    lang: ResolvedLang,
    pal: &Palette,
    sync_queue: &mut SyncQueue,
    sync_drawer_open: &mut bool,
    cmd_tx: &Sender<WorkerCmd>,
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
                        .on_hover_text("Ctrl+Shift+Enter")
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
            let entries = sync_queue.selected_entries();
            if !entries.is_empty() {
                let _ = cmd_tx.send(WorkerCmd::ExecuteMutation(ConfirmedMutation::ExecuteSync {
                    entries,
                }));
            }
        }
    }
}
