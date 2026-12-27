//! V2 button primitives: monochrome primary (36 pt), raised secondary (32 pt),
//! transparent-until-hover quiet (32 pt), and frameless icon buttons (16 pt icon in 32×32 target).

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, Vec2};

use crate::icons::{Icon, Named};
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Secondary,
    Quiet,
}

/// Primary call-to-action button (36 pt high, monochrome fill, semibold label; V2 / V6).
/// Use at most one filled primary button per view.
pub fn primary(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> egui::Response {
    label_button(ui, pal, ButtonKind::Primary, icon, label, enabled)
}

/// Secondary raised button (32 pt high, subtle surface fill and 1 px border; V2 / V6).
pub fn secondary(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> egui::Response {
    label_button(ui, pal, ButtonKind::Secondary, icon, label, enabled)
}

/// Quiet button (32 pt high, transparent at rest and tinted on hover; V2 / V6).
pub fn quiet(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> egui::Response {
    label_button(ui, pal, ButtonKind::Quiet, icon, label, enabled)
}

/// Frameless icon button (16 pt icon inside a 32×32 pt target; V2 / V6).
/// Requires a localized `tooltip` used as both hover tooltip and AccessKit name;
/// when `active` is true the icon uses `pal.playing_accent`.
pub fn icon_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let size = Vec2::splat(tokens::ICON_TARGET);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    icon_button_at(
        ui,
        rect,
        id,
        pal,
        IconBtn {
            icon,
            tooltip,
            active,
            enabled,
        },
    )
}

/// Configuration for [`icon_button_at`].
#[derive(Clone, Copy)]
pub(crate) struct IconBtn<'a> {
    pub icon: Icon,
    pub tooltip: &'a str,
    pub active: bool,
    pub enabled: bool,
}

/// Paint and interact with a frameless icon button at an exact `rect` with a stable `id`.
pub(crate) fn icon_button_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    pal: &Palette,
    btn: IconBtn<'_>,
) -> egui::Response {
    let IconBtn {
        icon,
        tooltip,
        active,
        enabled,
    } = btn;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let resp = ui.interact(rect, id, sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let bg = if pressed {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), bg);
    }

    let tint = if !enabled {
        dim_color(pal.text_subtle, pal.dark_mode)
    } else if active {
        pal.playing_accent
    } else if hovered {
        pal.text_primary
    } else {
        pal.text_muted
    };

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_MD));
    icon.image(tokens::ICON_MD, tint).paint_at(ui, icon_rect);

    if enabled && hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    if active {
        resp.named_toggle(true, tooltip)
    } else {
        resp.named(tooltip)
    }
}

fn label_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    kind: ButtonKind,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let (height, pad_x, font_id) = match kind {
        ButtonKind::Primary => (
            tokens::PRIMARY_BTN_H,
            tokens::SPACE_XL,
            egui::FontId::new(
                ui.text_style_height(&egui::TextStyle::Body) * 0.85,
                crate::fonts::semibold_family(),
            ),
        ),
        ButtonKind::Secondary | ButtonKind::Quiet => (
            tokens::CONTROL_H,
            tokens::SPACE_LG,
            egui::TextStyle::Button.resolve(ui.style()),
        ),
    };
    // PLACEHOLDER takes the state colour chosen below; a fixed colour would win over it.
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font_id, Color32::PLACEHOLDER));
    let icon_w = if icon.is_some() {
        tokens::ICON_MD + tokens::SPACE_MD
    } else {
        0.0
    };
    let total_w = pad_x * 2.0 + icon_w + galley.size().x;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let (fill, stroke, fg) = button_colors(pal, kind, enabled, hovered, pressed);
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL);
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, radius, fill);
    }
    if stroke != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    }

    let mut x = rect.left() + pad_x;
    if let Some(ic) = icon {
        let icon_rect = Rect::from_center_size(
            egui::pos2(x + tokens::ICON_MD * 0.5, rect.center().y),
            Vec2::splat(tokens::ICON_MD),
        );
        ic.image(tokens::ICON_MD, fg).paint_at(ui, icon_rect);
        x += tokens::ICON_MD + tokens::SPACE_MD;
    }
    let text_pos = egui::pos2(x, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley, fg);

    if enabled && hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    resp
}

fn button_colors(
    pal: &Palette,
    kind: ButtonKind,
    enabled: bool,
    hovered: bool,
    pressed: bool,
) -> (Color32, Stroke, Color32) {
    if !enabled {
        let fg = dim_color(pal.text_subtle, pal.dark_mode);
        return match kind {
            ButtonKind::Primary => (pal.bg_elevated, Stroke::NONE, fg),
            ButtonKind::Secondary => (pal.bg_elevated, Stroke::new(1.0_f32, pal.border_subtle), fg),
            ButtonKind::Quiet => (Color32::TRANSPARENT, Stroke::NONE, fg),
        };
    }
    match kind {
        ButtonKind::Primary => {
            let fill = if pressed {
                shift_tone(pal.primary_btn_bg, !pal.dark_mode, 28)
            } else if hovered {
                shift_tone(pal.primary_btn_bg, !pal.dark_mode, 14)
            } else {
                pal.primary_btn_bg
            };
            (fill, Stroke::NONE, pal.primary_btn_fg)
        }
        ButtonKind::Secondary => {
            let fill = if pressed {
                pal.selection_bg
            } else if hovered {
                pal.bg_hover
            } else {
                pal.bg_elevated
            };
            (
                fill,
                Stroke::new(1.0_f32, pal.border_subtle),
                pal.text_primary,
            )
        }
        ButtonKind::Quiet => {
            let fill = if pressed {
                pal.selection_bg
            } else if hovered {
                pal.bg_hover
            } else {
                Color32::TRANSPARENT
            };
            let fg = if hovered || pressed {
                pal.text_primary
            } else {
                pal.text_muted
            };
            (fill, Stroke::NONE, fg)
        }
    }
}

fn shift_tone(c: Color32, darken: bool, delta: u8) -> Color32 {
    let shift = |v: u8| {
        if darken {
            v.saturating_sub(delta)
        } else {
            v.saturating_add(delta)
        }
    };
    Color32::from_rgb(shift(c.r()), shift(c.g()), shift(c.b()))
}

fn dim_color(c: Color32, dark_mode: bool) -> Color32 {
    let alpha = if dark_mode { 115 } else { 120 };
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

#[cfg(test)]
#[path = "buttons_tests.rs"]
mod tests;
