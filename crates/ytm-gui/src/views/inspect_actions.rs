use std::collections::{HashMap, HashSet};
use std::time::Instant;

use eframe::egui;
use ytm_core::{Playlist, Track};

use crate::navigation::ToastState;
use crate::play_origin::EntryKey;
use crate::playback_ops::PlayAction;
use crate::reveal::{
    REVEAL_HIGHLIGHT_DURATION, REVEAL_TARGET_TTL, RevealHighlight, RevealRowEffect, RevealState,
};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::views::inspect_helpers::compute_drop_reorder;
use crate::views::inspect_rows::RowRenderOutcome;
use crate::views::inspect_sort::cached_visible_row_count;

/// True when a keyboard-focused Inspector row will claim `Space` this frame,
/// so global playback toggle must leave `Space` unconsumed.
#[must_use]
pub(crate) fn space_claims_inspect_row(ctx: &egui::Context, app: &crate::app::YtmGuiApp) -> bool {
    if app.active_tab != crate::state::GuiTab::Inspector
        || app.split_state.enabled
        || app.focus_search_once
        || ctx.wants_keyboard_input()
        || crate::views::repertoire_tree::is_open(ctx)
    {
        return false;
    }
    let Some(idx) = app.inspect_focused_row else {
        return false;
    };
    let Some(pid) = app.selected_playlist_id.as_deref() else {
        return false;
    };
    let draft = app.draft_cache.get(pid, app.sync_queue.revision());
    if draft.is_none() && app.draft_cache.preview(pid).is_some() {
        return false;
    }
    let Some(pl) = draft.as_deref().or_else(|| app.playlist_cache.get(pid)) else {
        return false;
    };
    let visible_len = cached_visible_row_count(ctx, pid).unwrap_or(pl.tracks.len());
    idx < visible_len
}

/// Find `entry` inside `rows` (indexes into `pl.tracks`) without allocating `Vec<&Track>`.
fn find_in_indexed_tracks(entry: &EntryKey, pl: &Playlist, rows: &[usize]) -> Option<usize> {
    if let Some(svid) = entry.set_video_id.as_deref().filter(|s| !s.is_empty()) {
        return rows.iter().position(|&ti| {
            pl.tracks.get(ti).and_then(|t| t.set_video_id.as_deref()) == Some(svid)
        });
    }
    if entry.item_id.is_empty() {
        return None;
    }
    if rows
        .get(entry.position)
        .and_then(|&ti| pl.tracks.get(ti))
        .is_some_and(|t| t.video_id == entry.item_id)
    {
        return Some(entry.position);
    }
    if let Some(idx) = rows.iter().position(|&ti| {
        pl.tracks
            .get(ti)
            .is_some_and(|t| t.position == entry.position && t.video_id == entry.item_id)
    }) {
        return Some(idx);
    }
    rows.iter().position(|&ti| {
        pl.tracks
            .get(ti)
            .is_some_and(|t| t.video_id == entry.item_id)
    })
}

/// Index-based equivalent of `RevealState::consume_for_playlist` (avoids per-frame `Vec<&Track>`
/// without modifying `reveal.rs`).
pub(crate) fn consume_reveal_for_playlist(
    reveal: &mut RevealState,
    pl: &Playlist,
    rows: &[usize],
    now: Instant,
) -> RevealRowEffect {
    let mut effect = RevealRowEffect::default();
    let playlist_id = pl.id.as_str();

    if let Some(target) = reveal.target.as_ref() {
        if now.saturating_duration_since(target.requested_at) >= REVEAL_TARGET_TTL {
            reveal.target = None;
        } else if target.list.is_playlist(playlist_id) && !target.awaiting_load {
            if let Some(target) = reveal.target.take()
                && let Some(idx) = find_in_indexed_tracks(&target.entry, pl, rows)
            {
                reveal.highlight = Some(RevealHighlight {
                    list: target.list,
                    entry: target.entry,
                    expires_at: now + REVEAL_HIGHLIGHT_DURATION,
                });
                effect.scroll_to = Some(idx);
                effect.highlight_row = Some(idx);
                effect.repaint_after = Some(REVEAL_HIGHLIGHT_DURATION);
                return effect;
            }
        } else if !target.list.is_playlist(playlist_id) {
            reveal.target = None;
        }
    }

    if let Some(hl) = reveal.highlight.as_ref() {
        if now >= hl.expires_at || !hl.list.is_playlist(playlist_id) {
            reveal.highlight = None;
        } else {
            effect.highlight_row = find_in_indexed_tracks(&hl.entry, pl, rows);
            effect.repaint_after = Some(hl.expires_at.saturating_duration_since(now));
        }
    }

    effect
}

#[allow(clippy::too_many_arguments)]
pub fn handle_table_keyboard(
    ctx: &egui::Context,
    pl: &Playlist,
    visible: &[usize],
    editable: bool,
    selected_positions: &mut HashSet<usize>,
    last_clicked: &mut Option<usize>,
    focused_row: &mut Option<usize>,
    kb_selection: &mut bool,
    scroll_target_row: &mut Option<usize>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
) -> Option<PlayAction> {
    if ctx.wants_keyboard_input() || visible.is_empty() {
        return None;
    }
    let esc_reserved = crate::interaction::escape_reserved_for_menu(ctx);
    let (ctrl_a, esc, del, up, down, home, end, enter) = ctx.input_mut(|i| {
        (
            (i.modifiers.ctrl || i.modifiers.mac_cmd) && i.key_pressed(egui::Key::A),
            !esc_reserved && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Home),
            i.key_pressed(egui::Key::End),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    let space = focused_row.is_some_and(|idx| idx < visible.len())
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
    if ctrl_a {
        for &ti in visible {
            selected_positions.insert(pl.tracks[ti].position);
        }
        *kb_selection = true;
    } else if esc {
        selected_positions.clear();
        *focused_row = None;
        *kb_selection = false;
    } else if del && editable && !selected_positions.is_empty() {
        let picked: Vec<Track> = pl
            .tracks
            .iter()
            .filter(|t| selected_positions.contains(&t.position))
            .cloned()
            .collect();
        let cnt = picked.len();
        let eid = sync_queue.push(StagedOp::RemoveTracks {
            playlist_id: pl.id.clone(),
            playlist_title: pl.title.clone(),
            tracks: picked,
        });
        selected_positions.clear();
        *kb_selection = false;
        *toast = Some(ToastState::staged(
            format!("Added {cnt} removal(s) to Changes."),
            Some(eid),
        ));
    } else if down {
        let next = focused_row.map_or(0, |r| (r + 1).min(visible.len() - 1));
        *focused_row = Some(next);
        *scroll_target_row = Some(next);
    } else if up {
        let prev = focused_row.map_or(0, |r| r.saturating_sub(1));
        *focused_row = Some(prev);
        *scroll_target_row = Some(prev);
    } else if home {
        *focused_row = Some(0);
        *scroll_target_row = Some(0);
    } else if end {
        let last = visible.len() - 1;
        *focused_row = Some(last);
        *scroll_target_row = Some(last);
    } else if space
        && let Some(idx) = *focused_row
        && let Some(&ti) = visible.get(idx)
        && let Some(t) = pl.tracks.get(ti)
    {
        if !selected_positions.remove(&t.position) {
            selected_positions.insert(t.position);
            *kb_selection = true;
        } else if selected_positions.is_empty() {
            *kb_selection = false;
        }
        *last_clicked = Some(t.position);
    } else if enter && let Some(idx) = *focused_row {
        return Some(PlayAction::PlayFromOrigin {
            tracks: visible.iter().map(|&ti| pl.tracks[ti].clone()).collect(),
            origin: crate::play_origin::ListOrigin::YouTubePlaylist {
                playlist_id: pl.id.clone(),
            },
            start_idx: idx,
        });
    }
    None
}

pub fn apply_row_outcome(
    pl: &Playlist,
    outcome: RowRenderOutcome,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    selected_positions: &mut HashSet<usize>,
    search: &mut String,
    toast: &mut Option<ToastState>,
) -> Vec<PlayAction> {
    if let Some((dragged_sids, target_pos)) = outcome.intra_reorder
        && let Some(target_order) = compute_drop_reorder(pl, &dragged_sids, target_pos)
    {
        match sync_queue.stage_reorder(&pl.id, &pl.title, target_order, playlist_cache) {
            Ok(n) => {
                selected_positions.clear();
                *toast = Some(if n == 0 {
                    ToastState::info(true, "The order is back to how it was; nothing to change.")
                } else {
                    ToastState::staged(
                        format!("Added {n} move(s) to Changes."),
                        sync_queue.last_entry_id(),
                    )
                });
            }
            Err(e) => *toast = Some(ToastState::info(false, e)),
        }
    }
    if let Some((dest_id, dest_title, tracks, remove_source)) = outcome.batch_copy_move {
        let cnt = tracks.len();
        // One entry for a move: only songs that reach the target leave this playlist.
        let eid = sync_queue.push(if remove_source {
            StagedOp::MoveTracks {
                source_playlist_id: pl.id.clone(),
                source_playlist_title: pl.title.clone(),
                target_playlist_id: dest_id,
                target_playlist_title: dest_title.clone(),
                tracks,
            }
        } else {
            StagedOp::AddTracks {
                playlist_id: dest_id,
                playlist_title: dest_title.clone(),
                tracks,
                allow_duplicates: false,
            }
        });
        selected_positions.clear();
        *toast = Some(ToastState::staged(
            if remove_source {
                format!("Added a move of {cnt} song(s) to '{dest_title}' to Changes.")
            } else {
                format!("Added {cnt} song(s) for '{dest_title}' to Changes.")
            },
            Some(eid),
        ));
    }
    if let Some(track) = outcome.remove_single {
        let eid = sync_queue.push(StagedOp::RemoveTracks {
            playlist_id: pl.id.clone(),
            playlist_title: pl.title.clone(),
            tracks: vec![track.clone()],
        });
        *toast = Some(ToastState::staged(
            format!("Added the removal of '{}' to Changes.", track.title),
            Some(eid),
        ));
    }
    if let Some(artist) = outcome.filter_artist {
        *search = artist;
    }
    outcome.play_actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use ytm_core::{MusicVideoType, PlaylistPrivacy, TrackAvailability};

    fn test_playlist(id: &str) -> Playlist {
        Playlist {
            id: id.into(),
            title: "Mix".into(),
            description: None,
            privacy: PlaylistPrivacy::Private,
            owned: true,
            track_count: 2,
            tracks: (0..2)
                .map(|i| Track {
                    video_id: format!("v{i}"),
                    set_video_id: Some(format!("s{i}")),
                    position: i,
                    title: format!("T{i}"),
                    artists: Vec::new(),
                    album: None,
                    duration_sec: Some(120),
                    release_year: None,
                    music_video_type: MusicVideoType::AudioTrack,
                    availability: TrackAvailability::Available,
                    thumbnail_url: None,
                })
                .collect(),
        }
    }

    #[test]
    fn ctrl_enter_does_not_play_focused_inspector_row() {
        let pl = test_playlist("PL1");
        let rows = [0, 1];
        let mut selected = HashSet::new();
        let mut last = None;
        let mut focused = Some(0);
        let mut kb = false;
        let mut scroll = None;
        let mut queue = SyncQueue::default();
        let mut toast = None;
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            modifiers: egui::Modifiers::CTRL,
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
            ..Default::default()
        };
        let mut act = None;
        let _ = ctx.run(raw, |ctx| {
            act = handle_table_keyboard(
                ctx,
                &pl,
                &rows,
                true,
                &mut selected,
                &mut last,
                &mut focused,
                &mut kb,
                &mut scroll,
                &mut queue,
                &mut toast,
            );
        });
        assert!(act.is_none(), "Ctrl+Enter must not play the focused row");
    }

    #[test]
    fn space_is_not_claimed_when_organizer_or_preview_is_visible() {
        let (tx, _) = mpsc::channel();
        let (_, rx) = mpsc::channel();
        let mut app = crate::app::YtmGuiApp::init_with_channels(tx, rx, "./backups".into(), None);
        let pl = test_playlist("PL1");
        app.active_tab = crate::state::GuiTab::Inspector;
        app.selected_playlist_id = Some(pl.id.clone());
        app.playlist_cache.insert(pl.id.clone(), pl.clone());
        app.inspect_focused_row = Some(0);

        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(space_claims_inspect_row(ctx, &app));
            crate::views::repertoire_tree::request_open(ctx);
            assert!(
                !space_claims_inspect_row(ctx, &app),
                "Organizer must not steal Space"
            );
            crate::views::repertoire_tree::close(ctx);
        });

        app.playlist_cache.clear();
        app.draft_cache.set_preview("PL1".into(), pl);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(
                !space_claims_inspect_row(ctx, &app),
                "Playlist preview must not steal Space"
            );
        });
    }
}
