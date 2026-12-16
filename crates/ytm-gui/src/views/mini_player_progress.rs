use eframe::egui;

use crate::i18n::ResolvedLang;
use crate::player::PlayerSnapshot;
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
            ui.monospace(format_duration(snap.position_sec.max(0.0) as u64));
            let slider = ui.add_enabled(
                has_current && snap.duration_sec > 0.0,
                egui::Slider::new(&mut pos, 0.0..=max_dur)
                    .show_value(false)
                    .trailing_fill(true),
            );
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                bar_out.seek_to = Some(f64::from(pos));
            }
            ui.monospace(format_duration(snap.duration_sec.max(0.0) as u64));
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
