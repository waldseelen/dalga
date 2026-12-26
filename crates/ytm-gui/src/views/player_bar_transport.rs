//! Center transport controls and seek rail (or live radio badge) for the floating player bar.

use eframe::egui::{self, Vec2};

use super::widgets::{
    SeekRail, live_badge, monochrome_play_button, neutral_icon_button, seek_rail, tinted_clock_slot,
};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::play_queue::{PlayQueue, RepeatMode};
use crate::player::PlayerSnapshot;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::clock_label::clock_width;
use crate::views::inspect_helpers::format_duration;
use crate::views::player_bar::PlayerBarOutcome;

/// Render the single-row center zone: transport buttons above the seek line (or LIVE badge).
pub(super) fn render_center_transport(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    show_shuffle_repeat: bool,
    out: &mut PlayerBarOutcome,
) {
    let has_current = queue.current_track().is_some();
    let avail_w = ui.available_width();
    let gap = tokens::SPACE_XS;
    let strip_w = if show_shuffle_repeat {
        4.0 * tokens::ICON_TARGET + tokens::PLAY_BTN_SIZE + 4.0 * gap
    } else {
        2.0 * tokens::ICON_TARGET + tokens::PLAY_BTN_SIZE + 2.0 * gap
    };
    let side_pad = ((avail_w - strip_w) * 0.5).max(0.0);

    ui.spacing_mut().item_spacing.y = 2.0;
    ui.allocate_ui_with_layout(
        Vec2::new(avail_w, tokens::PLAY_BTN_SIZE),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if side_pad > 0.5 {
                ui.add_space(side_pad);
            }
            if show_shuffle_repeat {
                let shuf_on = queue.is_shuffle();
                if buttons::icon_button(
                    ui,
                    pal,
                    Icon::Shuffle,
                    tr(lang, Key::PlayerShuffle),
                    shuf_on,
                    true,
                )
                .clicked()
                {
                    out.toggle_shuffle = true;
                }
            }
            if neutral_icon_button(
                ui,
                pal,
                Icon::Prev,
                tr(lang, Key::PlayerPrev),
                false,
                has_current,
            )
            .clicked()
            {
                out.previous = true;
            }
            if monochrome_play_button(
                ui,
                pal,
                tokens::PLAY_BTN_SIZE,
                &snap.state,
                lang,
                has_current,
            )
            .clicked()
            {
                out.toggle_pause = true;
            }
            if neutral_icon_button(
                ui,
                pal,
                Icon::Next,
                tr(lang, Key::PlayerNext),
                false,
                has_current,
            )
            .clicked()
            {
                out.next = true;
            }
            if show_shuffle_repeat {
                let rep = queue.repeat_mode();
                let rep_on = rep != RepeatMode::Off;
                if buttons::icon_button(
                    ui,
                    pal,
                    rep.icon_kind(),
                    tr(lang, Key::PlayerRepeat),
                    rep_on,
                    true,
                )
                .clicked()
                {
                    out.cycle_repeat = true;
                }
            }
        },
    );

    render_seek_row(ui, pal, lang, snap, has_current, out);
}

/// Compact two-row bottom strip: Prev / Play / Next on the left, seek rail (or LIVE) filling the rest.
pub(super) fn render_compact_transport_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    out: &mut PlayerBarOutcome,
) {
    let has_current = queue.current_track().is_some();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        if neutral_icon_button(
            ui,
            pal,
            Icon::Prev,
            tr(lang, Key::PlayerPrev),
            false,
            has_current,
        )
        .clicked()
        {
            out.previous = true;
        }
        if monochrome_play_button(ui, pal, 36.0, &snap.state, lang, has_current).clicked() {
            out.toggle_pause = true;
        }
        if neutral_icon_button(
            ui,
            pal,
            Icon::Next,
            tr(lang, Key::PlayerNext),
            false,
            has_current,
        )
        .clicked()
        {
            out.next = true;
        }
        ui.add_space(tokens::SPACE_SM);
        render_seek_row(ui, pal, lang, snap, has_current, out);
    });
}

fn render_seek_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    snap: &PlayerSnapshot,
    has_current: bool,
    out: &mut PlayerBarOutcome,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        if snap.is_live {
            live_badge(ui, pal, lang, &snap.state, snap.position_sec);
            return;
        }
        let dur_sec = snap.duration_sec.max(0.0);
        let pos_sec = snap.position_sec.max(0.0);
        let pos_str = format_duration(pos_sec as u64);
        let dur_str = format_duration(dur_sec as u64);
        tinted_clock_slot(ui, &pos_str, &dur_str, egui::Align::Max, pal.text_subtle);
        let dur_w = clock_width(ui, &dur_str);
        let bar_w = (ui.available_width() - dur_w - tokens::SPACE_MD).max(24.0);
        let enabled = has_current && dur_sec > 0.0;
        let res = seek_rail(
            ui,
            pal,
            SeekRail {
                id: ui.id().with("player_bar_seek"),
                value: pos_sec,
                max_value: dur_sec,
                width: bar_w,
                active_color: pal.playing_accent,
                enabled,
                step_amount: 5.0,
                label: tr(lang, Key::ShortcutPlayPause),
            },
        );
        if res.hovered && enabled {
            let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
            if let Some(target) =
                crate::bar_layout::scroll_seek_target(pos_sec, dur_sec, scroll.y, scroll.x, shift)
            {
                out.seek_to = Some(target);
            }
        }
        if let Some(sec) = res.committed_to {
            out.seek_to = Some(sec);
        }
        tinted_clock_slot(ui, &dur_str, &dur_str, egui::Align::Min, pal.text_subtle);
    });
}
