//! Right zone of the floating V2 player bar: Queue, Lyrics, Mini Player, Mute, Volume rail, and `…`.

use std::time::Instant;

use eframe::egui;
use ytm_core::PlaylistSummary;

use super::menu::{MoreMenuCtx, format_codec_badge, render_more_menu};
use super::widgets::{SeekRail, neutral_icon_button, seek_rail};
use crate::audio_fx::AudioEffects;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::media_source::PlayableItem;
use crate::play_queue::PlayQueue;
use crate::player::PlayerSnapshot;
use crate::right_drawer::RightDrawerTab;
use crate::theme::Palette;
use crate::tokens;
use crate::views::player_bar::PlayerBarOutcome;

pub(super) struct RightControlsCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub current: Option<&'a PlayableItem>,
    pub liked: bool,
    pub queue: &'a PlayQueue,
    pub snap: &'a PlayerSnapshot,
    pub muted: bool,
    pub right_drawer: RightDrawerTab,
    pub mini_player_open: bool,
    pub favourite_playlist_id: Option<&'a str>,
    pub playlists: &'a [PlaylistSummary],
    pub current_effects: &'a mut AudioEffects,
    pub show_volume_rail: bool,
    pub volume_width: f32,
    pub show_right_extras_inline: bool,
    pub shuffle_repeat_in_menu: bool,
    pub like_in_menu: bool,
}

pub(super) fn render_right_controls(
    ui: &mut egui::Ui,
    ctx: RightControlsCtx<'_>,
    out: &mut PlayerBarOutcome,
) {
    let RightControlsCtx {
        lang,
        pal,
        current,
        liked,
        queue,
        snap,
        muted,
        right_drawer,
        mini_player_open,
        favourite_playlist_id,
        playlists,
        current_effects,
        show_volume_rail,
        volume_width,
        show_right_extras_inline,
        shuffle_repeat_in_menu,
        like_in_menu,
    } = ctx;
    ui.spacing_mut().item_spacing.x = 0.0;

    // Drawn right-to-left so the trailing `…` button anchors cleanly to the right edge.
    render_more_menu(
        ui,
        MoreMenuCtx {
            lang,
            pal,
            current,
            liked,
            queue,
            snap,
            muted,
            right_drawer,
            mini_player_open,
            favourite_playlist_id,
            playlists,
            current_effects,
            include_right_extras: !show_right_extras_inline,
            include_shuffle_repeat: shuffle_repeat_in_menu,
            include_like: like_in_menu,
        },
        out,
    );

    if show_right_extras_inline {
        if show_volume_rail && volume_width >= 32.0 {
            let vol_res = seek_rail(
                ui,
                pal,
                SeekRail {
                    id: ui.id().with("player_bar_volume"),
                    value: if muted { 0.0 } else { snap.volume },
                    max_value: 100.0,
                    width: volume_width,
                    active_color: pal.text_muted,
                    enabled: true,
                    step_amount: 5.0,
                    label: tr(lang, Key::PlayerMute),
                },
            );
            if let Some(v) = vol_res.changed_to {
                out.volume_to = Some(v);
            }
            if vol_res.hovered {
                let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
                if let Some(target) =
                    crate::bar_layout::scroll_volume_target(snap.volume, scroll.y, scroll.x, shift)
                {
                    out.volume_to = Some(target);
                }
            }
        }

        let mute_icon = if muted || snap.volume <= 0.1 {
            Icon::VolumeMute
        } else {
            Icon::VolumeOn
        };
        let codec_hint = format_codec_badge(snap)
            .map(|b| format!(" · {b}"))
            .unwrap_or_default();
        let mute_resp = neutral_icon_button(
            ui,
            pal,
            mute_icon,
            &format!(
                "{:.0}% — {}{codec_hint}",
                snap.volume,
                tr(lang, Key::PlayerMute)
            ),
            muted,
            true,
        );
        if mute_resp.clicked() {
            out.toggle_mute = true;
        }
        if mute_resp.hovered() {
            let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
            if let Some(target) =
                crate::bar_layout::scroll_volume_target(snap.volume, scroll.y, scroll.x, shift)
            {
                out.volume_to = Some(target);
            }
        }

        if neutral_icon_button(
            ui,
            pal,
            Icon::MiniPlayer,
            tr(lang, Key::MiniPlayerToggle),
            mini_player_open,
            true,
        )
        .clicked()
        {
            out.toggle_mini_player = true;
        }

        if neutral_icon_button(
            ui,
            pal,
            Icon::Mic,
            tr(lang, Key::PlayerLyrics),
            right_drawer == RightDrawerTab::Lyrics,
            true,
        )
        .clicked()
        {
            out.toggle_lyrics_drawer = true;
        }

        let q_len = queue.tracks().len();
        if neutral_icon_button(
            ui,
            pal,
            Icon::ListMusic,
            &format!("{} ({q_len})", tr(lang, Key::PlayerQueue)),
            right_drawer == RightDrawerTab::Queue,
            true,
        )
        .clicked()
        {
            out.toggle_queue_drawer = true;
        }
    }

    // Static armed sleep timer readout (no background repaint when paused/idle).
    if let Some(deadline) = snap.sleep_deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        ui.add_space(tokens::SPACE_XS);
        ui.label(
            egui::RichText::new(crate::audio_fx::format_remaining(left))
                .size(tokens::FONT_CAPTION)
                .color(pal.text_subtle),
        )
        .on_hover_text(tr(lang, Key::PlayerSleepTimer));
    }
}
