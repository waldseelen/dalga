//! Phase 5.6 Watch workspace: stream video URLs via the single mpv instance + yt-dlp (K3, W-D4).

use eframe::egui::{self, RichText, ScrollArea};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::icons::{Icon, paint_icon};
use crate::media_dl_state::WatchQuality;
use crate::playback_ops::start_playing_item;
use crate::state::WorkerCmd;
use crate::views::layout_helpers::{centered_container, paint_list_row_chrome, section_card};

/// Render the Watch workspace (Task 5.6.4) inside a centered `flat-dense` container.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;

    centered_container(ui, 880.0, |ui| {
        ui.horizontal(|ui| {
            paint_icon(ui, Icon::Monitor, 16.0, pal.accent_primary);
            ui.heading(tr(lang, Key::WatchTitle));
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);

        section_card(ui, None, &pal, |ui| {
            ui.label(RichText::new(tr(lang, Key::WatchSubtitle)).color(pal.text_muted));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let controls_w = 290.0;
                let url_w = (ui.available_width() - controls_w).max(200.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut app.watch_ui.url_input)
                        .hint_text(tr(lang, Key::WatchUrlHint))
                        .desired_width(url_w),
                );
                crate::views::layout_helpers::paint_focus_ring(ui, &resp, pal.accent_primary);
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                egui::ComboBox::from_id_salt("watch_quality_combo")
                    .selected_text(app.watch_ui.quality.label())
                    .show_ui(ui, |ui| {
                        for q in WatchQuality::ALL {
                            ui.selectable_value(&mut app.watch_ui.quality, q, q.label());
                        }
                    });

                let url = app.watch_ui.url_input.trim().to_string();
                let enabled = !url.is_empty() && !app.watch_ui.resolving;
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            RichText::new(tr(lang, Key::WatchPlayBtn))
                                .color(pal.accent_text)
                                .strong(),
                        )
                        .fill(pal.accent_primary),
                    )
                    .clicked()
                    || (enter && enabled)
                {
                    app.player
                        .set_ytdl_format(app.watch_ui.quality.ytdl_format());
                    app.watch_ui.resolving = true;
                    let _ = app.cmd_tx.send(WorkerCmd::WatchOpen {
                        url,
                        add_to_queue: false,
                    });
                } else if ui
                    .add_enabled(enabled, egui::Button::new(tr(lang, Key::WatchQueueBtn)))
                    .clicked()
                {
                    app.player
                        .set_ytdl_format(app.watch_ui.quality.ytdl_format());
                    app.watch_ui.resolving = true;
                    let _ = app.cmd_tx.send(WorkerCmd::WatchOpen {
                        url,
                        add_to_queue: true,
                    });
                }
            });

            if app.watch_ui.resolving {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(lang, Key::PlayerLoading));
                });
            }
        });

        ui.add_space(12.0);
        let cur_idx = app.play_queue.current_index();
        let queue_len = app.play_queue.tracks().len();
        let mut jump_idx: Option<usize> = None;

        section_card(ui, Some(tr(lang, Key::PlayerQueue)), &pal, |ui| {
            if queue_len == 0 {
                ui.label(RichText::new(tr(lang, Key::PlayerPlayHint)).color(pal.text_muted));
                return;
            }
            const ROW_H: f32 = 30.0;
            ScrollArea::vertical()
                .id_salt("watch_queue_scroll")
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 16.0).max(160.0))
                .show_rows(ui, ROW_H, queue_len, |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for idx in range {
                        let item = &app.play_queue.tracks()[idx];
                        let is_playing = cur_idx == Some(idx);
                        let (row_rect, row_resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_H),
                            egui::Sense::click(),
                        );
                        paint_list_row_chrome(ui, row_rect, is_playing, row_resp.hovered(), &pal);
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(row_rect.shrink2(egui::vec2(8.0, 2.0)))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        let icon_col = if is_playing {
                            pal.accent_primary
                        } else {
                            pal.text_muted
                        };
                        paint_icon(&mut child, Icon::Play, 12.0, icon_col);
                        let title_col = if is_playing {
                            pal.accent_primary
                        } else {
                            pal.text_primary
                        };
                        child.add(
                            egui::Label::new(RichText::new(&item.title).strong().color(title_col))
                                .truncate(),
                        );
                        if let Some(artist) = item.primary_artist_name() {
                            child.add(
                                egui::Label::new(
                                    RichText::new(artist).small().color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        }
                        if row_resp.clicked() {
                            jump_idx = Some(idx);
                        }
                    }
                });
        });

        if let Some(idx) = jump_idx
            && let Some(item) = app.play_queue.jump_to(idx).cloned()
        {
            start_playing_item(&item, app);
        }
    });
}
