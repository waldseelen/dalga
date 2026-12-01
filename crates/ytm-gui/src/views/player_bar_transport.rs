use eframe::egui;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_button};
use crate::play_queue::{PlayQueue, RepeatMode};
use crate::player::{PlayerSnapshot, PlayerState};
use crate::views::inspect_helpers::{format_duration, format_elapsed_hms};
use crate::views::player_bar::PlayerBarOutcome;

/// Center transport buttons + seek/progress row for the persistent player bar.
pub(super) fn render_center_transport(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    out: &mut PlayerBarOutcome,
) {
    let has_current = queue.current_track().is_some();
    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            let side_pad = ((ui.available_width() - 168.0) * 0.5).max(0.0);
            if side_pad > 0.0 {
                ui.add_space(side_pad);
            }
            let shuf_tint = if queue.is_shuffle() {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().text_color()
            };
            if ui
                .add(
                    egui::Button::image(Icon::Shuffle.image(15.0, shuf_tint))
                        .selected(queue.is_shuffle()),
                )
                .on_hover_text(tr(lang, Key::PlayerShuffle))
                .clicked()
            {
                out.toggle_shuffle = true;
            }
            if ui
                .add_enabled(
                    has_current,
                    egui::Button::image(Icon::Prev.image(18.0, ui.visuals().text_color())),
                )
                .on_hover_text(tr(lang, Key::PlayerPrev))
                .clicked()
            {
                out.previous = true;
            }
            let play_icon = match &snap.state {
                PlayerState::Playing { .. } => Icon::Pause,
                PlayerState::Loading { .. } => Icon::Refresh,
                _ => Icon::Play,
            };
            let play_hover = match &snap.state {
                PlayerState::Playing { .. } => tr(lang, Key::PlayerPause),
                PlayerState::Loading { .. } => tr(lang, Key::PlayerLoading),
                _ => tr(lang, Key::PlayerPlay),
            };
            let is_playing = matches!(snap.state, PlayerState::Playing { .. });
            let play_btn = egui::Button::image(play_icon.image(18.0, ui.visuals().text_color()))
                .corner_radius(14.0)
                .min_size(egui::vec2(34.0, 28.0))
                .selected(is_playing);
            if ui
                .add(play_btn)
                .on_hover_text(format!("{} (Space)", play_hover))
                .clicked()
            {
                out.toggle_pause = true;
            }
            if icon_button(ui, Icon::Next, 18.0, has_current, tr(lang, Key::PlayerNext)).clicked() {
                out.next = true;
            }
            let rep = queue.repeat_mode();
            if ui
                .add(
                    egui::Button::image(rep.icon_kind().image(15.0, ui.visuals().text_color()))
                        .selected(rep != RepeatMode::Off),
                )
                .on_hover_text(tr(lang, Key::PlayerRepeat))
                .clicked()
            {
                out.cycle_repeat = true;
            }
        });

        ui.horizontal(|ui| {
            // Live radio: no seek slider, no duration — fixed-width elapsed + LIVE badge (H-D3).
            if snap.is_live {
                render_live_elapsed_badge(ui, snap.position_sec);
                return;
            }
            let pos_str = format_duration(snap.position_sec.max(0.0) as u64);
            let dur_str = format_duration(snap.duration_sec.max(0.0) as u64);
            ui.monospace(pos_str);
            let mono_font = egui::TextStyle::Monospace.resolve(ui.style());
            let dur_w = ui.fonts(|f| {
                f.layout_no_wrap(dur_str.clone(), mono_font, ui.visuals().text_color())
                    .size()
                    .x
            });
            let bar_w =
                (ui.available_width() - dur_w - ui.spacing().item_spacing.x - 8.0).max(40.0);
            seek_bar(ui, snap, has_current, bar_w, out);
            ui.monospace(dur_str);
        });
        ui.add_space(2.0);
    });
}

/// Fixed-width live-stream elapsed clock + `LIVE` badge (zero-allocation width measurement, H-D3).
pub(crate) fn render_live_elapsed_badge(ui: &mut egui::Ui, position_sec: f64) {
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let w = ui.fonts(|f| f.glyph_width(&mono, '0')) * 8.0 + 4.0;
    ui.allocate_ui_with_layout(
        egui::vec2(w, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.monospace(format_elapsed_hms(position_sec));
        },
    );
    ui.label(
        egui::RichText::new("LIVE")
            .small()
            .strong()
            .color(egui::Color32::from_rgb(34, 197, 94)),
    );
}

/// Slim, always-visible seek rail with a hover/drag preview (replaces the oversized default slider).
fn seek_bar(
    ui: &mut egui::Ui,
    snap: &PlayerSnapshot,
    enabled: bool,
    width: f32,
    out: &mut PlayerBarOutcome,
) {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::click_and_drag());
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 4.0));
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, ui.visuals().widgets.inactive.bg_fill);

    let duration = snap.duration_sec.max(0.0);
    if !enabled || duration <= 0.0 {
        return;
    }

    let played = (snap.position_sec / duration).clamp(0.0, 1.0) as f32;
    let preview = resp
        .interact_pointer_pos()
        .filter(|_| resp.hovered() || resp.dragged())
        .map(|p| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0));
    let shown = preview.unwrap_or(played);
    let knob_x = track.left() + track.width() * shown;
    painter.rect_filled(
        egui::Rect::from_min_max(track.min, egui::pos2(knob_x, track.max.y)),
        2.0,
        ui.visuals().selection.stroke.color,
    );
    painter.circle_filled(
        egui::pos2(knob_x, track.center().y),
        if resp.hovered() || resp.dragged() {
            6.0
        } else {
            4.5
        },
        ui.visuals().selection.stroke.color,
    );

    if resp.hovered() {
        let hover_sec = (f64::from(shown) * duration) as u64;
        resp.clone().on_hover_text(format_duration(hover_sec));
        let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
        if let Some(target) = crate::bar_layout::scroll_seek_target(
            snap.position_sec,
            duration,
            scroll.y,
            scroll.x,
            shift,
        ) {
            out.seek_to = Some(target);
        }
    }
    if (resp.clicked() || resp.drag_stopped())
        && let Some(frac) = preview
    {
        out.seek_to = Some(f64::from(frac) * duration);
    }
}
