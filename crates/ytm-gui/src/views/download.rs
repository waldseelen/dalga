//! Phase 5.6 Download workspace: URL probe, format presets, playlist batch selector, and job queue.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use ytm_media::{AudioFormat, Container, DownloadSpec, Preset, available_heights, height_label};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::icons::Icon;
use crate::media_dl_state::ticked_entries;
use crate::state::{AsyncState, WorkerCmd};
use crate::views::download_queue::{QueueRowAction, show_job_rows};
use crate::views::layout_helpers::{centered_container, page_header, section_card};
use crate::worker_torrent::TorrentRejection;

/// Render the Download workspace (Task 5.6.3) as a responsive centered 2-column `flat-dense` layout.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    if !app.media_dl.loaded_once {
        app.media_dl.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::MediaLoadJobs);
    }

    centered_container(ui, crate::tokens::CONTENT_MAX_WIDE, |ui| {
        page_header(
            ui,
            &pal,
            Some(Icon::Download),
            tr(lang, Key::DlTitle),
            |ui| {
                if ui.button(tr(lang, Key::DlSystemCheckBtn)).clicked() {
                    let _ = app.cmd_tx.send(crate::state::WorkerCmd::DetectDeps);
                    app.system_check_open = true;
                }
            },
        );

        let avail_w = ui.available_width();
        let wide = avail_w >= 900.0;
        if wide {
            let left_w = 430.0;
            let gap = 12.0;
            let right_w = (avail_w - left_w - gap).max(300.0);
            let col_h = ui.available_height();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, col_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        render_input_and_probe_cards(ui, app);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(right_w, col_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        render_queue_card(ui, app);
                    },
                );
            });
        } else {
            render_input_and_probe_cards(ui, app);
            ui.add_space(10.0);
            render_queue_card(ui, app);
        }
    });
}

fn render_input_and_probe_cards(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;

    section_card(ui, Some(tr(lang, Key::DlTitle)), &pal, |ui| {
        ui.horizontal(|ui| {
            let url_w = (ui.available_width() - 84.0).max(160.0);
            let url_resp = ui.add(
                egui::TextEdit::singleline(&mut app.media_dl.url_input)
                    .hint_text(tr(lang, Key::DlUrlHint))
                    .desired_width(url_w),
            );
            let enter = url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let url_trimmed = app.media_dl.url_input.trim().to_string();
            if (ui
                .add(
                    egui::Button::new(
                        RichText::new(tr(lang, Key::DlFetchBtn))
                            .color(pal.accent_text)
                            .strong(),
                    )
                    .fill(pal.accent_primary),
                )
                .clicked()
                || enter)
                && !url_trimmed.is_empty()
            {
                app.media_dl.torrent_notice = None;
                if ytm_media::looks_like_torrent(&url_trimmed) {
                    let _ = app.cmd_tx.send(WorkerCmd::MediaEnqueueTorrent {
                        input: url_trimmed,
                        out_dir: PathBuf::from(app.media_dl.out_dir.trim()),
                    });
                } else {
                    app.media_dl.probe_state = AsyncState::Loading(tr(lang, Key::DlProbing).into());
                    app.media_dl.probed_url.clone_from(&url_trimmed);
                    let _ = app.cmd_tx.send(WorkerCmd::MediaProbe { url: url_trimmed });
                }
            }
        });
        render_torrent_line(ui, app);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(lang, Key::DlOutDirLabel)).color(pal.text_muted));
            let dir_w = (ui.available_width() - 80.0).max(120.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.media_dl.out_dir)
                    .hint_text("/path/to/Downloads")
                    .desired_width(dir_w),
            );
            if ui.button(tr(lang, Key::DlBrowseBtn)).clicked() {
                let _ = app.cmd_tx.send(WorkerCmd::MediaPickFolder);
            }
        });
    });

    ui.add_space(crate::tokens::SPACE_LG);
    section_card(ui, None, &pal, |ui| {
        render_probe_section(ui, app);
    });
}

/// One status line under the URL field: why a magnet / `.torrent` request was refused, or a hint
/// that such input uses the optional `aria2c` tool.
fn render_torrent_line(ui: &mut egui::Ui, app: &YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    if let Some(reason) = app.media_dl.torrent_notice {
        let key = match reason {
            TorrentRejection::Aria2Missing => Key::DlTorrentNeedsAria2,
            TorrentRejection::Invalid => Key::DlTorrentInvalid,
            TorrentRejection::FolderMissing => Key::DlTorrentBadFolder,
        };
        ui.label(RichText::new(tr(lang, key)).small().color(pal.status_warn));
    } else if ytm_media::looks_like_torrent(&app.media_dl.url_input) {
        ui.label(
            RichText::new(tr(lang, Key::DlTorrentHint))
                .small()
                .color(pal.text_muted),
        );
    }
}

fn render_queue_card(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let action = section_card(ui, Some(tr(lang, Key::DlQueueHeader)), &pal, |ui| {
        show_job_rows(ui, lang, &pal, &app.media_dl.jobs)
    });
    if let Some(act) = action {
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
    let pal = app.theme_state.palette;
    let mut enqueue_batch: Vec<(String, DownloadSpec)> = Vec::new();
    match &app.media_dl.probe_state {
        AsyncState::Idle => {
            ui.label(RichText::new(tr(lang, Key::DlIdleHint)).color(pal.text_muted));
        }
        AsyncState::Failed(err) => {
            ui.label(RichText::new(err).color(pal.status_err));
            ui.label(RichText::new(tr(lang, Key::DlIdleHint)).color(pal.text_muted));
        }
        AsyncState::Loading(msg) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(msg);
            });
        }
        AsyncState::Ready(info) => {
            let info = info.clone();
            let heights = available_heights(&info);
            ui.label(RichText::new(&info.title).strong().color(pal.text_primary));
            if let Some(up) = &info.uploader {
                ui.label(RichText::new(up).small().color(pal.text_muted));
            }
            ui.add_space(6.0);

            // Clean Video / Audio mode switch + independent Resolution / Container / Audio Format selectors.
            let is_audio = matches!(app.media_dl.selected_preset, Preset::Audio { .. });
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(!is_audio, tr(lang, Key::DlKindVideo))
                    .clicked()
                    && is_audio
                {
                    app.media_dl.selected_preset = Preset::Video {
                        max_height: None,
                        container: Container::Mp4,
                    };
                }
                if ui
                    .selectable_label(is_audio, tr(lang, Key::DlKindAudio))
                    .clicked()
                    && !is_audio
                {
                    app.media_dl.selected_preset = Preset::Audio {
                        format: AudioFormat::Flac,
                    };
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                match &mut app.media_dl.selected_preset {
                    Preset::Video {
                        max_height,
                        container,
                    } => {
                        if let Some(h) = *max_height
                            && !heights.contains(&h)
                        {
                            *max_height = None;
                        }
                        egui::ComboBox::from_id_salt("dl_height_combo")
                            .selected_text(height_label(*max_height))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(max_height, None, height_label(None));
                                for &h in &heights {
                                    ui.selectable_value(max_height, Some(h), height_label(Some(h)));
                                }
                            });
                        egui::ComboBox::from_id_salt("dl_container_combo")
                            .selected_text(container.label())
                            .show_ui(ui, |ui| {
                                for c in Container::ALL {
                                    ui.selectable_value(container, c, c.label());
                                }
                            });
                    }
                    Preset::Audio { format } => {
                        egui::ComboBox::from_id_salt("dl_audio_combo")
                            .selected_text(format.label())
                            .show_ui(ui, |ui| {
                                for f in AudioFormat::ALL {
                                    ui.selectable_value(format, f, f.label());
                                }
                            });
                    }
                }
                let nothing_ticked = info.is_playlist
                    && !info.entries.is_empty()
                    && app.media_dl.selected_entries.is_empty();
                if ui
                    .add_enabled(
                        !nothing_ticked,
                        egui::Button::new(
                            RichText::new(tr(lang, Key::DlEnqueueBtn))
                                .color(pal.accent_text)
                                .strong(),
                        )
                        .fill(pal.accent_primary),
                    )
                    .clicked()
                {
                    let out_dir = PathBuf::from(app.media_dl.out_dir.trim());
                    let preset = app.media_dl.selected_preset;
                    if info.is_playlist && !info.entries.is_empty() {
                        for entry in ticked_entries(&info.entries, &app.media_dl.selected_entries) {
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
                    } else {
                        enqueue_batch.push((
                            info.title.clone(),
                            DownloadSpec {
                                url: app.media_dl.probed_url.clone(),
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
                ui.add_space(6.0);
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
                    .max_height(180.0)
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
