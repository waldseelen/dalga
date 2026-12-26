use eframe::egui;
use egui_extras::{Column, TableBuilder};
use ytm_core::{PlaylistPrivacy, Track};

use crate::app::YtmGuiApp;
use crate::i18n::txt;
use crate::icons::{Icon, icon_button, icon_text_button};
use crate::navigation::ToastState;
use crate::play_queue::RepeatMode;
use crate::playback_ops::{PlayAction, start_playing_item};
use crate::sync_queue::StagedOp;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::inspect_helpers::format_duration;

const LYRICS_MIN_WIDTH: f32 = 240.0;
const QUEUE_MIN_WIDTH: f32 = 320.0;

/// Render live Play Queue management alongside InnerTube Lyrics panel.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    // Lyrics sit in a side panel so the divider can be dragged; the queue takes the rest.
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

    ui.horizontal_wrapped(|ui| {
        let heading = txt(lang, "Çalma Sırası", "Play Queue");
        ui.heading(format!("{heading} ({})", app.play_queue.tracks().len()));
        if ui
            .add(
                egui::Button::image_and_text(
                    Icon::Shuffle.image(14.0, ui.visuals().text_color()),
                    txt(lang, "Karışık", "Shuffle"),
                )
                .selected(app.play_queue.is_shuffle()),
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
        if icon_text_button(ui, rep.icon_kind(), rep_label, 14.0, true).clicked() {
            app.play_queue.cycle_repeat();
        }
        if let Some(cur) = app.play_queue.current_track().cloned()
            && icon_text_button(
                ui,
                Icon::Radio,
                txt(lang, "Radyo Başlat", "Start Radio"),
                14.0,
                true,
            )
            .clicked()
        {
            actions.push(PlayAction::StartRadio(Track::from(&cur)));
        }
        if !app.play_queue.tracks().is_empty()
            && ui
                .button(txt(lang, "+ Liste Olarak Ekle", "+ Stage as Playlist"))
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
        if !app.play_queue.tracks().is_empty() && ui.button(txt(lang, "Temizle", "Clear")).clicked()
        {
            app.play_queue.clear();
            app.player.stop();
            let done = txt(lang, "Çalma sırası temizlendi.", "Play queue cleared.");
            app.toast = Some(ToastState::info(true, done));
        }
    });
    ui.separator();

    if app.play_queue.tracks().is_empty() {
        ui.label(txt(
            lang,
            "Sıra boş. Ana Sayfa, Ara veya bir listeden şarkı çalınca burada görünür.",
            "The queue is empty. Play a song from Home, Search or a playlist to fill it.",
        ));
    } else {
        render_queue_table(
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

fn render_queue_table(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    jump_to: &mut Option<usize>,
    move_pair: &mut Option<(usize, usize)>,
    remove_idx: &mut Option<usize>,
    actions: &mut Vec<PlayAction>,
) {
    let lang = app.lang();
    let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let cur_idx = app.play_queue.current_index();
    let tracks = app.play_queue.tracks();
    let len = tracks.len();
    let table_h = ui.available_height().max(120.0);

    ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
        TableBuilder::new(ui)
            .id_salt("queue_table")
            .striped(true)
            .column(Column::exact(38.0))
            .column(Column::exact(24.0))
            .column(Column::remainder().clip(true))
            .column(Column::exact(44.0))
            // Three icon buttons: narrower than this hides "Remove" behind the lyrics divider.
            .column(Column::exact(104.0))
            .body(|body| {
                body.rows(26.0, tracks.len(), |mut row| {
                    let idx = row.index();
                    let t = &tracks[idx];
                    let active = cur_idx == Some(idx);
                    row.set_selected(active);

                    row.col(|ui| {
                        let active_col = ui.visuals().selection.stroke.color;
                        let resp = if active {
                            ui.add(egui::Button::image_and_text(
                                Icon::Play.image(12.0, active_col),
                                egui::RichText::new(format!("{}", idx + 1))
                                    .strong()
                                    .color(active_col),
                            ))
                        } else {
                            ui.small_button(format!("{}", idx + 1))
                        };
                        if resp.clicked() {
                            *jump_to = Some(idx);
                        }
                    });

                    row.col(|ui| {
                        if let Some(url) = t.effective_thumbnail_url()
                            && let Some(tex) = app.artwork.texture_for(ui.ctx(), &url)
                        {
                            ui.add(
                                egui::Image::new((tex.id(), egui::vec2(20.0, 20.0)))
                                    .corner_radius(3.0),
                            );
                        }
                    });

                    row.col(|ui| {
                        let text =
                            format!("{} — {}", t.title, t.primary_artist_name().unwrap_or("-"));
                        let resp = ui.add(
                            egui::Label::new(if active {
                                egui::RichText::new(text).strong()
                            } else {
                                egui::RichText::new(text)
                            })
                            .truncate()
                            .sense(egui::Sense::click()),
                        );
                        if let Some(id) = t.video_id() {
                            crate::play_ahead::mark(&resp, id);
                        }
                        if resp.double_clicked() {
                            *jump_to = Some(idx);
                        }
                        attach_context_menu(
                            &resp,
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
                        );
                    });

                    row.col(|ui| {
                        if let Some(d) = t.duration_sec {
                            ui.small(format_duration(u64::from(d)));
                        }
                    });

                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let up = txt(lang, "Yukarı taşı", "Move Up");
                            if icon_button(ui, Icon::ArrowUp, 12.0, idx > 0, up).clicked() {
                                *move_pair = Some((idx, idx - 1));
                            }
                            let down = txt(lang, "Aşağı taşı", "Move Down");
                            if icon_button(ui, Icon::ArrowDown, 12.0, idx + 1 < len, down).clicked()
                            {
                                *move_pair = Some((idx, idx + 1));
                            }
                            let out = txt(lang, "Sıradan çıkar", "Remove from queue");
                            if icon_button(ui, Icon::Close, 12.0, true, out).clicked() {
                                *remove_idx = Some(idx);
                            }
                        });
                    });
                });
            });
    });
}
