use std::collections::HashSet;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::Playlist;

use crate::i18n::{ResolvedLang, txt};
use crate::state::{DragTrackPayload, WorkerCmd};
use crate::theme::Palette;
use crate::views::async_banner;
use crate::views::inspect_rows::RowRenderOutcome;

pub(crate) fn show_load_banner(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    is_loading: bool,
    load_error: Option<&str>,
    selected_playlist_id: &Option<String>,
    loading_playlists: &mut HashSet<String>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let loading_msg = is_loading.then_some(txt(lang, "Liste yükleniyor...", "Loading playlist..."));
    async_banner(ui, loading_msg, load_error);
    if load_error.is_some()
        && let Some(pid) = selected_playlist_id.as_ref()
        && ui.button(txt(lang, "Tekrar Dene", "Retry Load")).clicked()
        && loading_playlists.insert(pid.clone())
    {
        let _ = cmd_tx.send(WorkerCmd::LoadPlaylist(pid.clone()));
    }
}

pub(crate) fn handle_end_drop_zone(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    pl: &Playlist,
    outcome: &mut RowRenderOutcome,
) {
    if !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        return;
    }
    let end_resp =
        ui.allocate_response(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    let hovered = end_resp.dnd_hover_payload::<DragTrackPayload>().is_some();
    if hovered {
        ui.painter().hline(
            end_resp.rect.x_range(),
            end_resp.rect.top() + 1.0,
            egui::Stroke::new(2.0_f32, pal.selection_border),
        );
    }
    ui.painter().text(
        end_resp.rect.center(),
        egui::Align2::CENTER_CENTER,
        txt(
            lang,
            "Listenin sonuna taşımak için buraya bırak",
            "Drop here to move to end of playlist",
        ),
        egui::FontId::proportional(crate::tokens::FONT_CAPTION),
        if hovered {
            pal.text_primary
        } else {
            pal.text_subtle
        },
    );
    if let Some(p) = end_resp.dnd_release_payload::<DragTrackPayload>()
        && p.source_playlist_id == pl.id
    {
        let sids: Vec<String> = p
            .tracks
            .iter()
            .filter_map(|tr| tr.set_video_id.clone())
            .collect();
        if !sids.is_empty() {
            outcome.intra_reorder = Some((sids, pl.tracks.len()));
        }
    }
}
