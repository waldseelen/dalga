//! Result table for `views::set_ops`.

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use ytm_ops::DiffPlan;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};
use crate::playback_ops::PlayAction;
use crate::state::DragTrackPayload;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

pub(super) fn render_set_ops_table(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    plan: &DiffPlan,
    actions: &mut Vec<PlayAction>,
) {
    let table_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(160.0, 420.0);
    ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
        TableBuilder::new(ui)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .id_salt("set_ops_v2_tbl")
            .resizable(true)
            .column(Column::exact(24.0))
            .column(Column::exact(34.0))
            .column(Column::exact(42.0))
            .column(Column::initial(170.0).clip(true))
            .column(Column::remainder().clip(true))
            .header(24.0, |mut h| {
                for label in [
                    "",
                    "",
                    "#",
                    txt(lang, "Sanatçı", "Artist"),
                    txt(lang, "Şarkı", "Title"),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(label).small().color(pal.text_subtle));
                    });
                }
            })
            .body(|body| {
                body.rows(
                    tokens::ROW_HEIGHT_COMPACT,
                    plan.result_tracks.len(),
                    |mut row| {
                        let idx = row.index();
                        let t = &plan.result_tracks[idx];
                        row.col(|ui| {
                            let drag = ui
                                .dnd_drag_source(
                                    egui::Id::new(("setop_row", idx, &t.video_id)),
                                    DragTrackPayload {
                                        source_playlist_id: "__SET_OP__".to_string(),
                                        tracks: vec![t.clone()],
                                    },
                                    |ui| paint_icon(ui, Icon::DragHandle, 12.0, pal.text_subtle),
                                )
                                .response;
                            if drag.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                        });
                        row.col(|ui| {
                            if buttons::icon_button(
                                ui,
                                pal,
                                Icon::Play,
                                txt(lang, "Çal", "Play"),
                                false,
                                true,
                            )
                            .clicked()
                            {
                                actions.push(PlayAction::PlayFromList {
                                    tracks: plan.result_tracks.clone(),
                                    start_idx: idx,
                                });
                            }
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new((idx + 1).to_string())
                                    .small()
                                    .color(pal.text_subtle),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(t.primary_artist_name().unwrap_or("-"))
                                    .small()
                                    .color(pal.text_muted),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&t.title).color(pal.text_primary));
                        });
                    },
                );
            });
    });
}
