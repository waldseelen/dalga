//! Virtualized download queue rows (`ScrollArea::show_rows`) for `views::download`.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use ytm_media::{DownloadJob, JobId, JobState};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::theme::Palette;

const ROW_HEIGHT: f32 = 44.0;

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
        ui.label(RichText::new(tr(lang, Key::DlQueueEmpty)).color(ui.visuals().weak_text_color()));
        return None;
    }

    let mut action = None;
    ScrollArea::vertical()
        .id_salt("download_job_rows")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, jobs.len(), |ui, range| {
            for idx in range {
                let job = &jobs[jobs.len() - 1 - idx]; // newest first
                egui::Frame::NONE
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_min_height(ROW_HEIGHT - 12.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&job.title).strong()).truncate(),
                                );
                                ui.horizontal(|ui| {
                                    ui.small(job.spec.preset.label());
                                    match &job.state {
                                        JobState::Queued => {
                                            ui.small(tr(lang, Key::DlStatusQueued));
                                        }
                                        JobState::Running {
                                            pct,
                                            speed_bps,
                                            eta_sec,
                                        } => {
                                            let bar = egui::ProgressBar::new(pct.unwrap_or(0.0))
                                                .desired_width(120.0)
                                                .show_percentage();
                                            ui.add(bar);
                                            if let Some(bps) = speed_bps {
                                                ui.small(format!("{:.1} MB/s", bps / 1_000_000.0));
                                            }
                                            if let Some(eta) = eta_sec {
                                                ui.small(format!(
                                                    "{} {eta}s",
                                                    tr(lang, Key::DlEta)
                                                ));
                                            }
                                        }
                                        JobState::Done { path } => {
                                            ui.colored_label(
                                                pal.status_ok,
                                                path.file_name()
                                                    .and_then(|n| n.to_str())
                                                    .unwrap_or(tr(lang, Key::DlStatusDone)),
                                            );
                                        }
                                        JobState::Failed { message, .. } => {
                                            ui.colored_label(pal.status_err, message);
                                        }
                                        JobState::Cancelled => {
                                            ui.small(tr(lang, Key::DlStatusCancelled));
                                        }
                                    }
                                });
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| match &job.state {
                                    JobState::Queued | JobState::Running { .. } => {
                                        if ui.small_button(tr(lang, Key::DlCancelBtn)).clicked() {
                                            action = Some(QueueRowAction::Cancel(job.id));
                                        }
                                    }
                                    JobState::Failed { .. } | JobState::Cancelled => {
                                        if ui.small_button(tr(lang, Key::DlRetryBtn)).clicked() {
                                            action = Some(QueueRowAction::Retry(job.id));
                                        }
                                    }
                                    JobState::Done { path } => {
                                        if ui.small_button(tr(lang, Key::DlOpenFolderBtn)).clicked()
                                        {
                                            let dir = path
                                                .parent()
                                                .unwrap_or(&job.spec.out_dir)
                                                .to_path_buf();
                                            action = Some(QueueRowAction::OpenFolder(dir));
                                        }
                                    }
                                },
                            );
                        });
                    });
            }
        });
    action
}
