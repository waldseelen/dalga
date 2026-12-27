//! V2 instant search dropdown anchored below the top-bar search input (V8).
//!
//! Shows cached matches in fixed sections: Your library, Local files, Radio, and YouTube
//! strictly below them so rows already shown never jump when YouTube responds.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary, SearchFilter};
use ytm_store::LocalTrack;

#[path = "search_dropdown_items.rs"]
mod items;

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::playback_ops::PlayAction;
use crate::radio_state::RadioState;
use crate::search_controller::SearchController;
use crate::state::{GuiTab, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;

use items::{
    DispatchArgs, DropdownItem, DropdownRow, build_entries, dispatch_item, render_section_label,
    render_yt_status_footer,
};

/// Borrowed state for [`show_search_dropdown`].
pub struct SearchDropdownCtx<'a> {
    pub anchor_rect: egui::Rect,
    pub ctrl: &'a mut SearchController,
    pub palette: &'a Palette,
    pub lang: ResolvedLang,
    pub catalog_query: &'a mut String,
    pub catalog_filter: SearchFilter,
    pub active_tab: &'a mut GuiTab,
    pub recent_persisted: &'a mut Vec<String>,
    pub local_tracks: &'a Arc<[LocalTrack]>,
    pub playlists: &'a [PlaylistSummary],
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub sync_queue: &'a SyncQueue,
    pub radio: &'a RadioState,
    pub uses_youtube: bool,
    pub no_account: bool,
    pub offline_mode: bool,
    pub selected_playlist_id: &'a mut Option<String>,
    pub loading_playlists: &'a mut HashSet<String>,
    pub now_ms: u64,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Render the instant search dropdown anchored directly below the top-bar search input.
pub fn show_search_dropdown(ctx: &egui::Context, dd: SearchDropdownCtx<'_>) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    if !dd.ctrl.dropdown_open || !dd.anchor_rect.is_positive() {
        return actions;
    }

    if !crate::interaction::escape_reserved_for_menu(ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        dd.ctrl.dropdown_open = false;
        dd.ctrl.highlighted_idx = None;
        return actions;
    }

    let trimmed = dd.ctrl.query.trim().to_string();
    let entries = build_entries(ctx, &dd, &trimmed);
    let show_yt_section = !trimmed.is_empty() && dd.uses_youtube;
    if entries.is_empty() && !show_yt_section {
        return actions;
    }

    let hl_key_id = egui::Id::new("dalga_search_dd_hl_key");
    if let Some(prev_key) = ctx.data(|d| d.get_temp::<String>(hl_key_id))
        && dd.ctrl.highlighted_idx.is_some()
    {
        // Re-resolve by stable row key so arriving YouTube rows never shift selection.
        dd.ctrl.highlighted_idx = entries
            .iter()
            .position(|r| format!("{}::{}", r.section, r.label) == prev_key);
    } else if dd.ctrl.highlighted_idx.is_some_and(|i| i >= entries.len()) {
        dd.ctrl.highlighted_idx = None;
    }

    let (down, up, enter) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::Enter),
        )
    });
    let kb_moved = down || up;
    if !entries.is_empty() {
        if down {
            dd.ctrl.highlighted_idx = Some(
                dd.ctrl
                    .highlighted_idx
                    .map_or(0, |i| (i + 1) % entries.len()),
            );
        } else if up {
            dd.ctrl.highlighted_idx = Some(match dd.ctrl.highlighted_idx {
                Some(0) | None => entries.len() - 1,
                Some(i) => i - 1,
            });
        }
    } else {
        dd.ctrl.highlighted_idx = None;
    }
    if let Some(idx) = dd.ctrl.highlighted_idx
        && let Some(row) = entries.get(idx)
    {
        let key = format!("{}::{}", row.section, row.label);
        ctx.data_mut(|d| d.insert_temp(hl_key_id, key));
    } else {
        ctx.data_mut(|d| d.remove::<String>(hl_key_id));
    }

    let mut chosen: Option<DropdownItem> = None;
    if enter
        && let Some(idx) = dd.ctrl.highlighted_idx
        && let Some(row) = entries.get(idx)
    {
        chosen = Some(row.item.clone());
    }

    let screen = ctx.screen_rect();
    let margin = tokens::SPACE_MD;
    let max_w = (screen.width() - margin * 2.0).max(160.0);
    let dd_w = dd.anchor_rect.width().max(320.0).min(max_w);
    let left = dd.anchor_rect.left().clamp(
        screen.left() + margin,
        (screen.right() - margin - dd_w).max(screen.left() + margin),
    );
    let top = dd.anchor_rect.bottom() + tokens::SPACE_XS;
    let max_h = (screen.bottom() - top - margin).max(96.0);
    let mut retry_live = false;

    let area_resp = egui::Area::new(egui::Id::new("dalga_instant_search_dropdown"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(left, top))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(dd.palette.bg_elevated)
                .stroke(egui::Stroke::new(1.0_f32, dd.palette.border_subtle))
                .corner_radius(tokens::RADIUS_OVERLAY)
                .inner_margin(tokens::SPACE_MD)
                .show(ui, |ui| {
                    ui.set_width((dd_w - tokens::SPACE_MD * 2.0).max(120.0));
                    ui.set_max_height(max_h);
                    egui::ScrollArea::vertical()
                        .id_salt("dalga_search_dd_scroll")
                        .max_height((max_h - 32.0).max(60.0))
                        .show(ui, |ui| {
                            let yt_sec = txt(dd.lang, "YouTube Music", "YouTube Music");
                            let mut last_section = "";
                            let mut yt_header_shown = false;

                            for (idx, row) in entries.iter().enumerate() {
                                if row.section != last_section {
                                    if !last_section.is_empty() {
                                        ui.add_space(tokens::SPACE_XS);
                                    }
                                    render_section_label(ui, dd.palette, row.section);
                                    last_section = row.section;
                                    if row.section == yt_sec {
                                        yt_header_shown = true;
                                    }
                                }
                                let selected = dd.ctrl.highlighted_idx == Some(idx);
                                if render_dropdown_row(
                                    ui,
                                    dd.palette,
                                    row,
                                    selected,
                                    selected && kb_moved,
                                ) {
                                    chosen = Some(row.item.clone());
                                }
                            }

                            if show_yt_section {
                                render_yt_status_footer(
                                    ui,
                                    dd.lang,
                                    dd.palette,
                                    dd.ctrl,
                                    dd.no_account,
                                    dd.offline_mode,
                                    yt_header_shown,
                                    !last_section.is_empty(),
                                    &mut chosen,
                                    &mut retry_live,
                                );
                            }
                        });
                    ui.add_space(tokens::SPACE_XS);
                    ui.label(
                        egui::RichText::new(tr(dd.lang, Key::SearchEnterHint))
                            .size(tokens::FONT_CAPTION)
                            .color(dd.palette.text_subtle),
                    );
                });
        })
        .response;

    if retry_live && let Some((req_id, query)) = dd.ctrl.retry_live(dd.now_ms) {
        let _ = dd
            .cmd_tx
            .send(WorkerCmd::SearchInstantLive { req_id, query });
    }

    if let Some(item) = chosen {
        dd.ctrl.dropdown_open = false;
        dd.ctrl.highlighted_idx = None;
        let mut d = DispatchArgs {
            ctrl: dd.ctrl,
            catalog_query: dd.catalog_query,
            catalog_filter: dd.catalog_filter,
            active_tab: dd.active_tab,
            recent_persisted: dd.recent_persisted,
            selected_playlist_id: dd.selected_playlist_id,
            loading_playlists: dd.loading_playlists,
            playlist_cache: dd.playlist_cache,
            uses_youtube: dd.uses_youtube && !dd.no_account,
            cmd_tx: dd.cmd_tx,
            actions: &mut actions,
        };
        dispatch_item(ctx, item, &mut d);
        return actions;
    }

    if ctx.input(|i| i.pointer.any_pressed())
        && let Some(ptr) = ctx.pointer_interact_pos()
        && !area_resp.rect.contains(ptr)
        && !dd.anchor_rect.contains(ptr)
    {
        dd.ctrl.dropdown_open = false;
        dd.ctrl.highlighted_idx = None;
    }

    actions
}

fn render_dropdown_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    row: &DropdownRow,
    selected: bool,
    scroll_into_view: bool,
) -> bool {
    let icon = match &row.item {
        DropdownItem::Query(_) => Icon::Search,
        DropdownItem::LibraryPlaylist(_) => Icon::ListMusic,
        DropdownItem::LibraryTrack { .. } | DropdownItem::LocalTrack(_) => Icon::Music,
        DropdownItem::RadioStation(_) => Icon::Radio,
        DropdownItem::Track(_) => Icon::Play,
        DropdownItem::Browse(_) => Icon::Layers,
        DropdownItem::ConnectAccount => Icon::ExternalLink,
    };
    let h = 28.0;
    let w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    if selected || resp.hovered() {
        let fill = if selected {
            pal.selection_bg
        } else {
            pal.bg_hover
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(tokens::RADIUS_CONTROL), fill);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let ic_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Vec2::splat(tokens::ICON_SM),
    );
    icon.image(tokens::ICON_SM, pal.text_muted)
        .paint_at(ui, ic_rect);
    let text = if row.sub.is_empty() {
        row.label.clone()
    } else {
        format!("{} — {}", row.label, row.sub)
    };
    let mut job = egui::text::LayoutJob::single_section(
        text,
        egui::TextFormat {
            font_id: egui::FontId::proportional(tokens::FONT_BODY),
            color: pal.text_primary,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: (rect.width() - 32.0).max(20.0),
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(
        egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );
    if let DropdownItem::Track(t) | DropdownItem::LibraryTrack { track: t, .. } = &row.item {
        crate::play_ahead::mark(&resp, &t.video_id);
        if selected {
            crate::play_ahead::mark_focused(ui.ctx(), &t.video_id);
        }
    }
    if scroll_into_view {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, &row.label)
    });
    resp.clicked()
}
