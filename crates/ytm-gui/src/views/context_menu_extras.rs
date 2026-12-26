//! Optional Inspector and Queue context menu extras split from `context_menu.rs`.

use eframe::egui;
use ytm_core::{PlaylistSummary, Track};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, icon_text_button};
use crate::views::context_menu::{InspectorContextExtras, QueueContextExtras, close_any_menu};
use crate::views::menu_layout;

pub(super) fn render_inspector_extras(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    track: &Track,
    playlists: &[PlaylistSummary],
    extra: &mut InspectorContextExtras<'_>,
) {
    ui.separator();
    if let Some(artist) = track.artists.first()
        && ui
            .button(format!(
                "{}: {}",
                txt(lang, "Sanatçıya göre süz", "Filter by Artist"),
                artist.name
            ))
            .clicked()
    {
        *extra.filter_artist = Some(artist.name.clone());
        close_any_menu(ui);
    }
    let batch_cnt = extra.selection_len;
    let copy = txt(lang, "Listeye kopyala", "Copy to Playlist");
    menu_layout::section(ui, format!("{copy} ({batch_cnt})"), |ui| {
        for dest in playlists {
            if !dest.owned || dest.id.eq_ignore_ascii_case("LM") || dest.id == extra.pl_id {
                continue;
            }
            if ui.button(&dest.title).clicked() {
                *extra.batch_copy_move = Some((
                    dest.id.clone(),
                    dest.title.clone(),
                    (extra.selection)(),
                    false,
                ));
                close_any_menu(ui);
            }
        }
    });
    ui.add_enabled_ui(extra.editable, |ui| {
        let moved = txt(lang, "Listeye taşı", "Move to Playlist");
        menu_layout::section(ui, format!("{moved} ({batch_cnt})"), |ui| {
            for dest in playlists {
                if !dest.owned || dest.id.eq_ignore_ascii_case("LM") || dest.id == extra.pl_id {
                    continue;
                }
                if ui.button(&dest.title).clicked() {
                    *extra.batch_copy_move = Some((
                        dest.id.clone(),
                        dest.title.clone(),
                        (extra.selection)(),
                        true,
                    ));
                    close_any_menu(ui);
                }
            }
        });
    });
    if ui
        .add_enabled(
            extra.editable,
            egui::Button::new(txt(
                lang,
                "Parçayı kaldır (beklemeye al)",
                "Remove Track (Stage)",
            )),
        )
        .clicked()
    {
        *extra.remove_single = Some(track.clone());
        close_any_menu(ui);
    }
}

pub(super) fn render_queue_extras(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    q: &mut QueueContextExtras<'_>,
) {
    ui.separator();
    if icon_text_button(
        ui,
        Icon::ArrowUp,
        txt(lang, "Yukarı taşı", "Move Up"),
        13.0,
        q.idx > 0,
    )
    .clicked()
    {
        *q.move_pair = Some((q.idx, q.idx - 1));
        close_any_menu(ui);
    }
    if icon_text_button(
        ui,
        Icon::ArrowDown,
        txt(lang, "Aşağı taşı", "Move Down"),
        13.0,
        q.idx + 1 < q.len,
    )
    .clicked()
    {
        *q.move_pair = Some((q.idx, q.idx + 1));
        close_any_menu(ui);
    }
    if icon_text_button(
        ui,
        Icon::Close,
        txt(lang, "Sıradan çıkar", "Remove from queue"),
        13.0,
        true,
    )
    .clicked()
    {
        *q.remove_idx = Some(q.idx);
        close_any_menu(ui);
    }
}
