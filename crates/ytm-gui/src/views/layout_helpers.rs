//! Reusable `flat-dense` layout primitives: centered containers, surface-raised cards,
//! row seam dividers, focus rings, and dynamic accent top rules.

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, Stroke, Vec2};

use crate::icons::{Icon, paint_icon};
use crate::theme::Palette;
use crate::tokens;

/// Center content horizontally inside a bounded `max_width` column on wide viewports
/// while preserving full available vertical height for nested `ScrollArea`s.
pub fn centered_container<R>(
    ui: &mut egui::Ui,
    max_width: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let avail_rect = ui.available_rect_before_wrap();
    let target_w = avail_rect.width().min(max_width).max(240.0);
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
            add_contents(ui)
        },
    )
    .inner
}

/// Render a `flat-dense` raised surface card with 1px seam border, 8px radius, and neutral title.
pub fn section_card<R>(
    ui: &mut egui::Ui,
    title: Option<&str>,
    pal: &Palette,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(
            tokens::CARD_MARGIN_X,
            tokens::CARD_MARGIN_Y,
        ));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(heading) = title {
                ui.label(
                    crate::fonts::semibold(heading)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.add_space(tokens::SPACE_SM);
            }
            add_contents(ui)
        })
        .inner
}

/// Paint a legacy list row background (neutral `selection_bg` when active, `bg_hover` on hover)
/// and a 1px bottom seam border. New lists should use [`crate::views::track_row::track_row`].
pub fn paint_list_row_chrome(
    ui: &egui::Ui,
    rect: Rect,
    is_playing: bool,
    is_hovered: bool,
    pal: &Palette,
) {
    let fill = if is_playing {
        pal.selection_bg
    } else if is_hovered {
        pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let y = rect.bottom() - 0.5;
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, pal.border_subtle),
    );
}

/// Paint a crisp 2px focus ring with 2px offset when the widget has keyboard focus (`TASTE.md` §1.9).
pub fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response, accent: Color32) {
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            CornerRadius::same(tokens::RADIUS_CONTROL),
            Stroke::new(2.0_f32, accent),
            egui::StrokeKind::Outside,
        );
    }
}

/// Paint a subtle 1.5px horizontal accent rule along the top edge of a panel (e.g. Player Bar).
pub fn paint_top_accent_rule(ui: &egui::Ui, accent: Color32) {
    let rect = ui.max_rect();
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.top() + 0.75),
            egui::pos2(rect.right(), rect.top() + 0.75),
        ],
        Stroke::new(1.5_f32, accent),
    );
}

/// Consistent page header: muted icon, heading, right-aligned actions, then a seam.
/// The icon is decoration, so it uses the muted text tier (accent is reserved for live state).
pub fn page_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Option<Icon>,
    title: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        if let Some(icon) = icon {
            paint_icon(ui, icon, tokens::ICON_HEADER, pal.text_muted);
        }
        ui.heading(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    ui.add_space(tokens::SPACE_MD);
}

/// Muted explanatory text for an empty or idle region (the one empty-state look).
pub fn empty_note(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).color(pal.text_muted));
}
