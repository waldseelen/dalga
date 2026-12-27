//! Mini Player lyrics strip: the current and the next timed line, when timed lyrics exist and
//! `gui_config.mini_player_lyrics_strip` is enabled (default on).
//!
//! Kept exclusively in the Mini Player (main player uses the Queue/Lyrics drawer to keep the
//! floating player bar calm and strictly bounded in height).

use eframe::egui;
use ytm_core::lyrics::timeline::lyric_position_ms;

use crate::app::YtmGuiApp;
use crate::state::AsyncState;
use crate::tokens;
use crate::views::lyrics_panel_model::{TimedView, interlude_text_and_tick, is_radio_source};

/// Draw a fixed two-line slot under the Mini Player track info. Draws nothing when turned off,
/// on radio streams, or without timed lyrics.
pub(crate) fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    if !app.gui_config.mini_player_lyrics_strip {
        return;
    }
    if app.play_queue.current_track().is_some_and(is_radio_source) {
        return;
    }
    let lang = app.lang();
    crate::views::lyrics_feed::request_providers(app, lang);
    let AsyncState::Ready(Some(payload)) = &app.lyrics_payload else {
        return;
    };
    let view = TimedView::from_payload(payload);
    if view.is_empty() {
        return;
    }
    let pal = app.theme_state.palette;
    let playback_ms = (app.player.snapshot().position_sec.max(0.0) * 1000.0) as u64;
    let pos_ms = lyric_position_ms(playback_ms, app.lyrics_ui.offset_ms);
    let (active, _) = view.active_row(pos_ms);
    let next = active.map_or(0, |i| i + 1);
    let line_h = (ui.text_style_height(&egui::TextStyle::Small)
        * (tokens::FONT_CAPTION / tokens::FONT_SMALL))
        .max(14.0);

    // Reserve both lines with fixed height so changing lyrics never resizes the Mini Player.
    let current_text = active.and_then(|i| view.get(i)).map_or_else(
        || " ".to_string(),
        |row| {
            if row.interlude || row.text.trim().is_empty() {
                let next_ms =
                    active.and_then(|i| (i + 1 < view.len()).then(|| view.start_ms(i + 1)));
                interlude_text_and_tick(true, pos_ms, next_ms, lang).0
            } else {
                row.text.to_string()
            }
        },
    );
    let following_text = view.get(next).map_or_else(
        || " ".to_string(),
        |row| {
            if row.interlude || row.text.trim().is_empty() {
                "· · ·".to_string()
            } else {
                row.text.to_string()
            }
        },
    );

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width().max(60.0), line_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(current_text)
                        .size(tokens::FONT_CAPTION)
                        .color(pal.text_primary),
                )
                .truncate(),
            );
        },
    );
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width().max(60.0), line_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(following_text)
                        .size(tokens::FONT_CAPTION)
                        .color(pal.text_subtle),
                )
                .truncate(),
            );
        },
    );
}
