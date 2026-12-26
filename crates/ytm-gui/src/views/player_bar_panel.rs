//! Floating `egui::Area` shell hosting the V2 player bar.
//!
//! Positioned centred in `ctx.available_rect()`, `PLAYER_BOTTOM_OFFSET` above its bottom edge,
//! capped at `PLAYER_MAX_WIDTH`, on `egui::Order::Middle` (below menus and modal windows).
//! Swallows pointer hover, clicks, and wheel scrolls so rows behind it are never hit through it.

use eframe::egui::{self, CornerRadius, Margin, Rect, Stroke};

use super::layout::{compute_bar_rect, compute_layout, floating_shadow};
use crate::app::YtmGuiApp;
use crate::i18n::ResolvedLang;
use crate::tokens;
use crate::views::player_bar::{self, PlayerBarCtx, PlayerBarOutcome};

/// Render the floating player bar inside `ctx.available_rect()`.
pub(crate) fn render_panel(
    app: &mut YtmGuiApp,
    ctx: &egui::Context,
    lang: ResolvedLang,
    current_art: Option<&egui::TextureHandle>,
) -> Option<PlayerBarOutcome> {
    let avail = ctx.available_rect();
    if avail.width() < 80.0 || avail.height() < 40.0 {
        return None;
    }
    let font_scale = ctx
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| (f.size / tokens::FONT_BODY).clamp(0.8, 2.0))
        .unwrap_or(1.0);
    let max_bar_w = (avail.width() - super::layout::PLAYER_SIDE_MARGIN * 2.0)
        .clamp(0.0, tokens::PLAYER_MAX_WIDTH);
    let layout = compute_layout(max_bar_w, font_scale);
    let bar_rect = compute_bar_rect(avail, layout.bar_height);
    let pal = app.theme_state.palette;
    let playlists_for_bar = app.library.data().map(Vec::as_slice).unwrap_or(&[]);

    let area_id = egui::Id::new("dalga_floating_player_bar");
    let mut bar_out = None;
    let frame = egui::Frame::NONE
        .fill(pal.bg_floating)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_PLAYER))
        .shadow(floating_shadow(pal.dark_mode))
        .inner_margin(Margin::ZERO);

    egui::Area::new(area_id)
        .order(egui::Order::Middle)
        .fixed_pos(bar_rect.min)
        .movable(false)
        .interactable(true)
        .constrain(false)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(bar_rect.size());
                ui.set_max_size(bar_rect.size());
                let full_rect = Rect::from_min_size(ui.min_rect().min, bar_rect.size());
                // Register a background interactive surface so clicks, hovers, and wheel events
                // over empty parts of the floating bar never leak to rows behind it.
                let _bg_resp = ui.interact(
                    full_rect,
                    area_id.with("bg_shield"),
                    egui::Sense::click_and_drag(),
                );
                bar_out = Some(player_bar::show(
                    ui,
                    PlayerBarCtx {
                        lang,
                        pal,
                        queue: &app.play_queue,
                        player: &app.player,
                        playlists: playlists_for_bar,
                        favourite_playlist_id: app.gui_config.favourite_playlist_id.as_deref(),
                        muted: app.muted,
                        right_drawer: app.right_drawer,
                        mini_player_open: app.mini_player.open,
                        art_tex: current_art,
                        current_effects: &mut app.audio_effects,
                        sync_queue: &mut app.sync_queue,
                        toast: &mut app.toast,
                        favorite_ids: &app.favorite_ids,
                    },
                ));
            });
        });

    if let Some(out) = bar_out.as_mut()
        && out.toggle_mini_player
    {
        out.toggle_mini_player = false;
        app.mini_player.open = !app.mini_player.open;
    }
    bar_out
}
