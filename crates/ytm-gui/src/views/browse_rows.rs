//! Full-width `flat-dense` track rows for Home shelves and Browse pages with right-aligned hover actions.

use eframe::egui;
use ytm_core::{PlaylistAccess, Track};

use crate::i18n::txt;
use crate::icons::{Icon, icon_button, icon_text_button};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::sync_queue::StagedOp;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::home_cards::{ShelfUiEnv, paint_art_box};
use crate::views::inspect_helpers::format_duration;
use crate::views::menu_layout;

pub(crate) fn render_track_row(
    ui: &mut egui::Ui,
    track: &Track,
    list: &[Track],
    idx: usize,
    env: &mut ShelfUiEnv<'_>,
) {
    let total_w = ui.available_width();
    let row_h = 30.0;
    let (rect, row_resp) = ui.allocate_exact_size(egui::vec2(total_w, row_h), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return; // scrolled out: only its space matters
    }
    let hovered = row_resp.hovered()
        || ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|pos| rect.contains(pos));
    if hovered {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().widgets.hovered.bg_fill);
    }
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.bottom() - 0.5),
            egui::pos2(rect.right(), rect.bottom() - 0.5),
        ],
        egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    crate::play_ahead::mark(&row_resp, &track.video_id);
    if row_resp.double_clicked() {
        env.actions.push(PlayAction::PlayFromList {
            tracks: list.to_vec(),
            start_idx: idx,
        });
    }
    attach_context_menu(
        &row_resp,
        || ContextTarget::Track {
            track: track.clone(),
            queue_list: std::sync::Arc::from(list.to_vec()),
            row_idx: idx,
        },
        ContextMenuEnv {
            lang: env.lang,
            playlists: env.playlists,
            sync_queue: env.sync_queue,
            toast: env.toast,
            actions: env.actions,
        },
        None,
    );

    let actions_w = 220.0;
    let info_w = (total_w - actions_w - 12.0).max(160.0);
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.allocate_ui_with_layout(
        egui::vec2(info_w, row_h - 4.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            if icon_button(ui, Icon::Play, 12.0, true, "Play track").clicked() {
                env.actions.push(PlayAction::PlayFromList {
                    tracks: list.to_vec(),
                    start_idx: idx,
                });
            }
            if let Some(url) = track.effective_thumbnail_url() {
                paint_art_box(ui, &url, egui::vec2(22.0, 22.0), env.artwork);
            }
            let title_resp = ui
                .add(
                    egui::Label::new(egui::RichText::new(&track.title).strong())
                        .truncate()
                        .sense(egui::Sense::click()),
                )
                .on_hover_text("Double-click to play • Right-click for menu");
            crate::play_ahead::mark(&title_resp, &track.video_id);
            if title_resp.double_clicked() {
                env.actions.push(PlayAction::PlayFromList {
                    tracks: list.to_vec(),
                    start_idx: idx,
                });
            }
            if let Some(artist) = track.artists.first() {
                ui.small("—");
                if let Some(bid) = &artist.browse_id {
                    if ui.link(&artist.name).clicked() {
                        env.actions.push(PlayAction::OpenBrowse(bid.clone()));
                    }
                } else {
                    ui.add(egui::Label::new(egui::RichText::new(&artist.name).small()).truncate());
                }
            }
            if let Some(album) = &track.album {
                ui.small("•");
                if let Some(bid) = &album.browse_id {
                    if ui.link(&album.name).clicked() {
                        env.actions.push(PlayAction::OpenBrowse(bid.clone()));
                    }
                } else {
                    ui.add(egui::Label::new(egui::RichText::new(&album.name).small()).truncate());
                }
            }
        },
    );

    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(dur) = track.duration_sec {
            ui.label(
                egui::RichText::new(format_duration(u64::from(dur)))
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
        }
        if hovered {
            let has_editable = env
                .playlists
                .iter()
                .any(|p| p.access() == PlaylistAccess::EditableOwned);
            if has_editable {
                ui.menu_button(txt(env.lang, "+ Beklet", "+ Stage"), |ui| {
                    menu_layout::scroll(ui, |ui| {
                        for dest in env
                            .playlists
                            .iter()
                            .filter(|p| p.access() == PlaylistAccess::EditableOwned)
                        {
                            if ui.button(&dest.title).clicked() {
                                let eid = env.sync_queue.push(StagedOp::AddTracks {
                                    playlist_id: dest.id.clone(),
                                    playlist_title: dest.title.clone(),
                                    tracks: vec![track.clone()],
                                    allow_duplicates: false,
                                });
                                let staged = txt(env.lang, "Beklemeye alındı", "Staged");
                                *env.toast = Some(ToastState::staged(
                                    format!("{staged} '{}' -> '{}'", track.title, dest.title),
                                    Some(eid),
                                ));
                                ui.close_menu();
                            }
                        }
                    });
                });
            }
            if icon_button(ui, Icon::Radio, 12.0, true, "Start Radio").clicked() {
                env.actions.push(PlayAction::StartRadio(track.clone()));
            }
            if ui
                .small_button("+Q")
                .on_hover_text("Add to queue")
                .clicked()
            {
                env.actions.push(PlayAction::AppendQueue(track.clone()));
            }
            if icon_text_button(ui, Icon::Next, "Next", 12.0, true).clicked() {
                env.actions.push(PlayAction::PlayNext(track.clone()));
            }
        }
    });
}
