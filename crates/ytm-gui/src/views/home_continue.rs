//! Calm, borderless "Continue listening" row and skeleton shelves for Home/Browse.

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, Vec2};
use ytm_core::Track;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::home_cards::{ShelfUiEnv, paint_art_rect, shelf_card_width};
use crate::views::layout_helpers::paint_focus_ring;

const CONTINUE_ART_SIZE: f32 = 52.0;

/// Render the calm, borderless "Continue listening" row from the active playback session.
pub(crate) fn render_continue_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    queue: &PlayQueue,
    env: &mut ShelfUiEnv<'_>,
) {
    let Some(track) = queue.current_track() else {
        return;
    };
    let idx = queue.current_index().unwrap_or(0);
    let total = queue.tracks().len();
    let lang = env.lang;
    let avail_w = ui.available_width();
    let row_h = CONTINUE_ART_SIZE + tokens::SPACE_MD * 2.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), egui::Sense::hover());
    let row_id = ui.make_persistent_id("home_continue_row");
    let row_resp = ui.interact(row_rect, row_id, egui::Sense::click());
    let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);

    if hovered {
        ui.painter().rect_filled(
            row_rect,
            CornerRadius::same(tokens::RADIUS_CARD),
            pal.bg_hover,
        );
    }

    let art_rect = Rect::from_min_size(
        egui::pos2(
            row_rect.left() + tokens::SPACE_MD,
            row_rect.center().y - CONTINUE_ART_SIZE * 0.5,
        ),
        Vec2::splat(CONTINUE_ART_SIZE),
    );
    let art_url = track.effective_thumbnail_url();
    paint_art_rect(
        ui,
        pal,
        art_rect,
        art_url.as_deref(),
        tokens::RADIUS_ART as f32,
        env.artwork,
    );
    if hovered {
        ui.painter().rect_filled(
            art_rect,
            CornerRadius::same(tokens::RADIUS_ART),
            Color32::from_black_alpha(140),
        );
        let ic = Rect::from_center_size(art_rect.center(), Vec2::splat(tokens::ICON_MD));
        Icon::Play
            .image(tokens::ICON_MD, Color32::WHITE)
            .paint_at(ui, ic);
    }

    let show_resume_btn = avail_w >= 340.0;
    let btn_reserve = if show_resume_btn { 116.0 } else { 0.0 };
    let text_left = art_rect.right() + tokens::SPACE_LG;
    let text_w = (row_rect.right() - text_left - btn_reserve - tokens::SPACE_MD).max(60.0);
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, art_rect.top()),
        egui::pos2(text_left + text_w, art_rect.bottom()),
    );
    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    text_ui.spacing_mut().item_spacing.y = 1.0;
    text_ui.add(
        egui::Label::new(
            egui::RichText::new(tr(lang, Key::HomeContinueListening))
                .font(FontId::proportional(tokens::FONT_CAPTION))
                .color(pal.text_muted),
        )
        .truncate()
        .selectable(false),
    );
    text_ui.add(
        egui::Label::new(
            egui::RichText::new(&track.title)
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_primary),
        )
        .truncate()
        .selectable(false),
    );
    let sub = format!(
        "{} · {}/{}",
        track.primary_artist_name().unwrap_or("-"),
        idx + 1,
        total.max(1)
    );
    text_ui.add(
        egui::Label::new(
            egui::RichText::new(sub)
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        )
        .truncate()
        .selectable(false),
    );

    let mut resume_clicked = false;
    if show_resume_btn {
        let btn_area = Rect::from_min_max(
            egui::pos2(row_rect.right() - btn_reserve, row_rect.top()),
            egui::pos2(row_rect.right() - tokens::SPACE_MD, row_rect.bottom()),
        );
        let mut btn_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(btn_area)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        resume_clicked = buttons::secondary(
            &mut btn_ui,
            pal,
            Some(Icon::Play),
            tr(lang, Key::HomeResume),
            true,
        )
        .clicked();
    }

    if hovered && !resume_clicked {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &row_resp, pal.focus_ring());

    let enter = row_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if resume_clicked || row_resp.clicked() || enter {
        env.actions.push(PlayAction::PlayFromList {
            tracks: queue.tracks().iter().map(Track::from).collect(),
            start_idx: idx,
        });
    }
    if let Some(id) = track.video_id() {
        crate::play_ahead::mark(&row_resp, id);
    }
    attach_context_menu(
        &row_resp,
        || ContextTarget::Track {
            track: Track::from(track),
            queue_list: std::sync::Arc::from(
                queue.tracks().iter().map(Track::from).collect::<Vec<_>>(),
            ),
            row_idx: idx,
        },
        ContextMenuEnv {
            lang,
            playlists: env.playlists,
            sync_queue: env.sync_queue,
            toast: env.toast,
            actions: env.actions,
        },
        None,
    );
    ui.add_space(tokens::SPACE_XL);
}

/// Render borderless skeleton shelves while Home/Browse data is loading.
pub(crate) fn render_skeleton_shelves(ui: &mut egui::Ui, pal: &Palette, msg: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(
            egui::RichText::new(msg)
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        );
    });
    ui.add_space(tokens::SPACE_XL);
    let card_w = shelf_card_width(ui.available_width());
    for shelf_idx in 0..2 {
        let (title_rect, _) = ui.allocate_exact_size(Vec2::new(148.0, 18.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(title_rect, CornerRadius::same(4), pal.bg_elevated);
        ui.add_space(tokens::SPACE_LG);
        egui::ScrollArea::horizontal()
            .id_salt(("home_skeleton_shelf", shelf_idx))
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_LG;
                    for _ in 0..5 {
                        ui.vertical(|ui| {
                            ui.set_width(card_w);
                            ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
                            let (cover, _) =
                                ui.allocate_exact_size(Vec2::splat(card_w), egui::Sense::hover());
                            ui.painter().rect_filled(
                                cover,
                                CornerRadius::same(tokens::RADIUS_ART),
                                pal.bg_elevated,
                            );
                            let (l1, _) = ui.allocate_exact_size(
                                Vec2::new(card_w * 0.78, 13.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(l1, CornerRadius::same(3), pal.bg_elevated);
                            let (l2, _) = ui.allocate_exact_size(
                                Vec2::new(card_w * 0.52, 11.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(l2, CornerRadius::same(3), pal.bg_elevated);
                        });
                    }
                });
            });
        ui.add_space(tokens::SPACE_3XL);
    }
}

/// Render a collapsible bio / album subtitle with comfortable reading width.
pub(crate) fn render_collapsible_subtitle(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    browse_id: &str,
    text: &str,
) {
    let bio_id = egui::Id::new(("dalga_bio_expanded", browse_id));
    let expanded = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(bio_id))
        .unwrap_or(false);
    let long = text.chars().count() > 220 || text.lines().count() > 3;
    ui.vertical(|ui| {
        ui.set_max_width(ui.available_width().min(560.0));
        if long && !expanded {
            let preview: String = text.chars().take(216).collect();
            ui.label(
                egui::RichText::new(format!("{}…", preview.trim_end()))
                    .font(FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
            );
            if buttons::quiet(
                ui,
                pal,
                None,
                crate::i18n::txt(lang, "Daha fazla", "Show more"),
                true,
            )
            .clicked()
            {
                ui.ctx().data_mut(|d| d.insert_temp(bio_id, true));
            }
        } else {
            ui.label(
                egui::RichText::new(text)
                    .font(FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
            );
            if long
                && buttons::quiet(
                    ui,
                    pal,
                    None,
                    crate::i18n::txt(lang, "Daha az", "Show less"),
                    true,
                )
                .clicked()
            {
                ui.ctx().data_mut(|d| d.insert_temp(bio_id, false));
            }
        }
    });
}
