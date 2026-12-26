//! Local detail views for Albums, Artists, and Playlists built on the shared V4 track row
//! with origin-preserving playback, one-shot reveal highlight, and `PLAYER_CLEARANCE`.

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, CornerRadius, FontId, Rect, Stroke, Vec2};
use ytm_store::LocalTrack;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::local_state::play_local_items;
use crate::media_source::PlayableItem;
use crate::play_intent::{ClickIntent, click_intent, is_current_file};
use crate::play_origin::ListOrigin;
use crate::reveal::{MetadataLinkTarget, open_track_link};
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_helpers::{fmt_duration_buf, format_duration};
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row, track_row_header,
};
use crate::views::track_row_scroll::{paint_reveal_highlight, scroll_rows_with_clearance};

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

/// Render a local Album, Artist, or Playlist track list using [`track_row`].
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

    ui.horizontal(|ui| {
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
        }
        paint_local_cover(ui, cover_path, Vec2::splat(64.0), pal, &mut app.artwork);
        ui.add_space(tokens::SPACE_SM);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{subtitle} · {} {} · {}",
                    tracks.len(),
                    tr(lang, Key::LocalTracksSuffix),
                    format_duration(total_secs)
                ))
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                let has = !tracks.is_empty();
                if buttons::primary(ui, pal, Some(Icon::Play), txt(lang, "Çal", "Play"), has)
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
                    let out = app.local_lib.export_path.trim().to_string();
                    if buttons::quiet(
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
                    }
                }
            });
        });
    });
    ui.add_space(tokens::SPACE_SM);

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

/// Shared V4 track row renderer for local songs, favorites, album/artist details, and playlists.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_local_track_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    id_salt: impl std::hash::Hash,
    tracks: &[&LocalTrack],
    fields: TrackRowFields,
    origin: ListOrigin,
    app: &mut YtmGuiApp,
) {
    let now = Instant::now();
    let mut scroll_to = None;
    let mut highlight_row = None;
    // Only built while a reveal is active, never on an ordinary frame.
    let path_ids = || -> Vec<&str> { tracks.iter().map(|t| t.path.as_str()).collect() };

    if let Some(target) = app.reveal.consume_matching(now, |o| o == &origin)
        && let Some(idx) = target.entry.find_in_ids(&path_ids())
    {
        scroll_to = Some(idx);
        highlight_row = Some(idx);
        ui.ctx()
            .request_repaint_after(crate::reveal::REVEAL_HIGHLIGHT_DURATION);
    } else if let Some((entry, remaining)) = app.reveal.active_highlight(now, |o| o == &origin) {
        highlight_row = entry.find_in_ids(&path_ids());
        ui.ctx().request_repaint_after(remaining);
    }

    let snap = app.player.snapshot();
    let is_playing_state = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let current_src = snap.current_source.clone();

    track_row_header(ui, pal, lang, fields, true);

    let mut play_idx: Option<usize> = None;
    let mut toggle_pause = false;
    let mut open_link: Option<(PlayableItem, MetadataLinkTarget)> = None;

    scroll_rows_with_clearance(
        ui,
        id_salt,
        fields.row_height(),
        tracks.len(),
        scroll_to,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            let mut dur_buf = [0u8; 16];
            for idx in range {
                let t = &tracks[idx];
                let current = is_current_file(current_src.as_ref(), &t.path);
                let play_state = if !current {
                    RowPlayState::Idle
                } else if is_playing_state {
                    RowPlayState::Playing
                } else {
                    RowPlayState::Paused
                };
                let artwork_id = if fields.cover {
                    t.cover_path
                        .as_deref()
                        .and_then(|p| app.artwork.texture_for(ui.ctx(), p))
                        .map(egui::TextureHandle::id)
                } else {
                    None
                };
                let artists = [t.artist.as_str()];
                let row_in = TrackRowInput {
                    id: egui::Id::new(("local_v4_row", idx, &t.path)),
                    number: Some(idx + 1),
                    artwork: artwork_id,
                    title: &t.title,
                    artists: &artists,
                    album: (!t.album.is_empty()).then_some(t.album.as_str()),
                    duration: t
                        .duration_sec
                        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf)),
                    media_type: Some("Local"),
                    track_id: Some(t.path.as_str()),
                    play_state,
                    unavailable: false,
                    selected: false,
                    fields,
                };
                let out = track_row(ui, pal, lang, &row_in);
                if highlight_row == Some(idx) {
                    paint_reveal_highlight(ui, out.response.rect, pal);
                }
                match out.action {
                    TrackRowAction::None
                    | TrackRowAction::RowClicked { .. }
                    | TrackRowAction::MenuRequested => {}
                    TrackRowAction::PlayPause => {
                        if current {
                            toggle_pause = true;
                        } else {
                            play_idx = Some(idx);
                        }
                    }
                    TrackRowAction::RowDoubleClicked => {
                        play_idx = Some(idx);
                    }
                    TrackRowAction::ArtistClicked(i) => {
                        open_link = Some((
                            PlayableItem::from_local_track(t),
                            MetadataLinkTarget::Artist(i),
                        ));
                    }
                    TrackRowAction::AlbumClicked => {
                        open_link =
                            Some((PlayableItem::from_local_track(t), MetadataLinkTarget::Album));
                    }
                }
            }
        },
    );

    if toggle_pause {
        crate::transport::play_pause(app);
    } else if let Some(idx) = play_idx {
        let current = is_current_file(snap.current_source.as_ref(), &tracks[idx].path);
        if click_intent(current, &snap.state) == ClickIntent::Play || !current {
            let items: Vec<PlayableItem> = tracks
                .iter()
                .map(|t| PlayableItem::from_local_track(t))
                .collect();
            play_local_items(app, items, origin, idx);
        }
    }
    if let Some((item, target)) = open_link {
        open_track_link(&item, target, app);
    }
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
