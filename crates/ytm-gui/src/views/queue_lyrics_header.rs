//! Header row and narrow-width tab switcher for the Queue & Lyrics page.

use eframe::egui;
use ytm_core::{PlaylistPrivacy, Track};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::notices::localize;
use crate::play_queue::RepeatMode;
use crate::playback_ops::PlayAction;
use crate::sync_queue::StagedOp;
use crate::tokens;
use crate::views::{buttons, menu_layout};

/// Active tab when the Queue & Lyrics page is narrower than [`SPLIT_BELOW_WIDTH`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum NarrowTab {
    #[default]
    Queue,
    Lyrics,
}

const NARROW_HEADER_MENU_BELOW: f32 = 620.0;
const TAB_STATE_SALT: &str = "queue_lyrics_narrow_tab";

/// Read the active narrow-mode tab persisted in egui temporary memory.
pub(super) fn load_narrow_tab(ctx: &egui::Context) -> NarrowTab {
    ctx.data(|d| {
        d.get_temp::<NarrowTab>(egui::Id::new(TAB_STATE_SALT))
            .unwrap_or(NarrowTab::Queue)
    })
}

/// Persist the active narrow-mode tab in egui temporary memory.
pub(super) fn store_narrow_tab(ctx: &egui::Context, tab: NarrowTab) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(TAB_STATE_SALT), tab));
}

/// Render the Queue / Lyrics tab bar shown when the page width is below 700 pt.
pub(super) fn render_tab_bar(ui: &mut egui::Ui, app: &YtmGuiApp, active: NarrowTab) -> NarrowTab {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let mut next = active;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        let q_label = format!(
            "{} ({})",
            tr(lang, Key::PlayerQueue),
            app.play_queue.tracks().len()
        );
        let q_resp = if active == NarrowTab::Queue {
            buttons::secondary(ui, &pal, Some(Icon::ListMusic), &q_label, true)
        } else {
            buttons::quiet(ui, &pal, Some(Icon::ListMusic), &q_label, true)
        };
        if q_resp.clicked() {
            next = NarrowTab::Queue;
        }
        let l_resp = if active == NarrowTab::Lyrics {
            buttons::secondary(ui, &pal, Some(Icon::Mic), tr(lang, Key::PlayerLyrics), true)
        } else {
            buttons::quiet(ui, &pal, Some(Icon::Mic), tr(lang, Key::PlayerLyrics), true)
        };
        if l_resp.clicked() {
            next = NarrowTab::Lyrics;
        }
    });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    ui.add_space(tokens::SPACE_XS);
    next
}

/// Render the Play Queue header. On narrow widths secondary actions fold into a `…` menu
/// so controls stay on one crisp line even at 125 % UI scale.
pub(super) fn render_queue_header(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    actions: &mut Vec<PlayAction>,
) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let compact = ui.available_width() < NARROW_HEADER_MENU_BELOW;
    let has_tracks = !app.play_queue.tracks().is_empty();
    let has_current = app.play_queue.current_track().is_some();

    let mut do_radio = false;
    let mut do_save = false;
    let mut do_clear = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        let heading = txt(lang, "Çalma Sırası", "Play Queue");
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("{heading} ({})", app.play_queue.tracks().len()))
                    .font(egui::FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
            if compact {
                let more = buttons::icon_button(
                    ui,
                    &pal,
                    Icon::More,
                    txt(lang, "Sıra seçenekleri", "Queue options"),
                    false,
                    has_tracks || has_current,
                );
                let popup_id = ui.make_persistent_id("queue_header_menu");
                if more.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    popup_id,
                    &more,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(180.0);
                        menu_layout::scroll(ui, |ui| {
                            if has_current
                                && ui
                                    .button(txt(lang, "Radyo Başlat", "Start Radio"))
                                    .clicked()
                            {
                                do_radio = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if has_tracks
                                && ui
                                    .button(txt(lang, "Liste olarak ekle", "Save as playlist"))
                                    .clicked()
                            {
                                do_save = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if has_tracks && ui.button(txt(lang, "Temizle", "Clear")).clicked() {
                                do_clear = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                        });
                    },
                );
            } else {
                if has_tracks
                    && buttons::quiet(ui, &pal, None, txt(lang, "Temizle", "Clear"), true).clicked()
                {
                    do_clear = true;
                }
                if has_tracks
                    && buttons::quiet(
                        ui,
                        &pal,
                        Some(Icon::Plus),
                        txt(lang, "Liste olarak ekle", "Save as playlist"),
                        true,
                    )
                    .on_hover_text(txt(
                        lang,
                        "Sıradaki şarkılardan yeni özel liste hazırla; Değişiklikler'de onaylayınca oluşur",
                        "Stage current play queue as a new private playlist in Sync",
                    ))
                    .clicked()
                {
                    do_save = true;
                }
                if has_current
                    && buttons::quiet(
                        ui,
                        &pal,
                        Some(Icon::Radio),
                        txt(lang, "Radyo Başlat", "Start Radio"),
                        true,
                    )
                    .clicked()
                {
                    do_radio = true;
                }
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
        });
    });

    if do_radio && let Some(cur) = app.play_queue.current_track().cloned() {
        actions.push(PlayAction::StartRadio(Track::from(&cur)));
    }
    if do_save {
        save_queue_as_playlist(app);
    }
    if do_clear {
        app.play_queue.clear();
        app.player.stop();
        let done = txt(lang, "Çalma sırası temizlendi.", "Play queue cleared.");
        app.toast = Some(ToastState::info(true, done));
    }
}

fn save_queue_as_playlist(app: &mut YtmGuiApp) {
    let tracks: Vec<Track> = app.play_queue.tracks().iter().map(Track::from).collect();
    let lang = app.lang();
    let title = localize(lang, &format!("Queue Mix ({})", tracks.len())).into_owned();
    let eid = app.sync_queue.push(StagedOp::CreatePlaylist {
        title: title.clone(),
        description: localize(lang, "Saved from Dalga Play Queue").into_owned(),
        privacy: PlaylistPrivacy::Private,
        tracks,
    });
    app.toast = Some(ToastState::staged(
        format!("Added new playlist '{title}' to Changes."),
        Some(eid),
    ));
}
