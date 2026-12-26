use eframe::egui;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, Named};
use crate::play_intent::{StatusLabel, status_label};
use crate::play_queue::{PlayQueue, RepeatMode};
use crate::player::{PlayerSnapshot, PlayerState};
use crate::views::clock_label::{clock_slot, clock_width};
use crate::views::inspect_helpers::{format_duration, format_elapsed_hms};
use crate::views::player_bar::PlayerBarOutcome;

/// Horizontal gap between transport buttons, and between the clocks and the seek rail.
const TRANSPORT_GAP: f32 = 10.0;

/// Center transport buttons + seek/progress row for the persistent player bar.
pub(super) fn render_center_transport(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    out: &mut PlayerBarOutcome,
) {
    let has_current = queue.current_track().is_some();
    let accent = ui.visuals().selection.stroke.color;
    let accent_soft = ui.visuals().selection.bg_fill;
    let ink = ui.visuals().text_color();
    let muted = ui.visuals().weak_text_color();

    ui.vertical_centered(|ui| {
        // Exact symmetric transport strip: 28 + 30 + 34 + 30 + 28 + 4 gaps, vertically centered.
        let avail_w = ui.available_width();
        let strip_w = 150.0 + 4.0 * TRANSPORT_GAP;
        let side_pad = ((avail_w - strip_w) * 0.5).max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(avail_w, 34.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = TRANSPORT_GAP;
                ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                if side_pad > 0.5 {
                    ui.add_space(side_pad - TRANSPORT_GAP.min(side_pad));
                }

                // 1. Shuffle (28x28)
                let shuf_on = queue.is_shuffle();
                let shuf_btn = egui::Button::image(
                    Icon::Shuffle.image(14.0, if shuf_on { accent } else { muted }),
                )
                .min_size(egui::vec2(28.0, 28.0))
                .corner_radius(6.0)
                .fill(if shuf_on {
                    accent_soft
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if shuf_on {
                    egui::Stroke::new(1.0_f32, accent)
                } else {
                    egui::Stroke::NONE
                });
                if ui
                    .add(shuf_btn)
                    .named_toggle(shuf_on, tr(lang, Key::PlayerShuffle))
                    .clicked()
                {
                    out.toggle_shuffle = true;
                }

                // 2. Previous (30x28)
                let prev_btn = egui::Button::image(Icon::Prev.image(16.0, ink))
                    .min_size(egui::vec2(30.0, 28.0))
                    .corner_radius(6.0)
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::NONE);
                if ui
                    .add_enabled(has_current, prev_btn)
                    .named(tr(lang, Key::PlayerPrev))
                    .clicked()
                {
                    out.previous = true;
                }

                // 3. Play / Pause / Buffering Spinner / Error Reload (34x34 exact circle)
                let is_busy = matches!(
                    snap.state,
                    PlayerState::Loading { .. }
                        | PlayerState::Buffering { .. }
                        | PlayerState::Retrying { .. }
                );
                let play_icon = match &snap.state {
                    PlayerState::Playing { .. } => Icon::Pause,
                    PlayerState::Error(_) | PlayerState::Offline => Icon::Refresh,
                    _ => Icon::Play,
                };
                let play_hover = match &snap.state {
                    PlayerState::Playing { .. } => tr(lang, Key::PlayerPause),
                    PlayerState::Loading { .. }
                    | PlayerState::Buffering { .. }
                    | PlayerState::Retrying { .. } => tr(lang, Key::PlayerLoading),
                    PlayerState::Error(_) | PlayerState::Offline => tr(lang, Key::BrowseRetry),
                    _ => tr(lang, Key::PlayerPlay),
                };
                let play_ink = crate::theme_accent::best_contrast_bw(accent);
                let play_resp = if is_busy {
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                    ui.painter().circle_filled(rect.center(), 17.0, accent);
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(egui::Rect::from_center_size(
                                rect.center(),
                                egui::vec2(16.0, 16.0),
                            ))
                            .layout(egui::Layout::centered_and_justified(
                                egui::Direction::LeftToRight,
                            )),
                    );
                    child.add(egui::Spinner::new().size(16.0).color(play_ink));
                    resp.named(&format!("{play_hover} (Space)"))
                } else {
                    let play_btn = egui::Button::image(play_icon.image(16.0, play_ink))
                        .min_size(egui::vec2(34.0, 34.0))
                        .corner_radius(17.0)
                        .fill(accent)
                        .stroke(egui::Stroke::NONE);
                    ui.add(play_btn).named(&format!("{play_hover} (Space)"))
                };
                if play_resp.clicked() {
                    out.toggle_pause = true;
                }

                // 4. Next (30x28)
                let next_btn = egui::Button::image(Icon::Next.image(16.0, ink))
                    .min_size(egui::vec2(30.0, 28.0))
                    .corner_radius(6.0)
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::NONE);
                if ui
                    .add_enabled(has_current, next_btn)
                    .named(tr(lang, Key::PlayerNext))
                    .clicked()
                {
                    out.next = true;
                }

                // 5. Repeat (28x28)
                let rep = queue.repeat_mode();
                let rep_on = rep != RepeatMode::Off;
                let rep_btn = egui::Button::image(
                    rep.icon_kind()
                        .image(14.0, if rep_on { accent } else { muted }),
                )
                .min_size(egui::vec2(28.0, 28.0))
                .corner_radius(6.0)
                .fill(if rep_on {
                    accent_soft
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if rep_on {
                    egui::Stroke::new(1.0_f32, accent)
                } else {
                    egui::Stroke::NONE
                });
                if ui
                    .add(rep_btn)
                    .named_toggle(rep_on, tr(lang, Key::PlayerRepeat))
                    .clicked()
                {
                    out.cycle_repeat = true;
                }
            },
        );

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TRANSPORT_GAP;
            // Live radio: no seek slider, no duration — fixed-width elapsed + LIVE badge (H-D3).
            if snap.is_live {
                render_live_elapsed_badge(ui, lang, &snap.state, snap.position_sec);
                return;
            }
            let pos_str = format_duration(snap.position_sec.max(0.0) as u64);
            let dur_str = format_duration(snap.duration_sec.max(0.0) as u64);
            // The position slot is shaped like the duration so the rail never shifts.
            clock_slot(ui, &pos_str, &dur_str, egui::Align::Max);
            let dur_w = clock_width(ui, &dur_str);
            let bar_w =
                (ui.available_width() - dur_w - ui.spacing().item_spacing.x - 8.0).max(40.0);
            seek_bar(ui, snap, has_current, bar_w, out);
            clock_slot(ui, &dur_str, &dur_str, egui::Align::Min);
        });
    });
}

fn status_text(ui: &mut egui::Ui, text: &str) {
    let muted = ui.visuals().weak_text_color();
    ui.label(egui::RichText::new(text).small().color(muted));
}

/// Fixed-width live-stream elapsed clock + `LIVE` badge (zero-allocation width measurement, H-D3).
/// Shows only a status text until audio has started, and nothing when there is no stream.
pub(crate) fn render_live_elapsed_badge(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    state: &PlayerState,
    position_sec: f64,
) {
    let label = status_label(state);
    if let Some(key) = label.key() {
        status_text(ui, tr(lang, key));
        return;
    }
    if label != StatusLabel::Live && !matches!(state, PlayerState::Paused { .. }) {
        return;
    }
    let elapsed = format_elapsed_hms(position_sec);
    clock_slot(ui, &elapsed, &elapsed, egui::Align::Min);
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
