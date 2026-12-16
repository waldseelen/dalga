//! Jitter-free clock text in the proportional font: each slot is sized as if every digit were
//! the widest one, so ticking digits never move the neighbouring widgets.

use eframe::egui;

const SLOT_MIN_HEIGHT: f32 = 18.0;

/// Width reserved for any clock string shaped like `shape` (e.g. `00:00` or `01:00:00`).
pub(crate) fn clock_width(ui: &egui::Ui, shape: &str) -> f32 {
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.fonts(|f| {
        let digit = ('0'..='9')
            .map(|c| f.glyph_width(&font, c))
            .fold(0.0_f32, f32::max);
        shape
            .chars()
            .map(|c| {
                if c.is_ascii_digit() {
                    digit
                } else {
                    f.glyph_width(&font, c)
                }
            })
            .sum::<f32>()
            .ceil()
    })
}

/// Paint `text` inside a fixed slot wide enough for both `text` and `shape`.
pub(crate) fn clock_slot(ui: &mut egui::Ui, text: &str, shape: &str, align: egui::Align) {
    let width = clock_width(ui, shape).max(clock_width(ui, text));
    let height = ui
        .text_style_height(&egui::TextStyle::Small)
        .max(SLOT_MIN_HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let anchor = egui::Align2([align, egui::Align::Center]);
    ui.painter().text(
        anchor.pos_in_rect(&rect),
        anchor,
        text,
        egui::TextStyle::Small.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(natural width of the string, x of the widget that follows its clock slot)`.
    fn measure(text: &str) -> (f32, f32) {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut out = (0.0, 0.0);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let font = egui::TextStyle::Small.resolve(ui.style());
                out.0 = ui.fonts(|f| text.chars().map(|c| f.glyph_width(&font, c)).sum());
                ui.horizontal(|ui| {
                    clock_slot(ui, text, text, egui::Align::Max);
                    out.1 = ui.label("x").rect.left();
                });
            });
        });
        out
    }

    #[test]
    fn ticking_digits_do_not_move_the_next_widget() {
        let (narrow_w, narrow_x) = measure("11:11");
        let (wide_w, wide_x) = measure("00:00");
        assert!(
            narrow_w < wide_w,
            "Inter digits are expected to be proportional"
        );
        assert!(
            (narrow_x - wide_x).abs() < f32::EPSILON,
            "{narrow_x} != {wide_x}"
        );
    }
}
