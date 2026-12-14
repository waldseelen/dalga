//! Lyrics panel (Queue & Lyrics tab and the right drawer): provider requests, timed highlight,
//! click-to-seek, auto-scroll that yields to manual scrolling, and the per-track timing offset.

use eframe::egui;
use ytm_core::LyricsPayload;
use ytm_core::lyrics::timeline::lyric_position_ms;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_text_button};
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::views::async_banner;
pub(crate) use crate::views::lyrics_feed::{meta_loaded, payload_loaded};
use crate::views::lyrics_feed::{refresh_displayed, request_providers};
pub use crate::views::lyrics_panel_model::LyricsUi;
pub(crate) use crate::views::lyrics_panel_model::ScrollEvent;
use crate::views::lyrics_panel_model::{
    Row, active_row, ms_until_next_word, repaint_delay_ms, rows, seek_target_sec, source_key,
    sung_prefix_len,
};
use crate::worker_lyrics::provider_of;

const OFFSET_STEPS_MS: [i64; 4] = [-500, -100, 100, 500];
/// Reading sizes of the timed list: the sung line is larger than its neighbours.
const LINE_SIZE: f32 = 16.0;
const ACTIVE_LINE_SIZE: f32 = 21.0;
const LINE_GAP: f32 = 10.0;

fn offset_toolbar(ui: &mut egui::Ui, app: &mut YtmGuiApp, lang: ResolvedLang) {
    let Some(video_id) = app.lyrics_ui.video_id.clone() else {
        return;
    };
    let current = app.lyrics_ui.offset_ms;
    let mut next = current;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr(lang, Key::LyricsTiming))
            .on_hover_text(tr(lang, Key::LyricsTimingHint));
        for step in OFFSET_STEPS_MS {
            if ui.small_button(format!("{step:+}")).clicked() {
                next = ytm_store::clamp_offset_ms(current.saturating_add(step));
            }
        }
        ui.monospace(format!("{current:+} ms"));
        if ui
            .add_enabled(
                current != 0,
                egui::Button::new(tr(lang, Key::LyricsTimingReset)).small(),
            )
            .clicked()
        {
            next = 0;
        }
    });
    if next != current {
        app.lyrics_ui.offset_ms = next;
        let _ = app.cmd_tx.send(WorkerCmd::SetLyricsOffset {
            video_id,
            offset_ms: next,
        });
    }
}

/// Outcome of drawing the timed list, applied after the payload borrow ends.
#[derive(Default)]
struct ListOutcome {
    seek_to_sec: Option<f64>,
    user_scrolled: bool,
    active: Option<usize>,
    repaint_in_ms: Option<u64>,
}

fn timed_list(
    ui: &mut egui::Ui,
    rows: &[Row<'_>],
    pal: &Palette,
    lang: ResolvedLang,
    pos_ms: u64,
    follow: bool,
    offset_ms: i64,
) -> ListOutcome {
    let (active, until) = active_row(rows, pos_ms);
    let mut out = ListOutcome {
        active,
        repaint_in_ms: until,
        ..ListOutcome::default()
    };
    let scroll = egui::ScrollArea::vertical()
        .id_salt("lyrics_timed_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LINE_GAP;
            ui.add_space(LINE_GAP);
            for (idx, row) in rows.iter().enumerate() {
                let is_active = active == Some(idx);
                // Lines already sung fade back; upcoming lines stay readable.
                let idle_color = if active.is_some_and(|a| idx < a) {
                    pal.text_muted.gamma_multiply(0.55)
                } else {
                    pal.text_muted
                };
                let text = if row.interlude || row.text.trim().is_empty() {
                    "· · ·"
                } else {
                    row.text
                };
                let label = if is_active && !row.words.is_empty() {
                    out.repaint_in_ms = out
                        .repaint_in_ms
                        .into_iter()
                        .chain(ms_until_next_word(row.words, pos_ms))
                        .min();
                    egui::Label::new(sweep_job(ui, text, row, pos_ms, pal))
                } else if is_active {
                    egui::Label::new(
                        egui::RichText::new(text)
                            .size(ACTIVE_LINE_SIZE)
                            .strong()
                            .color(pal.accent_primary),
                    )
                } else {
                    egui::Label::new(egui::RichText::new(text).size(LINE_SIZE).color(idle_color))
                };
                let resp = ui
                    .add(label.wrap().sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tr(lang, Key::LyricsSeekHint));
                if resp.clicked() {
                    out.seek_to_sec = Some(seek_target_sec(row.start_ms, offset_ms));
                }
                if is_active && follow {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
            }
            // Room below the last line so it can still scroll to the middle.
            ui.add_space(ui.clip_rect().height() * 0.4);
        });
    out.user_scrolled =
        ui.rect_contains_pointer(scroll.inner_rect) && ui.input(|i| i.raw_scroll_delta.y != 0.0);
    out
}

/// Active line with word timing: the sung part in the accent colour, the rest in primary text.
fn sweep_job(
    ui: &egui::Ui,
    text: &str,
    row: &Row<'_>,
    pos_ms: u64,
    pal: &Palette,
) -> egui::text::LayoutJob {
    let split = sung_prefix_len(text, row.words, pos_ms);
    let font = egui::FontId::new(
        ACTIVE_LINE_SIZE,
        egui::TextStyle::Body.resolve(ui.style()).family,
    );
    let mut job = egui::text::LayoutJob::default();
    for (part, color) in [
        (&text[..split], pal.accent_primary),
        (&text[split..], pal.text_primary),
    ] {
        job.append(
            part,
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color,
                ..egui::TextFormat::default()
            },
        );
    }
    job
}

/// Render the Lyrics panel (reused by both `GuiTab::QueueLyrics` and the right drawer).
pub(crate) fn show_lyrics_section(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    request_providers(app, lang);

    let has_track = app.lyrics_ui.video_id.is_some();
    let mut cycle = false;
    ui.horizontal_wrapped(|ui| {
        ui.heading(tr(lang, Key::LyricsTitle));
        if let AsyncState::Ready(Some(payload)) = &app.lyrics_payload {
            let provider = app
                .lyrics_ui
                .selected()
                .map_or_else(|| provider_of(payload), |(p, _)| *p);
            let badge = tr(lang, source_key(provider));
            if !app.lyrics_ui.can_cycle() {
                ui.weak(badge);
            } else if ui
                .small_button(badge)
                .on_hover_text(tr(lang, Key::LyricsSourceCycleHint))
                .clicked()
            {
                cycle = true;
            }
        }
        if has_track
            && icon_text_button(ui, Icon::Refresh, tr(lang, Key::LyricsReload), 14.0, true)
                .clicked()
        {
            let video_id = app.lyrics_ui.video_id.clone();
            app.lyrics_ui.reset_for(video_id.as_deref());
            app.lyrics_ui.force_lookup = true;
            app.lyrics_payload = AsyncState::Idle;
        }
        if app.lyrics_ui.scroll_paused
            && icon_text_button(
                ui,
                Icon::ArrowDown,
                tr(lang, Key::LyricsResumeScroll),
                14.0,
                true,
            )
            .clicked()
        {
            app.lyrics_ui.on_scroll(ScrollEvent::Resume);
        }
    });
    if cycle && let Some(video_id) = app.lyrics_ui.video_id.clone() {
        let pin = app.lyrics_ui.next_pin();
        app.lyrics_ui.pin = pin;
        refresh_displayed(app);
        let _ = app.cmd_tx.send(WorkerCmd::SetLyricsPin { video_id, pin });
    }
    if let Some(cur) = app.play_queue.current_track() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "{} — {}",
                    cur.title,
                    cur.primary_artist_name().unwrap_or("-")
                ))
                .small(),
            )
            .truncate(),
        );
    }
    let timed = matches!(
        &app.lyrics_payload,
        AsyncState::Ready(Some(LyricsPayload::Synced(_) | LyricsPayload::Rich(_)))
    );
    if timed {
        offset_toolbar(ui, app, lang);
    }
    ui.separator();

    let snap = app.player.snapshot();
    let playback_ms = (snap.position_sec.max(0.0) * 1000.0) as u64;
    let pos_ms = lyric_position_ms(playback_ms, app.lyrics_ui.offset_ms);
    let mut outcome = ListOutcome::default();
    match &app.lyrics_payload {
        AsyncState::Idle => {
            if has_track {
                async_banner(ui, Some(tr(lang, Key::LyricsLoading)), None);
            } else {
                ui.label(tr(lang, Key::LyricsPlayToFetch));
            }
        }
        AsyncState::Loading(msg) => async_banner(ui, Some(msg.as_str()), None),
        AsyncState::Failed(err) => async_banner(ui, None, Some(err.as_str())),
        AsyncState::Ready(None) => {
            ui.label(tr(lang, Key::LyricsUnavailable));
        }
        AsyncState::Ready(Some(LyricsPayload::Plain(text))) => {
            egui::ScrollArea::vertical()
                .id_salt("lyrics_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(egui::Label::new(text.as_str()).wrap());
                });
        }
        AsyncState::Ready(Some(payload)) => {
            let rows = rows(payload);
            if rows.is_empty() {
                ui.label(tr(lang, Key::LyricsInstrumental));
            } else {
                let (active, _) = active_row(&rows, pos_ms);
                let follow = app.lyrics_ui.should_follow(active);
                outcome = timed_list(
                    ui,
                    &rows,
                    &pal,
                    lang,
                    pos_ms,
                    follow,
                    app.lyrics_ui.offset_ms,
                );
            }
        }
    }

    if outcome.user_scrolled {
        app.lyrics_ui.on_scroll(ScrollEvent::UserScrolled);
    }
    if outcome.active.is_some() {
        app.lyrics_ui.last_active = outcome.active;
    }
    if let Some(sec) = outcome.seek_to_sec {
        app.player.seek_absolute(sec);
        app.lyrics_ui.on_scroll(ScrollEvent::Resume);
    }
    let playing = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let window_active = ui
        .ctx()
        .input(|i| i.viewport().minimized != Some(true) && i.viewport().focused != Some(false));
    if let Some(ms) = repaint_delay_ms(outcome.repaint_in_ms, playing, window_active) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(ms));
    }
}

#[cfg(test)]
#[path = "lyrics_panel_tests.rs"]
mod tests;
