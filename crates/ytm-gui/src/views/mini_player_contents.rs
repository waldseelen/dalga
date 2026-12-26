//! What the Mini Player window shows.

use eframe::egui;
use ytm_core::Track;

use crate::app::YtmGuiApp;
use crate::contracts::MiniPlayerMode;
use crate::i18n::{Key, tr};
use crate::icons::{Icon, Named, icon_button, paint_icon};
use crate::playback_ops::{PlayAction, apply_player_bar_outcome};
use crate::player::PlayerState;
use crate::views::mini_player_search::render_mini_expanded_search;
use crate::views::player_bar::PlayerBarOutcome;
use crate::window_lifecycle::set_main_window_visible;

#[path = "mini_player_progress.rs"]
mod mini_player_progress;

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
    ui.spacing_mut().item_spacing.y = crate::tokens::SPACE_SM;

    // Header drag strip + mode toggle + restore main + close
    ui.horizontal(|ui| {
        let drag_w = (ui.available_width() - 84.0).max(80.0);
        let (drag_rect, drag_resp) =
            ui.allocate_exact_size(egui::vec2(drag_w, 20.0), egui::Sense::click_and_drag());
        let mut drag_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(drag_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        paint_icon(&mut drag_ui, Icon::DragHandle, 13.0, pal.text_muted);
        drag_ui.strong(crate::brand::APP_NAME);
        if native_chrome && drag_resp.drag_started() {
            mini_ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, 13.0, true, tr(lang, Key::DrawerClose)).clicked() {
                app.mini_player.open = false;
            }
            if icon_button(
                ui,
                Icon::ExternalLink,
                13.0,
                true,
                tr(lang, Key::MiniPlayerRestoreMain),
            )
            .clicked()
            {
                set_main_window_visible(main_ctx, app, true);
            }
            let (exp_icon, exp_tip) = match app.mini_player.mode {
                MiniPlayerMode::Compact => (Icon::Search, tr(lang, Key::MiniPlayerExpand)),
                MiniPlayerMode::Expanded => (Icon::ChevronUp, tr(lang, Key::MiniPlayerCollapse)),
            };
            if icon_button(ui, exp_icon, 13.0, true, exp_tip).clicked() {
                app.mini_player.mode = match app.mini_player.mode {
                    MiniPlayerMode::Compact => MiniPlayerMode::Expanded,
                    MiniPlayerMode::Expanded => MiniPlayerMode::Compact,
                };
            }
        });
    });

    // Track info + like + cover
    let snap = app.player.snapshot();
    let current = app.play_queue.current_track().cloned();
    let art_tex = current
        .as_ref()
        .and_then(|t| t.effective_thumbnail_url())
        .and_then(|url| app.artwork.texture_for(mini_ctx, &url).cloned());
    ui.horizontal(|ui| {
        if let Some(tex) = &art_tex {
            ui.add(egui::Image::new((tex.id(), egui::vec2(44.0, 44.0))).corner_radius(4.0));
        } else {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().widgets.inactive.bg_fill);
            paint_icon(ui, Icon::Music, 18.0, pal.text_muted);
        }
        ui.vertical(|ui| {
            if let Some(track) = &current {
                ui.add(egui::Label::new(crate::fonts::semibold(&track.title).strong()).truncate());
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(track.primary_artist_name().unwrap_or("-")).small(),
                    )
                    .truncate(),
                );
            } else {
                ui.label(crate::fonts::semibold(tr(lang, Key::PlayerNotPlaying)).strong());
                ui.small(tr(lang, Key::PlayerPlayHint));
            }
        });
    });
    crate::views::lyrics_strip::show(ui, app);

    // Transport + Like + Shuffle + Repeat
    let has_current = current.is_some();
    ui.horizontal(|ui| {
        if let Some(track) = &current {
            if track.source.is_remote_account() {
                let liked = app
                    .play_queue
                    .is_liked(track.video_id().unwrap_or_default());
                let heart_col = if liked {
                    egui::Color32::from_rgb(235, 85, 115)
                } else {
                    ui.visuals().weak_text_color()
                };
                if ui
                    .add(egui::Button::image(Icon::Heart.image(14.0, heart_col)))
                    .named_toggle(liked, tr(lang, Key::PlayerLike))
                    .clicked()
                {
                    bar_out
                        .actions
                        .push(PlayAction::ToggleLike(Track::from(track)));
                }
            } else {
                let fav = app.favorite_ids.contains(&track.source.stable_id());
                let heart_col = if fav {
                    egui::Color32::from_rgb(235, 85, 115)
                } else {
                    ui.visuals().weak_text_color()
                };
                if ui
                    .add(egui::Button::image(Icon::Heart.image(14.0, heart_col)))
                    .named(if fav {
                        tr(lang, Key::PlayerUnlike)
                    } else {
                        tr(lang, Key::PlayerLike)
                    })
                    .clicked()
                {
                    bar_out.toggle_local_favorite = Some(track.source.clone());
                }
            }
        }
        if ui
            .add(
                egui::Button::image(Icon::Shuffle.image(14.0, ui.visuals().text_color()))
                    .selected(app.play_queue.is_shuffle()),
            )
            .named_toggle(app.play_queue.is_shuffle(), tr(lang, Key::PlayerShuffle))
            .clicked()
        {
            bar_out.toggle_shuffle = true;
        }
        if icon_button(ui, Icon::Prev, 14.0, has_current, tr(lang, Key::PlayerPrev)).clicked() {
            bar_out.previous = true;
        }
        let is_busy = matches!(
            snap.state,
            PlayerState::Loading { .. }
                | PlayerState::Buffering { .. }
                | PlayerState::Retrying { .. }
        );
        let play_icon = match &snap.state {
            PlayerState::Playing { .. } => Icon::Pause,
            PlayerState::Error(_) | PlayerState::Offline => Icon::Refresh,
            _ => Icon::Play,
        };
        if is_busy {
            ui.add(egui::Spinner::new().size(15.0));
        } else if icon_button(
            ui,
            play_icon,
            15.0,
            has_current,
            tr(lang, Key::ShortcutPlayPause),
        )
        .clicked()
        {
            bar_out.toggle_pause = true;
        }
        if icon_button(ui, Icon::Next, 14.0, has_current, tr(lang, Key::PlayerNext)).clicked() {
            bar_out.next = true;
        }
        let rep = app.play_queue.repeat_mode();
        if icon_button(ui, rep.icon_kind(), 14.0, true, tr(lang, Key::PlayerRepeat)).clicked() {
            bar_out.cycle_repeat = true;
        }
    });

    // Seekable progress row + resize grip
    mini_player_progress::render_mini_progress(
        ui,
        lang,
        &snap,
        has_current,
        &mut bar_out,
        native_chrome,
        mini_ctx,
    );
    // Expanded search reusing app.search_controller
    if app.mini_player.mode == MiniPlayerMode::Expanded {
        ui.separator();
        render_mini_expanded_search(ui, app, lang, &mut bar_out.actions);
    }

    apply_player_bar_outcome(bar_out, app);
}
