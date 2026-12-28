//! The Settings / options row: label and help on the left, control on the right.

use eframe::egui::{self, FontId, Stroke, Vec2};

use super::small_wrapped;
use crate::theme::Palette;
use crate::tokens;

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
