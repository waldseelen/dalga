use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui::{self, Color32, CornerRadius, Vec2};
use ytm_core::{Playlist, PlaylistSummary};

use crate::draft_cache::DraftCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::interaction::auto_scroll_on_drag;
use crate::navigation::ToastState;
use crate::overlays::handle_cross_playlist_drop;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::sidebar_playlist_menu::{render_playlist_context_menu, select_playlist};
use crate::state::{
    AsyncState, DragDropMode, DragTrackPayload, DropPrompt, GuiTab, PendingMutation, SetOpsForm,
    SidebarSearchMode, SplitPaneState, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::repertoire_tree::collect_repertoire_matches;

/// Everything the scrollable playlist rows need.
pub struct RowsCtx<'a> {
    pub lang: ResolvedLang,
    pub palette: &'a Palette,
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

/// Playlist filter + keyboard navigation + scrollable row list with drag-and-drop & context menus.
/// Returns `Some(playlist_id)` when the user double-clicks a playlist to start Shuffle playback.
pub fn show_rows(ui: &mut egui::Ui, ctx: &mut RowsCtx<'_>) -> Option<String> {
    let playlists = ctx.library.data()?;
    let pal = ctx.palette;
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
        ui.horizontal(|ui| {
            ui.add_space(tokens::SPACE_MD);
            ui.label(
                egui::RichText::new(tr(ctx.lang, Key::SidebarNoMatch))
                    .size(tokens::FONT_SMALL)
                    .color(pal.text_subtle),
            );
        });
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
            ui.spacing_mut().item_spacing.y = 1.0;
            for (vis_idx, pl) in filtered.iter().enumerate() {
                // Home, Radio and the like highlight themselves: a playlist lights up only on tabs that use it.
                let selected = crate::studio_menu::uses_selected_playlist(*ctx.active_tab)
                    && ctx.selected_playlist_id.as_deref() == Some(pl.id.as_str());
                let kb_focused = *ctx.focused_idx == Some(vis_idx);
                let draft_count = ctx
                    .draft_cache
                    .track_count(&pl.id, ctx.sync_queue, ctx.playlist_cache)
                    .or(pl.track_count);
                let count = draft_count.map_or_else(|| "?".to_string(), |c| c.to_string());
                let dirty = dirty_ids.contains(&pl.id);
                let loading = ctx.loading_playlists.contains(&pl.id);
                let hits = track_hit_counts.get(&pl.id).copied();

                let resp = paint_playlist_row(
                    ui,
                    pal,
                    PlaylistRowVisual {
                        title: &pl.title,
                        count: &count,
                        dirty,
                        loading,
                        hits,
                        selected,
                        kb_focused,
                    },
                );
                if kb_focused && kb_moved {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if resp.dnd_hover_payload::<DragTrackPayload>().is_some() {
                    ui.painter().rect_stroke(
                        resp.rect.expand(1.0),
                        CornerRadius::same(tokens::RADIUS_CONTROL),
                        egui::Stroke::new(2.0_f32, pal.selection_border),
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

                render_playlist_context_menu(&resp, pl, ctx);
            }
            auto_scroll_on_drag(ui, ui.clip_rect());
        });
    shuffle_play_id
}

struct PlaylistRowVisual<'a> {
    title: &'a str,
    count: &'a str,
    dirty: bool,
    loading: bool,
    hits: Option<usize>,
    selected: bool,
    kb_focused: bool,
}

fn paint_playlist_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    row: PlaylistRowVisual<'_>,
) -> egui::Response {
    let PlaylistRowVisual {
        title,
        count,
        dirty,
        loading,
        hits,
        selected,
        kb_focused,
    } = row;
    let w = ui.available_width().max(40.0);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(w, tokens::CONTROL_H), egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if selected || kb_focused {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), bg);
    }

    let suffix = match (hits, loading) {
        (Some(h), true) => format!("{count} [{h}] ..."),
        (Some(h), false) => format!("{count} [{h}]"),
        (None, true) => format!("{count} ..."),
        (None, false) => count.to_string(),
    };
    let count_galley = ui.fonts(|f| {
        f.layout_no_wrap(
            suffix,
            egui::FontId::proportional(tokens::FONT_CAPTION),
            pal.text_subtle,
        )
    });
    let prefix = if dirty { "* " } else { "" };
    let display_title = format!("{prefix}{title}");
    let fg = if selected || kb_focused || hovered {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let font_id = if selected {
        egui::FontId::new(tokens::FONT_BODY, crate::fonts::semibold_family())
    } else {
        egui::FontId::proportional(tokens::FONT_BODY)
    };
    let left_x = rect.left() + tokens::SPACE_MD;
    let right_reserve = count_galley.size().x + tokens::SPACE_MD * 2.0;
    let max_title_w = (rect.right() - right_reserve - left_x).max(0.0);
    let title_galley = ui.fonts(|f| {
        let mut job = egui::text::LayoutJob::simple_singleline(display_title, font_id, fg);
        job.wrap = egui::text::TextWrapping {
            max_width: max_title_w,
            max_rows: 1,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        f.layout_job(job)
    });

    ui.painter().galley(
        egui::pos2(left_x, rect.center().y - title_galley.size().y * 0.5),
        title_galley,
        fg,
    );
    ui.painter().galley(
        egui::pos2(
            rect.right() - tokens::SPACE_MD - count_galley.size().x,
            rect.center().y - count_galley.size().y * 0.5,
        ),
        count_galley,
        pal.text_subtle,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
    });
    resp
}
