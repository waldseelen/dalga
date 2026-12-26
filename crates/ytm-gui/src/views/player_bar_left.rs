use eframe::egui;
use std::collections::HashSet;
use ytm_core::{PlaylistAccess, PlaylistSummary, Track};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, Named};
use crate::media_source::PlayableItem;
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::sync_queue::SyncQueue;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::menu_layout;
use crate::views::player_bar::PlayerBarOutcome;

pub(super) struct LeftTrackCtx<'a> {
    pub lang: ResolvedLang,
    pub current: Option<&'a PlayableItem>,
    pub queue: &'a PlayQueue,
    pub playlists: &'a [PlaylistSummary],
    pub art_tex: Option<&'a egui::TextureHandle>,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub favorite_ids: &'a HashSet<String>,
}

pub(super) fn render_left_track_info(
    ui: &mut egui::Ui,
    ctx: LeftTrackCtx<'_>,
    out: &mut PlayerBarOutcome,
) {
    let LeftTrackCtx {
        lang,
        current,
        queue,
        playlists,
        art_tex,
        sync_queue,
        toast,
        favorite_ids,
    } = ctx;
    ui.spacing_mut().button_padding = egui::vec2(6.0, 3.0);
    ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_SM;
    ui.spacing_mut().interact_size = egui::vec2(26.0, 22.0);
    let art_size = egui::vec2(42.0, 42.0);
    let art_resp = if let Some(tex) = art_tex {
        let uv = crate::artwork_hires::cover_crop_uv(tex.size_vec2(), art_size);
        let resp = ui.add(
            egui::Image::new((tex.id(), art_size))
                .uv(uv)
                .corner_radius(6.0)
                .sense(egui::Sense::click()),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp
            .clone()
            .on_hover_text(tr(lang, Key::PlayerOpenCover))
            .clicked()
            && current.is_some()
        {
            out.open_lightbox = true;
        }
        Some(resp)
    } else {
        let (rect, resp) = ui.allocate_exact_size(art_size, egui::Sense::click());
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().widgets.inactive.bg_fill);
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
        Icon::Music
            .image(20.0, ui.visuals().weak_text_color())
            .paint_at(ui, icon_rect);
        Some(resp)
    };

    let Some(track) = current else {
        ui.vertical(|ui| {
            ui.label(crate::fonts::semibold(tr(lang, Key::PlayerNotPlaying)).strong());
            ui.small(tr(lang, Key::PlayerPlayHint));
        });
        return;
    };

    if let Some(resp) = art_resp {
        attach_player_track_menu(&resp, track, lang, playlists, sync_queue, toast, out);
    }

    // Keep title + inline Heart/+ tightly grouped next to the artwork (never pushed 500px right).
    let action_w = 64.0;
    let info_w = (ui.available_width() - action_w - 8.0).clamp(90.0, 230.0);
    let info_resp = ui
        .allocate_ui_with_layout(
            egui::vec2(info_w, 42.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(info_w);
                let title_resp = ui.add(
                    egui::Label::new(crate::fonts::semibold(&track.title).strong())
                        .truncate()
                        .sense(egui::Sense::click()),
                );
                if title_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if title_resp.clicked() {
                    out.actions.push(PlayAction::RevealCurrent);
                }
                let artist_name = track.primary_artist_name().unwrap_or("");
                let sub_line = match &track.album {
                    Some(al) if !al.name.is_empty() && !artist_name.is_empty() => {
                        format!("{artist_name} • {}", al.name)
                    }
                    Some(al) if !al.name.is_empty() => al.name.clone(),
                    _ => artist_name.to_string(),
                };
                if !sub_line.is_empty() {
                    let sub_resp = ui.add(
                        egui::Label::new(egui::RichText::new(sub_line).small())
                            .truncate()
                            .sense(egui::Sense::click()),
                    );
                    if sub_resp.clicked() {
                        out.actions.push(PlayAction::OpenTrackLink {
                            item: track.clone(),
                            target: crate::reveal::MetadataLinkTarget::Artist(0),
                        });
                    }
                }
            },
        )
        .response
        .interact(egui::Sense::click());
    attach_player_track_menu(&info_resp, track, lang, playlists, sync_queue, toast, out);

    ui.horizontal(|ui| {
        if track.source.is_remote_account() {
            let liked = queue.is_liked(track.video_id().unwrap_or_default());
            let color = if liked {
                egui::Color32::from_rgb(235, 85, 115)
            } else {
                ui.visuals().weak_text_color()
            };
            if ui
                .add(egui::Button::image(Icon::Heart.image(14.0, color)))
                .named(if liked {
                    tr(lang, Key::PlayerUnlike)
                } else {
                    tr(lang, Key::PlayerLike)
                })
                .clicked()
            {
                out.actions.push(PlayAction::ToggleLike(Track::from(track)));
            }
            ui.menu_button("+", |ui| {
                menu_layout::scroll(ui, |ui| {
                    ui.label(tr(lang, Key::PlayerStageAddTitle));
                    for pl in playlists
                        .iter()
                        .filter(|p| p.access() == PlaylistAccess::EditableOwned)
                    {
                        if ui.button(&pl.title).clicked() {
                            out.stage_add =
                                Some((pl.id.clone(), pl.title.clone(), Track::from(track)));
                            ui.close_menu();
                        }
                    }
                });
            });
        } else {
            let fav = favorite_ids.contains(&track.source.stable_id());
            let color = if fav {
                egui::Color32::from_rgb(235, 85, 115)
            } else {
                ui.visuals().weak_text_color()
            };
            if ui
                .add(egui::Button::image(Icon::Heart.image(14.0, color)))
                .named(if fav {
                    tr(lang, Key::PlayerUnlike)
                } else {
                    tr(lang, Key::PlayerLike)
                })
                .clicked()
            {
                out.toggle_local_favorite = Some(track.source.clone());
            }
        }
    });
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
