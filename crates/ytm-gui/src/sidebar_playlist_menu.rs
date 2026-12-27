//! Context menu and selection helper for sidebar playlist rows.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary};

use crate::navigation::ToastState;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::sidebar_playlists::RowsCtx;
use crate::state::{ConfirmedMutation, GuiTab, PendingMutation, WorkerCmd};

pub(crate) fn render_playlist_context_menu(
    resp: &egui::Response,
    pl: &PlaylistSummary,
    ctx: &mut RowsCtx<'_>,
) {
    resp.context_menu(|ui| {
        crate::interaction::mark_context_menu_open(ui.ctx());
        if ui.button("Open in Main Pane").clicked() {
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
        if ui.button("Open in Split Pane B (Diff)").clicked() {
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
        if ui.button("Set as Diff A").clicked() {
            ctx.set_form.playlist_a = pl.id.clone();
            ui.close_menu();
        }
        if ui.button("Set as Diff B").clicked() {
            ctx.set_form.playlist_b = pl.id.clone();
            ui.close_menu();
        }
        if ui.button("Force Refresh from YTM").clicked() {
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
                    egui::Button::new("Edit Details / Privacy..."),
                )
                .on_disabled_hover_text(
                    "Load playlist first so description and privacy are hydrated.",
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
            if hydrated.is_none() && ui.button("Load Details to Edit...").clicked() {
                if ctx.loading_playlists.insert(pl.id.clone()) {
                    let _ = ctx.cmd_tx.send(WorkerCmd::LoadPlaylist(pl.id.clone()));
                }
                *ctx.toast = Some(ToastState::info(
                    true,
                    format!("Loading '{}' metadata before editing...", pl.title),
                ));
                ui.close_menu();
            }
            if ui.button("Delete Playlist...").clicked() {
                *ctx.pending_modal = Some(PendingMutation {
                    title: format!("Delete Playlist '{}'", pl.title),
                    summary: format!(
                        "Permanently delete '{}' ({}) on YouTube Music? A local pre-delete SQLite snapshot will be saved first.",
                        pl.title, pl.id
                    ),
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
