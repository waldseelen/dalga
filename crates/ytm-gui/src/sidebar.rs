//! Single V2 left sidebar: borderless, flat, neutral selection, source-mode aware.
//! Playlists fill the scrollable middle while Watch, Downloads, and Studio stay pinned at bottom.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{BROWSE_HOME, BROWSE_LIKED_ALBUMS, Playlist, PlaylistSummary};

use crate::draft_cache::DraftCache;
use crate::gui_config::GuiAppConfig;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::local_state::LocalSubView;
use crate::navigation::ToastState;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::shell_icons::NavGlyph;
use crate::sidebar_controls::{render_create_control, render_filter_controls};
use crate::sidebar_mode::{SidebarMode, SidebarUiState, SourceScope};
use crate::sidebar_nav::{
    SidebarAction, render_add_source_button, render_bottom_group, render_full_top_group,
    render_library_group, render_local_only_group,
};
use crate::sidebar_row::nav_row;
use crate::state::{
    AsyncState, DragDropMode, DropPrompt, GuiTab, PendingMutation, SetOpsForm, SidebarSearchMode,
    SplitPaneState, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

/// All state borrowed by the V2 sidebar (replaces the old 26-parameter signature).
pub struct SidebarCtx<'a> {
    pub lang: ResolvedLang,
    pub palette: &'a Palette,
    pub mode: SidebarMode,
    pub scope: SourceScope,
    pub ui_state: &'a mut SidebarUiState,
    pub library: &'a AsyncState<Vec<PlaylistSummary>>,
    pub sidebar_filter: &'a mut String,
    pub search_mode: &'a mut SidebarSearchMode,
    pub drag_mode: DragDropMode,
    pub new_playlist_title: &'a mut String,
    pub browse_target: &'a mut String,
    pub local_sub_view: &'a mut LocalSubView,
    pub selected_playlist_id: &'a mut Option<String>,
    pub loading_playlists: &'a mut HashSet<String>,
    pub playlist_cache: &'a mut HashMap<String, Playlist>,
    pub draft_cache: &'a mut DraftCache,
    pub sync_queue: &'a mut SyncQueue,
    pub split_state: &'a mut SplitPaneState,
    pub set_form: &'a mut SetOpsForm,
    pub active_tab: &'a mut GuiTab,
    pub sync_drawer_open: &'a mut bool,
    pub drop_prompt: &'a mut Option<DropPrompt>,
    pub meta_modal: &'a mut Option<PlaylistMetaModal>,
    pub pending_modal: &'a mut Option<PendingMutation>,
    pub toast: &'a mut Option<ToastState>,
    pub focus_filter: bool,
    pub focused_idx: &'a mut Option<usize>,
    pub running_downloads: usize,
    pub mode_picker_open: &'a mut bool,
    pub cfg: &'a GuiAppConfig,
    pub no_account: bool,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Outcome flags returned to the shell after rendering the sidebar.
#[derive(Debug, Default)]
pub struct SidebarOutcome {
    pub shuffle_playlist_id: Option<String>,
    pub picked_destination: bool,
    pub open_browse: Option<String>,
}

/// Render the V2 sidebar contents inside either the left panel or the narrow overlay drawer.
pub fn show(ui: &mut egui::Ui, ctx: &mut SidebarCtx<'_>) -> SidebarOutcome {
    let mut out = SidebarOutcome::default();
    let expanded = ctx.mode != SidebarMode::Rail;
    let pal = ctx.palette;
    let lang = ctx.lang;
    let mut pending_action: Option<SidebarAction> = None;

    ui.spacing_mut().item_spacing.y = 2.0;
    // Pin bottom rows first using a bottom-up layout so Watch, Downloads, and Studio remain
    // visible beside the floating player bar regardless of how many playlists exist.
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(tokens::SPACE_XL);
        if ctx.scope == SourceScope::Full {
            // Bottom-up renders Studio, then Downloads, then Watch from bottom to top.
            if let Some(act) = render_bottom_reversed(
                ui,
                pal,
                lang,
                *ctx.active_tab,
                ctx.running_downloads,
                expanded,
            ) {
                pending_action = Some(act);
            }
        } else if let Some(act) = render_add_source_button(ui, pal, lang, expanded) {
            pending_action = Some(act);
        }

        let top_rect = ui.available_rect_before_wrap();
        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(top_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(act) = render_top_and_library(ui, ctx, expanded) {
                    pending_action = Some(act);
                }
                if ctx.scope == SourceScope::Full && expanded {
                    out.shuffle_playlist_id = render_playlists_section(ui, ctx);
                }
            },
        );
    });

    if let Some(action) = pending_action {
        out.picked_destination = true;
        match action {
            SidebarAction::Home => {
                *ctx.active_tab = GuiTab::Browse;
                out.open_browse = Some(BROWSE_HOME.to_string());
            }
            SidebarAction::LibraryAlbums => {
                *ctx.active_tab = GuiTab::Browse;
                out.open_browse = Some(BROWSE_LIKED_ALBUMS.to_string());
            }
            SidebarAction::LikedSongs => {
                *ctx.active_tab = GuiTab::Inspector;
                *ctx.selected_playlist_id = Some("LM".to_string());
                if !ctx.playlist_cache.contains_key("LM")
                    && ctx.loading_playlists.insert("LM".to_string())
                {
                    let _ = ctx.cmd_tx.send(WorkerCmd::LoadPlaylist("LM".to_string()));
                }
            }
            SidebarAction::Tab(tab) => *ctx.active_tab = tab,
            SidebarAction::LocalSub(sub) => {
                *ctx.active_tab = GuiTab::LocalLibrary;
                *ctx.local_sub_view = sub;
            }
            SidebarAction::ModePicker => *ctx.mode_picker_open = true,
        }
    }
    out
}

fn render_bottom_reversed(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    running_downloads: usize,
    expanded: bool,
) -> Option<SidebarAction> {
    let h = tokens::CONTROL_H * 3.0 + 4.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(32.0), h),
        egui::Sense::hover(),
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            render_bottom_group(ui, pal, lang, active_tab, running_downloads, expanded)
        },
    )
    .inner
}

fn render_top_and_library(
    ui: &mut egui::Ui,
    ctx: &mut SidebarCtx<'_>,
    expanded: bool,
) -> Option<SidebarAction> {
    let pal = ctx.palette;
    let lang = ctx.lang;
    match ctx.scope {
        SourceScope::Full => {
            render_full_top_group(ui, pal, lang, *ctx.active_tab, ctx.browse_target, expanded)
                .or_else(|| {
                    render_library_group(
                        ui,
                        pal,
                        lang,
                        *ctx.active_tab,
                        ctx.browse_target,
                        ctx.selected_playlist_id.as_deref(),
                        expanded,
                    )
                })
        }
        SourceScope::RadioOnly => nav_row(
            ui,
            pal,
            NavGlyph::Std(Icon::Radio),
            txt(lang, "Radyo", "Radio"),
            *ctx.active_tab == GuiTab::Radio,
            expanded,
            None,
        )
        .clicked()
        .then_some(SidebarAction::Tab(GuiTab::Radio)),
        SourceScope::LocalOnly => render_local_only_group(
            ui,
            pal,
            lang,
            *ctx.active_tab,
            *ctx.local_sub_view,
            expanded,
        ),
        SourceScope::WatchOnly => {
            let mut act = None;
            if nav_row(
                ui,
                pal,
                NavGlyph::Std(Icon::Monitor),
                txt(lang, "İzle", "Watch"),
                *ctx.active_tab == GuiTab::Watch,
                expanded,
                None,
            )
            .clicked()
            {
                act = Some(SidebarAction::Tab(GuiTab::Watch));
            }
            let badge = (ctx.running_downloads > 0).then_some(ctx.running_downloads);
            if nav_row(
                ui,
                pal,
                NavGlyph::Std(Icon::Download),
                txt(lang, "İndirilenler", "Downloads"),
                *ctx.active_tab == GuiTab::Download,
                expanded,
                badge,
            )
            .clicked()
            {
                act = Some(SidebarAction::Tab(GuiTab::Download));
            }
            act
        }
    }
}

fn render_playlists_section(ui: &mut egui::Ui, ctx: &mut SidebarCtx<'_>) -> Option<String> {
    let pal = ctx.palette;
    let lang = ctx.lang;
    let show_filter =
        ctx.ui_state.filter_open || ctx.focus_filter || !ctx.sidebar_filter.is_empty();
    let show_create = ctx.ui_state.create_open || !ctx.new_playlist_title.is_empty();

    ui.add_space(tokens::SPACE_LG);
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_MD);
        ui.label(
            egui::RichText::new(txt(lang, "Listeler", "Playlists"))
                .size(tokens::FONT_CAPTION)
                .color(pal.text_subtle),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if buttons::icon_button(
                ui,
                pal,
                Icon::Plus,
                tr(lang, Key::SidebarStageCreate),
                show_create,
                true,
            )
            .clicked()
            {
                ctx.ui_state.create_open = !show_create;
                if !ctx.ui_state.create_open {
                    ctx.new_playlist_title.clear();
                }
            }
            if buttons::icon_button(
                ui,
                pal,
                Icon::Filter,
                tr(lang, Key::SidebarFilterHint),
                show_filter,
                true,
            )
            .clicked()
            {
                ctx.ui_state.filter_open = !show_filter;
                if !ctx.ui_state.filter_open {
                    ctx.sidebar_filter.clear();
                }
            }
        });
    });

    if show_filter {
        render_filter_controls(ui, ctx);
    }
    if show_create {
        render_create_control(ui, ctx);
    }

    if let AsyncState::Loading(m) = ctx.library {
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_MD);
            ui.spinner();
            ui.label(
                egui::RichText::new(m)
                    .size(tokens::FONT_SMALL)
                    .color(pal.text_muted),
            );
        });
        return None;
    }
    if let AsyncState::Failed(err) = ctx.library {
        ui.label(
            egui::RichText::new(err)
                .size(tokens::FONT_SMALL)
                .color(pal.status_err),
        );
        if buttons::secondary(ui, pal, None, txt(lang, "Tekrar Dene", "Retry"), true).clicked() {
            let _ = ctx.cmd_tx.send(WorkerCmd::RefreshLibrary);
        }
        return None;
    }
    if let Some(key) = empty_note(ctx.library, ctx.no_account) {
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_MD);
            ui.label(
                egui::RichText::new(tr(lang, key))
                    .size(tokens::FONT_SMALL)
                    .color(pal.text_subtle),
            );
        });
        return None;
    }

    let sidebar_active = ui.rect_contains_pointer(ui.max_rect())
        || *ctx.active_tab != GuiTab::Inspector
        || ctx.selected_playlist_id.is_none();
    crate::sidebar_playlists::show_rows(
        ui,
        &mut crate::sidebar_playlists::RowsCtx {
            lang,
            palette: pal,
            library: ctx.library,
            sidebar_filter: ctx.sidebar_filter.as_str(),
            search_mode: *ctx.search_mode,
            drag_mode: ctx.drag_mode,
            selected_playlist_id: ctx.selected_playlist_id,
            loading_playlists: ctx.loading_playlists,
            playlist_cache: ctx.playlist_cache,
            draft_cache: ctx.draft_cache,
            sync_queue: ctx.sync_queue,
            split_state: ctx.split_state,
            set_form: ctx.set_form,
            active_tab: ctx.active_tab,
            drop_prompt: ctx.drop_prompt,
            meta_modal: ctx.meta_modal,
            pending_modal: ctx.pending_modal,
            toast: ctx.toast,
            focused_idx: ctx.focused_idx,
            sidebar_active,
            cmd_tx: ctx.cmd_tx,
        },
    )
}

/// Why there are no rows. `Loading` and `Failed` say so themselves.
fn empty_note(library: &AsyncState<Vec<PlaylistSummary>>, no_account: bool) -> Option<Key> {
    match library {
        AsyncState::Idle if no_account => Some(Key::AccountNotConnected),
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
