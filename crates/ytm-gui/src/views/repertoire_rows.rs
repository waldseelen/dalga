//! Neutral V2 track row for the Organizer's left file-tree pane.

use eframe::egui;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::playback_ops::PlayAction;
use crate::state::{
    DragDropMode, DragTrackPayload, RepertoireGroupMode, RepertoireMatchScope, RepertoireTreeState,
    SidebarSearchMode, WorkerCmd,
};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_helpers::format_duration;
use crate::views::repertoire_target::PlaylistMatches;
use crate::views::repertoire_tree::{close, selection_key};

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_toolbar(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    query: &mut String,
    search_mode: &mut SidebarSearchMode,
    matches: &[PlaylistMatches],
    total_hits: usize,
    cached_pl_cnt: usize,
    total_pl_cnt: usize,
    cached_album_cnt: usize,
    tree_state: &mut RepertoireTreeState,
    drag_mode: &mut DragDropMode,
    cmd_tx: &std::sync::mpsc::Sender<WorkerCmd>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        ui.label(
            crate::fonts::semibold(txt(lang, "Düzenleyici", "Organizer"))
                .size(tokens::FONT_PAGE_TITLE)
                .color(pal.text_primary),
        );
        search_box_with_clear(
            ui,
            "rep_tree_main_search",
            query,
            txt(
                lang,
                "Sanatçı, şarkı, albüm filtrele…",
                "Filter artist, track, album…",
            ),
            200.0,
            false,
        );
        ui.label(
            egui::RichText::new(format!(
                "{total_hits} {} · {}: {cached_pl_cnt}/{total_pl_cnt} · {}: {cached_album_cnt}",
                txt(lang, "şarkı", "tracks"),
                txt(lang, "Liste", "Lists"),
                txt(lang, "Albüm", "Albums"),
            ))
            .size(tokens::FONT_SMALL)
            .color(pal.text_muted),
        );
        if buttons::secondary(
            ui,
            pal,
            Some(Icon::Refresh),
            txt(lang, "Eksikleri Tara", "Index Missing"),
            true,
        )
        .on_hover_text(txt(
            lang,
            "Önbellekte olmayan listeleri ve kayıtlı albümleri yerel dizine ekle",
            "Scan uncached playlists and saved albums into the local index",
        ))
        .clicked()
        {
            let _ = cmd_tx.send(WorkerCmd::IndexAllPlaylists { missing_only: true });
        }
        if buttons::quiet(ui, pal, None, txt(lang, "Tümünü Aç", "Expand All"), true).clicked() {
            tree_state.collapsed_playlists.clear();
        }
        if buttons::quiet(
            ui,
            pal,
            None,
            txt(lang, "Tümünü Kapat", "Collapse All"),
            true,
        )
        .clicked()
        {
            tree_state
                .collapsed_playlists
                .extend(matches.iter().map(|m| m.playlist.id.clone()));
        }
        if buttons::quiet(
            ui,
            pal,
            Some(Icon::Close),
            txt(lang, "Kapat", "Close"),
            true,
        )
        .clicked()
        {
            close(ui.ctx());
            *search_mode = SidebarSearchMode::Playlists;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(txt(lang, "Alan:", "Field:"))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
        for scope in RepertoireMatchScope::ALL {
            ui.selectable_value(&mut tree_state.match_scope, scope, scope.label(lang));
        }
        ui.separator();
        ui.label(
            egui::RichText::new(txt(lang, "Grup:", "Group:"))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
        for mode in RepertoireGroupMode::ALL {
            ui.selectable_value(&mut tree_state.group_mode, mode, mode.label(lang));
        }
        ui.separator();
        ui.label(
            egui::RichText::new(txt(lang, "Sürükle:", "Drag:"))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
        for mode in DragDropMode::ALL {
            ui.selectable_value(drag_mode, mode, mode.label(lang));
        }
    });
}

/// Render a single matched track row in the left Organizer pane.
pub(crate) fn render_track_row(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    group: &PlaylistMatches,
    track_idx: usize,
    selected_count: usize,
    tree_state: &mut RepertoireTreeState,
) -> Option<PlayAction> {
    let pl = &group.playlist;
    let t = &group.tracks[track_idx];
    let key = selection_key(&pl.id, t);
    let mut checked = tree_state.selected_keys.contains(&key);
    let drag_id = egui::Id::new(("tree_drag", &pl.id, track_idx, &t.video_id));

    let tracks = if !ui.ctx().is_being_dragged(drag_id) {
        Vec::new()
    } else if checked && selected_count > 1 {
        group
            .tracks
            .iter()
            .filter(|tr| {
                tree_state
                    .selected_keys
                    .contains(&selection_key(&pl.id, tr))
            })
            .cloned()
            .collect()
    } else {
        vec![t.clone()]
    };
    let payload = DragTrackPayload {
        source_playlist_id: if tracks.is_empty() {
            String::new()
        } else {
            pl.id.clone()
        },
        tracks,
    };

    let mut action = None;
    ui.horizontal(|ui| {
        ui.add_space(tokens::SPACE_XL);
        if ui.checkbox(&mut checked, "").changed() {
            if checked {
                tree_state.selected_keys.insert(key);
            } else {
                tree_state.selected_keys.remove(&key);
            }
        }
        let drag_resp = ui
            .dnd_drag_source(drag_id, payload, |ui| {
                let dur = t
                    .duration_sec
                    .map_or_else(|| "-".into(), |d| format_duration(u64::from(d)));
                let album_part = t
                    .album
                    .as_ref()
                    .map(|a| format!(" · {}", a.name))
                    .unwrap_or_default();
                let line = format!(
                    "{} — {}{} ({dur})",
                    t.primary_artist_name().unwrap_or("-"),
                    t.title,
                    album_part
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(line)
                            .size(tokens::FONT_SMALL)
                            .color(pal.text_primary),
                    )
                    .truncate(),
                );
            })
            .response;
        crate::play_ahead::mark(&drag_resp, &t.video_id);
        if drag_resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if drag_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if buttons::icon_button(
            ui,
            pal,
            Icon::Play,
            txt(lang, "Şarkıyı çal", "Play track"),
            false,
            true,
        )
        .clicked()
        {
            action = Some(PlayAction::PlayFromList {
                tracks: group.tracks.clone(),
                start_idx: track_idx,
            });
        }
    });
    action
}
