use eframe::egui;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, icon_button, paint_icon};
use crate::navigation::ToastState;
use crate::state::{ConfirmedMutation, PendingMutation};
use crate::sync_queue::{StagedEntry, StagedOp, SyncQueue};
use crate::views::components::post_preview_meta;

#[path = "sync_details.rs"]
mod details;
use details::render_op_diff_details;

/// Build the mandatory review/confirmation modal payload for selected staged changes.
#[must_use]
pub fn build_sync_confirmation(queue: &SyncQueue) -> Option<PendingMutation> {
    let selected_entries = queue.selected_entries();
    if selected_entries.is_empty() {
        return None;
    }
    let affected = queue.affected_playlist_ids();
    let total_chunks: usize = selected_entries
        .iter()
        .map(|e| post_preview_meta(&e.op, 50).1)
        .sum();
    let has_delete = selected_entries
        .iter()
        .any(|e| matches!(e.op, StagedOp::DeletePlaylist { .. }));
    Some(PendingMutation {
        title: if has_delete {
            "Confirm Sync (Includes Playlist Deletion)".to_string()
        } else {
            "Confirm Sync to YouTube Music".to_string()
        },
        summary: format!(
            "Save mandatory pre-sync SQLite snapshots for {} playlist(s) and dispatch {} selected action(s) (~{} HTTP POST chunk(s))?",
            affected.len(),
            selected_entries.len(),
            total_chunks
        ),
        action: ConfirmedMutation::ExecuteSync {
            entries: selected_entries,
        },
    })
}

pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    queue: &mut SyncQueue,
    pending_modal: &mut Option<PendingMutation>,
    toast: &mut Option<ToastState>,
) {
    let entries = queue.entries().to_vec();
    let selected_entries = queue.selected_entries();
    let can_sync = !selected_entries.is_empty();
    let affected = queue.affected_playlist_ids();
    let total_chunks: usize = selected_entries
        .iter()
        .map(|e| post_preview_meta(&e.op, 50).1)
        .sum();

    ui.horizontal_wrapped(|ui| {
        ui.heading(format!(
            "{} ({}/{})",
            txt(lang, "İncele ve Uygula", "Review & Dispatch"),
            selected_entries.len(),
            entries.len()
        ));
        ui.label(format!(
            "{}: {} | POST: {}",
            txt(lang, "Listeler", "Playlists"),
            affected.len(),
            total_chunks
        ));
        if ui.available_size_before_wrap().x < 360.0 {
            ui.end_row();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(
                    can_sync,
                    egui::Button::new(txt(lang, "Seçilenleri Uygula...", "Sync Selected...")),
                )
                .on_hover_text("Inspect & confirm remote POSTs (Ctrl+Enter)")
                .clicked()
            {
                *pending_modal = build_sync_confirmation(queue);
            }
            if ui
                .add_enabled(
                    !entries.is_empty(),
                    egui::Button::new(txt(lang, "Sonunu Geri Al", "Undo Last")),
                )
                .on_hover_text(txt(
                    lang,
                    "En son bekleyen değişikliği geri al (Ctrl+Z)",
                    "Undo most recent staged change (Ctrl+Z)",
                ))
                .clicked()
                && queue.undo_last().is_some()
            {
                *toast = Some(ToastState::info(
                    true,
                    txt(
                        lang,
                        "Son bekleyen değişiklik geri alındı.",
                        "Undid last staged action.",
                    ),
                ));
            }
            if ui
                .add_enabled(
                    !entries.is_empty(),
                    egui::Button::new(txt(lang, "Tümünü At", "Discard All")),
                )
                .clicked()
            {
                queue.clear();
                *toast = Some(ToastState::info(true, "Cleared all staged Sync actions."));
            }
            if !entries.is_empty() {
                let all_sel = selected_entries.len() == entries.len();
                let sel_lbl = if all_sel {
                    txt(lang, "Hiçbiri", "Select None")
                } else {
                    txt(lang, "Tümü", "Select All")
                };
                if ui.small_button(sel_lbl).clicked() {
                    for e in &entries {
                        if e.selected == all_sel {
                            queue.toggle_selected(e.id);
                        }
                    }
                }
            }
        });
    });
    ui.separator();

    if entries.is_empty() {
        ui.label(txt(
            lang,
            "Bekleyen değişiklik yok. Liste düzenlemeleri, sıralamalar ve Stüdyo planları gönderilmeden önce burada incelenir.",
            "No staged changes yet. Edit playlists, drag tracks, sort columns, or stage plans from Studio tabs to preview exact POST payloads here before sending.",
        ));
        return;
    }

    let mut toggle_id = None;
    let mut remove_id = None;
    let mut move_op: Option<(u64, isize)> = None;
    let total = entries.len();

    egui::ScrollArea::vertical()
        .id_salt("sync_review_cards_scroll")
        .show(ui, |ui| {
            for (idx, entry) in entries.iter().enumerate() {
                render_staged_card(
                    ui,
                    idx,
                    total,
                    entry,
                    &mut toggle_id,
                    &mut move_op,
                    &mut remove_id,
                );
                ui.add_space(4.0);
            }
            ui.add_space(crate::tokens::PLAYER_CLEARANCE);
        });

    if let Some(id) = toggle_id {
        queue.toggle_selected(id);
    }
    if let Some((id, delta)) = move_op
        && let Err(reason) = queue.move_entry(id, delta)
    {
        *toast = Some(ToastState::info(false, reason));
    }
    if let Some(id) = remove_id {
        queue.remove_entry(id);
        *toast = Some(ToastState::info(
            true,
            "Removed staged item and updated local draft.",
        ));
    }
}

fn render_staged_card(
    ui: &mut egui::Ui,
    idx: usize,
    total: usize,
    entry: &StagedEntry,
    toggle_id: &mut Option<u64>,
    move_op: &mut Option<(u64, isize)>,
    remove_id: &mut Option<u64>,
) {
    let (icon, color) = op_badge(ui.visuals(), &entry.op);
    let (endpoint, chunks) = post_preview_meta(&entry.op, 50);

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            let mut checked = entry.selected;
            if ui.checkbox(&mut checked, "").changed() {
                *toggle_id = Some(entry.id);
            }
            ui.label(format!("#{}", idx + 1));
            paint_icon(ui, icon, 14.0, color);
            ui.colored_label(color, entry.op.kind_label());
            ui.strong(entry.op.target_label());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Discard").clicked() {
                    *remove_id = Some(entry.id);
                }
                if icon_button(
                    ui,
                    Icon::ArrowDown,
                    12.0,
                    idx + 1 < total,
                    "Move down in execution order",
                )
                .clicked()
                {
                    *move_op = Some((entry.id, 1));
                }
                if icon_button(
                    ui,
                    Icon::ArrowUp,
                    12.0,
                    idx > 0,
                    "Move up in execution order",
                )
                .clicked()
                {
                    *move_op = Some((entry.id, -1));
                }
            });
        });

        ui.indent(("sync_card_body", entry.id), |ui| {
            ui.label(entry.op.summary());
            egui::CollapsingHeader::new("Pre-Flight Diff & POST Payload Preview")
                .id_salt(("sync_card_preview", entry.id))
                .default_open(false)
                .show(ui, |ui| {
                    ui.weak(format!("{endpoint} ({chunks} chunk(s))"));
                    render_op_diff_details(ui, &entry.op);
                    let json_id = egui::Id::new(("sync_raw_json", entry.id));
                    let mut show_json = ui
                        .ctx()
                        .memory(|m| m.data.get_temp::<bool>(json_id).unwrap_or(false));
                    if ui
                        .checkbox(&mut show_json, "Show Raw JSON Payload")
                        .changed()
                    {
                        ui.ctx()
                            .memory_mut(|m| m.data.insert_temp(json_id, show_json));
                    }
                    if show_json && let Ok(pretty) = serde_json::to_string_pretty(&entry.op) {
                        egui::ScrollArea::vertical()
                            .id_salt(("sync_json_scroll", entry.id))
                            .max_height(140.0)
                            .show(ui, |ui| {
                                ui.monospace(pretty);
                            });
                    }
                });
        });
    });
}

fn op_badge(visuals: &egui::Visuals, op: &StagedOp) -> (Icon, egui::Color32) {
    match op {
        StagedOp::AddTracks { .. } | StagedOp::CreatePlaylist { .. } => {
            (Icon::Plus, crate::theme::ok_color(visuals))
        }
        StagedOp::RemoveTracks { .. } | StagedOp::DeletePlaylist { .. } => {
            (Icon::Minus, visuals.error_fg_color)
        }
        StagedOp::Reorder { .. }
        | StagedOp::UpgradeTracks { .. }
        | StagedOp::MoveTracks { .. }
        | StagedOp::RestoreSnapshot { .. } => (Icon::Sync, visuals.selection.stroke.color),
        StagedOp::UpdatePlaylistMeta { .. } => (Icon::Edit, visuals.warn_fg_color),
        StagedOp::SetLikeStatus { .. } | StagedOp::SetLikeStatusBatch { .. } => {
            (Icon::Heart, egui::Color32::from_rgb(235, 120, 160))
        }
    }
}
