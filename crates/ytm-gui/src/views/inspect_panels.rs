//! Collapsible secondary panels opened from the playlist header's `…` menu
//! (Quick Add, Go to position, Backup & Export) so the default listening view stays calm.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use ytm_core::{Playlist, Track};
use ytm_store::ExportFormat;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_helpers::show_quick_search_results;

/// Transient per-playlist panel toggles stored in egui temp memory.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct InspectPanels {
    pub quick_add: bool,
    pub jump: bool,
    pub export: bool,
    pub confirm_delete: bool,
}

impl InspectPanels {
    pub(crate) fn load(ctx: &egui::Context, playlist_id: &str) -> Self {
        let id = egui::Id::new(("inspect_panels", playlist_id));
        ctx.data(|d| d.get_temp::<Self>(id)).unwrap_or_default()
    }

    pub(crate) fn save(self, ctx: &egui::Context, playlist_id: &str) {
        let id = egui::Id::new(("inspect_panels", playlist_id));
        ctx.data_mut(|d| d.insert_temp(id, self));
    }

    pub(crate) fn any_body_open(self) -> bool {
        self.quick_add || self.jump || self.export
    }
}

pub(crate) struct InspectPanelsEnv<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub pl: &'a Playlist,
    pub editable: bool,
    pub ytm_query: &'a mut String,
    pub search_results: &'a AsyncState<Vec<Track>>,
    pub jump_input: &'a mut String,
    pub focused_row: &'a mut Option<usize>,
    pub export_dir: &'a mut String,
    pub export_fmt: &'a mut ExportFormat,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Render whichever secondary panels were toggled open from the `…` menu.
/// Returns `(scroll_target_row, play_actions)`.
pub(crate) fn show_open_panels(
    ui: &mut egui::Ui,
    panels: &mut InspectPanels,
    env: &mut InspectPanelsEnv<'_>,
) -> (Option<usize>, Vec<PlayAction>) {
    if !panels.any_body_open() {
        return (None, Vec::new());
    }
    let mut scroll_target_row = None;
    let mut actions = Vec::new();
    let lang = env.lang;
    let pal = env.pal;

    let frame = egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(12, 8));

    ui.add_space(tokens::SPACE_SM);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        if panels.quick_add {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(lang, "Hızlı ekle:", "Quick Add:"));
                let qa = search_box_with_clear(
                    ui,
                    "quick_add_box",
                    env.ytm_query,
                    txt(lang, "YouTube Music'te ara...", "Search YouTube Music..."),
                    200.0,
                    false,
                );
                let q_trim = env.ytm_query.trim().to_string();
                let search_label = txt(lang, "Ara", "Search");
                if !q_trim.is_empty()
                    && (qa.submitted
                        || buttons::secondary(ui, pal, None, search_label, true).clicked())
                {
                    let _ = env.cmd_tx.send(WorkerCmd::SearchTracks(q_trim));
                } else if q_trim.is_empty() {
                    let _ = buttons::secondary(ui, pal, None, search_label, false);
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::Close,
                    txt(lang, "Kapat", "Close"),
                    false,
                    true,
                )
                .clicked()
                {
                    panels.quick_add = false;
                }
            });
            actions.extend(show_quick_search_results(
                ui,
                env.pl,
                env.editable,
                env.search_results,
                env.sync_queue,
                env.toast,
            ));
        }

        if panels.jump {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(lang, "Sıraya git:", "Go to #:"));
                let jump_resp =
                    ui.add(egui::TextEdit::singleline(env.jump_input).desired_width(64.0));
                let submitted = (jump_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || buttons::secondary(ui, pal, None, txt(lang, "Git", "Go"), true).clicked();
                if submitted
                    && let Ok(n) = env.jump_input.trim().parse::<usize>()
                    && n >= 1
                {
                    scroll_target_row = Some((n - 1).min(env.pl.tracks.len().saturating_sub(1)));
                    *env.focused_row = scroll_target_row;
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::Close,
                    txt(lang, "Kapat", "Close"),
                    false,
                    true,
                )
                .clicked()
                {
                    panels.jump = false;
                }
            });
        }

        if panels.export {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(lang, "Biçim:", "Format:"));
                egui::ComboBox::from_id_salt("export_fmt_combo")
                    .selected_text(format!("{:?}", env.export_fmt))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(env.export_fmt, ExportFormat::Json, "JSON");
                        ui.selectable_value(env.export_fmt, ExportFormat::Csv, "CSV");
                        ui.selectable_value(env.export_fmt, ExportFormat::M3u8, "M3U8");
                    });
                ui.add(egui::TextEdit::singleline(env.export_dir).desired_width(180.0));
                if buttons::secondary(
                    ui,
                    pal,
                    Some(Icon::Download),
                    txt(lang, "Yedekle", "Backup & Export"),
                    true,
                )
                .clicked()
                {
                    let _ = env.cmd_tx.send(WorkerCmd::BackupPlaylist {
                        target: env.pl.id.clone(),
                        format: *env.export_fmt,
                        out_dir: PathBuf::from(env.export_dir.trim()),
                    });
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::Close,
                    txt(lang, "Kapat", "Close"),
                    false,
                    true,
                )
                .clicked()
                {
                    panels.export = false;
                }
            });
        }
    });

    (scroll_target_row, actions)
}

pub(crate) fn show_delete_confirm_modal(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    pl: &Playlist,
    panels: &mut InspectPanels,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
) {
    if !panels.confirm_delete {
        return;
    }
    let mut keep_open = true;
    egui::Window::new(txt(lang, "Listeyi sil", "Delete playlist"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut keep_open)
        .show(ui.ctx(), |ui| {
            ui.set_max_width(360.0);
            ui.label(txt(
                lang,
                "Silme, Değişiklikler'e eklenir. Orada onaylayana kadar liste YouTube Music'ten silinmez.",
                "The deletion is added to Changes. Nothing is deleted from YouTube Music until you confirm it there.",
            ));
            ui.add_space(tokens::SPACE_SM);
            ui.label(egui::RichText::new(&pl.title).font(egui::FontId::new(
                tokens::FONT_BODY,
                crate::fonts::semibold_family(),
            )));
            ui.add_space(tokens::SPACE_MD);
            ui.horizontal(|ui| {
                if buttons::secondary(ui, pal, None, txt(lang, "Vazgeç", "Cancel"), true).clicked()
                {
                    panels.confirm_delete = false;
                }
                let del_btn = egui::Button::new(
                    egui::RichText::new(txt(lang, "Değişikliklere ekle", "Add to changes"))
                        .color(pal.status_err),
                );
                if ui.add(del_btn).clicked() {
                    let eid = sync_queue.push(crate::sync_queue::StagedOp::DeletePlaylist {
                        playlist_id: pl.id.clone(),
                        playlist_title: pl.title.clone(),
                    });
                    *toast = Some(ToastState::staged(
                        match lang {
                            crate::i18n::ResolvedLang::Tr => {
                                format!("'{}' listesinin silinmesi Değişiklikler'e eklendi.", pl.title)
                            }
                            crate::i18n::ResolvedLang::En => {
                                format!("Added the deletion of '{}' to Changes.", pl.title)
                            }
                        },
                        Some(eid),
                    ));
                    panels.confirm_delete = false;
                }
            });
        });
    if !keep_open {
        panels.confirm_delete = false;
    }
}
