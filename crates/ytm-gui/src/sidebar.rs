use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary};

use crate::draft_cache::DraftCache;
use crate::gui_config::GuiAppConfig;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::state::{
    AsyncState, DragDropMode, DropPrompt, GuiTab, PendingMutation, SetOpsForm, SidebarSearchMode,
    SplitPaneState, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::tab_bar::{Workspace, workspace_of};

/// Left rail: grouped workspace navigation + (YouTube workspaces only) playlist tools.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    library: &AsyncState<Vec<PlaylistSummary>>,
    sidebar_filter: &mut String,
    search_mode: &mut SidebarSearchMode,
    drag_mode: DragDropMode,
    new_playlist_title: &mut String,
    selected_playlist_id: &mut Option<String>,
    loading_playlists: &mut HashSet<String>,
    playlist_cache: &mut HashMap<String, Playlist>,
    draft_cache: &mut DraftCache,
    sync_queue: &mut SyncQueue,
    split_state: &mut SplitPaneState,
    set_form: &mut SetOpsForm,
    active_tab: &mut GuiTab,
    sync_drawer_open: &mut bool,
    drop_prompt: &mut Option<DropPrompt>,
    meta_modal: &mut Option<PlaylistMetaModal>,
    pending_modal: &mut Option<PendingMutation>,
    toast: &mut Option<ToastState>,
    focus_filter: bool,
    focused_idx: &mut Option<usize>,
    nav_collapsed: &mut bool,
    cfg: &GuiAppConfig,
    no_account: bool,
    cmd_tx: &Sender<WorkerCmd>,
) -> Option<String> {
    // Slim contextual header (primary navigation lives in the Top Workspace Nav bar).
    let toggle_label = if *nav_collapsed {
        tr(lang, Key::NavExpand)
    } else {
        tr(lang, Key::NavCollapse)
    };
    ui.horizontal(|ui| {
        let icon = if *nav_collapsed {
            crate::icons::Icon::ChevronRight
        } else {
            crate::icons::Icon::ChevronDown
        };
        if crate::icons::icon_button(ui, icon, 14.0, true, toggle_label).clicked() {
            *nav_collapsed = !*nav_collapsed;
            let mut next_cfg = cfg.clone();
            next_cfg.nav_collapsed = *nav_collapsed;
            let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(next_cfg));
        }
        if !*nav_collapsed {
            ui.label(crate::fonts::semibold(tr(lang, Key::SidebarLists)).strong());
        }
    });

    // Radio, local files, settings and auth have no YouTube playlists to show.
    if !matches!(
        workspace_of(*active_tab),
        Workspace::HomeExplore
            | Workspace::LibraryPlaylist
            | Workspace::StudioTools
            | Workspace::SafetyHistory
    ) {
        return None;
    }
    if *nav_collapsed {
        return None;
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.selectable_value(
            search_mode,
            SidebarSearchMode::Playlists,
            tr(lang, Key::SidebarLists),
        )
        .on_hover_text(tr(lang, Key::SidebarFilterHint));
        if ui
            .selectable_value(
                search_mode,
                SidebarSearchMode::AllTracks,
                tr(lang, Key::SidebarAllTracks),
            )
            .on_hover_text(tr(lang, Key::SidebarTrackFilterHint))
            .clicked()
        {
            *active_tab = GuiTab::Inspector;
        }
    });
    let hint = match *search_mode {
        SidebarSearchMode::Playlists => tr(lang, Key::SidebarFilterHint),
        SidebarSearchMode::AllTracks => tr(lang, Key::SidebarTrackFilterHint),
    };
    let prev_filter = sidebar_filter.clone();
    let box_w = (ui.available_width() - 52.0).clamp(100.0, 220.0);
    search_box_with_clear(
        ui,
        "sidebar_filter_box",
        sidebar_filter,
        hint,
        box_w,
        focus_filter,
    );
    if *search_mode == SidebarSearchMode::AllTracks
        && *sidebar_filter != prev_filter
        && !sidebar_filter.trim().is_empty()
    {
        *active_tab = GuiTab::Inspector;
    }
    if *search_mode == SidebarSearchMode::AllTracks {
        let total_pl = library.data().map_or(0, Vec::len);
        let cached_pl = library.data().map_or(0, |list| {
            list.iter()
                .filter(|p| playlist_cache.contains_key(&p.id))
                .count()
        });
        ui.horizontal(|ui| {
            let indexed = txt(lang, "Taranan", "Indexed");
            ui.small(format!("{indexed}: {cached_pl}/{total_pl}"));
            if ui
                .small_button(txt(lang, "Hepsini Tara", "Index All"))
                .on_hover_text(txt(
                    lang,
                    "Bütün listeleri indirip çevrimdışı aramaya hazırla",
                    "Download uncached playlists locally (350ms paced) for offline search",
                ))
                .clicked()
            {
                let _ = cmd_tx.send(WorkerCmd::IndexAllPlaylists { missing_only: true });
            }
        });
    }
    ui.horizontal(|ui| {
        let stage_lbl = format!("+ {}", tr(lang, Key::SidebarStageCreate));
        let input_w = (ui.available_width() - 92.0).clamp(80.0, 175.0);
        let new_resp = ui.add(
            egui::TextEdit::singleline(new_playlist_title)
                .hint_text(tr(lang, Key::SidebarNewPlaylistHint))
                .desired_width(input_w),
        );
        let enter_create = new_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let btn_clicked = ui
            .button(&stage_lbl)
            .on_hover_text(tr(lang, Key::SidebarNewPlaylistHint))
            .clicked();
        let title = new_playlist_title.trim().to_string();
        if !title.is_empty() && (enter_create || btn_clicked) {
            let eid = sync_queue.push(crate::sync_queue::StagedOp::CreatePlaylist {
                title: title.clone(),
                description: "Created by Dalga".to_string(),
                privacy: ytm_core::PlaylistPrivacy::Private,
                tracks: Vec::new(),
            });
            *toast = Some(ToastState::staged(
                format!("Staged new playlist '{title}' in Sync."),
                Some(eid),
            ));
            *sync_drawer_open = true;
            new_playlist_title.clear();
        } else if btn_clicked && title.is_empty() {
            new_resp.request_focus();
        }
    });
    ui.separator();

    if let AsyncState::Loading(m) = library {
        ui.spinner();
        ui.label(m);
        return None;
    }
    if let AsyncState::Failed(err) = library {
        ui.colored_label(ui.visuals().error_fg_color, err);
        if ui
            .button(txt(lang, "Tekrar Dene", "Retry Library"))
            .clicked()
        {
            let _ = cmd_tx.send(WorkerCmd::RefreshLibrary);
        }
        return None;
    }

    if let Some(key) = empty_note(library, no_account) {
        ui.weak(tr(lang, key));
        return None;
    }

    let sidebar_active = ui.rect_contains_pointer(ui.max_rect())
        || *active_tab != GuiTab::Inspector
        || selected_playlist_id.is_none();
    crate::sidebar_playlists::show_rows(
        ui,
        &mut crate::sidebar_playlists::RowsCtx {
            lang,
            library,
            sidebar_filter: sidebar_filter.as_str(),
            search_mode: *search_mode,
            drag_mode,
            selected_playlist_id,
            loading_playlists,
            playlist_cache,
            draft_cache,
            sync_queue,
            split_state,
            set_form,
            active_tab,
            drop_prompt,
            meta_modal,
            pending_modal,
            toast,
            focused_idx,
            sidebar_active,
            cmd_tx,
        },
    )
}

/// Why there are no rows. `Loading` and `Failed` say so themselves.
fn empty_note(library: &AsyncState<Vec<PlaylistSummary>>, no_account: bool) -> Option<Key> {
    match library {
        AsyncState::Idle if no_account => Some(Key::AccountNotConnected),
        // Radio/Local start: nothing has asked YouTube yet.
        AsyncState::Idle => Some(Key::StatusUnchecked),
        AsyncState::Ready(list) if list.is_empty() => Some(Key::SidebarNoLists),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_sidebar_always_has_a_reason() {
        let note = |library| empty_note(&library, false);
        assert_eq!(note(AsyncState::Idle), Some(Key::StatusUnchecked));
        assert_eq!(
            empty_note(&AsyncState::Idle, true),
            Some(Key::AccountNotConnected)
        );
        assert_eq!(
            note(AsyncState::Ready(Vec::new())),
            Some(Key::SidebarNoLists)
        );
        assert_eq!(note(AsyncState::Loading("...".into())), None);
        assert_eq!(note(AsyncState::Failed("x".into())), None);
    }
}
