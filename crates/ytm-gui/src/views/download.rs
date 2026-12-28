//! Calm Downloads page (V1 / V6 / V12): centered `CONTENT_MAX_PAGE`, header, paste field with
//! one filled primary button, options panel (folder + probed formats/entries), virtualized job
//! queue, designed empty/loading/error states, and `tokens::PLAYER_CLEARANCE`.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use ytm_media::{AudioFormat, Container, DownloadSpec, Preset, available_heights, height_label};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr, txt};
use crate::icons::Icon;
use crate::media_dl_state::ticked_entries;
use crate::notices::localize;
use crate::state::{AsyncState, WorkerCmd};
use crate::tokens;
use crate::views::buttons;
use crate::views::download_queue::{QueueRowAction, show_job_rows};
use crate::views::layout_helpers::centered_container;
use crate::views::tool_frame::{
    calm_card, error_state, loading_state, page_title, player_clearance, section_heading,
    status_notice,
};
use crate::worker_torrent::TorrentRejection;

/// Render the calm Downloads page.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    if !app.media_dl.loaded_once {
        app.media_dl.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::MediaLoadJobs);
    }

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        ScrollArea::vertical()
            .id_salt("download_page_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_LG;

                ui.horizontal_wrapped(|ui| {
                    page_title(
                        ui,
                        &pal,
                        tr(lang, Key::DlTitle),
                        Some(txt(
                            lang,
                            "Video, ses veya liste bağlantısını yapıştırın ve indirme kuyruğunu izleyin.",
                            "Paste a video, audio, or playlist link and follow the download queue.",
                        )),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if buttons::quiet(
                            ui,
                            &pal,
                            Some(Icon::Settings),
                            tr(lang, Key::DlSystemCheckBtn),
                            true,
                        )
                        .clicked()
                        {
                            let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
                            app.system_check_open = true;
                        }
                    });
                });

                render_paste_card(ui, app);
                render_options_panel(ui, app);
                render_queue_section(ui, app);
                player_clearance(ui);
            });
    });
}

fn render_paste_card(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    calm_card(ui, &pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
        let url_trimmed = app.media_dl.url_input.trim().to_string();
        let can_fetch = !url_trimmed.is_empty();
        let mut submit = false;
        ui.spacing_mut().interact_size.y = tokens::PRIMARY_BTN_H;
        ui.horizontal(|ui| {
            let btn_reserve = 120.0;
            let url_w = (ui.available_width() - btn_reserve).max(120.0);
            let url_resp = ui.add(
                egui::TextEdit::singleline(&mut app.media_dl.url_input)
                    .id_salt("dl_url_input")
                    .margin(egui::Margin::symmetric(8, 4))
                    .hint_text(tr(lang, Key::DlUrlHint))
                    .desired_width(url_w),
            );
            if url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            if buttons::primary(
                ui,
                &pal,
                Some(Icon::Download),
                tr(lang, Key::DlFetchBtn),
                can_fetch,
            )
            .clicked()
            {
                submit = true;
            }
        });
        if submit && can_fetch {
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
        render_torrent_line(ui, app);
    });
}

fn render_torrent_line(ui: &mut egui::Ui, app: &YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    if let Some(reason) = app.media_dl.torrent_notice {
        let key = match reason {
            TorrentRejection::Aria2Missing => Key::DlTorrentNeedsAria2,
            TorrentRejection::Invalid => Key::DlTorrentInvalid,
            TorrentRejection::FolderMissing => Key::DlTorrentBadFolder,
        };
        status_notice(ui, Icon::Warn, pal.status_warn, tr(lang, key));
    } else if ytm_media::looks_like_torrent(&app.media_dl.url_input) {
        ui.add(
            egui::Label::new(
                RichText::new(tr(lang, Key::DlTorrentHint))
                    .small()
                    .color(pal.text_muted),
            )
            .wrap(),
        );
    }
}

fn render_options_panel(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let has_probe = !matches!(app.media_dl.probe_state, AsyncState::Idle);
    calm_card(ui, &pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
        ui.spacing_mut().interact_size.y = tokens::CONTROL_H;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tr(lang, Key::DlOutDirLabel))
                    .small()
                    .color(pal.text_muted),
            );
            let dir_w = (ui.available_width() - 110.0).clamp(120.0, 420.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.media_dl.out_dir)
                    .id_salt("dl_out_dir_input")
                    .margin(egui::Margin::symmetric(8, 4))
                    .hint_text("/path/to/Downloads")
                    .desired_width(dir_w),
            );
            if buttons::secondary(ui, &pal, None, tr(lang, Key::DlBrowseBtn), true).clicked() {
                let _ = app.cmd_tx.send(WorkerCmd::MediaPickFolder);
            }
        });
        if has_probe {
            ui.separator();
            render_probe_section(ui, app);
        } else {
            ui.add(
                egui::Label::new(
                    RichText::new(tr(lang, Key::DlIdleHint))
                        .small()
                        .color(pal.text_subtle),
                )
                .wrap(),
            );
        }
    });
}

fn render_queue_section(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    section_heading(ui, &pal, tr(lang, Key::DlQueueHeader));
    let action = calm_card(ui, &pal, |ui| {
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
        AsyncState::Idle => {}
        AsyncState::Failed(err) => {
            error_state(
                ui,
                &pal,
                err,
                txt(
                    lang,
                    "Bağlantıyı kontrol edin veya Sistem Kontrolü ile yt-dlp kurulumunu doğrulayın.",
                    "Check the link or run System Check to verify yt-dlp.",
                ),
            );
        }
        AsyncState::Loading(msg) => {
            loading_state(ui, &pal, msg);
        }
        AsyncState::Ready(info) => {
            let info = info.clone();
            let heights = available_heights(&info);
            ui.add(egui::Label::new(RichText::new(&info.title).color(pal.text_primary)).wrap());
            if let Some(up) = &info.uploader {
                ui.add(egui::Label::new(RichText::new(up).small().color(pal.text_muted)).wrap());
            }

            let is_audio = matches!(app.media_dl.selected_preset, Preset::Audio { .. });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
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
                            .selected_text(localize(lang, &height_label(*max_height)))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    max_height,
                                    None,
                                    localize(lang, &height_label(None)),
                                );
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
                            .selected_text(localize(lang, format.label()))
                            .show_ui(ui, |ui| {
                                for f in AudioFormat::ALL {
                                    ui.selectable_value(format, f, localize(lang, f.label()));
                                }
                            });
                    }
                }
                let nothing_ticked = info.is_playlist
                    && !info.entries.is_empty()
                    && app.media_dl.selected_entries.is_empty();
                if buttons::secondary(
                    ui,
                    &pal,
                    Some(Icon::Plus),
                    tr(lang, Key::DlEnqueueBtn),
                    !nothing_ticked,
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
                ui.horizontal_wrapped(|ui| {
                    if buttons::quiet(ui, &pal, None, tr(lang, Key::DlSelectAll), true).clicked() {
                        app.media_dl.selected_entries =
                            info.entries.iter().map(|e| e.url.clone()).collect();
                    }
                    if buttons::quiet(ui, &pal, None, tr(lang, Key::DlSelectNone), true).clicked() {
                        app.media_dl.selected_entries.clear();
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}/{}",
                            app.media_dl.selected_entries.len(),
                            info.entries.len()
                        ))
                        .small()
                        .color(pal.text_subtle),
                    );
                });
                ScrollArea::vertical()
                    .id_salt("dl_playlist_entries")
                    .max_height(180.0)
                    .show_rows(ui, 24.0, info.entries.len(), |ui, range| {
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
