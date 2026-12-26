//! Reusable metadata text links with hand cursor, hover underline, truncation,
//! keyboard focus, `Enter` activation, and AccessKit `Link` role. Contains no navigation logic.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, text::LayoutJob};

use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;

/// Visual styling for a metadata link.
#[derive(Debug, Clone)]
pub struct LinkStyle {
    pub font_id: FontId,
    pub color: Color32,
    pub hover_color: Color32,
}

impl LinkStyle {
    /// Secondary 12 pt link used for artists and albums (`text_muted` → `text_primary`).
    #[must_use]
    pub fn secondary(ui: &egui::Ui, pal: &Palette) -> Self {
        Self {
            font_id: egui::TextStyle::Small.resolve(ui.style()),
            color: pal.text_muted,
            hover_color: pal.text_primary,
        }
    }

    /// 14 pt regular-weight link used for track titles in the player bar and queue.
    #[must_use]
    pub fn title(ui: &egui::Ui, pal: &Palette) -> Self {
        let size = ui.text_style_height(&egui::TextStyle::Body) * 0.85;
        Self {
            font_id: FontId::proportional(size.max(tokens::FONT_BODY)),
            color: pal.text_primary,
            hover_color: pal.text_primary,
        }
    }
}

/// Interaction result of a single [`metadata_link`].
pub struct LinkResponse {
    /// Underlying egui response for hover, focus, rect, or tooltip queries.
    pub response: egui::Response,
    /// `true` when clicked or activated with `Enter` while keyboard-focused.
    pub activated: bool,
}

/// Render a single-line truncating metadata link in flow layout.
pub fn metadata_link(
    ui: &mut egui::Ui,
    id: egui::Id,
    text: &str,
    max_width: f32,
    style: &LinkStyle,
) -> LinkResponse {
    let galley = layout_elided(ui, text, max_width.max(0.0), &style.font_id, style.color);
    let size = galley.size();
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    paint_and_interact_link(ui, rect, id, text, galley, style)
}

/// Render a single-line truncating metadata link positioned at `rect`'s left edge.
pub fn metadata_link_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    text: &str,
    style: &LinkStyle,
) -> LinkResponse {
    let galley = layout_elided(ui, text, rect.width().max(0.0), &style.font_id, style.color);
    let draw_rect = Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5),
        egui::vec2(galley.size().x.min(rect.width().max(0.0)), galley.size().y),
    );
    paint_and_interact_link(ui, draw_rect, id, text, galley, style)
}

/// Lay out multiple artist names as separate links separated by `", "` within `max_width`.
/// Returns the index of the artist clicked or activated by `Enter`, or `None`.
pub fn artist_links(
    ui: &mut egui::Ui,
    id_salt: egui::Id,
    artists: &[&str],
    max_width: f32,
    style: &LinkStyle,
) -> Option<usize> {
    let line_h = ui.fonts(|f| f.row_height(&style.font_id));
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(max_width.max(0.0), line_h), egui::Sense::hover());
    artist_links_at(ui, rect, id_salt, artists, style)
}

/// Lay out multiple artist links inside an exact `rect`, separated by `", "`.
/// Never leaves a trailing comma; returns the activated artist index if any.
pub fn artist_links_at(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: egui::Id,
    artists: &[&str],
    style: &LinkStyle,
) -> Option<usize> {
    if artists.is_empty() || rect.width() <= 1.0 {
        return None;
    }
    let sep_galley =
        ui.fonts(|f| f.layout_no_wrap(", ".to_owned(), style.font_id.clone(), style.color));
    let sep_w = sep_galley.size().x;
    let mut x = rect.left();
    let right = rect.right();
    let mut activated = None;

    for (idx, &name) in artists.iter().enumerate() {
        let need_sep = idx > 0;
        let avail_after_sep = if need_sep {
            right - x - sep_w
        } else {
            right - x
        };
        if avail_after_sep < 16.0 {
            break;
        }
        if need_sep {
            let sep_pos = Pos2::new(x, rect.center().y - sep_galley.size().y * 0.5);
            ui.painter()
                .galley(sep_pos, sep_galley.clone(), style.color);
            x += sep_w;
        }
        let avail = (right - x).max(0.0);
        let galley = layout_elided(ui, name, avail, &style.font_id, style.color);
        let w = galley.size().x.min(avail);
        let link_rect = Rect::from_min_size(
            Pos2::new(x, rect.center().y - galley.size().y * 0.5),
            egui::vec2(w, galley.size().y),
        );
        let elided = galley.elided;
        let res = paint_and_interact_link(
            ui,
            link_rect,
            id_salt.with(("artist", idx)),
            name,
            galley,
            style,
        );
        if res.activated && activated.is_none() {
            activated = Some(idx);
        }
        x += w;
        if elided || x >= right {
            break;
        }
    }
    activated
}

/// Width the comma-separated `artists` need when nothing is cut.
pub(crate) fn artists_width(ui: &egui::Ui, artists: &[&str], font_id: &FontId) -> f32 {
    if artists.is_empty() {
        return 0.0;
    }
    ui.fonts(|f| {
        let sep_w = f
            .layout_no_wrap(", ".to_owned(), font_id.clone(), Color32::WHITE)
            .size()
            .x;
        let mut total = 0.0_f32;
        for (i, name) in artists.iter().enumerate() {
            if i > 0 {
                total += sep_w;
            }
            total += f
                .layout_no_wrap((*name).to_owned(), font_id.clone(), Color32::WHITE)
                .size()
                .x;
        }
        total
    })
}

fn layout_elided(
    ui: &egui::Ui,
    text: &str,
    max_width: f32,
    font_id: &FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font_id.clone(),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

fn paint_and_interact_link(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    text: &str,
    galley: std::sync::Arc<egui::Galley>,
    style: &LinkStyle,
) -> LinkResponse {
    let elided = galley.elided;
    let resp = ui.interact(rect, id, egui::Sense::click());
    let hovered = resp.hovered();
    let focused = resp.has_focus();
    let fg = if hovered || focused {
        style.hover_color
    } else {
        style.color
    };

    ui.painter().galley(rect.min, galley, fg);
    if hovered || focused {
        let y = rect.bottom() - 0.5;
        ui.painter().line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, fg),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, ui.visuals().selection.stroke.color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, text));
    let enter = focused && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let response = if elided {
        resp.on_hover_text(text)
    } else {
        resp
    };
    let activated = response.clicked() || enter;
    LinkResponse {
        response,
        activated,
    }
}

#[cfg(test)]
#[path = "metadata_links_tests.rs"]
mod tests;
