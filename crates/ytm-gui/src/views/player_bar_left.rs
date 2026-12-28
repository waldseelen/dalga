//! Left zone of the floating V2 player bar: cover art, metadata links, calm state text, and like.

use eframe::egui::{self, CornerRadius, Rect, Stroke, Vec2};
use std::collections::HashSet;
use ytm_core::{PlaylistSummary, Track};

use super::widgets::{MetaOpts, neutral_icon_button, player_track_metadata};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::media_source::PlayableItem;
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::player::PlayerState;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::player_bar::PlayerBarOutcome;

pub(super) struct LeftTrackCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub current: Option<&'a PlayableItem>,
    pub state: &'a PlayerState,
    pub queue: &'a PlayQueue,
    pub playlists: &'a [PlaylistSummary],
    pub art_tex: Option<&'a egui::TextureHandle>,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub favorite_ids: &'a HashSet<String>,
    pub cover_size: f32,
    pub show_album: bool,
    pub show_like: bool,
}

pub(super) fn render_left_track_info(
    ui: &mut egui::Ui,
    ctx: LeftTrackCtx<'_>,
    out: &mut PlayerBarOutcome,
) {
    let LeftTrackCtx {
        lang,
        pal,
        current,
        state,
        queue,
        playlists,
        art_tex,
        sync_queue,
        toast,
        favorite_ids,
        cover_size,
        show_album,
        show_like,
    } = ctx;
    ui.spacing_mut().item_spacing.x = tokens::SPACE_LG;

    let art_size = Vec2::splat(cover_size);
    let art_resp = render_cover(ui, pal, art_tex, art_size, current.is_some(), lang, out);

    let Some(track) = current else {
        let info_w = ui.available_width().max(60.0);
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, cover_size),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add_space(((cover_size - 32.0) * 0.5).max(0.0));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(tr(lang, Key::PlayerNotPlaying))
                            .size(tokens::FONT_BODY)
                            .color(pal.text_muted),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(tr(lang, Key::PlayerPlayHint))
                            .size(tokens::FONT_SMALL)
                            .color(pal.text_subtle),
                    )
                    .truncate(),
                );
            },
        );
        return;
    };

    attach_player_track_menu(&art_resp, track, lang, playlists, sync_queue, toast, out);

    let like_reserve = if show_like {
        tokens::ICON_TARGET + tokens::SPACE_MD
    } else {
        0.0
    };
    let info_w = (ui.available_width() - like_reserve).max(48.0);
    let info_resp = ui
        .allocate_ui_with_layout(
            Vec2::new(info_w, cover_size),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_max_width(info_w);
                let top_pad = ((cover_size - 36.0) * 0.5).max(0.0);
                ui.add_space(top_pad);
                player_track_metadata(
                    ui,
                    pal,
                    track,
                    MetaOpts {
                        show_album,
                        max_width: info_w,
                        id_salt: egui::Id::new("player_bar_meta"),
                    },
                    &mut out.actions,
                );
                render_inline_state(ui, pal, lang, state, out);
            },
        )
        .response
        .interact(egui::Sense::click());
    attach_player_track_menu(&info_resp, track, lang, playlists, sync_queue, toast, out);

    if show_like {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        let liked = is_track_liked(track, queue, favorite_ids);
        let tip = if liked {
            tr(lang, Key::PlayerUnlike)
        } else {
            tr(lang, Key::PlayerLike)
        };
        if neutral_icon_button(ui, pal, Icon::Heart, tip, liked, true).clicked() {
            if track.source.is_remote_account() {
                out.actions.push(PlayAction::ToggleLike(Track::from(track)));
            } else {
                out.toggle_local_favorite = Some(track.source.clone());
            }
        }
    }
}

pub(super) fn is_track_liked(
    track: &PlayableItem,
    queue: &PlayQueue,
    favorite_ids: &HashSet<String>,
) -> bool {
    if track.source.is_remote_account() {
        queue.is_liked(track.video_id().unwrap_or_default())
    } else {
        favorite_ids.contains(&track.source.stable_id())
    }
}

fn render_cover(
    ui: &mut egui::Ui,
    pal: &Palette,
    art_tex: Option<&egui::TextureHandle>,
    art_size: Vec2,
    has_track: bool,
    lang: ResolvedLang,
    out: &mut PlayerBarOutcome,
) -> egui::Response {
    let radius = CornerRadius::same(tokens::RADIUS_ART);
    if let Some(tex) = art_tex {
        let uv = crate::artwork_hires::cover_crop_uv(tex.size_vec2(), art_size);
        let resp = ui.add(
            egui::Image::new((tex.id(), art_size))
                .uv(uv)
                .corner_radius(radius)
                .sense(if has_track {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                }),
        );
        // Subtle 1 px border keeps pale covers on light theme and dark covers on dark theme crisp.
        ui.painter().rect_stroke(
            resp.rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
        if has_track {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let tip = tr(lang, Key::PlayerOpenCover);
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::ImageButton, true, tip)
            });
            if resp.clone().on_hover_text(tip).clicked() {
                out.open_lightbox = true;
            }
        }
        resp
    } else {
        let (rect, resp) = ui.allocate_exact_size(art_size, egui::Sense::click());
        ui.painter().rect_filled(rect, radius, pal.bg_elevated);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_LG));
        Icon::Music
            .image(tokens::ICON_LG, pal.text_subtle)
            .paint_at(ui, icon_rect);
        resp
    }
}

fn render_inline_state(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    state: &PlayerState,
    out: &mut PlayerBarOutcome,
) {
    match state {
        PlayerState::Error(err) => {
            let err = crate::notices::localize(lang, err);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
                let msg_resp = ui.add(
                    egui::Label::new(
                        egui::RichText::new(err.as_ref())
                            .size(tokens::FONT_CAPTION)
                            .color(pal.status_err),
                    )
                    .truncate(),
                );
                msg_resp.on_hover_text(err.as_ref());
                let retry = ui.add(
                    egui::Button::new(
                        egui::RichText::new(tr(lang, Key::BrowseRetry))
                            .size(tokens::FONT_CAPTION)
                            .color(pal.text_primary),
                    )
                    .frame(false),
                );
                if retry.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if retry.clicked() {
                    out.toggle_pause = true;
                }
            });
        }
        PlayerState::Offline => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
                ui.label(
                    egui::RichText::new(txt(lang, "Çevrimdışı", "Offline"))
                        .size(tokens::FONT_CAPTION)
                        .color(pal.status_err),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(tr(lang, Key::BrowseRetry))
                                .size(tokens::FONT_CAPTION)
                                .color(pal.text_primary),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    out.toggle_pause = true;
                }
            });
        }
        _ => {}
    }
}

fn attach_player_track_menu(
    resp: &egui::Response,
    track: &PlayableItem,
    lang: ResolvedLang,
    playlists: &[PlaylistSummary],
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    out: &mut PlayerBarOutcome,
) {
    attach_context_menu(
        resp,
        || {
            let t = Track::from(track);
            ContextTarget::Track {
                queue_list: std::sync::Arc::from([t.clone()]),
                track: t,
                row_idx: 0,
            }
        },
        ContextMenuEnv {
            lang,
            playlists,
            sync_queue,
            toast,
            actions: &mut out.actions,
        },
        None,
    );
}
