//! Compact header bar for the V2 Mini Player: drag handle, Like/Shuffle/Repeat, Expand/Restore/Close.

use eframe::egui::{self, Vec2};
use ytm_core::Track;

use crate::app::YtmGuiApp;
use crate::contracts::MiniPlayerMode;
use crate::i18n::{Key, tr};
use crate::icons::{Icon, paint_icon};
use crate::media_source::PlayableItem;
use crate::playback_ops::PlayAction;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::player_bar::PlayerBarOutcome;
use crate::views::player_bar::widgets::{NeutralBtnOpts, neutral_icon_button_sized};
use crate::window_lifecycle::set_main_window_visible;

pub(super) const HEADER_BTN_SIZE: f32 = 20.0;
const HEADER_ICON_SIZE: f32 = 12.0;

#[inline]
pub(super) fn mini_btn(
    icon: Icon,
    target_size: f32,
    icon_size: f32,
    tooltip: &str,
    selected: bool,
    enabled: bool,
) -> NeutralBtnOpts<'_> {
    NeutralBtnOpts {
        icon,
        target_size,
        icon_size,
        tooltip,
        selected,
        enabled,
    }
}

pub(super) fn render_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    main_ctx: &egui::Context,
    app: &mut YtmGuiApp,
    current: Option<&PlayableItem>,
    native_ctx: Option<&egui::Context>,
    bar_out: &mut PlayerBarOutcome,
) {
    let lang = app.lang();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let controls_w = (HEADER_BTN_SIZE + 2.0) * 7.0 + 6.0;
        let drag_w = (ui.available_width() - controls_w).max(52.0);
        let (drag_rect, drag_resp) =
            ui.allocate_exact_size(Vec2::new(drag_w, 18.0), egui::Sense::click_and_drag());
        let mut drag_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(drag_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        paint_icon(&mut drag_ui, Icon::DragHandle, 11.0, pal.text_subtle);
        drag_ui.label(
            egui::RichText::new(crate::brand::APP_NAME)
                .size(tokens::FONT_CAPTION)
                .color(pal.text_muted),
        );
        if let Some(mini_ctx) = native_ctx
            && drag_resp.drag_started()
        {
            mini_ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if neutral_icon_button_sized(
                ui,
                pal,
                mini_btn(
                    Icon::Close,
                    HEADER_BTN_SIZE,
                    HEADER_ICON_SIZE,
                    tr(lang, Key::DrawerClose),
                    false,
                    true,
                ),
            )
            .clicked()
            {
                app.mini_player.open = false;
            }
            if neutral_icon_button_sized(
                ui,
                pal,
                mini_btn(
                    Icon::ExternalLink,
                    HEADER_BTN_SIZE,
                    HEADER_ICON_SIZE,
                    tr(lang, Key::MiniPlayerRestoreMain),
                    false,
                    true,
                ),
            )
            .clicked()
            {
                set_main_window_visible(main_ctx, app, true);
            }
            let (exp_icon, exp_tip) = match app.mini_player.mode {
                MiniPlayerMode::Compact => (Icon::Search, tr(lang, Key::MiniPlayerExpand)),
                MiniPlayerMode::Expanded => (Icon::ChevronUp, tr(lang, Key::MiniPlayerCollapse)),
            };
            if neutral_icon_button_sized(
                ui,
                pal,
                mini_btn(
                    exp_icon,
                    HEADER_BTN_SIZE,
                    HEADER_ICON_SIZE,
                    exp_tip,
                    app.mini_player.mode == MiniPlayerMode::Expanded,
                    true,
                ),
            )
            .clicked()
            {
                app.mini_player.mode = match app.mini_player.mode {
                    MiniPlayerMode::Compact => MiniPlayerMode::Expanded,
                    MiniPlayerMode::Expanded => MiniPlayerMode::Compact,
                };
            }
            let more_resp = neutral_icon_button_sized(
                ui,
                pal,
                mini_btn(
                    Icon::More,
                    HEADER_BTN_SIZE,
                    HEADER_ICON_SIZE,
                    crate::i18n::txt(lang, "Mini oynatıcı seçenekleri", "Mini player options"),
                    false,
                    true,
                ),
            );
            let popup_id = ui.make_persistent_id("mini_player_options_menu");
            if more_resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup_id));
            }
            egui::popup_below_widget(
                ui,
                popup_id,
                &more_resp,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(180.0);
                    crate::views::menu_layout::scroll(ui, |ui| {
                        let mut show_lyrics = app.gui_config.mini_player_lyrics_strip;
                        if ui
                            .checkbox(
                                &mut show_lyrics,
                                crate::i18n::txt(lang, "Şarkı sözlerini göster", "Show lyrics"),
                            )
                            .changed()
                        {
                            app.gui_config.mini_player_lyrics_strip = show_lyrics;
                            let _ = app.cmd_tx.send(crate::state::WorkerCmd::UpdateGuiConfig(
                                app.gui_config.clone(),
                            ));
                            ui.memory_mut(|m| m.close_popup());
                        }
                    });
                },
            );
            ui.add_space(4.0);
            let rep = app.play_queue.repeat_mode();
            if compact_accent_button(
                ui,
                pal,
                rep.icon_kind(),
                tr(lang, Key::PlayerRepeat),
                rep != crate::play_queue::RepeatMode::Off,
            )
            .clicked()
            {
                bar_out.cycle_repeat = true;
            }
            if compact_accent_button(
                ui,
                pal,
                Icon::Shuffle,
                tr(lang, Key::PlayerShuffle),
                app.play_queue.is_shuffle(),
            )
            .clicked()
            {
                bar_out.toggle_shuffle = true;
            }
            if let Some(track) = current {
                let liked = if track.source.is_remote_account() {
                    app.play_queue
                        .is_liked(track.video_id().unwrap_or_default())
                } else {
                    app.favorite_ids.contains(&track.source.stable_id())
                };
                let tip = if liked {
                    tr(lang, Key::PlayerUnlike)
                } else {
                    tr(lang, Key::PlayerLike)
                };
                if neutral_icon_button_sized(
                    ui,
                    pal,
                    mini_btn(
                        Icon::Heart,
                        HEADER_BTN_SIZE,
                        HEADER_ICON_SIZE,
                        tip,
                        liked,
                        true,
                    ),
                )
                .clicked()
                {
                    if track.source.is_remote_account() {
                        bar_out
                            .actions
                            .push(PlayAction::ToggleLike(Track::from(track)));
                    } else {
                        bar_out.toggle_local_favorite = Some(track.source.clone());
                    }
                }
            }
        });
    });
}

/// Compact shuffle/repeat toggle using `pal.playing_accent` only when active (V1).
fn compact_accent_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    active: bool,
) -> egui::Response {
    let rect_size = Vec2::splat(HEADER_BTN_SIZE);
    let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    buttons::icon_button_at(
        ui,
        rect,
        id,
        pal,
        buttons::IconBtn {
            icon,
            tooltip,
            active,
            enabled: true,
        },
    )
}
