use eframe::egui;

use crate::i18n::ResolvedLang;
use crate::player::PlayerSnapshot;
use crate::views::clock_label::{clock_slot, clock_width};
use crate::views::inspect_helpers::format_duration;
use crate::views::player_bar::PlayerBarOutcome;

/// Mini player seek/progress row (live radio shows elapsed + LIVE, no slider) + resize grip.
pub(super) fn render_mini_progress(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    snap: &PlayerSnapshot,
    has_current: bool,
    bar_out: &mut PlayerBarOutcome,
    native_chrome: bool,
    mini_ctx: &egui::Context,
) {
    ui.horizontal(|ui| {
        if snap.is_live {
            crate::views::player_bar::render_live_elapsed_badge(
                ui,
                lang,
                &snap.state,
                snap.position_sec,
            );
        } else {
            let max_dur = snap.duration_sec.max(1.0) as f32;
            let mut pos = (snap.position_sec as f32).clamp(0.0, max_dur);
            let pos_str = format_duration(snap.position_sec.max(0.0) as u64);
            let dur_str = format_duration(snap.duration_sec.max(0.0) as u64);
            clock_slot(ui, &pos_str, &dur_str, egui::Align::Max);
            // The slider takes what the duration and the resize grip leave.
            let grip_width = if native_chrome { 16.0 } else { 0.0 };
            let taken = clock_width(ui, &dur_str) + grip_width + 2.0 * ui.spacing().item_spacing.x;
            ui.spacing_mut().slider_width = (ui.available_width() - taken).max(40.0);
            let slider = ui.add_enabled(
                has_current && snap.duration_sec > 0.0,
                egui::Slider::new(&mut pos, 0.0..=max_dur)
                    .show_value(false)
                    .trailing_fill(true),
            );
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                bar_out.seek_to = Some(f64::from(pos));
            }
            clock_slot(ui, &dur_str, &dur_str, egui::Align::Min);
        }
        if native_chrome {
            let grip = ui
                .add(egui::Label::new(egui::RichText::new("..").small()).sense(egui::Sense::drag()))
                .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
            if grip.drag_started() {
                mini_ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                    egui::ResizeDirection::SouthEast,
                ));
            }
        }
    });
}
