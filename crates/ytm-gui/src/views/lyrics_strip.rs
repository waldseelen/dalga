//! Mini Player lyrics strip: the current and the next timed line, when timed lyrics exist.
//!
//! Kept exclusively in the Mini Player (main player uses the Queue/Lyrics drawer to keep the
//! floating player bar calm and strictly bounded in height).

use eframe::egui;
use ytm_core::lyrics::timeline::lyric_position_ms;

use crate::app::YtmGuiApp;
use crate::state::AsyncState;
use crate::tokens;
use crate::views::lyrics_panel_model::{active_row, rows};

/// Draw up to two lines under the Mini Player track info. Draws nothing without timed lyrics.
pub(crate) fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    crate::views::lyrics_feed::request_providers(app, app.lang());
    let AsyncState::Ready(Some(payload)) = &app.lyrics_payload else {
        return;
    };
    let rows = rows(payload);
    if rows.is_empty() {
        return;
    }
    let pal = app.theme_state.palette;
    let playback_ms = (app.player.snapshot().position_sec.max(0.0) * 1000.0) as u64;
    let pos_ms = lyric_position_ms(playback_ms, app.lyrics_ui.offset_ms);
    let (active, _) = active_row(&rows, pos_ms);
    let next = active.map_or(0, |i| i + 1);
    // Both lines keep their place: the window is sized to them.
    let current = active.and_then(|i| rows.get(i)).map_or(" ", |row| row.text);
    ui.add(
        egui::Label::new(
            egui::RichText::new(current)
                .size(tokens::FONT_CAPTION)
                .color(pal.text_primary),
        )
        .truncate(),
    );
    let following = rows.get(next).map_or(" ", |row| row.text);
    ui.add(
        egui::Label::new(
            egui::RichText::new(following)
                .size(tokens::FONT_CAPTION)
                .color(pal.text_subtle),
        )
        .truncate(),
    );
}
