use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{FetchManifest, Playlist, PlaylistAccess, PlaylistSummary, Track};
use ytm_store::ExportFormat;

use crate::artwork::ArtworkCache;
use crate::draft_cache::DraftCache;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::state::{
    AsyncState, DropPrompt, InspectColumn, InspectSortState, SplitPaneState, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::inspect_actions::{apply_row_outcome, handle_table_keyboard};
use crate::views::inspect_columns::TableColumnId;
use crate::views::inspect_header::{InspectHeaderEnv, show_playlist_header};
use crate::views::inspect_helpers::{show_selection_bar, show_sort_stage_bar};
use crate::views::inspect_panels::{InspectPanels, InspectPanelsEnv, show_open_panels};
use crate::views::inspect_rows::{InspectRowsEnv, PlayingRowCtx, render_inspect_rows};
use crate::views::inspect_sort::{render_sort_header, visible_rows};
use crate::views::inspect_toolbar::{handle_end_drop_zone, show_load_banner};
use crate::views::layout_helpers::centered_container;
use crate::views::split_diff;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    lang: crate::i18n::ResolvedLang,
    pal: &Palette,
    playing: PlayingRowCtx<'_>,
    playlist: Option<&Arc<Playlist>>,
    manifest: Option<&FetchManifest>,
    selected_playlist_id: &mut Option<String>,
    is_loading: bool,
    load_error: Option<&str>,
    playlists: &[PlaylistSummary],
    library: &AsyncState<Vec<PlaylistSummary>>,
    loading_playlists: &mut HashSet<String>,
    playlist_cache: &mut HashMap<String, Playlist>,
    draft_cache: &mut DraftCache,
    sync_queue: &mut SyncQueue,
    sort_state: &mut InspectSortState,
    selected_positions: &mut HashSet<usize>,
    last_clicked: &mut Option<usize>,
    focused_row: &mut Option<usize>,
    jump_input: &mut String,
    search: &mut String,
    ytm_query: &mut String,
    search_results: &AsyncState<Vec<Track>>,
    export_dir: &mut String,
    export_fmt: &mut ExportFormat,
    split: &mut SplitPaneState,
    drop_prompt: &mut Option<DropPrompt>,
    meta_modal: &mut Option<PlaylistMetaModal>,
    artwork: &mut ArtworkCache,
    toast: &mut Option<ToastState>,
    focus_search: bool,
    reveal: &mut crate::reveal::RevealState,
    gui_config: &mut crate::gui_config::GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
) -> Vec<PlayAction> {
    let mut play_actions = Vec::new();
    let Some(pl) = playlist else {
        centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
            show_load_banner(
                ui,
                lang,
                is_loading,
                load_error,
                selected_playlist_id,
                loading_playlists,
                cmd_tx,
            );
            ui.label(
                egui::RichText::new(crate::i18n::txt(
                    lang,
                    "Şarkılarını görmek için soldan bir liste seç.",
                    "Pick a playlist on the left to see its tracks.",
                ))
                .color(pal.text_muted),
            );
        });
        return play_actions;
    };

    let manifest_locked = manifest.is_some_and(|m| m.completeness.is_mutation_locked());
    let editable = pl.access() == PlaylistAccess::EditableOwned && !manifest_locked;
    let kb_id = egui::Id::new(("inspect_kb_selection", &pl.id));
    let mut kb_selection = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(kb_id))
        .unwrap_or(false);
    let mut panels = InspectPanels::load(ui.ctx(), &pl.id);
    let mut cols_changed = false;

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        show_load_banner(
            ui,
            lang,
            is_loading,
            load_error,
            selected_playlist_id,
            loading_playlists,
            cmd_tx,
        );

        let header_out = show_playlist_header(
            ui,
            &mut InspectHeaderEnv {
                lang,
                pal,
                pl,
                manifest,
                editable,
                loading_playlists,
                playlist_cache,
                draft_cache,
                split,
                meta_modal,
                search,
                focus_search,
                artwork,
                columns: &mut gui_config.inspect_columns,
                panels: &mut panels,
                sync_queue,
                toast,
                cmd_tx,
            },
        );
        play_actions.extend(header_out.actions);
        cols_changed |= header_out.cols_changed;

        if split.enabled {
            ui.separator();
            split_diff::show(
                ui,
                Some(pl),
                selected_playlist_id,
                playlists,
                library,
                loading_playlists,
                playlist_cache,
                split,
                sync_queue,
                drop_prompt,
                toast,
                focus_search,
                cmd_tx,
            );
            return;
        }

        let (mut scroll_target_row, panel_actions) = show_open_panels(
            ui,
            &mut panels,
            &mut InspectPanelsEnv {
                lang,
                pal,
                pl,
                editable,
                ytm_query,
                search_results,
                jump_input,
                focused_row,
                export_dir,
                export_fmt,
                sync_queue,
                toast,
                cmd_tx,
            },
        );
        play_actions.extend(panel_actions);

        let needle = search.trim().to_ascii_lowercase();
        let rows = visible_rows(ui.ctx(), pl, &needle, *sort_state);
        let visible: Vec<&Track> = rows.iter().map(|&i| &pl.tracks[i]).collect();
        let reveal_eff = reveal.consume_for_playlist(&pl.id, &visible, std::time::Instant::now());
        if scroll_target_row.is_none() {
            scroll_target_row = reveal_eff.scroll_to;
        }
        if let Some(after) = reveal_eff.repaint_after {
            ui.ctx().request_repaint_after(after);
        }
        if let Some(act) = handle_table_keyboard(
            ui.ctx(),
            pl,
            &visible,
            editable,
            selected_positions,
            last_clicked,
            focused_row,
            &mut kb_selection,
            &mut scroll_target_row,
            sync_queue,
            toast,
        ) {
            play_actions.push(act);
        }

        ui.add_space(tokens::SPACE_XS);
        show_selection_bar(
            ui,
            lang,
            pal,
            pl,
            editable,
            &mut kb_selection,
            sync_queue,
            selected_positions,
            toast,
        );
        show_sort_stage_bar(
            ui,
            lang,
            pal,
            pl,
            editable,
            playlist_cache,
            sync_queue,
            sort_state,
            toast,
        );

        let fields = gui_config.inspect_columns.to_track_row_fields();
        let show_number = gui_config.inspect_columns.is_visible(TableColumnId::Index);
        cols_changed |= render_sort_header(
            ui,
            pal,
            lang,
            fields,
            show_number,
            sort_state,
            &mut gui_config.inspect_columns,
        );

        let can_drag_reorder = editable
            && sort_state.column == InspectColumn::Position
            && sort_state.asc
            && needle.is_empty();
        let mut outcome = render_inspect_rows(
            ui,
            &mut InspectRowsEnv {
                lang,
                pal,
                pl,
                visible: &visible,
                fields,
                show_number,
                editable,
                can_drag_reorder,
                playlists,
                selected_positions,
                last_clicked,
                focused_row,
                kb_selection: &mut kb_selection,
                scroll_target_row,
                highlight_row: reveal_eff.highlight_row,
                playing,
                sync_queue,
                artwork,
                toast,
            },
        );
        if can_drag_reorder {
            handle_end_drop_zone(ui, lang, pal, pl, &mut outcome);
        }
        play_actions.extend(apply_row_outcome(
            pl,
            outcome,
            playlist_cache,
            sync_queue,
            selected_positions,
            search,
            toast,
        ));
    });

    ui.ctx().data_mut(|d| d.insert_temp(kb_id, kb_selection));
    panels.save(ui.ctx(), &pl.id);
    if cols_changed {
        let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(gui_config.clone()));
    }
    play_actions
}

#[cfg(test)]
#[path = "inspect_layout_tests.rs"]
mod layout_tests;
