use std::time::{Duration, Instant};

use eframe::egui;
use ytm_core::{PlaylistSummary, Track};

use crate::media_source::PlayableItem;

use crate::audio_fx::{AudioEffects, EqPreset};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, Named};
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::player::PlayerSnapshot;
use crate::right_drawer::RightDrawerTab;
use crate::views::menu_layout;
use crate::views::player_bar::PlayerBarOutcome;

pub(super) struct RightControlsCtx<'a> {
    pub lang: ResolvedLang,
    pub current: Option<&'a PlayableItem>,
    pub queue: &'a PlayQueue,
    pub snap: &'a PlayerSnapshot,
    pub muted: bool,
    pub right_drawer: RightDrawerTab,
    pub favourite_playlist_id: Option<&'a str>,
    pub playlists: &'a [PlaylistSummary],
    pub current_effects: &'a mut AudioEffects,
    pub show_secondary_inline: bool,
    pub show_codec_badge: bool,
    pub volume_width: f32,
}

fn format_codec_badge(snap: &PlayerSnapshot) -> Option<String> {
    snap.codec_name
        .as_ref()
        .map(|codec| match snap.bitrate_kbps {
            Some(kbps) if kbps > 0 => format!("{} {kbps}k", codec.to_ascii_uppercase()),
            _ => codec.to_ascii_uppercase(),
        })
}

pub(super) fn render_right_controls(
    ui: &mut egui::Ui,
    ctx: RightControlsCtx<'_>,
    out: &mut PlayerBarOutcome,
) {
    let RightControlsCtx {
        lang,
        current,
        queue,
        snap,
        muted,
        right_drawer,
        favourite_playlist_id,
        playlists,
        current_effects,
        show_secondary_inline,
        show_codec_badge,
        volume_width,
    } = ctx;
    ui.spacing_mut().button_padding = egui::vec2(6.0, 3.0);
    ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_SM;
    ui.spacing_mut().interact_size = egui::vec2(26.0, 22.0);
    let mut vol = snap.volume as f32;
    let vol_slider_resp = if volume_width >= 36.0 {
        let slider = egui::Slider::new(&mut vol, 0.0..=100.0)
            .show_value(false)
            .trailing_fill(true);
        let resp = ui.add_sized([volume_width, 18.0], slider);
        if resp.changed() {
            out.volume_to = Some(f64::from(vol));
        }
        Some(resp)
    } else {
        None
    };
    let mute_icon = if muted || snap.volume <= 0.1 {
        Icon::VolumeMute
    } else {
        Icon::VolumeOn
    };
    let codec_hint = snap
        .codec_name
        .as_ref()
        .map(|codec| match snap.bitrate_kbps {
            Some(kbps) if kbps > 0 => format!(" · {} {kbps}k", codec.to_ascii_uppercase()),
            _ => format!(" · {}", codec.to_ascii_uppercase()),
        })
        .unwrap_or_default();
    let mute_resp = ui
        .add(egui::Button::image(
            mute_icon.image(14.0, ui.visuals().text_color()),
        ))
        .named_toggle(
            muted,
            &format!(
                "{:.0}% — {}{codec_hint}",
                snap.volume,
                tr(lang, Key::PlayerMute)
            ),
        );
    if mute_resp.clicked() {
        out.toggle_mute = true;
    }
    if vol_slider_resp.as_ref().is_some_and(|r| r.hovered()) || mute_resp.hovered() {
        let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
        if let Some(target) =
            crate::bar_layout::scroll_volume_target(snap.volume, scroll.y, scroll.x, shift)
        {
            out.volume_to = Some(target);
        }
    }
    if current.is_some_and(|item| item.source.supports_video())
        && ui
            .add(
                egui::Button::image(Icon::Monitor.image(14.0, ui.visuals().text_color()))
                    .selected(snap.video_mode),
            )
            .named_toggle(
                snap.video_mode,
                if snap.video_mode {
                    "Close video window (return to audio-only)"
                } else {
                    "Open borderless video window (mpv)"
                },
            )
            .clicked()
    {
        out.toggle_video_mode = true;
    }
    if ui
        .add(
            egui::Button::image(Icon::Mic.image(14.0, ui.visuals().text_color()))
                .selected(right_drawer == RightDrawerTab::Lyrics),
        )
        .named_toggle(
            right_drawer == RightDrawerTab::Lyrics,
            tr(lang, Key::PlayerLyrics),
        )
        .clicked()
    {
        out.toggle_lyrics_drawer = true;
    }
    if show_secondary_inline
        && let (Some(fav_id), Some(track)) = (favourite_playlist_id, current)
        && track.source.is_remote_account()
        && !fav_id.is_empty()
    {
        let fav_title = playlists
            .iter()
            .find(|p| p.id == fav_id)
            .map(|p| p.title.as_str())
            .unwrap_or("Favourite Playlist");
        if ui
            .add(egui::Button::image(
                Icon::Plus.image(14.0, ui.visuals().text_color()),
            ))
            .named(&format!(
                "{} — {}",
                fav_title,
                tr(lang, Key::PlayerQuickAddTooltip)
            ))
            .clicked()
        {
            out.stage_add = Some((
                fav_id.to_string(),
                fav_title.to_string(),
                Track::from(track),
            ));
        }
    }
    let q_len = queue.tracks().len();
    if ui
        .add(
            egui::Button::image(Icon::ListMusic.image(14.0, ui.visuals().text_color()))
                .selected(right_drawer == RightDrawerTab::Queue),
        )
        .named_toggle(
            right_drawer == RightDrawerTab::Queue,
            &format!("{} ({q_len})", tr(lang, Key::PlayerQueue)),
        )
        .clicked()
    {
        out.toggle_queue_drawer = true;
    }
    ui.menu_button("•••", |ui| {
        menu_layout::scroll(ui, |ui| {
            if let Some(badge) = format_codec_badge(snap) {
                ui.colored_label(
                    egui::Color32::from_rgb(115, 200, 150),
                    format!("{}: {badge}", txt(lang, "Yayın", "Stream")),
                );
                ui.separator();
            }
            if let Some(track) = current
                && track.source.is_remote_account()
            {
                if ui.button(tr(lang, Key::PlayerRadio)).clicked() {
                    out.actions.push(PlayAction::StartRadio(Track::from(track)));
                    ui.close_menu();
                }
                if let Some(fav_id) = favourite_playlist_id
                    && !fav_id.is_empty()
                {
                    let fav_title = playlists
                        .iter()
                        .find(|p| p.id == fav_id)
                        .map(|p| p.title.as_str())
                        .unwrap_or(txt(lang, "Favori liste", "Favourite Playlist"));
                    if ui.button(format!("+ {fav_title}")).clicked() {
                        out.stage_add = Some((
                            fav_id.to_string(),
                            fav_title.to_string(),
                            Track::from(track),
                        ));
                        ui.close_menu();
                    }
                }
                let links = txt(lang, "YouTube Bağlantıları", "YouTube Links");
                menu_layout::section(ui, links, |ui| render_yt_menu(ui, lang, track, snap, out));
                ui.separator();
            }
            let fx = txt(
                lang,
                "Ses Efektleri / EQ / Zamanlayıcı",
                "Audio FX / EQ / Timer",
            );
            menu_layout::section(ui, fx, |ui| {
                render_fx_menu(ui, lang, current_effects, snap.sleep_deadline, out);
            });
        });
    })
    .response
    .on_hover_text(txt(
        lang,
        "Radyo, YouTube bağlantıları, ses efektleri ve codec bilgisi",
        "Radio, YouTube links, Audio FX & Codec info",
    ));

    if show_codec_badge && let Some(badge) = format_codec_badge(snap) {
        ui.colored_label(egui::Color32::from_rgb(115, 200, 150), badge)
            .on_hover_text("Live mpv audio stream codec & bitrate");
    }
}

fn render_yt_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    track: &PlayableItem,
    snap: &PlayerSnapshot,
    out: &mut PlayerBarOutcome,
) {
    let vid = track.video_id().unwrap_or_default();
    let base_url = crate::youtube_links::ytm_track_url(vid, None);
    let at_url = crate::youtube_links::ytm_track_url(vid, Some(snap.position_sec.max(0.0) as u64));
    let search_url = crate::youtube_links::youtube_search_url(&format!(
        "{} {}",
        track.primary_artist_name().unwrap_or(""),
        track.title
    ));
    if ui.button(tr(lang, Key::OpenInYtm)).clicked() {
        out.open_ytm_url = Some(base_url.clone());
        ui.close_menu();
    }
    if ui.button(tr(lang, Key::OpenInYtmAtTime)).clicked() {
        out.open_ytm_url = Some(at_url);
        ui.close_menu();
    }
    if ui.button(tr(lang, Key::SearchOnYoutube)).clicked() {
        out.open_ytm_url = Some(search_url);
        ui.close_menu();
    }
    if ui.button(tr(lang, Key::CopyLink)).clicked() {
        out.copy_ytm_url = Some(base_url);
        ui.close_menu();
    }
}

fn preset_label(lang: ResolvedLang, preset: EqPreset) -> &'static str {
    match preset {
        EqPreset::Flat => txt(lang, "Düz", "Flat"),
        EqPreset::BassBoost => txt(lang, "Bas Güçlendirme", "Bass Boost"),
        EqPreset::Vocal => txt(lang, "Vokal", "Vocal"),
        EqPreset::Custom5Band => txt(lang, "Özel (5 bant)", "Custom (5-band)"),
        EqPreset::Custom10Band => txt(lang, "Özel (10 bant)", "Custom (10-band)"),
    }
}

fn render_fx_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    current_effects: &mut AudioEffects,
    sleep_deadline: Option<Instant>,
    out: &mut PlayerBarOutcome,
) {
    ui.label(crate::fonts::semibold(tr(lang, Key::PlayerEqPreset)).strong());
    for preset in EqPreset::ALL {
        let selected = current_effects.eq_preset == preset;
        if ui
            .selectable_label(selected, preset_label(lang, preset))
            .clicked()
        {
            current_effects.eq_preset = preset;
            out.apply_audio_filters = Some(preset.filter_string().to_string());
            ui.close_menu();
        }
    }
    ui.separator();
    ui.label(crate::fonts::semibold(tr(lang, Key::PlayerSpeed)).strong());
    let mut speed_val = current_effects.speed.0;
    let speed_text = format!("{:.2}x", speed_val as f64 / 100.0);
    if ui
        .add(
            egui::Slider::new(&mut speed_val, 75..=150)
                .text(speed_text)
                .integer(),
        )
        .changed()
    {
        current_effects.speed = crate::audio_fx::PlaybackSpeed(speed_val);
        out.set_speed = Some(current_effects.speed.as_f64());
    }
    ui.separator();
    ui.label(crate::fonts::semibold(tr(lang, Key::PlayerSleepTimer)).strong());
    if let Some(deadline) = sleep_deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        ui.label(format!(
            "{}: {}",
            txt(lang, "Kalan", "Remaining"),
            crate::audio_fx::format_remaining(left)
        ));
        // Paused playback draws no frames by itself; this runs only while the menu is open.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        if ui.button(txt(lang, "İptal", "Cancel")).clicked() {
            out.cancel_sleep_timer = true;
            ui.close_menu();
        }
    } else {
        for &mins in &[15, 30, 45, 60, 90, 120] {
            let unit = txt(lang, "dk", "min");
            if ui.button(format!("{mins} {unit}")).clicked() {
                out.set_sleep_timer = Some(Duration::from_secs(mins * 60));
                ui.close_menu();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delay_with(deadline: Option<Instant>) -> Duration {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        let mut effects = AudioEffects::default();
        let mut delay = Duration::ZERO;
        for _ in 0..5 {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut out = PlayerBarOutcome::default();
                    render_fx_menu(ui, ResolvedLang::En, &mut effects, deadline, &mut out);
                });
            });
            delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        }
        delay
    }

    #[test]
    fn an_open_sleep_timer_menu_counts_down_even_when_paused() {
        let armed = delay_with(Some(Instant::now() + Duration::from_secs(900)));
        assert!(armed <= Duration::from_secs(1), "{armed:?}");
        assert!(
            delay_with(None) > Duration::from_secs(3600),
            "disarmed is idle"
        );
    }
}
