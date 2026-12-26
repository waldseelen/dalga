//! Reusable neutral V2 sidebar navigation row primitive and section caption.

use eframe::egui::{self, Color32, CornerRadius, Rect, Vec2};

use crate::shell_icons::NavGlyph;
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;

/// Height of one V2 sidebar item row (logical points).
pub(crate) const NAV_ROW_H: f32 = tokens::CONTROL_H;

/// Paint a single neutral V2 sidebar nav row (full label when `expanded`, icon-only tooltip in rail).
pub(crate) fn nav_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    glyph: NavGlyph,
    label: &str,
    selected: bool,
    expanded: bool,
    badge: Option<usize>,
) -> egui::Response {
    let row_w = if expanded {
        ui.available_width().max(32.0)
    } else {
        tokens::ICON_TARGET
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, NAV_ROW_H), egui::Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();

    // V1: navigation selection is strictly neutral (no album accent).
    let bg = if selected || pressed {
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

    let fg = if selected || hovered {
        pal.text_primary
    } else {
        pal.text_muted
    };

    if expanded {
        let icon_rect = Rect::from_center_size(
            egui::pos2(
                rect.left() + tokens::SPACE_MD + tokens::ICON_MD * 0.5,
                rect.center().y,
            ),
            Vec2::splat(tokens::ICON_MD),
        );
        glyph.image(tokens::ICON_MD, fg).paint_at(ui, icon_rect);

        let badge_text = badge.filter(|&n| n > 0).map(|n| n.to_string());
        let badge_galley = badge_text.as_ref().map(|s| {
            ui.fonts(|f| {
                f.layout_no_wrap(
                    s.clone(),
                    egui::FontId::proportional(tokens::FONT_CAPTION),
                    pal.text_subtle,
                )
            })
        });
        let right_reserve = badge_galley
            .as_ref()
            .map_or(tokens::SPACE_MD, |g| g.size().x + tokens::SPACE_LG);
        let text_left = icon_rect.right() + tokens::SPACE_LG;
        let text_max_w = (rect.right() - right_reserve - text_left).max(0.0);
        let font_id = if selected {
            egui::FontId::new(tokens::FONT_BODY, crate::fonts::semibold_family())
        } else {
            egui::FontId::proportional(tokens::FONT_BODY)
        };
        let galley = ui.fonts(|f| {
            let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font_id, fg);
            job.wrap = egui::text::TextWrapping {
                max_width: text_max_w,
                max_rows: 1,
                break_anywhere: false,
                overflow_character: Some('…'),
            };
            f.layout_job(job)
        });
        let text_pos = egui::pos2(text_left, rect.center().y - galley.size().y * 0.5);
        ui.painter().galley(text_pos, galley, fg);
        if let Some(bg_galley) = badge_galley {
            let bx = rect.right() - tokens::SPACE_MD - bg_galley.size().x;
            let by = rect.center().y - bg_galley.size().y * 0.5;
            ui.painter()
                .galley(egui::pos2(bx, by), bg_galley, pal.text_subtle);
        }
    } else {
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_MD));
        glyph.image(tokens::ICON_MD, fg).paint_at(ui, icon_rect);
        if let Some(n) = badge.filter(|&n| n > 0) {
            let galley = ui.fonts(|f| {
                f.layout_no_wrap(
                    n.to_string(),
                    egui::FontId::proportional(9.5),
                    pal.primary_btn_fg,
                )
            });
            let pill_w = (galley.size().x + 6.0).max(14.0);
            let pill_rect = Rect::from_center_size(
                egui::pos2(rect.right() - 7.0, rect.top() + 7.0),
                Vec2::new(pill_w, 13.0),
            );
            ui.painter()
                .rect_filled(pill_rect, CornerRadius::same(7), pal.text_primary);
            ui.painter().galley(
                pill_rect.center() - galley.size() * 0.5,
                galley,
                pal.primary_btn_fg,
            );
        }
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    if !expanded {
        let tip = match badge.filter(|&n| n > 0) {
            Some(n) => format!("{label} ({n})"),
            None => label.to_string(),
        };
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

/// Small `11 pt` section caption (`Library`, `Playlists`) used only in expanded mode.
pub(crate) fn section_caption(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.add_space(tokens::SPACE_LG);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_MD);
        ui.label(
            egui::RichText::new(text)
                .size(tokens::FONT_CAPTION)
                .color(pal.text_subtle),
        );
    });
    ui.add_space(tokens::SPACE_XS);
}
