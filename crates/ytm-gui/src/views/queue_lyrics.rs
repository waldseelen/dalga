use std::time::Instant;

use eframe::egui;
use ytm_core::{PlaylistPrivacy, Track};

use crate::app::YtmGuiApp;
use crate::i18n::txt;
use crate::icons::Icon;
use crate::interaction::{auto_scroll_on_drag, paint_drag_ghost};
use crate::navigation::ToastState;
use crate::play_queue::RepeatMode;
use crate::playback_ops::{PlayAction, start_playing_item};
use crate::reveal::MetadataLinkTarget;
use crate::sync_queue::StagedOp;
use crate::tokens;
use crate::views::buttons;
use crate::views::context_menu::{
    ContextMenuEnv, ContextTarget, QueueContextExtras, attach_context_menu_ex,
};
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::track_row::{RowPlayState, TrackRowAction, TrackRowInput, track_row};
use crate::views::track_row_scroll::{paint_reveal_highlight, scroll_rows_with_clearance};

const LYRICS_MIN_WIDTH: f32 = 240.0;
const QUEUE_MIN_WIDTH: f32 = 320.0;

#[derive(Clone, Copy)]
struct QueueDragPayload {
    from_idx: usize,
}

/// Render live Play Queue management alongside InnerTube Lyrics panel.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let avail = ui.available_width();
    egui::SidePanel::right("queue_lyrics_split")
        .resizable(true)
        .default_width((avail * 0.45).max(LYRICS_MIN_WIDTH))
        .width_range(LYRICS_MIN_WIDTH..=(avail - QUEUE_MIN_WIDTH).max(LYRICS_MIN_WIDTH))
        .show_inside(ui, |ui| {
            crate::views::lyrics_panel::show_lyrics_section(ui, app);
        });
    egui::CentralPanel::default().show_inside(ui, |ui| {
        actions.extend(show_queue_section(ui, app));
    });
    actions
}

/// Render the Play Queue panel (reused by both `GuiTab::QueueLyrics` and the right drawer).
pub(crate) fn show_queue_section(ui: &mut egui::Ui, app: &mut YtmGuiApp) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let mut jump_to: Option<usize> = None;
    let mut move_pair: Option<(usize, usize)> = None;
    let mut remove_idx: Option<usize> = None;
    let lang = app.lang();
    let pal = app.theme_state.palette;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
        let heading = txt(lang, "Çalma Sırası", "Play Queue");
        ui.label(
            egui::RichText::new(format!("{heading} ({})", app.play_queue.tracks().len()))
                .font(egui::FontId::new(
                    tokens::FONT_SECTION,
                    crate::fonts::semibold_family(),
                ))
                .color(pal.text_primary),
        );
        if buttons::icon_button(
            ui,
            &pal,
            Icon::Shuffle,
            txt(lang, "Karışık", "Shuffle"),
            app.play_queue.is_shuffle(),
            true,
        )
        .clicked()
        {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(7, |d| d.as_secs());
            app.play_queue.toggle_shuffle(seed);
        }
        let rep = app.play_queue.repeat_mode();
        let rep_label = match rep {
            RepeatMode::Off => txt(lang, "Tekrar: kapalı", "Repeat: off"),
            RepeatMode::All => txt(lang, "Tekrar: tümü", "Repeat: all"),
            RepeatMode::One => txt(lang, "Tekrar: tek", "Repeat: one"),
        };
        if buttons::icon_button(
            ui,
            &pal,
            rep.icon_kind(),
            rep_label,
            rep != RepeatMode::Off,
            true,
        )
        .clicked()
        {
            app.play_queue.cycle_repeat();
        }
        if let Some(cur) = app.play_queue.current_track().cloned()
            && buttons::quiet(
                ui,
                &pal,
                Some(Icon::Radio),
                txt(lang, "Radyo Başlat", "Start Radio"),
                true,
            )
            .clicked()
        {
            actions.push(PlayAction::StartRadio(Track::from(&cur)));
        }
        if !app.play_queue.tracks().is_empty()
            && buttons::quiet(
                ui,
                &pal,
                Some(Icon::Plus),
                txt(lang, "Liste olarak ekle", "Save as playlist"),
                true,
            )
            .on_hover_text(txt(
                lang,
                "Sıradaki şarkılardan yeni özel liste hazırla; Eşitleme'de onaylayınca oluşur",
                "Stage current play queue as a new private playlist in Sync",
            ))
            .clicked()
        {
            let tracks: Vec<Track> = app.play_queue.tracks().iter().map(Track::from).collect();
            let title = format!("Queue Mix ({})", tracks.len());
            let eid = app.sync_queue.push(StagedOp::CreatePlaylist {
                title: title.clone(),
                description: "Saved from Dalga Play Queue".to_string(),
                privacy: PlaylistPrivacy::Private,
                tracks,
            });
            app.toast = Some(ToastState::staged(
                format!("Staged '{title}' in Sync."),
                Some(eid),
            ));
        }
        if !app.play_queue.tracks().is_empty()
            && buttons::quiet(ui, &pal, None, txt(lang, "Temizle", "Clear"), true).clicked()
        {
            app.play_queue.clear();
            app.player.stop();
            let done = txt(lang, "Çalma sırası temizlendi.", "Play queue cleared.");
            app.toast = Some(ToastState::info(true, done));
        }
    });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();

    if app.play_queue.tracks().is_empty() {
        ui.add_space(tokens::SPACE_SM);
        ui.label(
            egui::RichText::new(txt(
                lang,
                "Sıra boş. Ana Sayfa, Ara veya bir listeden şarkı çalınca burada görünür.",
                "The queue is empty. Play a song from Home, Search or a playlist to fill it.",
            ))
            .color(pal.text_muted),
        );
    } else {
        render_queue_rows(
            ui,
            app,
            &mut jump_to,
            &mut move_pair,
            &mut remove_idx,
            &mut actions,
        );
    }

    if let Some((from, to)) = move_pair {
        app.play_queue.move_item(from, to);
    }
    if let Some(idx) = remove_idx {
        app.play_queue.remove(idx);
    }
    if let Some(idx) = jump_to
        && let Some(track) = app.play_queue.jump_to(idx).cloned()
    {
        start_playing_item(&track, app);
    }
    actions
}

fn render_queue_rows(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    jump_to: &mut Option<usize>,
    move_pair: &mut Option<(usize, usize)>,
    remove_idx: &mut Option<usize>,
    actions: &mut Vec<PlayAction>,
) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let cur_idx = app.play_queue.current_index();
    let is_playing_state = matches!(
        app.player.snapshot().state,
        crate::player::PlayerState::Playing { .. }
    );
    let tracks = app.play_queue.tracks();
    let len = tracks.len();
    let mut fields = app.gui_config.inspect_columns.to_track_row_fields();
    // Queue drawers are narrow; keep album inline only via TrackRow's narrow rule.
    if ui.available_width() < tokens::ROW_NARROW_BELOW {
        fields.album = false;
    }

    // One-shot reveal scroll/highlight inside the queue without stealing pending targets from
    // origin views when the queue is open as a side drawer.
    let now = Instant::now();
    let mut scroll_to = None;
    let mut highlight_row = None;
    let queue_scroll_id = egui::Id::new("queue_reveal_scrolled");
    if let Some((entry, remaining)) = app.reveal.active_highlight(now, |_| true) {
        let matched = tracks.iter().position(|t| {
            entry
                .set_video_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .is_some_and(|sv| t.set_video_id.as_deref() == Some(sv))
                || (!entry.item_id.is_empty() && t.video_id() == Some(entry.item_id.as_str()))
        });
        if let Some(idx) = matched {
            highlight_row = Some(idx);
            let last_key = ui.ctx().data(|d| d.get_temp::<String>(queue_scroll_id));
            let key = format!("{}:{idx}", entry.item_id);
            if last_key.as_deref() != Some(key.as_str()) {
                scroll_to = Some(idx);
                ui.ctx().data_mut(|d| d.insert_temp(queue_scroll_id, key));
            }
            ui.ctx().request_repaint_after(remaining);
        }
    } else if ui
        .ctx()
        .data(|d| d.get_temp::<String>(queue_scroll_id))
        .is_some()
    {
        ui.ctx().data_mut(|d| d.remove::<String>(queue_scroll_id));
    }

    let clip = ui.available_rect_before_wrap();
    auto_scroll_on_drag(ui, clip);
    if let Some(payload) = egui::DragAndDrop::payload::<QueueDragPayload>(ui.ctx())
        && let Some(t) = tracks.get(payload.from_idx)
    {
        paint_drag_ghost(ui.ctx(), &t.title);
    }

    scroll_rows_with_clearance(
        ui,
        "queue_v4_scroll",
        fields.row_height(),
        len,
        scroll_to,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            let mut artist_buf: Vec<&str> = Vec::with_capacity(4);
            let mut dur_buf = [0u8; 16];
            for idx in range {
                let t = &tracks[idx];
                let active = cur_idx == Some(idx);
                let play_state = if !active {
                    RowPlayState::Idle
                } else if is_playing_state {
                    RowPlayState::Playing
                } else {
                    RowPlayState::Paused
                };
                artist_buf.clear();
                for a in &t.artists {
                    artist_buf.push(a.name.as_str());
                }
                let artwork_id = if fields.cover {
                    t.effective_thumbnail_url()
                        .and_then(|url| app.artwork.texture_for(ui.ctx(), &url))
                        .map(egui::TextureHandle::id)
                } else {
                    None
                };
                let row_in = TrackRowInput {
                    id: egui::Id::new(("queue_v4_row", idx, t.source.stable_id())),
                    number: Some(idx + 1),
                    artwork: artwork_id,
                    title: &t.title,
                    artists: &artist_buf,
                    album: t.album.as_ref().map(|a| a.name.as_str()),
                    duration: t
                        .duration_sec
                        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf)),
                    media_type: Some(match t.source {
                        crate::media_source::MediaSource::YouTube { .. } => "YT",
                        crate::media_source::MediaSource::Radio { .. } => "Radio",
                        crate::media_source::MediaSource::LocalFile { .. } => "Local",
                        crate::media_source::MediaSource::Video { .. } => "Video",
                    }),
                    track_id: t.video_id(),
                    play_state,
                    unavailable: false,
                    selected: active,
                    fields,
                };
                let out = track_row(ui, &pal, lang, &row_in);
                let resp = &out.response;
                if let Some(id) = t.video_id() {
                    crate::play_ahead::mark(resp, id);
                }
                if highlight_row == Some(idx) {
                    paint_reveal_highlight(ui, resp.rect, &pal);
                }

                // Drag to reorder queue entries.
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), QueueDragPayload { from_idx: idx });
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if resp.dnd_hover_payload::<QueueDragPayload>().is_some() {
                    ui.painter().hline(
                        resp.rect.x_range(),
                        resp.rect.top() + 1.0,
                        egui::Stroke::new(2.0_f32, pal.selection_border),
                    );
                }
                if let Some(p) = resp.dnd_release_payload::<QueueDragPayload>()
                    && p.from_idx != idx
                {
                    *move_pair = Some((p.from_idx, idx));
                }

                let mut open_menu = false;
                match out.action {
                    TrackRowAction::None | TrackRowAction::RowClicked { .. } => {}
                    TrackRowAction::PlayPause => {
                        if active {
                            actions.push(PlayAction::TogglePause);
                        } else {
                            *jump_to = Some(idx);
                        }
                    }
                    TrackRowAction::RowDoubleClicked => {
                        *jump_to = Some(idx);
                    }
                    TrackRowAction::ArtistClicked(artist_idx) => {
                        actions.push(PlayAction::OpenTrackLink {
                            item: t.clone(),
                            target: MetadataLinkTarget::Artist(artist_idx),
                        });
                    }
                    TrackRowAction::AlbumClicked => {
                        actions.push(PlayAction::OpenTrackLink {
                            item: t.clone(),
                            target: MetadataLinkTarget::Album,
                        });
                    }
                    TrackRowAction::MenuRequested => {
                        open_menu = true;
                    }
                }

                attach_context_menu_ex(
                    ui,
                    resp,
                    open_menu,
                    || ContextTarget::Track {
                        track: Track::from(t),
                        queue_list: tracks.iter().map(Track::from).collect(),
                        row_idx: idx,
                    },
                    ContextMenuEnv {
                        lang,
                        playlists,
                        sync_queue: &mut app.sync_queue,
                        toast: &mut app.toast,
                        actions,
                    },
                    None,
                    Some(QueueContextExtras {
                        idx,
                        len,
                        move_pair,
                        remove_idx,
                    }),
                );
            }
        },
    );
}
