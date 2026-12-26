//! Shared virtualized scroll container with fixed bottom clearance for the floating player
//! bar (V12) and subtle neutral highlight chrome for revealed rows (V5).

use std::ops::Range;

use eframe::egui::{self, CornerRadius, Rect, Stroke, Vec2};

use crate::theme::Palette;
use crate::tokens;

/// Virtualize `row_count` fixed-height rows with `clearance` empty space at the bottom.
///
/// Using `show_viewport` keeps the scrollbar extent exact (`row_count * row_h + clearance`)
/// so scrolling to the end never jumps when the last row becomes visible.
pub fn scroll_rows_with_clearance<R>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    row_h: f32,
    row_count: usize,
    scroll_to_row: Option<usize>,
    clearance: f32,
    mut add_row: impl FnMut(&mut egui::Ui, Range<usize>) -> R,
) -> Option<R> {
    let total_h = row_count as f32 * row_h + clearance.max(0.0);
    let mut area = egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false]);
    if let Some(target) = scroll_to_row.filter(|&i| i < row_count) {
        let view_h = ui.available_height().max(row_h);
        let target_center = (target as f32 + 0.5) * row_h;
        let offset = (target_center - view_h * 0.5).clamp(0.0, (total_h - view_h).max(0.0));
        area = area.vertical_scroll_offset(offset);
    }

    let mut out = None;
    area.show_viewport(ui, |ui, viewport| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (full_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), total_h),
            egui::Sense::hover(),
        );
        if row_count == 0 {
            return;
        }
        let first = ((viewport.top() / row_h).floor().max(0.0) as usize).min(row_count);
        let last = ((viewport.bottom() / row_h).ceil().max(0.0) as usize).min(row_count);
        if first >= last {
            return;
        }
        let visible_rect = Rect::from_min_max(
            egui::pos2(full_rect.left(), full_rect.top() + first as f32 * row_h),
            egui::pos2(full_rect.right(), full_rect.top() + last as f32 * row_h),
        );
        let inner = ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(visible_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.set_width(visible_rect.width());
                ui.spacing_mut().item_spacing.y = 0.0;
                add_row(ui, first..last)
            },
        );
        out = Some(inner.inner);
    });
    out
}

/// Paint a brief neutral highlight outline on a row targeted by `RevealState`.
pub fn paint_reveal_highlight(ui: &egui::Ui, rect: Rect, pal: &Palette) {
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL),
        Stroke::new(1.5_f32, pal.selection_border),
        egui::StrokeKind::Inside,
    );
}
