//! Floating V2 player bar view (3-zone single row or compact 2-row depending on its own width).

use eframe::egui::{self, Vec2};
use std::collections::HashSet;
use std::time::Duration;
use ytm_core::{PlaylistSummary, Track};

use crate::audio_fx::AudioEffects;
use crate::i18n::ResolvedLang;
use crate::media_source::MediaSource;
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::player::PlayerController;
use crate::right_drawer::RightDrawerTab;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;

#[path = "player_bar_fx.rs"]
mod fx;
#[path = "player_bar_layout.rs"]
pub(crate) mod layout;
#[path = "player_bar_left.rs"]
mod left;
#[path = "player_bar_menu.rs"]
mod menu;
#[path = "player_bar_meta.rs"]
mod meta;
#[path = "player_bar_panel.rs"]
mod panel;
#[path = "player_bar_right.rs"]
mod right;
#[path = "player_bar_transport.rs"]
mod transport;
#[path = "player_bar_widgets.rs"]
pub(crate) mod widgets;

pub(crate) use panel::render_panel;
pub(crate) use widgets::live_badge as render_live_elapsed_badge;

/// Control events emitted by the floating player bar and mini player.
#[derive(Default)]
pub struct PlayerBarOutcome {
    pub toggle_pause: bool,
    pub previous: bool,
    pub next: bool,
    pub stop: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_mute: bool,
    pub seek_to: Option<f64>,
    pub volume_to: Option<f64>,
    pub toggle_queue_drawer: bool,
    pub toggle_lyrics_drawer: bool,
    pub toggle_mini_player: bool,
    pub open_lightbox: bool,
    pub open_ytm_url: Option<String>,
    pub copy_ytm_url: Option<String>,
    pub apply_pending_configure: bool,
    pub stage_add: Option<(String, String, Track)>,
    pub apply_audio_filters: Option<String>,
    pub set_speed: Option<f64>,
    pub set_sleep_timer: Option<Duration>,
    pub cancel_sleep_timer: bool,
    pub toggle_video_mode: bool,
    pub toggle_local_favorite: Option<MediaSource>,
    pub actions: Vec<PlayAction>,
}

pub struct PlayerBarCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: Palette,
    pub queue: &'a PlayQueue,
    pub player: &'a PlayerController,
    pub playlists: &'a [PlaylistSummary],
    pub favourite_playlist_id: Option<&'a str>,
    pub muted: bool,
    pub right_drawer: RightDrawerTab,
    pub mini_player_open: bool,
    pub art_tex: Option<&'a egui::TextureHandle>,
    pub current_effects: &'a mut AudioEffects,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub favorite_ids: &'a HashSet<String>,
}

/// Render the floating V2 player bar contents inside `ui`'s exact allocated rectangle.
pub fn show(ui: &mut egui::Ui, bar: PlayerBarCtx<'_>) -> PlayerBarOutcome {
    let PlayerBarCtx {
        lang,
        pal,
        queue,
        player,
        playlists,
        favourite_playlist_id,
        muted,
        right_drawer,
        mini_player_open,
        art_tex,
        current_effects,
        sync_queue,
        toast,
        favorite_ids,
    } = bar;
    let mut out = PlayerBarOutcome::default();
    let snap = player.snapshot();
    let current = queue.current_track();
    let liked = current.is_some_and(|item| left::is_track_liked(item, queue, favorite_ids));

    let available = ui.available_width();
    let font_scale = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| (f.size / tokens::FONT_BODY).clamp(0.8, 2.0))
        .unwrap_or(1.0);
    let geo = layout::compute_layout(available, font_scale);

    ui.set_min_height(geo.bar_height);
    ui.set_max_height(geo.bar_height);
    ui.spacing_mut().item_spacing.x = 0.0;

    let inner_w = (available - geo.pad_left - geo.pad_right).max(80.0);
    let origin = ui.cursor().min;
    let content_rect = egui::Rect::from_min_size(
        egui::pos2(origin.x + geo.pad_left, origin.y),
        Vec2::new(inner_w, geo.bar_height),
    );

    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            if geo.compact_two_row {
                let pad_y = 4.0;
                let row1_h = (geo.bar_height - pad_y * 2.0 - 4.0 - 38.0).max(36.0);
                let row2_h = (geo.bar_height - pad_y * 2.0 - 4.0 - row1_h).max(36.0);
                ui.add_space(pad_y);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
                    ui.allocate_ui_with_layout(
                        Vec2::new(geo.left_width, row1_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_max_width(geo.left_width);
                            left::render_left_track_info(
                                ui,
                                left::LeftTrackCtx {
                                    lang,
                                    pal: &pal,
                                    current,
                                    state: &snap.state,
                                    queue,
                                    playlists,
                                    art_tex,
                                    sync_queue,
                                    toast,
                                    favorite_ids,
                                    cover_size: geo.cover_size,
                                    show_album: false,
                                    show_like: false,
                                },
                                &mut out,
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        right::render_right_controls(
                            ui,
                            right::RightControlsCtx {
                                lang,
                                pal: &pal,
                                current,
                                liked,
                                queue,
                                snap: &snap,
                                muted,
                                right_drawer,
                                mini_player_open,
                                favourite_playlist_id,
                                playlists,
                                current_effects,
                                show_volume_rail: false,
                                volume_width: 0.0,
                                show_right_extras_inline: geo.show_right_extras_inline,
                                shuffle_repeat_in_menu: true,
                                like_in_menu: current.is_some(),
                            },
                            &mut out,
                        );
                    });
                });
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, row2_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        transport::render_compact_transport_row(
                            ui, &pal, lang, queue, &snap, &mut out,
                        );
                    },
                );
            } else {
                let row_h = geo.bar_height;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_LG;
                    ui.allocate_ui_with_layout(
                        Vec2::new(geo.left_width, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(geo.left_width);
                            ui.set_max_width(geo.left_width);
                            left::render_left_track_info(
                                ui,
                                left::LeftTrackCtx {
                                    lang,
                                    pal: &pal,
                                    current,
                                    state: &snap.state,
                                    queue,
                                    playlists,
                                    art_tex,
                                    sync_queue,
                                    toast,
                                    favorite_ids,
                                    cover_size: geo.cover_size,
                                    show_album: geo.show_album,
                                    show_like: geo.show_like,
                                },
                                &mut out,
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(geo.center_width, row_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(geo.center_width);
                            ui.set_max_width(geo.center_width);
                            let block_h = tokens::PLAY_BTN_SIZE + 2.0 + 20.0;
                            ui.add_space(((row_h - block_h) * 0.5).max(0.0));
                            transport::render_center_transport(
                                ui,
                                &pal,
                                lang,
                                queue,
                                &snap,
                                geo.show_shuffle_repeat_inline,
                                &mut out,
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(geo.right_width, row_h),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(geo.right_width);
                            ui.set_max_width(geo.right_width);
                            right::render_right_controls(
                                ui,
                                right::RightControlsCtx {
                                    lang,
                                    pal: &pal,
                                    current,
                                    liked,
                                    queue,
                                    snap: &snap,
                                    muted,
                                    right_drawer,
                                    mini_player_open,
                                    favourite_playlist_id,
                                    playlists,
                                    current_effects,
                                    show_volume_rail: geo.show_volume_rail,
                                    volume_width: geo.volume_width,
                                    show_right_extras_inline: true,
                                    shuffle_repeat_in_menu: !geo.show_shuffle_repeat_inline,
                                    like_in_menu: !geo.show_like && current.is_some(),
                                },
                                &mut out,
                            );
                        },
                    );
                });
            }
        },
    );

    out
}

#[cfg(test)]
#[path = "menu_layout_tests.rs"]
mod menu_layout_tests;

#[cfg(test)]
#[path = "player_bar_tests.rs"]
mod player_bar_tests;

#[cfg(test)]
#[path = "player_bar_interaction_tests.rs"]
mod player_bar_interaction_tests;
