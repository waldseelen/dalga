//! Result tables for `views::health`.

use std::collections::HashSet;

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use ytm_ops::HealthReport;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::playback_ops::PlayAction;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::section_heading;

pub(super) fn render_report_tables(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    report: &HealthReport,
    issue_excl: &mut HashSet<usize>,
    upg_excl: &mut HashSet<usize>,
    actions: &mut Vec<PlayAction>,
) {
    if !report.issues.is_empty() {
        section_heading(ui, pal, txt(lang, "Sorunlar", "Health issues"));
        let h = (report.issues.len() as f32 * 26.0 + 30.0).clamp(80.0, 220.0);
        ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            TableBuilder::new(ui)
                .id_salt("health_issues_v2_tbl")
                .column(Column::exact(32.0))
                .column(Column::exact(110.0))
                .column(Column::initial(180.0).clip(true))
                .column(Column::remainder().clip(true))
                .header(24.0, |mut hdr| {
                    for name in [
                        "",
                        "ID",
                        txt(lang, "Şarkı", "Title"),
                        txt(lang, "Sorun", "Issue"),
                    ] {
                        hdr.col(|ui| {
                            ui.label(RichText::new(name).small().color(pal.text_subtle));
                        });
                    }
                })
                .body(|body| {
                    body.rows(26.0, report.issues.len(), |mut row| {
                        let idx = row.index();
                        let issue = &report.issues[idx];
                        row.col(|ui| {
                            let mut include = !issue_excl.contains(&idx);
                            if ui.checkbox(&mut include, "").changed() {
                                if include {
                                    issue_excl.remove(&idx);
                                } else {
                                    issue_excl.insert(idx);
                                }
                            }
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(&issue.track.video_id)
                                    .small()
                                    .color(pal.text_subtle),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&issue.track.title).color(pal.text_primary));
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(format!("{:?}", issue.kind))
                                    .small()
                                    .color(pal.status_warn),
                            );
                        });
                    });
                });
        });
    }
    if !report.upgrade_candidates.is_empty() {
        ui.add_space(tokens::SPACE_MD);
        section_heading(
            ui,
            pal,
            txt(lang, "ATV yükseltmeleri", "Official ATV upgrades"),
        );
        let h = (report.upgrade_candidates.len() as f32 * 28.0 + 30.0).clamp(80.0, 240.0);
        ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            TableBuilder::new(ui)
                .id_salt("health_upgrades_v2_tbl")
                .column(Column::exact(32.0))
                .column(Column::exact(68.0))
                .column(Column::initial(160.0).clip(true))
                .column(Column::initial(160.0).clip(true))
                .column(Column::remainder())
                .header(24.0, |mut hdr| {
                    for name in [
                        "",
                        txt(lang, "Dinle", "Play"),
                        txt(lang, "Kaynak", "Source"),
                        "ATV",
                        "Sim",
                    ] {
                        hdr.col(|ui| {
                            ui.label(RichText::new(name).small().color(pal.text_subtle));
                        });
                    }
                })
                .body(|body| {
                    body.rows(28.0, report.upgrade_candidates.len(), |mut row| {
                        let idx = row.index();
                        let c = &report.upgrade_candidates[idx];
                        row.col(|ui| {
                            let mut include = !upg_excl.contains(&idx);
                            if ui.checkbox(&mut include, "").changed() {
                                if include {
                                    upg_excl.remove(&idx);
                                } else {
                                    upg_excl.insert(idx);
                                }
                            }
                        });
                        row.col(|ui| {
                            ui.horizontal(|ui| {
                                if buttons::icon_button(
                                    ui,
                                    pal,
                                    Icon::Play,
                                    txt(lang, "Kaynak çal", "Play source"),
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.push(PlayAction::PlayFromList {
                                        tracks: vec![c.source_track.clone()],
                                        start_idx: 0,
                                    });
                                }
                                if buttons::icon_button(
                                    ui,
                                    pal,
                                    Icon::Play,
                                    txt(lang, "ATV çal", "Play ATV"),
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.push(PlayAction::PlayFromList {
                                        tracks: vec![c.official_atv.clone()],
                                        start_idx: 0,
                                    });
                                }
                            });
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(&c.source_track.title)
                                    .small()
                                    .color(pal.text_muted),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&c.official_atv.title).color(pal.text_primary));
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(format!("{:.2}", c.similarity))
                                    .small()
                                    .color(pal.text_subtle),
                            );
                        });
                    });
                });
        });
    }
}
