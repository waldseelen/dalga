use eframe::egui;
use std::collections::HashSet;
use std::time::Duration;
use ytm_core::{PlaylistSummary, Track};

use crate::audio_fx::AudioEffects;
use crate::i18n::ResolvedLang;
use crate::media_source::MediaSource;
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::player::{PlayerController, PlayerState};
use crate::right_drawer::RightDrawerTab;
use crate::sync_queue::SyncQueue;

#[path = "player_bar_left.rs"]
mod left;
#[path = "player_bar_right.rs"]
mod right;
#[path = "player_bar_transport.rs"]
mod transport;

pub(crate) use transport::render_live_elapsed_badge;

/// Control events emitted by the persistent bottom player bar.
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
    pub queue: &'a PlayQueue,
    pub player: &'a PlayerController,
    pub playlists: &'a [PlaylistSummary],
    pub favourite_playlist_id: Option<&'a str>,
    pub muted: bool,
    pub right_drawer: RightDrawerTab,
    pub art_tex: Option<&'a egui::TextureHandle>,
    pub current_effects: &'a mut AudioEffects,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub favorite_ids: &'a HashSet<String>,
}

/// Render responsive 3-zone persistent bottom audio player bar (`mpv` IPC + `PlayQueue`).
pub fn show(ui: &mut egui::Ui, bar: PlayerBarCtx<'_>) -> PlayerBarOutcome {
    let PlayerBarCtx {
        lang,
        queue,
        player,
        playlists,
        favourite_playlist_id,
        muted,
        right_drawer,
        art_tex,
        current_effects,
        sync_queue,
        toast,
        favorite_ids,
    } = bar;
    let mut out = PlayerBarOutcome::default();
    let snap = player.snapshot();
    let current = queue.current_track();

    let available = ui.available_width();
    let font_scale = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| (f.size / crate::tokens::FONT_BODY).clamp(0.8, 2.0))
        .unwrap_or(1.0);
    let layout = crate::bar_layout::PlayerBarLayout::from_width(available, font_scale);

    // Pin the bar height so the panel never resizes between frames (no layout jump)
    // and transport buttons have clean vertical padding below the top accent rule.
    let bar_height = if layout.compact_two_row {
        84.0 * font_scale
    } else {
        66.0 * font_scale
    };
    ui.set_min_height(bar_height);
    ui.set_max_height(bar_height);
    crate::views::layout_helpers::paint_top_accent_rule(ui, ui.visuals().selection.stroke.color);
    ui.add_space(5.0);
    let inner_h = (bar_height - 7.0).max(48.0);

    if layout.compact_two_row {
        ui.vertical(|ui| {
            transport::render_center_transport(ui, lang, queue, &snap, &mut out);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let row_h = (bar_height - 34.0 * font_scale).max(40.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(layout.side_width, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        left::render_left_track_info(
                            ui,
                            left::LeftTrackCtx {
                                lang,
                                current,
                                queue,
                                playlists,
                                art_tex,
                                sync_queue,
                                toast,
                                favorite_ids,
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
                            current,
                            queue,
                            snap: &snap,
                            muted,
                            right_drawer,
                            favourite_playlist_id,
                            playlists,
                            current_effects,
                            show_secondary_inline: layout.show_secondary_inline,
                            show_codec_badge: layout.show_codec_badge,
                            volume_width: layout.volume_width,
                        },
                        &mut out,
                    );
                });
            });
        });
    } else {
        ui.horizontal(|ui| {
            let row_h = inner_h;
            ui.allocate_ui_with_layout(
                egui::vec2(layout.side_width, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(layout.side_width);
                    ui.set_max_width(layout.side_width);
                    left::render_left_track_info(
                        ui,
                        left::LeftTrackCtx {
                            lang,
                            current,
                            queue,
                            playlists,
                            art_tex,
                            sync_queue,
                            toast,
                            favorite_ids,
                        },
                        &mut out,
                    );
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(layout.center_width, row_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_min_width(layout.center_width);
                    ui.set_max_width(layout.center_width);
                    transport::render_center_transport(ui, lang, queue, &snap, &mut out);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(layout.side_width, row_h),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.set_min_width(layout.side_width);
                    ui.set_max_width(layout.side_width);
                    right::render_right_controls(
                        ui,
                        right::RightControlsCtx {
                            lang,
                            current,
                            queue,
                            snap: &snap,
                            muted,
                            right_drawer,
                            favourite_playlist_id,
                            playlists,
                            current_effects,
                            show_secondary_inline: layout.show_secondary_inline,
                            show_codec_badge: layout.show_codec_badge,
                            volume_width: layout.volume_width,
                        },
                        &mut out,
                    );
                },
            );
        });
    }

    if let PlayerState::Error(err) = &snap.state {
        ui.colored_label(
            egui::Color32::from_rgb(235, 100, 100),
            format!("Player error: {err}"),
        );
    }
    if let Some(pq) = snap.pending_configure
        && snap.state.is_active()
    {
        ui.horizontal(|ui| {
            ui.colored_label(
                egui::Color32::from_rgb(235, 185, 65),
                format!(
                    "Pending stream config ({}) — applies on next track.",
                    pq.label()
                ),
            );
            if ui.small_button("Apply Now").clicked() {
                out.apply_pending_configure = true;
            }
        });
    }

    out
}

#[cfg(test)]
#[path = "menu_layout_tests.rs"]
mod menu_layout_tests;
