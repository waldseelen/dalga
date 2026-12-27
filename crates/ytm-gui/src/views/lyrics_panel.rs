//! V2 Lyrics panel (Queue & Lyrics page and right drawer): calm typography, cached virtualized
//! layout, smooth 180 ms auto-scroll anchored at one third height, word sweep, interlude
//! countdown, soft edge fades, compact header with `…` options menu, and designed states.

use eframe::egui::{self, Color32};
use ytm_core::lyrics::timeline::lyric_position_ms;
use ytm_core::{LyricsPayload, LyricsProvider};

use crate::app::YtmGuiApp;
use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::state::{AsyncState, WorkerCmd};
pub(crate) use crate::views::lyrics_feed::{meta_loaded, payload_loaded};
use crate::views::lyrics_feed::{refresh_displayed, request_providers};
pub use crate::views::lyrics_panel_model::LyricsUi;
pub(crate) use crate::views::lyrics_panel_model::ScrollEvent;
use crate::views::lyrics_panel_model::{
    TimedView, detect_external_seek, has_copy_text, is_offline_error, is_radio_source,
    plain_copy_text, repaint_delay_ms,
};
use crate::worker_lyrics::provider_of;

#[path = "lyrics_layout.rs"]
mod layout;
#[path = "lyrics_menu.rs"]
mod menu;
#[path = "lyrics_render.rs"]
mod render;
#[path = "lyrics_states.rs"]
mod states;

use menu::{HeaderInput, HeaderOutcome, show_header_line};
use render::{ListOutcome, RenderEnv, plain_list, timed_list};
use states::{
    show_instrumental, show_loading, show_no_track, show_not_found, show_offline, show_radio,
};

/// Render the Lyrics panel using the default panel background for edge fades.
pub(crate) fn show_lyrics_section(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let bg = app.theme_state.palette.bg_panel;
    show_lyrics_section_with_bg(ui, app, bg);
}

/// Render the Lyrics panel with an explicit background color matching its container (for fades).
pub(crate) fn show_lyrics_section_with_bg(ui: &mut egui::Ui, app: &mut YtmGuiApp, bg: Color32) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let snap = app.player.snapshot();
    let playing = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let is_radio = app.play_queue.current_track().is_some_and(is_radio_source) || snap.is_live;

    if is_radio {
        if app.lyrics_ui.video_id.is_some() || !matches!(app.lyrics_payload, AsyncState::Idle) {
            app.lyrics_ui.reset_for(None);
            app.lyrics_payload = AsyncState::Idle;
        }
    } else {
        request_providers(app, lang);
    }

    let has_track = !is_radio && app.lyrics_ui.video_id.is_some();
    let now_t = ui.ctx().input(|i| i.time);
    let playback_ms = (snap.position_sec.max(0.0) * 1000.0) as u64;
    if !is_radio {
        let external_seek = detect_external_seek(
            app.lyrics_ui.scroll.last_playback_ms,
            app.lyrics_ui.scroll.last_frame_t,
            playback_ms,
            now_t,
            playing,
        );
        if external_seek && app.lyrics_ui.scroll_paused {
            app.lyrics_ui.on_scroll(ScrollEvent::Resume);
        }
        app.lyrics_ui.scroll.last_playback_ms = Some(playback_ms);
        app.lyrics_ui.scroll.last_frame_t = Some(now_t);
    }

    let pos_ms = lyric_position_ms(playback_ms, app.lyrics_ui.offset_ms);
    let is_timed = !is_radio
        && matches!(
            &app.lyrics_payload,
            AsyncState::Ready(Some(LyricsPayload::Synced(_) | LyricsPayload::Rich(_)))
        );
    let current_source = if is_radio {
        None
    } else {
        match &app.lyrics_payload {
            AsyncState::Ready(Some(payload)) => app
                .lyrics_ui
                .selected()
                .map_or_else(|| provider_of(payload), |(p, _)| *p)
                .into(),
            _ => None,
        }
    };
    let can_copy =
        !is_radio && matches!(&app.lyrics_payload, AsyncState::Ready(Some(p)) if has_copy_text(p));
    let candidate_providers: Vec<LyricsProvider> = if is_radio {
        Vec::new()
    } else {
        app.lyrics_ui
            .ordered()
            .into_iter()
            .map(|(p, _)| *p)
            .collect()
    };

    let header_out = show_header_line(
        ui,
        HeaderInput {
            lang,
            pal: &pal,
            has_track,
            is_radio,
            source: current_source,
            pinned: (!is_radio).then_some(app.lyrics_ui.pin).flatten(),
            candidates: &candidate_providers,
            show_resume: app.lyrics_ui.scroll_paused && is_timed,
            show_timing: is_timed,
            offset_ms: app.lyrics_ui.offset_ms,
            text_size: app.gui_config.lyrics_text_size,
            can_copy,
        },
    );
    apply_header_outcome(ui, app, lang, header_out);

    let render_env = RenderEnv {
        lang,
        pal,
        bg,
        text_size: app.gui_config.lyrics_text_size,
        reduced_motion: app.gui_config.reduced_motion,
        playing,
    };
    let mut outcome = ListOutcome::default();
    let mut reload_from_state = false;

    if is_radio {
        show_radio(ui, &pal, lang);
    } else if !has_track {
        show_no_track(ui, &pal, lang);
    } else {
        match &app.lyrics_payload {
            AsyncState::Idle | AsyncState::Loading(_) if app.offline_mode => {
                reload_from_state = show_offline(ui, &pal, lang);
            }
            AsyncState::Idle | AsyncState::Loading(_) => show_loading(ui, &pal, lang),
            AsyncState::Failed(err) if is_offline_error(err) || app.offline_mode => {
                reload_from_state = show_offline(ui, &pal, lang);
            }
            AsyncState::Ready(None) if app.offline_mode => {
                reload_from_state = show_offline(ui, &pal, lang);
            }
            AsyncState::Ready(None) => {
                let tried = app.lyrics_ui.tried_providers();
                let vid = app.lyrics_ui.video_id.as_deref();
                reload_from_state = show_not_found(ui, &pal, lang, &tried, vid, None);
            }
            AsyncState::Failed(err) => {
                let tried = app.lyrics_ui.tried_providers();
                let vid = app.lyrics_ui.video_id.as_deref();
                reload_from_state = show_not_found(ui, &pal, lang, &tried, vid, Some(err));
            }
            AsyncState::Ready(Some(LyricsPayload::Plain(text))) => {
                if text.trim().is_empty() {
                    show_instrumental(ui, &pal, lang);
                } else {
                    plain_list(ui, &render_env, app.lyrics_ui.payload_rev, text);
                }
            }
            AsyncState::Ready(Some(LyricsPayload::Rich(rich))) if rich.is_instrumental => {
                show_instrumental(ui, &pal, lang);
            }
            AsyncState::Ready(Some(payload)) => {
                let view = TimedView::from_payload(payload);
                if view.is_empty() || view.is_all_interludes() {
                    show_instrumental(ui, &pal, lang);
                } else {
                    outcome = timed_list(ui, &mut app.lyrics_ui, &render_env, view, pos_ms, now_t);
                }
            }
        }
    }

    if reload_from_state {
        trigger_reload(app);
    }
    if outcome.user_scrolled {
        let was_paused = app.lyrics_ui.scroll_paused;
        app.lyrics_ui.on_scroll(ScrollEvent::UserScrolled);
        if !was_paused {
            ui.ctx().request_repaint();
        }
    }
    if !is_radio && matches!(&app.lyrics_payload, AsyncState::Ready(Some(_))) {
        app.lyrics_ui.last_active = outcome.active;
    }
    if let Some(sec) = outcome.seek_to_sec {
        app.player.seek_absolute(sec);
        app.lyrics_ui.on_scroll(ScrollEvent::Resume);
    }

    let window_active = ui
        .ctx()
        .input(|i| i.viewport().minimized != Some(true) && i.viewport().focused != Some(false));
    if playing && outcome.anim_running && window_active {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    } else if let Some(ms) = repaint_delay_ms(outcome.repaint_in_ms, playing, window_active) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(ms));
    }
}

fn apply_header_outcome(
    ui: &egui::Ui,
    app: &mut YtmGuiApp,
    lang: ResolvedLang,
    out: HeaderOutcome,
) {
    if out.resume {
        app.lyrics_ui.on_scroll(ScrollEvent::Resume);
    }
    if let Some(pin) = out.set_pin
        && let Some(video_id) = app.lyrics_ui.video_id.clone()
    {
        app.lyrics_ui.pin = pin;
        refresh_displayed(app);
        let _ = app.cmd_tx.send(WorkerCmd::SetLyricsPin { video_id, pin });
    }
    if let Some(offset_ms) = out.set_offset
        && let Some(video_id) = app.lyrics_ui.video_id.clone()
        && offset_ms != app.lyrics_ui.offset_ms
    {
        app.lyrics_ui.offset_ms = offset_ms;
        let _ = app.cmd_tx.send(WorkerCmd::SetLyricsOffset {
            video_id,
            offset_ms,
        });
    }
    if let Some(size) = out.set_text_size
        && size != app.gui_config.lyrics_text_size
    {
        app.gui_config.lyrics_text_size = size;
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
    }
    if out.copy
        && let AsyncState::Ready(Some(payload)) = &app.lyrics_payload
        && let Some(text) = plain_copy_text(payload)
    {
        ui.ctx().copy_text(text);
        app.toast = Some(ToastState::info(
            true,
            txt(lang, "Sözler panoya kopyalandı.", "Lyrics copied."),
        ));
    }
    if out.reload {
        trigger_reload(app);
    }
}

fn trigger_reload(app: &mut YtmGuiApp) {
    let video_id = app.lyrics_ui.video_id.clone();
    app.lyrics_ui.reset_for(video_id.as_deref());
    app.lyrics_ui.force_lookup = true;
    app.lyrics_payload = AsyncState::Idle;
}

#[cfg(test)]
#[path = "lyrics_states_tests.rs"]
mod states_tests;
#[cfg(test)]
#[path = "lyrics_panel_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "lyrics_view_tests.rs"]
mod view_tests;
