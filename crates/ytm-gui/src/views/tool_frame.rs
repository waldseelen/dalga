//! Shared calm V2 tool frame and page primitives for Studio tools, Settings, Changes, and Backups.
//!
//! Keeps every Studio tool visually identical: centered `CONTENT_MAX_PAGE` column, 24 pt semibold
//! title, one-sentence summary, target line, essential options, collapsed Advanced section,
//! exactly one filled monochrome primary button, results area, footer actions, and bottom
//! `PLAYER_CLEARANCE` padding.

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Rect, Stroke, Vec2};

use crate::contracts::AccentPalette;
use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

const LANG_DATA_ID: &str = "dalga_ui_lang_ctx";
const PAL_DATA_ID: &str = "dalga_ui_palette_ctx";

/// Stash live `lang` and `Palette` once per frame so legacy view signatures stay untouched.
pub(crate) fn stash_context(ctx: &egui::Context, lang: ResolvedLang, pal: &Palette) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new(LANG_DATA_ID), lang);
        d.insert_temp(egui::Id::new(PAL_DATA_ID), *pal);
    });
}

/// Read the active UI language stashed for this frame (defaults to English in isolated tests).
#[must_use]
pub(crate) fn current_lang(ctx: &egui::Context) -> ResolvedLang {
    ctx.data(|d| {
        d.get_temp::<ResolvedLang>(egui::Id::new(LANG_DATA_ID))
            .unwrap_or(ResolvedLang::En)
    })
}

/// Read the active V2 palette stashed for this frame, falling back to neutral visuals palette.
#[must_use]
pub(crate) fn current_palette(ui: &egui::Ui) -> Palette {
    ui.ctx()
        .data(|d| d.get_temp::<Palette>(egui::Id::new(PAL_DATA_ID)))
        .unwrap_or_else(|| palette_from_visuals(ui.visuals()))
}

/// Derive a neutral V2 palette from egui's dark/light visuals (V1).
#[must_use]
pub(crate) fn palette_from_visuals(visuals: &egui::Visuals) -> Palette {
    if visuals.dark_mode {
        Palette::ultra_dark(AccentPalette::Emerald)
    } else {
        Palette::light(AccentPalette::Emerald)
    }
}

/// Scaled semibold title font helper.
#[must_use]
pub(crate) fn title_font(base_size: f32, ui: &egui::Ui) -> FontId {
    let body = egui::TextStyle::Body.resolve(ui.style()).size;
    let scale = (body / tokens::FONT_BODY).clamp(0.8, 1.5);
    FontId::new(
        (base_size * scale).clamp(13.0, 34.0),
        crate::fonts::semibold_family(),
    )
}

/// Render a 24 pt semibold page title with an optional single-line muted description.
pub(crate) fn page_title(ui: &mut egui::Ui, pal: &Palette, title: &str, subtitle: Option<&str>) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .font(title_font(tokens::FONT_PAGE_TITLE, ui))
                .color(pal.text_primary),
        )
        .wrap(),
    );
    if let Some(sub) = subtitle {
        ui.add_space(tokens::SPACE_XS);
        let max_w = ui.available_width().min(560.0);
        ui.allocate_ui_with_layout(
            Vec2::new(max_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(sub)
                            .font(FontId::proportional(tokens::FONT_SMALL))
                            .color(pal.text_muted),
                    )
                    .wrap(),
                );
            },
        );
    }
}

/// Render an 18 pt semibold section heading.
pub(crate) fn section_heading(ui: &mut egui::Ui, pal: &Palette, title: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .font(title_font(tokens::FONT_SECTION, ui))
                .color(pal.text_primary),
        )
        .wrap(),
    );
}

/// Calm Settings / options row: label + short help on the left, control on the right.
/// Stacks when the column is narrow, or when the control turns out too wide to fit beside it.
pub(crate) fn setting_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    help: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    let avail = ui.available_width();
    let label_w = (avail * 0.50).clamp(150.0, 320.0);
    let control_w = avail - label_w - tokens::SPACE_XL;
    let need_id = ui.id().with(("setting_row_need", label));
    let need: f32 = ui.data(|d| d.get_temp(need_id)).unwrap_or(0.0);
    if avail < 420.0 || need > control_w + 0.5 {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
            row_label(ui, pal, label, help);
            ui.horizontal_wrapped(|ui| {
                outline_controls(ui, pal);
                control(ui);
            });
        });
    } else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_XL;
            ui.allocate_ui_with_layout(
                Vec2::new(label_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(label_w);
                    row_label(ui, pal, label, help);
                },
            );
            let layout = egui::Layout::right_to_left(egui::Align::Center);
            let used = ui.allocate_ui_with_layout(Vec2::new(control_w, 0.0), layout, |ui| {
                ui.set_min_height(tokens::CONTROL_H);
                outline_controls(ui, pal);
                control(ui);
            });
            let used = used.response.rect.width();
            if used > control_w + 0.5 {
                // It ran over the label: lay this row out again, stacked, before anything is shown.
                ui.data_mut(|d| d.insert_temp(need_id, used));
                ui.ctx().request_discard("setting row too wide");
            }
        });
    }
    ui.add_space(tokens::SPACE_SM);
    let y = ui.cursor().top();
    let x_range = ui.available_rect_before_wrap().x_range();
    ui.painter()
        .hline(x_range, y, Stroke::new(1.0_f32, pal.border_subtle));
    ui.add_space(tokens::SPACE_SM);
}

/// An unchecked box is a dark dot on a dark page without an outline.
fn outline_controls(ui: &mut egui::Ui, pal: &Palette) {
    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.text_subtle);
}

fn row_label(ui: &mut egui::Ui, pal: &Palette, label: &str, help: Option<&str>) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(label)
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_primary),
        )
        .wrap(),
    );
    if let Some(h) = help {
        small_wrapped(ui, h, pal.text_subtle);
    }
}

/// Wrapped small-tier text label helper.
fn small_wrapped(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(color),
        )
        .wrap(),
    );
}

/// Calm inline status line with icon tinted only for warning/error/ok semantics.
pub(crate) fn status_notice(ui: &mut egui::Ui, icon: Icon, color: Color32, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
        paint_icon(ui, icon, tokens::ICON_SM, color);
        small_wrapped(ui, text, color);
    });
}

/// Designed empty state with icon, calm title, and next-step sentence.
pub(crate) fn empty_state(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    title: &str,
    next_step: &str,
) {
    ui.add_space(tokens::SPACE_XL);
    ui.vertical_centered(|ui| {
        paint_icon(ui, icon, tokens::ICON_LG, pal.text_subtle);
        ui.add_space(tokens::SPACE_MD);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(FontId::proportional(tokens::FONT_BODY))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        ui.add_space(tokens::SPACE_XS);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width().min(440.0), 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(next_step)
                            .font(FontId::proportional(tokens::FONT_SMALL))
                            .color(pal.text_muted),
                    )
                    .wrap(),
                );
            },
        );
    });
    ui.add_space(tokens::SPACE_XL);
}

/// Calm loading state with spinner and plain status message.
pub(crate) fn loading_state(ui: &mut egui::Ui, pal: &Palette, message: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        ui.spinner();
        small_wrapped(ui, message, pal.text_muted);
    });
}

/// Calm error state showing what failed and what the user should try next.
pub(crate) fn error_state(ui: &mut egui::Ui, pal: &Palette, error: &str, next_step: &str) {
    calm_card(ui, pal, |ui| {
        status_notice(ui, Icon::Warn, pal.status_err, error);
        ui.add_space(tokens::SPACE_XS);
        small_wrapped(ui, next_step, pal.text_muted);
    });
}

/// Neutral surface card with 1 px seam border and 8 px radius (no colorful accent chrome).
pub(crate) fn calm_card<R>(
    ui: &mut egui::Ui,
    pal: &Palette,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(
            tokens::CARD_MARGIN_X,
            tokens::CARD_MARGIN_Y,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// Configuration for the shared Studio [`tool_frame`].
pub(crate) struct ToolFrameConfig<'a> {
    pub id_salt: &'a str,
    pub max_width: f32,
    pub title: &'a str,
    pub summary: &'a str,
    pub target_label: Option<&'a str>,
    pub primary_label: &'a str,
    pub primary_enabled: bool,
    pub loading: Option<&'a str>,
    pub error: Option<&'a str>,
    pub error_hint: &'a str,
}

/// Output emitted by [`tool_frame`].
pub(crate) struct ToolFrameOutput {
    pub primary_clicked: bool,
}

/// Render the single shared Studio tool frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tool_frame(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    cfg: &ToolFrameConfig<'_>,
    options: impl FnOnce(&mut egui::Ui),
    advanced: Option<impl FnOnce(&mut egui::Ui)>,
    results: impl FnOnce(&mut egui::Ui),
    footer: impl FnOnce(&mut egui::Ui),
) -> ToolFrameOutput {
    let mut primary_clicked = false;
    let avail_rect = ui.available_rect_before_wrap();
    let target_w = avail_rect.width().clamp(240.0, cfg.max_width);
    let left = avail_rect.left() + ((avail_rect.width() - target_w) * 0.5).max(0.0);
    let inner_rect = Rect::from_min_size(
        egui::pos2(left, avail_rect.top()),
        Vec2::new(target_w, avail_rect.height().max(120.0)),
    );

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(target_w);
            egui::ScrollArea::vertical()
                .id_salt((cfg.id_salt, "page_scroll"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
                    page_title(ui, pal, cfg.title, Some(cfg.summary));
                    if let Some(target) = cfg.target_label {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
                            ui.label(
                                egui::RichText::new(txt(lang, "Hedef liste:", "Target playlist:"))
                                    .font(FontId::proportional(tokens::FONT_SMALL))
                                    .color(pal.text_subtle),
                            );
                            small_wrapped(ui, target, pal.text_primary);
                        });
                    }
                    calm_card(ui, pal, |ui| {
                        ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
                        ui.horizontal_wrapped(options);
                        if let Some(adv_fn) = advanced {
                            egui::CollapsingHeader::new(
                                egui::RichText::new(txt(
                                    lang,
                                    "Gelişmiş seçenekler",
                                    "Advanced options",
                                ))
                                .font(FontId::proportional(tokens::FONT_SMALL))
                                .color(pal.text_muted),
                            )
                            .id_salt((cfg.id_salt, "advanced"))
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(adv_fn);
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            primary_clicked = buttons::primary(
                                ui,
                                pal,
                                None,
                                cfg.primary_label,
                                cfg.primary_enabled,
                            )
                            .clicked();
                            footer(ui);
                        });
                    });
                    if let Some(msg) = cfg.loading {
                        loading_state(ui, pal, msg);
                    }
                    if let Some(err) = cfg.error {
                        error_state(ui, pal, err, cfg.error_hint);
                    }
                    results(ui);
                });
        },
    );
    ToolFrameOutput { primary_clicked }
}

/// Add a `tokens::PLAYER_CLEARANCE` spacer at the end of a scrolling page.
pub(crate) fn player_clearance(ui: &mut egui::Ui) {
    ui.add_space(tokens::PLAYER_CLEARANCE);
}

#[cfg(test)]
#[path = "tool_frame_tests.rs"]
mod tests;
