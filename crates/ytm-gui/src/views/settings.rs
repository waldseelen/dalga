//! Calm, single-page scrollable Settings workspace (V2 / V11 / V12).
//!
//! Centered and capped at `tokens::CONTENT_MAX_PAGE` (880 pt), with a slim in-page section list
//! on wide windows (collapsing to wrapped links on narrow windows), label+help left / control right
//! rows, a single filled primary Save button, and `tokens::PLAYER_CLEARANCE` bottom padding.

use std::sync::mpsc::Sender;

use eframe::egui::{self, CornerRadius, FontId, Vec2};

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::state::{GuiAppConfig, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
#[path = "settings_sections.rs"]
mod settings_sections;
#[path = "settings_track_list.rs"]
mod settings_track_list;
use crate::views::tool_frame::{page_title, player_clearance};
use settings_sections::{SettingsSection, SettingsSectionsCtx, render_section, section_anchor_id};

const SECTION_NAV_W: f32 = 160.0;
const WIDE_NAV_MIN_W: f32 = 680.0;
const JUMP_SALT: &str = "dalga_settings_jump_section";
const ACTIVE_SALT: &str = "dalga_settings_active_section";

/// Dedicated Settings page editing `config.toml` preferences, track-list layout, logs, and about.
pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
    open_mode_picker: &mut bool,
    ui_scale: &mut f32,
) -> bool {
    let mut open_system_check = false;
    let avail = ui.available_rect_before_wrap();
    let target_w = avail.width().clamp(240.0, tokens::CONTENT_MAX_PAGE);
    let left = avail.left() + ((avail.width() - target_w) * 0.5).max(0.0);
    let inner_rect = egui::Rect::from_min_size(
        egui::pos2(left, avail.top()),
        Vec2::new(target_w, avail.height().max(120.0)),
    );

    let active_id = egui::Id::new(ACTIVE_SALT);
    let jump_id = egui::Id::new(JUMP_SALT);
    let mut active = ui
        .ctx()
        .data(|d| d.get_temp::<SettingsSection>(active_id))
        .unwrap_or(SettingsSection::Account);
    let mut jump_to = ui
        .ctx()
        .data_mut(|d| d.get_temp::<SettingsSection>(jump_id));
    if jump_to.is_some() {
        ui.ctx().data_mut(|d| d.remove::<SettingsSection>(jump_id));
    }

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(target_w);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;

            // Header with single filled monochrome Save button.
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    page_title(
                        ui,
                        pal,
                        tr(lang, Key::SettingsTitle),
                        Some(txt(
                            lang,
                            "Hesap, görünüm, oynatma, entegrasyon ve sistem tercihleri.",
                            "Account, appearance, playback, integration, and system preferences.",
                        )),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if buttons::primary(ui, pal, None, tr(lang, Key::SettingsSave), true).clicked()
                    {
                        let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(cfg.clone()));
                    }
                });
            });

            let wide = target_w >= WIDE_NAV_MIN_W;
            if wide {
                let body_h = ui.available_height().max(120.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_3XL;
                    ui.allocate_ui_with_layout(
                        Vec2::new(SECTION_NAV_W, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(SECTION_NAV_W);
                            ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
                            for sec in SettingsSection::ALL {
                                if nav_link(ui, pal, sec.label(lang), active == sec) {
                                    active = sec;
                                    jump_to = Some(sec);
                                }
                            }
                        },
                    );
                    let content_w = (target_w - SECTION_NAV_W - tokens::SPACE_3XL).max(240.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(content_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(content_w);
                            render_scroll_body(
                                ui,
                                lang,
                                pal,
                                cfg,
                                cmd_tx,
                                open_mode_picker,
                                ui_scale,
                                &mut open_system_check,
                                jump_to,
                            );
                        },
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                    ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
                    for sec in SettingsSection::ALL {
                        if nav_link(ui, pal, sec.label(lang), active == sec) {
                            active = sec;
                            jump_to = Some(sec);
                        }
                    }
                });
                ui.separator();
                render_scroll_body(
                    ui,
                    lang,
                    pal,
                    cfg,
                    cmd_tx,
                    open_mode_picker,
                    ui_scale,
                    &mut open_system_check,
                    jump_to,
                );
            }
        },
    );

    ui.ctx().data_mut(|d| d.insert_temp(active_id, active));
    open_system_check
}

#[allow(clippy::too_many_arguments)]
fn render_scroll_body(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
    open_mode_picker: &mut bool,
    ui_scale: &mut f32,
    open_system_check: &mut bool,
    jump_to: Option<SettingsSection>,
) {
    let mut sctx = SettingsSectionsCtx {
        lang,
        pal,
        cfg,
        cmd_tx,
        open_mode_picker,
        ui_scale,
        open_system_check,
    };
    egui::ScrollArea::vertical()
        .id_salt("settings_panel_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
            for (idx, sec) in SettingsSection::ALL.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(tokens::SPACE_XL);
                }
                let anchor = section_anchor_id(*sec);
                let resp = ui.push_id(anchor, |ui| render_section(ui, *sec, &mut sctx));
                if jump_to == Some(*sec) {
                    resp.response.scroll_to_me(Some(egui::Align::TOP));
                }
            }
            player_clearance(ui);
        });
}

fn nav_link(ui: &mut egui::Ui, pal: &Palette, label: &str, active: bool) -> bool {
    let font = if active {
        FontId::new(tokens::FONT_BODY, crate::fonts::semibold_family())
    } else {
        FontId::proportional(tokens::FONT_BODY)
    };
    let fg = if active {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font, egui::Color32::PLACEHOLDER));
    let w = (galley.size().x + tokens::SPACE_LG * 2.0).min(ui.available_width());
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(w, tokens::CONTROL_H), egui::Sense::click());
    if active {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.selection_bg,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.bg_hover,
        );
    }
    let text_pos = egui::pos2(
        rect.left() + tokens::SPACE_LG,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
