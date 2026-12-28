//! Context menu and selection helper for sidebar playlist rows.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary};

use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::sidebar_playlists::RowsCtx;
use crate::state::{ConfirmedMutation, GuiTab, PendingMutation, WorkerCmd};

pub(crate) fn render_playlist_context_menu(
    resp: &egui::Response,
    pl: &PlaylistSummary,
    ctx: &mut RowsCtx<'_>,
) {
    let lang = ctx.lang;
    resp.context_menu(|ui| {
        crate::interaction::mark_context_menu_open(ui.ctx());
        if ui.button(txt(lang, "Listeyi aç", "Open playlist")).clicked() {
            *ctx.active_tab = GuiTab::Inspector;
            select_playlist(
                pl.id.clone(),
                ctx.selected_playlist_id,
                ctx.playlist_cache,
                ctx.loading_playlists,
                ctx.cmd_tx,
            );
            ui.close_menu();
        }
        if ui.button(txt(lang, "Yan yana karşılaştır", "Compare side by side")).clicked() {
            ctx.split_state.enabled = true;
            select_playlist(
                pl.id.clone(),
                &mut ctx.split_state.playlist_b_id,
                ctx.playlist_cache,
                ctx.loading_playlists,
                ctx.cmd_tx,
            );
            *ctx.active_tab = GuiTab::Inspector;
            ui.close_menu();
        }
        if ui.button(txt(lang, "Karşılaştırmada A yap", "Use as A in Compare")).clicked() {
            ctx.set_form.playlist_a = pl.id.clone();
            ui.close_menu();
        }
        if ui.button(txt(lang, "Karşılaştırmada B yap", "Use as B in Compare")).clicked() {
            ctx.set_form.playlist_b = pl.id.clone();
            ui.close_menu();
        }
        if ui.button(txt(lang, "YouTube Music'ten yenile", "Refresh from YouTube Music")).clicked() {
            ctx.playlist_cache.remove(&pl.id);
            ctx.draft_cache.invalidate_playlist(&pl.id);
            if ctx.loading_playlists.insert(pl.id.clone()) {
                let _ = ctx.cmd_tx.send(WorkerCmd::LoadPlaylist(pl.id.clone()));
            }
            ui.close_menu();
        }
        let editable_pl = pl.owned && !pl.id.eq_ignore_ascii_case("LM");
        if editable_pl {
            ui.separator();
            let hydrated =
                ctx.draft_cache
                    .get_or_compute(&pl.id, ctx.sync_queue, ctx.playlist_cache);
            let edit_btn = ui
                .add_enabled(
                    hydrated.is_some(),
                    egui::Button::new(txt(
                        lang,
                        "Ad, açıklama ve gizlilik…",
                        "Name, description and privacy…",
                    )),
                )
                .on_disabled_hover_text(
                    txt(lang, "Önce listeyi yükleyin.", "Load the playlist first."),
                );
            if edit_btn.clicked()
                && let Some(ref cached) = hydrated
            {
                *ctx.meta_modal = Some(PlaylistMetaModal::new(
                    cached.id.clone(),
                    cached.title.clone(),
                    cached.description.clone().unwrap_or_default(),
                    cached.privacy,
                ));
                ui.close_menu();
            }
            if hydrated.is_none() && ui.button(txt(lang, "Düzenlemek için yükle…", "Load to edit…")).clicked() {
                if ctx.loading_playlists.insert(pl.id.clone()) {
                    let _ = ctx.cmd_tx.send(WorkerCmd::LoadPlaylist(pl.id.clone()));
                }
                *ctx.toast = Some(ToastState::info(
                    true,
                    format!("{}: {}", txt(lang, "Yükleniyor", "Loading"), pl.title),
                ));
                ui.close_menu();
            }
            if ui.button(txt(lang, "Listeyi sil…", "Delete playlist…")).clicked() {
                *ctx.pending_modal = Some(PendingMutation {
                    title: match lang {
                        ResolvedLang::Tr => format!("'{}' silinsin mi?", pl.title),
                        ResolvedLang::En => format!("Delete '{}'?", pl.title),
                    },
                    summary: txt(
                        lang,
                        "Liste YouTube Music'ten kalıcı olarak silinir. Önce bu bilgisayara yedeği alınır.",
                        "The playlist is deleted from YouTube Music for good. A backup is saved on this computer first.",
                    )
                    .to_string(),
                    action: ConfirmedMutation::DeletePlaylist {
                        playlist_id: pl.id.clone(),
                        playlist_title: pl.title.clone(),
                    },
                });
                ui.close_menu();
            }
        }
    });
}

pub(crate) fn select_playlist(
    id: String,
    selected_playlist_id: &mut Option<String>,
    playlist_cache: &HashMap<String, Playlist>,
    loading_playlists: &mut HashSet<String>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    *selected_playlist_id = Some(id.clone());
    if !playlist_cache.contains_key(&id) && loading_playlists.insert(id.clone()) {
        let _ = cmd_tx.send(WorkerCmd::LoadPlaylist(id));
    }
}
