use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary};

use crate::draft_cache::DraftCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::interaction::auto_scroll_on_drag;
use crate::navigation::ToastState;
use crate::overlays::handle_cross_playlist_drop;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::state::{
    AsyncState, ConfirmedMutation, DragDropMode, DragTrackPayload, DropPrompt, GuiTab,
    PendingMutation, SetOpsForm, SidebarSearchMode, SplitPaneState, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::views::repertoire_tree::collect_repertoire_matches;

/// Everything the virtualized playlist rows need; grouped so the row renderer stays
/// a single readable function (extracted from the 396-line `sidebar.rs`).
pub struct RowsCtx<'a> {
    pub lang: ResolvedLang,
    pub library: &'a AsyncState<Vec<PlaylistSummary>>,
    pub sidebar_filter: &'a str,
    pub search_mode: SidebarSearchMode,
    pub drag_mode: DragDropMode,
    pub selected_playlist_id: &'a mut Option<String>,
    pub loading_playlists: &'a mut HashSet<String>,
    pub playlist_cache: &'a mut HashMap<String, Playlist>,
    pub draft_cache: &'a mut DraftCache,
    pub sync_queue: &'a mut SyncQueue,
    pub split_state: &'a mut SplitPaneState,
    pub set_form: &'a mut SetOpsForm,
    pub active_tab: &'a mut GuiTab,
    pub drop_prompt: &'a mut Option<DropPrompt>,
    pub meta_modal: &'a mut Option<PlaylistMetaModal>,
    pub pending_modal: &'a mut Option<PendingMutation>,
    pub toast: &'a mut Option<ToastState>,
    pub focused_idx: &'a mut Option<usize>,
    pub sidebar_active: bool,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Playlist filter + keyboard navigation + virtualized row list with context menus.
/// Returns `Some(playlist_id)` when the user double-clicks a playlist to start Shuffle playback.
pub fn show_rows(ui: &mut egui::Ui, ctx: &mut RowsCtx<'_>) -> Option<String> {
    let playlists = ctx.library.data()?;
    let mut shuffle_play_id: Option<String> = None;

    let dirty_ids = ctx.sync_queue.affected_playlist_ids();
    let needle = ctx.sidebar_filter.trim().to_ascii_lowercase();
    let track_hit_counts: HashMap<String, usize> =
        if ctx.search_mode == SidebarSearchMode::AllTracks && !needle.is_empty() {
            collect_repertoire_matches(&needle, playlists, ctx.playlist_cache, ctx.sync_queue)
                .into_iter()
                .map(|m| (m.playlist.id, m.tracks.len()))
                .collect()
        } else {
            HashMap::new()
        };
    let filtered: Vec<&PlaylistSummary> = playlists
        .iter()
        .filter(|pl| {
            if needle.is_empty() {
                true
            } else if ctx.search_mode == SidebarSearchMode::AllTracks {
                track_hit_counts.contains_key(&pl.id)
                    || pl.title.to_ascii_lowercase().contains(&needle)
            } else {
                pl.title.to_ascii_lowercase().contains(&needle)
            }
        })
        .collect();
    if filtered.is_empty() && !playlists.is_empty() {
        ui.weak(tr(ctx.lang, Key::SidebarNoMatch));
    }

    let mut kb_moved = false;
    if ctx.sidebar_active && !ui.ctx().wants_keyboard_input() && !filtered.is_empty() {
        let (up, down, enter) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if down {
            *ctx.focused_idx = Some(
                ctx.focused_idx
                    .map_or(0, |idx| (idx + 1).min(filtered.len() - 1)),
            );
            kb_moved = true;
        } else if up {
            *ctx.focused_idx = Some(ctx.focused_idx.map_or(0, |idx| idx.saturating_sub(1)));
            kb_moved = true;
        }
        if enter
            && let Some(idx) = *ctx.focused_idx
            && let Some(pl) = filtered.get(idx)
        {
            select_playlist(
                pl.id.clone(),
                ctx.selected_playlist_id,
                ctx.playlist_cache,
                ctx.loading_playlists,
                ctx.cmd_tx,
            );
        }
    }

    let pointer_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or_default();
    egui::ScrollArea::vertical()
        .id_salt("sidebar_playlists_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (vis_idx, pl) in filtered.iter().enumerate() {
                let selected = ctx.selected_playlist_id.as_deref() == Some(pl.id.as_str());
                let kb_focused = *ctx.focused_idx == Some(vis_idx);
                let draft_count = ctx
                    .draft_cache
                    .track_count(&pl.id, ctx.sync_queue, ctx.playlist_cache)
                    .or(pl.track_count);
                let count = draft_count.map_or_else(|| "?".to_string(), |c| c.to_string());
                let dirty_mark = if dirty_ids.contains(&pl.id) { "*" } else { "" };
                let loading_mark = if ctx.loading_playlists.contains(&pl.id) {
                    " ..."
                } else {
                    ""
                };
                let hit_mark = track_hit_counts
                    .get(&pl.id)
                    .map_or_else(String::new, |h| format!(" [{h} hits]"));
                let label =
                    format!("{dirty_mark}{} ({count}){hit_mark}{loading_mark}", pl.title);

                let resp = ui.add(
                    egui::Button::new(label)
                        .selected(selected || kb_focused)
                        .frame(selected || kb_focused)
                        .truncate(),
                );
                // Scroll only on the frame keyboard arrows moved selection; calling scroll_to_me
                // every frame fights mouse scrolling by snapping the clicked item back into view.
                if kb_focused && kb_moved {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if resp.dnd_hover_payload::<DragTrackPayload>().is_some() {
                    ui.painter().rect_stroke(
                        resp.rect.expand(1.0),
                        2.0,
                        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(90, 175, 240)),
                        egui::StrokeKind::Inside,
                    );
                }
                if let Some(payload) = resp.dnd_release_payload::<DragTrackPayload>()
                    && payload.source_playlist_id != pl.id
                {
                    let src_title = playlists
                        .iter()
                        .find(|p| p.id == payload.source_playlist_id)
                        .map_or_else(|| payload.source_playlist_id.clone(), |p| p.title.clone());
                    let prompt = DropPrompt {
                        pos: pointer_pos,
                        source_playlist_id: payload.source_playlist_id.clone(),
                        source_playlist_title: src_title,
                        target_playlist_id: pl.id.clone(),
                        target_playlist_title: pl.title.clone(),
                        tracks: payload.tracks.clone(),
                    };
                    handle_cross_playlist_drop(
                        ui.ctx(),
                        prompt,
                        ctx.drag_mode,
                        ctx.drop_prompt,
                        ctx.playlist_cache,
                        ctx.library,
                        ctx.sync_queue,
                        ctx.toast,
                    );
                }

                if resp.clicked() {
                    *ctx.focused_idx = Some(vis_idx);
                    *ctx.active_tab = crate::studio_menu::tab_after_playlist_pick(*ctx.active_tab);
                    select_playlist(
                        pl.id.clone(),
                        ctx.selected_playlist_id,
                        ctx.playlist_cache,
                        ctx.loading_playlists,
                        ctx.cmd_tx,
                    );
                }
                if resp.double_clicked() {
                    select_playlist(
                        pl.id.clone(),
                        ctx.selected_playlist_id,
                        ctx.playlist_cache,
                        ctx.loading_playlists,
                        ctx.cmd_tx,
                    );
                    shuffle_play_id = Some(pl.id.clone());
                }

                resp.context_menu(|ui| {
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
                            ctx.draft_cache.get_or_compute(&pl.id, ctx.sync_queue, ctx.playlist_cache);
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
            auto_scroll_on_drag(ui, ui.clip_rect());
        });
    shuffle_play_id
}

fn select_playlist(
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
