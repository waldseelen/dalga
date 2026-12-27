//! Local detail views for Albums, Artists, and Playlists built on the shared V4 track row
//! with origin-preserving playback, one-shot reveal highlight, and `PLAYER_CLEARANCE`.

use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, FontId, Margin, Rect, Stroke, Vec2};
use ytm_store::LocalTrack;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::local_state::play_local_items;
use crate::media_source::PlayableItem;
use crate::play_origin::ListOrigin;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_helpers::format_duration;

#[path = "local_library_rows.rs"]
mod rows;
pub(crate) use rows::show_local_track_rows;

/// Active local detail page stored in `egui::Context` temp data (zero changes to `LocalLibraryState`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LocalDetail {
    Album { album: String, artist: String },
    Artist { artist: String },
    Playlist { id: String, name: String },
}

impl LocalDetail {
    const ID: &'static str = "local_active_detail";

    pub(crate) fn load(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|d| d.get_temp::<Self>(egui::Id::new(Self::ID)))
    }

    pub(crate) fn open(ctx: &egui::Context, detail: Self) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(Self::ID), detail));
    }

    pub(crate) fn clear(ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Self>(egui::Id::new(Self::ID)));
    }
}

/// Render a local Album, Artist, or Playlist track list using [`crate::views::track_row::track_row`].
pub(crate) fn show_detail(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    detail: &LocalDetail,
    tracks: &[&LocalTrack],
    app: &mut YtmGuiApp,
) {
    let (title, subtitle, origin, can_export) = match detail {
        LocalDetail::Album { album, artist } => (
            album.as_str(),
            artist.as_str(),
            ListOrigin::LocalAlbum {
                album: album.clone(),
                artist: artist.clone(),
            },
            false,
        ),
        LocalDetail::Artist { artist } => (
            artist.as_str(),
            txt(lang, "Sanatçı", "Artist"),
            ListOrigin::LocalArtist {
                artist: artist.clone(),
            },
            false,
        ),
        LocalDetail::Playlist { id, name } => (
            name.as_str(),
            txt(lang, "Yerel liste", "Local playlist"),
            ListOrigin::LocalPlaylist { id: id.clone() },
            true,
        ),
    };

    let total_secs: u64 = tracks
        .iter()
        .filter_map(|t| t.duration_sec.map(u64::from))
        .sum();
    let cover_path = tracks.iter().find_map(|t| t.cover_path.as_deref());
    let cover_size = if ui.available_width() < 480.0 {
        64.0
    } else {
        88.0
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        if buttons::icon_button(
            ui,
            pal,
            Icon::ArrowLeft,
            txt(lang, "Geri", "Back"),
            false,
            true,
        )
        .clicked()
        {
            LocalDetail::clear(ui.ctx());
            if let Some(t) = app.reveal.target.as_ref()
                && matches!(
                    t.list,
                    ListOrigin::LocalAlbum { .. }
                        | ListOrigin::LocalArtist { .. }
                        | ListOrigin::LocalPlaylist { .. }
                )
            {
                app.reveal.target = None;
            }
        }
        paint_local_cover(
            ui,
            cover_path,
            Vec2::splat(cover_size),
            pal,
            &mut app.artwork,
        );
        let info_w = (ui.available_width() - tokens::SPACE_SM).max(120.0);
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, cover_size),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), tokens::PRIMARY_BTN_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                        let has = !tracks.is_empty();
                        if buttons::primary(
                            ui,
                            pal,
                            Some(Icon::Play),
                            txt(lang, "Çal", "Play"),
                            has,
                        )
                        .clicked()
                        {
                            let items: Vec<PlayableItem> = tracks
                                .iter()
                                .map(|t| PlayableItem::from_local_track(t))
                                .collect();
                            play_local_items(app, items, origin.clone(), 0);
                        }
                        if buttons::secondary(
                            ui,
                            pal,
                            Some(Icon::Shuffle),
                            txt(lang, "Karıştır", "Shuffle"),
                            has,
                        )
                        .clicked()
                        {
                            let items: Vec<PlayableItem> = tracks
                                .iter()
                                .map(|t| PlayableItem::from_local_track(t))
                                .collect();
                            let seed = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(7, |d| d.as_secs());
                            if let Some(cur) = app
                                .play_queue
                                .start_with_items_from(items, origin.clone(), 0, 1)
                                .cloned()
                            {
                                app.play_queue.toggle_shuffle(seed);
                                crate::playback_ops::start_playing_item(&cur, app);
                            }
                        }
                        if can_export {
                            show_playlist_export_menu(ui, lang, pal, tracks, app);
                        }
                    },
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{subtitle} · {} {} · {}",
                            tracks.len(),
                            tr(lang, Key::LocalTracksSuffix),
                            format_duration(total_secs)
                        ))
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .font(FontId::new(
                                tokens::FONT_PAGE_TITLE,
                                crate::fonts::semibold_family(),
                            ))
                            .color(pal.text_primary),
                    )
                    .truncate(),
                );
            },
        );
    });
    ui.add_space(tokens::SPACE_MD);

    let fields = app.gui_config.inspect_columns.to_track_row_fields();
    show_local_track_rows(
        ui,
        lang,
        pal,
        ("local_detail_rows", title),
        tracks,
        fields,
        origin,
        app,
    );
}

fn show_playlist_export_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    tracks: &[&LocalTrack],
    app: &mut YtmGuiApp,
) {
    let resp = buttons::icon_button(ui, pal, Icon::More, txt(lang, "Diğer", "More"), false, true);
    let popup_id = ui.make_persistent_id("local_detail_more_menu");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(220.0);
            ui.label(
                egui::RichText::new(tr(lang, Key::LocalExportM3u8))
                    .font(FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
            );
            ui.add_space(tokens::SPACE_XS);
            ui.add(
                egui::TextEdit::singleline(&mut app.local_lib.export_path)
                    .hint_text("/path/to/local.m3u8")
                    .margin(Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 4,
                    })
                    .desired_width(196.0),
            );
            ui.add_space(tokens::SPACE_SM);
            let out = app.local_lib.export_path.trim().to_string();
            if buttons::secondary(
                ui,
                pal,
                Some(Icon::Download),
                tr(lang, Key::LocalExportM3u8),
                !out.is_empty(),
            )
            .clicked()
            {
                let _ = app.cmd_tx.send(WorkerCmd::LocalExportPlaylistM3u8 {
                    path: PathBuf::from(out),
                    track_paths: tracks.iter().map(|t| t.path.clone()).collect(),
                });
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );
}

pub(crate) fn paint_local_cover(
    ui: &mut egui::Ui,
    cover_path: Option<&str>,
    size: Vec2,
    pal: &Palette,
    artwork: &mut crate::artwork::ArtworkCache,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let radius = CornerRadius::same(tokens::RADIUS_ART);
    ui.painter().rect_filled(rect, radius, pal.bg_elevated);
    if let Some(p) = cover_path
        && let Some(tex) = artwork.texture_for(ui.ctx(), p)
    {
        egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
            .corner_radius(radius)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
        let ic = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_MD));
        Icon::Music
            .image(tokens::ICON_MD, pal.text_subtle)
            .paint_at(ui, ic);
    }
    rect
}
