//! Virtualized results table for `views::dedupe`.

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use ytm_ops::DedupePlan;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::playback_ops::PlayAction;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::dedupe_state::{DedupeViewState, cluster_member};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_results_table(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    plan: &DedupePlan,
    ui_state: &mut DedupeViewState,
    actions: &mut Vec<PlayAction>,
    pending_swap: &mut Option<(usize, usize)>,
    pending_toggle: &mut Option<(usize, usize, bool)>,
) {
    let table_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(160.0, 440.0);
    ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
        TableBuilder::new(ui)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .id_salt("dedupe_v2_table")
            .resizable(true)
            .column(Column::exact(32.0))
            .column(Column::exact(34.0))
            .column(Column::exact(160.0))
            .column(Column::initial(180.0).clip(true))
            .column(Column::initial(140.0).clip(true))
            .column(Column::exact(52.0))
            .column(Column::remainder().clip(true))
            .header(24.0, |mut h| {
                for label in [
                    "",
                    "",
                    txt(lang, "İşlem", "Action"),
                    txt(lang, "Şarkı", "Title"),
                    txt(lang, "Sanatçı", "Artist"),
                    txt(lang, "Süre", "Length"),
                    txt(lang, "Eşleşme", "Match"),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(label).small().color(pal.text_subtle));
                    });
                }
            })
            .body(|body| {
                body.rows(
                    tokens::ROW_HEIGHT_COMPACT,
                    ui_state.cached_rows.len(),
                    |mut row| {
                        let r = &ui_state.cached_rows[row.index()];
                        row.col(|ui| {
                            if !r.is_keeper && r.can_remove {
                                let mut include = !ui_state
                                    .excluded_members
                                    .contains(&(r.cluster_idx, r.member_idx));
                                if ui.checkbox(&mut include, "").changed() {
                                    *pending_toggle = Some((r.cluster_idx, r.member_idx, include));
                                }
                            } else if r.is_keeper {
                                ui.label(
                                    RichText::new(format!("{}.", r.cluster_idx + 1))
                                        .small()
                                        .color(pal.text_subtle),
                                );
                            }
                        });
                        row.col(|ui| {
                            if buttons::icon_button(
                                ui,
                                pal,
                                Icon::Play,
                                txt(lang, "Dinle", "Listen"),
                                false,
                                true,
                            )
                            .clicked()
                            {
                                let track =
                                    cluster_member(&plan.clusters[r.cluster_idx], r.member_idx);
                                actions.push(PlayAction::PlayFromList {
                                    tracks: vec![track.clone()],
                                    start_idx: 0,
                                });
                            }
                        });
                        row.col(|ui| {
                            if r.is_keeper {
                                ui.label(
                                    RichText::new(txt(lang, "Kalacak", "Stays"))
                                        .small()
                                        .color(pal.status_ok),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(txt(lang, "Silinecek", "Remove"))
                                            .small()
                                            .color(pal.status_err),
                                    );
                                    if buttons::quiet(
                                        ui,
                                        pal,
                                        None,
                                        txt(lang, "Bunu tut", "Keep"),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        *pending_swap = Some((r.cluster_idx, r.member_idx));
                                    }
                                });
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.title).color(pal.text_primary));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.artist).small().color(pal.text_muted));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.duration).small().color(pal.text_subtle));
                        });
                        row.col(|ui| {
                            let percent = (r.similarity * 100.0).round();
                            let text = match (r.is_exact, lang) {
                                (true, _) => txt(lang, "Aynı video", "Same video").to_string(),
                                (false, ResolvedLang::Tr) => format!("%{percent} benzer"),
                                (false, ResolvedLang::En) => format!("{percent}% similar"),
                            };
                            ui.label(RichText::new(text).small().color(pal.text_subtle));
                        });
                    },
                );
            });
    });
}
