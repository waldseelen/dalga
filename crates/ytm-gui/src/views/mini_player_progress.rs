//! Mini player seek/progress row (live radio shows elapsed + LIVE, no slider) + resize grip.

use eframe::egui::{self, Pos2, Stroke, Vec2};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::player::PlayerSnapshot;
use crate::theme::Palette;
use crate::tokens;
use crate::views::clock_label::clock_width;
use crate::views::inspect_helpers::format_duration;
use crate::views::player_bar::PlayerBarOutcome;
use crate::views::player_bar::widgets::{SeekRail, seek_rail, tinted_clock_slot};

/// Render the mini player seek rail (or live radio elapsed + LIVE badge) and corner resize grip.
pub(super) fn render_mini_progress(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    snap: &PlayerSnapshot,
    has_current: bool,
    bar_out: &mut PlayerBarOutcome,
    native_ctx: Option<&egui::Context>,
) {
    let native_chrome = native_ctx.is_some();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        if snap.is_live {
            crate::views::player_bar::render_live_elapsed_badge(
                ui,
                pal,
                lang,
                &snap.state,
                snap.position_sec,
            );
        } else {
            let dur_sec = snap.duration_sec.max(0.0);
            let pos_sec = snap.position_sec.max(0.0);
            let pos_str = format_duration(pos_sec as u64);
            let dur_str = format_duration(dur_sec as u64);
            tinted_clock_slot(ui, &pos_str, &dur_str, egui::Align::Max, pal.text_subtle);
            let grip_w = if native_chrome { 14.0 } else { 0.0 };
            let extra_gaps = if native_chrome {
                tokens::SPACE_MD * 2.0
            } else {
                tokens::SPACE_MD
            };
            let rail_w =
                (ui.available_width() - clock_width(ui, &dur_str) - grip_w - extra_gaps).max(24.0);
            let enabled = has_current && dur_sec > 0.0;
            let res = seek_rail(
                ui,
                pal,
                SeekRail {
                    id: ui.id().with("mini_player_seek"),
                    value: pos_sec,
                    max_value: dur_sec,
                    width: rail_w,
                    active_color: pal.playing_accent,
                    enabled,
                    step_amount: 5.0,
                    label: tr(lang, Key::ShortcutPlayPause),
                },
            );
            if let Some(sec) = res.committed_to {
                bar_out.seek_to = Some(sec);
            }
            tinted_clock_slot(ui, &dur_str, &dur_str, egui::Align::Min, pal.text_subtle);
        }

        if let Some(mini_ctx) = native_ctx {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (rect, grip) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::drag());
                let stroke = Stroke::new(1.0_f32, pal.text_subtle);
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.right() - 8.0, rect.bottom() - 2.0),
                        Pos2::new(rect.right() - 2.0, rect.bottom() - 8.0),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.right() - 4.0, rect.bottom() - 2.0),
                        Pos2::new(rect.right() - 2.0, rect.bottom() - 4.0),
                    ],
                    stroke,
                );
                if grip.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if grip.drag_started() {
                    mini_ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                        egui::ResizeDirection::SouthEast,
                    ));
                }
            });
        }
    });
}
