//! Phase 5.6 Download workspace: URL probe, format presets, playlist batch selector, and job queue.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use ytm_media::{DownloadSpec, presets_for};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::{AsyncState, WorkerCmd};
use crate::views::download_queue::{QueueRowAction, show_job_rows};

/// Render the Download workspace (Task 5.6.3).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    if !app.media_dl.loaded_once {
        app.media_dl.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::MediaLoadJobs);
    }

    ui.horizontal(|ui| {
        paint_icon(
            ui,
            Icon::Download,
            16.0,
            ui.visuals().selection.stroke.color,
        );
        ui.heading(tr(lang, Key::DlTitle));
    });
    ui.separator();

    // URL + Fetch + Output directory bar
    ui.horizontal_wrapped(|ui| {
        let url_resp = ui.add(
            egui::TextEdit::singleline(&mut app.media_dl.url_input)
                .hint_text(tr(lang, Key::DlUrlHint))
                .desired_width(360.0),
        );
        let enter = url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let url_trimmed = app.media_dl.url_input.trim().to_string();
        if (ui.button(tr(lang, Key::DlFetchBtn)).clicked() || enter) && !url_trimmed.is_empty() {
            app.media_dl.probe_state = AsyncState::Loading("Probing media metadata...".into());
            let _ = app.cmd_tx.send(WorkerCmd::MediaProbe { url: url_trimmed });
        }
        ui.label(tr(lang, Key::DlOutDirLabel));
        ui.add(
            egui::TextEdit::singleline(&mut app.media_dl.out_dir)
                .hint_text("/path/to/Downloads")
                .desired_width(220.0),
        );
        if ui.small_button(tr(lang, Key::DlSystemCheckBtn)).clicked() {
            app.dep_statuses = crate::dep_check::detect_all_dependencies();
            app.system_check_open = true;
        }
    });

    ui.add_space(6.0);
    render_probe_section(ui, app);
    ui.separator();

    ui.strong(tr(lang, Key::DlQueueHeader));
    ui.add_space(4.0);
    if let Some(act) = show_job_rows(ui, lang, &app.media_dl.jobs) {
        match act {
            QueueRowAction::Cancel(id) => {
                let _ = app.cmd_tx.send(WorkerCmd::MediaCancel { id });
            }
            QueueRowAction::Retry(id) => {
                let _ = app.cmd_tx.send(WorkerCmd::MediaRetry { id });
            }
            QueueRowAction::OpenFolder(dir) => {
                let _ = crate::browser_launch::open_url_in_browser(&dir.to_string_lossy(), None);
            }
        }
    }
}

fn render_probe_section(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let mut enqueue_batch: Vec<(String, DownloadSpec)> = Vec::new();
    match &app.media_dl.probe_state {
        AsyncState::Idle => {
            ui.label(
                RichText::new(tr(lang, Key::DlIdleHint)).color(ui.visuals().weak_text_color()),
            );
        }
        AsyncState::Loading(msg) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(msg);
            });
        }
        AsyncState::Failed(_) => {
            // Errors are routed through Status Ribbon (U2); keep inline area quiet.
            ui.label(
                RichText::new(tr(lang, Key::DlIdleHint)).color(ui.visuals().weak_text_color()),
            );
        }
        AsyncState::Ready(info) => {
            let info = info.clone();
            let presets = presets_for(&info);
            if !presets.contains(&app.media_dl.selected_preset)
                && let Some(&first) = presets.first()
            {
                app.media_dl.selected_preset = first;
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(&info.title);
                if let Some(up) = &info.uploader {
                    ui.small(up);
                }
                egui::ComboBox::from_id_salt("dl_preset_combo")
                    .selected_text(app.media_dl.selected_preset.label())
                    .show_ui(ui, |ui| {
                        for p in &presets {
                            ui.selectable_value(&mut app.media_dl.selected_preset, *p, p.label());
                        }
                    });
                if ui.button(tr(lang, Key::DlEnqueueBtn)).clicked() {
                    let out_dir = PathBuf::from(app.media_dl.out_dir.trim());
                    let preset = app.media_dl.selected_preset;
                    if info.is_playlist && !info.entries.is_empty() {
                        for entry in &info.entries {
                            if app.media_dl.selected_entries.is_empty()
                                || app.media_dl.selected_entries.contains(&entry.url)
                            {
                                enqueue_batch.push((
                                    entry.title.clone(),
                                    DownloadSpec {
                                        url: entry.url.clone(),
                                        out_dir: out_dir.clone(),
                                        preset,
                                        embed_metadata: true,
                                        archive: None,
                                        no_playlist: true,
                                    },
                                ));
                            }
                        }
                    } else {
                        enqueue_batch.push((
                            info.title.clone(),
                            DownloadSpec {
                                url: app.media_dl.url_input.trim().to_string(),
                                out_dir,
                                preset,
                                embed_metadata: true,
                                archive: None,
                                no_playlist: true,
                            },
                        ));
                    }
                }
            });

            if info.is_playlist && !info.entries.is_empty() {
                ui.horizontal(|ui| {
                    if ui.small_button(tr(lang, Key::DlSelectAll)).clicked() {
                        app.media_dl.selected_entries =
                            info.entries.iter().map(|e| e.url.clone()).collect();
                    }
                    if ui.small_button(tr(lang, Key::DlSelectNone)).clicked() {
                        app.media_dl.selected_entries.clear();
                    }
                    ui.small(format!(
                        "{}/{}",
                        app.media_dl.selected_entries.len(),
                        info.entries.len()
                    ));
                });
                ScrollArea::vertical()
                    .id_salt("dl_playlist_entries")
                    .max_height(150.0)
                    .show_rows(ui, 22.0, info.entries.len(), |ui, range| {
                        for idx in range {
                            let entry = &info.entries[idx];
                            let mut checked = app.media_dl.selected_entries.contains(&entry.url);
                            if ui.checkbox(&mut checked, &entry.title).changed() {
                                if checked {
                                    app.media_dl.selected_entries.insert(entry.url.clone());
                                } else {
                                    app.media_dl.selected_entries.remove(&entry.url);
                                }
                            }
                        }
                    });
            }
        }
    }

    for (title, spec) in enqueue_batch {
        let _ = app.cmd_tx.send(WorkerCmd::MediaEnqueue { title, spec });
    }
}
