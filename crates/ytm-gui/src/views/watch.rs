//! Watch workspace (V2): stream video URLs via the single mpv instance + yt-dlp (K3, W-D4).
//! Calm header, centred `CONTENT_MAX_PAGE`, monochrome primary button, wrapping narrow layout,
//! and borderless queue rows ending with `PLAYER_CLEARANCE`.

use eframe::egui::{self, CornerRadius, FontId, Margin, Rect, RichText, ScrollArea, Vec2};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::media_dl_state::WatchQuality;
use crate::playback_ops::start_playing_item;
use crate::state::WorkerCmd;
use crate::tokens;
use crate::views::buttons;
use crate::views::layout_helpers::{centered_container, paint_focus_ring};

/// Render the Watch workspace inside a centred `CONTENT_MAX_PAGE` container.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(tr(lang, Key::WatchTitle))
                    .font(FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );
        ui.add_space(tokens::SPACE_XS);
        ui.separator();
        ui.add_space(tokens::SPACE_MD);

        ui.label(
            RichText::new(tr(lang, Key::WatchSubtitle))
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        );
        ui.add_space(tokens::SPACE_SM);

        let margin = Margin {
            left: 8,
            right: 8,
            top: 4,
            bottom: 4,
        };
        let url_w = (ui.available_width() - margin.sum().x).max(120.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.watch_ui.url_input)
                .hint_text(tr(lang, Key::WatchUrlHint))
                .margin(margin)
                .desired_width(url_w),
        );
        paint_focus_ring(ui, &resp, pal.focus_ring());
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        ui.add_space(tokens::SPACE_SM);
        let url = app.watch_ui.url_input.trim().to_string();
        let enabled = !url.is_empty() && !app.watch_ui.resolving;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP_BUTTONS, tokens::SPACE_SM);
            // Row height of the tallest control, so shorter ones are centred beside it.
            ui.spacing_mut().interact_size.y = tokens::PRIMARY_BTN_H;
            egui::ComboBox::from_id_salt("watch_quality_combo")
                .selected_text(app.watch_ui.quality.label(lang))
                .show_ui(ui, |ui| {
                    for q in WatchQuality::ALL {
                        ui.selectable_value(&mut app.watch_ui.quality, q, q.label(lang));
                    }
                });

            if buttons::primary(
                ui,
                &pal,
                Some(Icon::Play),
                tr(lang, Key::WatchPlayBtn),
                enabled,
            )
            .clicked()
                || (enter && enabled)
            {
                app.player
                    .set_ytdl_format(app.watch_ui.quality.ytdl_format());
                app.watch_ui.resolving = true;
                let _ = app.cmd_tx.send(WorkerCmd::WatchOpen {
                    url: url.clone(),
                    add_to_queue: false,
                });
            }
            if buttons::secondary(ui, &pal, None, tr(lang, Key::WatchQueueBtn), enabled).clicked() {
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
            ui.add_space(tokens::SPACE_SM);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(tr(lang, Key::PlayerLoading))
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                );
            });
        }

        ui.add_space(tokens::SPACE_2XL);
        ui.label(
            RichText::new(tr(lang, Key::PlayerQueue))
                .font(FontId::new(
                    tokens::FONT_SECTION,
                    crate::fonts::semibold_family(),
                ))
                .color(pal.text_primary),
        );
        ui.add_space(tokens::SPACE_SM);

        let cur_idx = app.play_queue.current_index();
        let queue_len = app.play_queue.tracks().len();
        let mut jump_idx: Option<usize> = None;

        if queue_len == 0 {
            ui.label(
                RichText::new(tr(lang, Key::PlayerPlayHint))
                    .font(FontId::proportional(tokens::FONT_BODY))
                    .color(pal.text_muted),
            );
            return;
        }

        let row_h = tokens::ROW_HEIGHT;
        let total_h = queue_len as f32 * row_h + tokens::PLAYER_CLEARANCE;
        ScrollArea::vertical()
            .id_salt("watch_queue_scroll")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (full_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), total_h),
                    egui::Sense::hover(),
                );
                let first = ((viewport.top() / row_h).floor().max(0.0) as usize).min(queue_len);
                let last = ((viewport.bottom() / row_h).ceil().max(0.0) as usize).min(queue_len);
                for idx in first..last {
                    let item = &app.play_queue.tracks()[idx];
                    let is_playing = cur_idx == Some(idx);
                    let row_rect = Rect::from_min_size(
                        egui::pos2(full_rect.left(), full_rect.top() + idx as f32 * row_h),
                        Vec2::new(full_rect.width(), row_h),
                    );
                    let row_id = ui.make_persistent_id(("watch_q_row", idx));
                    let row_resp = ui.interact(row_rect, row_id, egui::Sense::click());
                    let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
                    if hovered {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::same(tokens::RADIUS_CONTROL),
                            pal.bg_hover,
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    paint_focus_ring(ui, &row_resp, pal.focus_ring());

                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(row_rect.shrink2(egui::vec2(tokens::SPACE_SM, 4.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    child.spacing_mut().item_spacing.x = tokens::SPACE_MD;
                    let icon_col = if is_playing {
                        pal.playing_accent
                    } else {
                        pal.text_subtle
                    };
                    paint_icon(
                        &mut child,
                        if is_playing { Icon::Wave } else { Icon::Play },
                        tokens::ICON_SM,
                        icon_col,
                    );
                    let title_col = if is_playing {
                        pal.playing_accent
                    } else {
                        pal.text_primary
                    };
                    child.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.title)
                                    .font(FontId::proportional(tokens::FONT_BODY))
                                    .color(title_col),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        let sub = item
                            .primary_artist_name()
                            .unwrap_or_else(|| txt(lang, "Video akışı", "Video stream"));
                        ui.add(
                            egui::Label::new(
                                RichText::new(sub)
                                    .font(FontId::proportional(tokens::FONT_SMALL))
                                    .color(pal.text_muted),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });

                    let enter_row =
                        row_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if row_resp.clicked() || enter_row {
                        jump_idx = Some(idx);
                    }
                }
            });

        if let Some(idx) = jump_idx
            && let Some(item) = app.play_queue.jump_to(idx).cloned()
        {
            start_playing_item(&item, app);
        }
    });
}
