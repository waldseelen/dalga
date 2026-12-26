//! Compact V2 Mini Player contents: minimal header, cover + metadata links + transport, seek rail.

use eframe::egui::{self, CornerRadius, Rect, Stroke, Vec2};

use crate::app::YtmGuiApp;
use crate::contracts::MiniPlayerMode;
use crate::i18n::{Key, tr};
use crate::icons::Icon;
use crate::playback_ops::apply_player_bar_outcome;
use crate::theme::Palette;
use crate::tokens;
use crate::views::mini_player_search::render_mini_expanded_search;
use crate::views::player_bar::PlayerBarOutcome;
use crate::views::player_bar::widgets::{
    MetaOpts, monochrome_play_button, neutral_icon_button_sized, player_track_metadata,
};
use crate::window_lifecycle::set_main_window_visible;

#[path = "mini_player_header.rs"]
mod header;
#[path = "mini_player_progress.rs"]
mod mini_player_progress;

use header::{mini_btn, render_header};

const COVER_SIZE: f32 = 42.0;
const TRANSPORT_BTN_SIZE: f32 = 26.0;
const TRANSPORT_PLAY_SIZE: f32 = 30.0;

pub(super) fn render_mini_contents(
    ui: &mut egui::Ui,
    mini_ctx: &egui::Context,
    main_ctx: &egui::Context,
    app: &mut YtmGuiApp,
    native_chrome: bool,
) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let mut bar_out = PlayerBarOutcome::default();
    ui.spacing_mut().item_spacing.y = 4.0;

    let snap = app.player.snapshot();
    let current = app.play_queue.current_track().cloned();
    let has_current = current.is_some();

    render_header(
        ui,
        &pal,
        main_ctx,
        app,
        current.as_ref(),
        native_chrome.then_some(mini_ctx),
        &mut bar_out,
    );

    let art_tex = current
        .as_ref()
        .and_then(|t| t.effective_thumbnail_url())
        .and_then(|url| app.artwork.texture_for(mini_ctx, &url).cloned());
    let mut show_main = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        render_cover(ui, &pal, art_tex.as_ref());
        let transport_w = TRANSPORT_BTN_SIZE * 2.0 + TRANSPORT_PLAY_SIZE + 8.0;
        let info_w = (ui.available_width() - transport_w - tokens::SPACE_MD).max(60.0);
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, COVER_SIZE),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.set_max_width(info_w);
                ui.add_space(3.0);
                if let Some(track) = &current {
                    if player_track_metadata(
                        ui,
                        &pal,
                        track,
                        MetaOpts {
                            show_album: false,
                            max_width: info_w,
                            id_salt: egui::Id::new("mini_player_meta"),
                        },
                        &mut bar_out.actions,
                    ) {
                        show_main = true;
                    }
                } else {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr(lang, Key::PlayerNotPlaying))
                                .size(tokens::FONT_BODY)
                                .color(pal.text_muted),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr(lang, Key::PlayerPlayHint))
                                .size(tokens::FONT_CAPTION)
                                .color(pal.text_subtle),
                        )
                        .truncate(),
                    );
                }
            },
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if neutral_icon_button_sized(
                ui,
                &pal,
                mini_btn(
                    Icon::Next,
                    TRANSPORT_BTN_SIZE,
                    tokens::ICON_SM,
                    tr(lang, Key::PlayerNext),
                    false,
                    has_current,
                ),
            )
            .clicked()
            {
                bar_out.next = true;
            }
            if monochrome_play_button(
                ui,
                &pal,
                TRANSPORT_PLAY_SIZE,
                &snap.state,
                lang,
                has_current,
            )
            .clicked()
            {
                bar_out.toggle_pause = true;
            }
            if neutral_icon_button_sized(
                ui,
                &pal,
                mini_btn(
                    Icon::Prev,
                    TRANSPORT_BTN_SIZE,
                    tokens::ICON_SM,
                    tr(lang, Key::PlayerPrev),
                    false,
                    has_current,
                ),
            )
            .clicked()
            {
                bar_out.previous = true;
            }
        });
    });

    if show_main {
        set_main_window_visible(main_ctx, app, true);
    }

    crate::views::lyrics_strip::show(ui, app);

    mini_player_progress::render_mini_progress(
        ui,
        &pal,
        lang,
        &snap,
        has_current,
        &mut bar_out,
        native_chrome.then_some(mini_ctx),
    );

    if app.mini_player.mode == MiniPlayerMode::Expanded {
        ui.separator();
        render_mini_expanded_search(ui, app, lang, &mut bar_out.actions);
    }

    apply_player_bar_outcome(bar_out, app);
}

fn render_cover(ui: &mut egui::Ui, pal: &Palette, art_tex: Option<&egui::TextureHandle>) {
    let size = Vec2::splat(COVER_SIZE);
    let radius = CornerRadius::same(tokens::RADIUS_ART);
    if let Some(tex) = art_tex {
        let uv = crate::artwork_hires::cover_crop_uv(tex.size_vec2(), size);
        let resp = ui.add(
            egui::Image::new((tex.id(), size))
                .uv(uv)
                .corner_radius(radius),
        );
        ui.painter().rect_stroke(
            resp.rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
    } else {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(rect, radius, pal.bg_elevated);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_MD));
        Icon::Music
            .image(tokens::ICON_MD, pal.text_subtle)
            .paint_at(ui, icon_rect);
    }
}
