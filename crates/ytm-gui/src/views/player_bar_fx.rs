//! YouTube links, Audio FX / EQ presets, speed slider, and sleep timer menu sections.

use std::time::{Duration, Instant};

use eframe::egui;

use crate::audio_fx::{AudioEffects, EqPreset};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::media_source::PlayableItem;
use crate::player::PlayerSnapshot;
use crate::views::player_bar::PlayerBarOutcome;

pub(super) fn render_yt_menu(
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

pub(super) fn render_fx_menu(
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
