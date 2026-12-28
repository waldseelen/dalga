//! The confirmation dialog in front of every remote change.

use std::sync::mpsc::Sender;

use eframe::egui;

use crate::i18n::{ResolvedLang, txt};
use crate::state::{ConfirmedMutation, PendingMutation, WorkerCmd};

/// Ask before anything is sent. Deleting a playlist also asks for its name.
pub(crate) fn show(
    ctx: &egui::Context,
    lang: ResolvedLang,
    pending_modal: &mut Option<PendingMutation>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let Some(pending) = pending_modal.clone() else {
        return;
    };
    let typed_id = egui::Id::new("delete_confirm_title");
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        ctx.memory_mut(|m| m.data.remove::<String>(typed_id));
        *pending_modal = None;
        return;
    }
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(120));
        });

    let required_title = match &pending.action {
        ConfirmedMutation::DeletePlaylist { playlist_title, .. } => Some(playlist_title.as_str()),
        _ => None,
    };
    let mut typed = ctx.memory_mut(|m| m.data.get_temp::<String>(typed_id).unwrap_or_default());
    let mut execute = false;
    let mut cancel = false;
    egui::Window::new(&pending.title)
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(&pending.summary);
            if let Some(title) = required_title {
                ui.add_space(6.0);
                ui.label(match lang {
                    ResolvedLang::Tr => format!("Kalıcı olarak silmek için '{title}' yazın:"),
                    ResolvedLang::En => format!("Type '{title}' to delete it for good:"),
                });
                ui.add(egui::TextEdit::singleline(&mut typed).desired_width(280.0));
            }
            ui.add_space(10.0);
            let can_confirm = required_title.is_none_or(|t| typed.trim() == t.trim());
            ui.horizontal(|ui| {
                let btn_label = if required_title.is_some() {
                    txt(lang, "Kalıcı olarak sil", "Delete for good")
                } else {
                    txt(lang, "Uygula", "Apply")
                };
                if ui
                    .add_enabled(can_confirm, egui::Button::new(btn_label))
                    .clicked()
                {
                    execute = true;
                }
                if ui
                    .button(txt(lang, "Vazgeç (Esc)", "Cancel (Esc)"))
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    if execute {
        ctx.memory_mut(|m| m.data.remove::<String>(typed_id));
        let _ = cmd_tx.send(WorkerCmd::ExecuteMutation(pending.action));
        *pending_modal = None;
    } else if cancel {
        ctx.memory_mut(|m| m.data.remove::<String>(typed_id));
        *pending_modal = None;
    } else if required_title.is_some() {
        ctx.memory_mut(|m| m.data.insert_temp(typed_id, typed));
    }
}
