//! Calm Changes (Sync review) view (V1 / V6 / V9 / V12).
//!
//! Centered at `CONTENT_MAX_PAGE`, lists readable summaries of queued playlist changes with
//! per-entry Undo, a single filled primary `"Apply…"` button that ONLY opens the confirmation
//! modal (never executes directly), and `tokens::PLAYER_CLEARANCE` bottom padding.

use eframe::egui::{self, FontId, RichText};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};
use crate::navigation::ToastState;
use crate::state::{ConfirmedMutation, PendingMutation};
use crate::sync_queue::{StagedEntry, StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::components::post_preview_meta;
use crate::views::layout_helpers::centered_container;
use crate::views::tool_frame::{
    calm_card, current_palette, empty_state, page_title, player_clearance,
};

#[path = "sync_details.rs"]
mod details;
use details::{op_badge, render_op_diff_details};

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
    let pal = current_palette(ui);
    let entry_count = queue.entries().len();
    let selected_count = queue.entries().iter().filter(|e| e.selected).count();
    let can_sync = selected_count > 0;
    let affected_count = queue.affected_playlist_ids().len();
    let total_chunks: usize = queue
        .entries()
        .iter()
        .filter(|e| e.selected)
        .map(|e| post_preview_meta(&e.op, 50).1)
        .sum();

    let mut toggle_id = None;
    let mut remove_id = None;
    let mut move_op: Option<(u64, isize)> = None;
    let mut toggle_all_to: Option<bool> = None;
    let mut undo_last = false;
    let mut discard_all = false;

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("sync_review_cards_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;

                page_title(
                    ui,
                    &pal,
                    txt(lang, "Bekleyen değişiklikler", "Changes"),
                    Some(txt(
                        lang,
                        "YouTube Music'e göndermeden önce sıraya alınan değişiklikleri inceleyin. Her uygulamadan önce yerel yedek alınır.",
                        "Review queued edits before sending them to YouTube Music. A local backup is saved before every apply.",
                    )),
                );

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                    if buttons::primary(
                        ui,
                        &pal,
                        None,
                        txt(lang, "Uygula…", "Apply…"),
                        can_sync,
                    )
                    .on_hover_text(txt(
                        lang,
                        "Önizlemeyi ve onayı aç (Ctrl+Enter)",
                        "Open confirmation dialog (Ctrl+Enter)",
                    ))
                    .clicked()
                    {
                        *pending_modal = build_sync_confirmation(queue);
                    }
                    if entry_count > 0 {
                        let all_sel = selected_count == entry_count;
                        let sel_lbl = if all_sel {
                            txt(lang, "Hiçbiri", "Select None")
                        } else {
                            txt(lang, "Tümü", "Select All")
                        };
                        if buttons::secondary(ui, &pal, None, sel_lbl, true).clicked() {
                            toggle_all_to = Some(!all_sel);
                        }
                        if buttons::quiet(
                            ui,
                            &pal,
                            Some(Icon::ArrowLeft),
                            txt(lang, "Sonunu geri al", "Undo last"),
                            true,
                        )
                        .clicked()
                        {
                            undo_last = true;
                        }
                        ui.label(
                            RichText::new(format!(
                                "{selected_count}/{entry_count} · {affected_count} {} · ~{total_chunks} POST",
                                txt(lang, "liste", "playlist(s)")
                            ))
                            .small()
                            .color(pal.text_subtle),
                        );
                    }
                });

                if entry_count == 0 {
                    empty_state(
                        ui,
                        &pal,
                        Icon::Check,
                        txt(lang, "Bekleyen değişiklik yok", "No pending changes"),
                        txt(
                            lang,
                            "Listeleri düzenleyin veya Stüdyo araçlarını çalıştırın; değişiklikler gönderilmeden önce burada toplanır.",
                            "Edit playlists or run a Studio tool; changes gather here for review before anything is sent.",
                        ),
                    );
                } else {
                    let entries = queue.entries();
                    let total = entries.len();
                    for (idx, entry) in entries.iter().enumerate() {
                        render_staged_card(
                            ui,
                            lang,
                            &pal,
                            idx,
                            total,
                            entry,
                            &mut toggle_id,
                            &mut move_op,
                            &mut remove_id,
                        );
                    }

                    // Destructive action separated cleanly from Apply….
                    ui.add_space(tokens::SPACE_LG);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let disc_text = RichText::new(txt(lang, "Tümünü at", "Discard all"))
                            .color(pal.status_err);
                        if ui.add(egui::Button::new(disc_text).frame(false)).clicked() {
                            discard_all = true;
                        }
                    });
                }

                player_clearance(ui);
            });
    });

    if let Some(want_sel) = toggle_all_to {
        let ids: Vec<u64> = queue
            .entries()
            .iter()
            .filter(|e| e.selected != want_sel)
            .map(|e| e.id)
            .collect();
        for id in ids {
            queue.toggle_selected(id);
        }
    }
    if undo_last && queue.undo_last().is_some() {
        *toast = Some(ToastState::info(
            true,
            txt(
                lang,
                "Son bekleyen değişiklik geri alındı.",
                "Undid last staged action.",
            ),
        ));
    }
    if discard_all {
        queue.clear();
        *toast = Some(ToastState::info(
            true,
            txt(
                lang,
                "Tüm bekleyen değişiklikler atıldı.",
                "Cleared all pending changes.",
            ),
        ));
    }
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
            txt(
                lang,
                "Değişiklik geri alındı ve yerel taslak güncellendi.",
                "Undid change and updated local draft.",
            ),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn render_staged_card(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    idx: usize,
    total: usize,
    entry: &StagedEntry,
    toggle_id: &mut Option<u64>,
    move_op: &mut Option<(u64, isize)>,
    remove_id: &mut Option<u64>,
) {
    let (icon, color) = op_badge(pal, &entry.op);
    let (endpoint, chunks) = post_preview_meta(&entry.op, 50);

    calm_card(ui, pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
        ui.horizontal_wrapped(|ui| {
            let mut checked = entry.selected;
            if ui.checkbox(&mut checked, "").changed() {
                *toggle_id = Some(entry.id);
            }
            ui.label(
                RichText::new(format!("#{}", idx + 1))
                    .small()
                    .color(pal.text_subtle),
            );
            paint_icon(ui, icon, tokens::ICON_SM, color);
            ui.label(RichText::new(entry.op.kind_label()).small().color(color));
            ui.add(
                egui::Label::new(
                    RichText::new(entry.op.target_label())
                        .font(FontId::proportional(tokens::FONT_BODY))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                if buttons::quiet(
                    ui,
                    pal,
                    Some(Icon::ArrowLeft),
                    txt(lang, "Geri al", "Undo"),
                    true,
                )
                .clicked()
                {
                    *remove_id = Some(entry.id);
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::ArrowDown,
                    txt(lang, "Aşağı taşı", "Move down"),
                    false,
                    idx + 1 < total,
                )
                .clicked()
                {
                    *move_op = Some((entry.id, 1));
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::ArrowUp,
                    txt(lang, "Yukarı taşı", "Move up"),
                    false,
                    idx > 0,
                )
                .clicked()
                {
                    *move_op = Some((entry.id, -1));
                }
            });
        });

        ui.add(
            egui::Label::new(
                RichText::new(entry.op.summary())
                    .small()
                    .color(pal.text_muted),
            )
            .wrap(),
        );

        egui::CollapsingHeader::new(
            RichText::new(txt(
                lang,
                "Ayrıntılar ve POST önizleme",
                "Details & POST preview",
            ))
            .small()
            .color(pal.text_subtle),
        )
        .id_salt(("sync_card_preview", entry.id))
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{endpoint} ({chunks} chunk)"))
                    .small()
                    .color(pal.text_subtle),
            );
            render_op_diff_details(ui, pal, &entry.op);
            let json_id = egui::Id::new(("sync_raw_json", entry.id));
            let mut show_json = ui
                .ctx()
                .memory(|m| m.data.get_temp::<bool>(json_id).unwrap_or(false));
            if ui
                .checkbox(
                    &mut show_json,
                    txt(lang, "Ham JSON verisini göster", "Show raw JSON payload"),
                )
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
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
