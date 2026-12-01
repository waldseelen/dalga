//! Cross-platform (Windows & Linux) branded startup splash overlay.
//!
//! Renders a centered Dalga logo + wordmark + thin accent sweep bar over the main viewport
//! during the initial launch window, then smoothly fades out into the app with zero extra
//! OS window flicker. Dismisses immediately on any pointer click or key press.

use eframe::egui::{self, Color32, CornerRadius, Order, RichText, Vec2};

use crate::brand::{APP_NAME, logo_texture_for_mode};
use crate::theme::Palette;

const HOLD_MS: f32 = 750.0;
const FADE_MS: f32 = 300.0;
const REDUCED_TOTAL_MS: f32 = 320.0;

/// Compute `(visible, alpha, progress)` for a given elapsed launch time in milliseconds.
#[must_use]
pub fn splash_curve(elapsed_ms: u64, reduced_motion: bool) -> (bool, f32, f32) {
    let t = elapsed_ms as f32;
    if reduced_motion {
        if t >= REDUCED_TOTAL_MS {
            return (false, 0.0, 1.0);
        }
        return (true, 1.0, (t / REDUCED_TOTAL_MS).clamp(0.0, 1.0));
    }
    let total = HOLD_MS + FADE_MS;
    if t >= total {
        return (false, 0.0, 1.0);
    }
    let alpha = if t <= HOLD_MS {
        1.0
    } else {
        let u = ((t - HOLD_MS) / FADE_MS).clamp(0.0, 1.0);
        // Smooth ease-out curve.
        1.0 - (u * u * (3.0 - 2.0 * u))
    };
    let progress = (t / HOLD_MS).clamp(0.0, 1.0);
    (true, alpha, progress)
}

/// Render the startup splash overlay when still within its launch window.
/// Returns `true` while active so the frame scheduler keeps smooth 60fps animation until fade ends.
pub fn show_startup_splash(
    ctx: &egui::Context,
    pal: &Palette,
    elapsed_ms: u64,
    reduced_motion: bool,
) -> bool {
    #[cfg(feature = "screenshot-harness")]
    {
        let _ = (ctx, pal, elapsed_ms, reduced_motion);
        return false;
    }
    #[cfg(not(feature = "screenshot-harness"))]
    {
        let dismiss_id = egui::Id::new("dalga_splash_dismissed");
        if ctx
            .data(|d| d.get_temp::<bool>(dismiss_id))
            .unwrap_or(false)
        {
            return false;
        }
        let user_dismissed = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if user_dismissed && elapsed_ms >= 150 {
            ctx.data_mut(|d| d.insert_temp(dismiss_id, true));
            return false;
        }

        let (visible, alpha, progress) = splash_curve(elapsed_ms, reduced_motion);
        if !visible {
            ctx.data_mut(|d| d.insert_temp(dismiss_id, true));
            return false;
        }

        let screen = ctx.screen_rect();
        let bg = pal.bg_canvas.linear_multiply(alpha);
        let ink = pal.text_primary.linear_multiply(alpha);
        let muted = pal.text_muted.linear_multiply(alpha);
        let accent = pal.accent_primary.linear_multiply(alpha);
        let track = pal.border_subtle.linear_multiply(alpha);

        egui::Area::new(egui::Id::new("dalga_startup_splash_overlay"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.painter().rect_filled(screen, 0.0, bg);

                let center = screen.center();
                // Logo (96x96)
                if let Some(tex) = logo_texture_for_mode(ctx, pal.dark_mode) {
                    let logo_rect = egui::Rect::from_center_size(
                        center - Vec2::new(0.0, 34.0),
                        Vec2::splat(96.0),
                    );
                    let tint = Color32::from_white_alpha((alpha * 255.0).round() as u8);
                    egui::Image::new((tex.id(), Vec2::splat(96.0)))
                        .corner_radius(CornerRadius::same(18))
                        .tint(tint)
                        .paint_at(ui, logo_rect);
                }

                // Wordmark & version
                let wordmark_rect = egui::Rect::from_center_size(
                    center + Vec2::new(0.0, 36.0),
                    Vec2::new(260.0, 48.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(wordmark_rect)
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );
                child.label(RichText::new(APP_NAME).size(24.0).strong().color(ink));
                child.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .small()
                        .monospace()
                        .color(muted),
                );

                // Thin 160x3px accent progress sweep bar
                let bar_w = 160.0_f32;
                let bar_rect = egui::Rect::from_center_size(
                    center + Vec2::new(0.0, 74.0),
                    Vec2::new(bar_w, 3.0),
                );
                ui.painter().rect_filled(bar_rect, 2.0, track);
                let fill_rect = egui::Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new((bar_w * progress).max(4.0), 3.0),
                );
                ui.painter().rect_filled(fill_rect, 2.0, accent);
            });

        ctx.request_repaint();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splash_curve_holds_fades_and_terminates() {
        let (vis0, a0, p0) = splash_curve(0, false);
        assert!(vis0 && (a0 - 1.0).abs() < 1e-3 && p0 == 0.0);
        let (vis_mid, a_mid, _) = splash_curve(900, false);
        assert!(vis_mid && a_mid > 0.0 && a_mid < 1.0);
        let (vis_end, a_end, p_end) = splash_curve(1200, false);
        assert!(!vis_end && a_end == 0.0 && (p_end - 1.0).abs() < 1e-3);
    }

    #[test]
    fn reduced_motion_splash_finishes_quickly() {
        let (vis, a, _) = splash_curve(100, true);
        assert!(vis && (a - 1.0).abs() < 1e-3);
        let (vis_done, _, _) = splash_curve(400, true);
        assert!(!vis_done);
    }
}
