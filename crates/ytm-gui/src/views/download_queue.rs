//! Calm virtualized download queue rows (`ScrollArea::show_rows`) for `views::download`.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea, Stroke};
use ytm_media::{DownloadJob, JobId, JobState};

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::empty_state;

const ROW_HEIGHT: f32 = 52.0;

pub(super) enum QueueRowAction {
    Cancel(JobId),
    Retry(JobId),
    OpenFolder(PathBuf),
}

/// Render the virtualized job list; returns at most one user action per frame.
pub(super) fn show_job_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    jobs: &[DownloadJob],
) -> Option<QueueRowAction> {
    if jobs.is_empty() {
        empty_state(
            ui,
            pal,
            Icon::Download,
            tr(lang, Key::DlQueueEmpty),
            txt(
                lang,
                "Başlamak için yukarıya bir bağlantı yapıştırın.",
                "Paste a link above to add your first download.",
            ),
        );
        return None;
    }

    let mut action = None;
    let list_h = (jobs.len() as f32 * ROW_HEIGHT).clamp(ROW_HEIGHT, 420.0);
    ScrollArea::vertical()
        .id_salt("download_job_rows")
        .max_height(list_h)
        .auto_shrink([false, true])
        .show_rows(ui, ROW_HEIGHT, jobs.len(), |ui, range| {
            for idx in range {
                let job = &jobs[jobs.len() - 1 - idx]; // newest first
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                if idx + 1 < jobs.len() {
                    ui.painter().hline(
                        rect.x_range(),
                        rect.bottom() - 0.5,
                        Stroke::new(1.0_f32, pal.border_subtle),
                    );
                }
                ui.allocate_new_ui(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(tokens::SPACE_XS, tokens::SPACE_SM)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        let btn_w = 104.0;
                        let info_w = (ui.available_width() - btn_w).max(80.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(info_w, rect.height() - tokens::SPACE_MD),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(info_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&job.title).color(pal.text_primary),
                                    )
                                    .truncate(),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
                                    ui.label(
                                        RichText::new(crate::notices::localize(
                                            lang,
                                            &job.spec.preset.label(),
                                        ))
                                        .small()
                                        .color(pal.text_subtle),
                                    );
                                    render_job_status(ui, lang, pal, &job.state);
                                });
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match &job.state {
                                JobState::Queued | JobState::Running { .. } => {
                                    if buttons::quiet(
                                        ui,
                                        pal,
                                        Some(Icon::Close),
                                        tr(lang, Key::DlCancelBtn),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        action = Some(QueueRowAction::Cancel(job.id));
                                    }
                                }
                                JobState::Failed { .. } | JobState::Cancelled => {
                                    if buttons::secondary(
                                        ui,
                                        pal,
                                        None,
                                        tr(lang, Key::DlRetryBtn),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        action = Some(QueueRowAction::Retry(job.id));
                                    }
                                }
                                JobState::Done { path } => {
                                    if buttons::secondary(
                                        ui,
                                        pal,
                                        Some(Icon::ExternalLink),
                                        tr(lang, Key::DlOpenFolderBtn),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        let dir = path
                                            .parent()
                                            .unwrap_or(&job.spec.out_dir)
                                            .to_path_buf();
                                        action = Some(QueueRowAction::OpenFolder(dir));
                                    }
                                }
                            }
                        });
                    },
                );
            }
        });
    action
}

fn render_job_status(ui: &mut egui::Ui, lang: ResolvedLang, pal: &Palette, state: &JobState) {
    match state {
        JobState::Queued => {
            ui.label(
                RichText::new(tr(lang, Key::DlStatusQueued))
                    .small()
                    .color(pal.text_muted),
            );
        }
        JobState::Running {
            pct,
            speed_bps,
            eta_sec,
        } => {
            let bar_w = ui.available_width().clamp(60.0, 120.0);
            let bar = egui::ProgressBar::new(pct.unwrap_or(0.0))
                .desired_width(bar_w)
                .fill(pal.playing_accent)
                .show_percentage();
            ui.add(bar);
            if let Some(bps) = speed_bps {
                ui.label(
                    RichText::new(format!("{:.1} MB/s", bps / 1_000_000.0))
                        .small()
                        .color(pal.text_subtle),
                );
            }
            if let Some(eta) = eta_sec {
                ui.label(
                    RichText::new(format!("{} {eta}s", tr(lang, Key::DlEta)))
                        .small()
                        .color(pal.text_subtle),
                );
            }
        }
        JobState::Done { path } => {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(tr(lang, Key::DlStatusDone));
            ui.add(egui::Label::new(RichText::new(name).small().color(pal.status_ok)).truncate());
        }
        JobState::Failed { message, .. } => {
            ui.add(
                egui::Label::new(
                    RichText::new(crate::notices::localize(lang, message))
                        .small()
                        .color(pal.status_err),
                )
                .truncate(),
            );
        }
        JobState::Cancelled => {
            ui.label(
                RichText::new(tr(lang, Key::DlStatusCancelled))
                    .small()
                    .color(pal.text_subtle),
            );
        }
    }
}
