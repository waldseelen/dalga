//! Duration formatting and quick-add search results split from `inspect_helpers.rs`.

use crate::i18n::txt;
use eframe::egui;
use ytm_core::{Playlist, Track};

use crate::icons::{Icon, icon_button, paint_icon};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, DragTrackPayload};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;

pub fn show_quick_search_results(
    ui: &mut egui::Ui,
    pl: &Playlist,
    editable: bool,
    search_results: &AsyncState<Vec<Track>>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
) -> Vec<PlayAction> {
    let lang = crate::views::tool_frame::current_lang(ui.ctx());
    let mut actions = Vec::new();
    let Some(found) = search_results.data() else {
        return actions;
    };
    if found.is_empty() {
        return actions;
    }
    ui.add_space(tokens::SPACE_XS);
    for (idx, t) in found.iter().take(5).enumerate() {
        ui.horizontal(|ui| {
            let drag = ui
                .dnd_drag_source(
                    egui::Id::new(("quick_search_drag", idx, &t.video_id)),
                    DragTrackPayload {
                        source_playlist_id: "__SEARCH__".to_string(),
                        tracks: vec![t.clone()],
                    },
                    |ui| {
                        paint_icon(ui, Icon::DragHandle, 12.0, ui.visuals().weak_text_color());
                    },
                )
                .response;
            if drag.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if icon_button(
                ui,
                Icon::Play,
                12.0,
                true,
                txt(lang, "Şimdi çal", "Play now"),
            )
            .clicked()
            {
                actions.push(PlayAction::PlayFromList {
                    tracks: vec![t.clone()],
                    start_idx: 0,
                });
            }
            ui.label(format!(
                "{} - {} ({})",
                t.primary_artist_name().unwrap_or("-"),
                t.title,
                t.duration_sec
                    .map_or_else(|| "-".to_string(), |d| format!("{d}s"))
            ));
            if ui
                .add_enabled(
                    editable,
                    egui::Button::new(txt(lang, "Değişikliklere ekle", "Add to changes")),
                )
                .clicked()
            {
                let eid = sync_queue.push(StagedOp::AddTracks {
                    playlist_id: pl.id.clone(),
                    playlist_title: pl.title.clone(),
                    tracks: vec![t.clone()],
                    allow_duplicates: false,
                });
                *toast = Some(ToastState::staged(
                    format!(
                        "Added '{title}' to Changes for '{ptitle}'.",
                        title = t.title,
                        ptitle = pl.title
                    ),
                    Some(eid),
                ));
            }
        });
    }
    actions
}

pub fn format_duration(total_secs: u64) -> String {
    let (hrs, mins, secs) = (total_secs / 3600, (total_secs % 3600) / 60, total_secs % 60);
    if hrs > 0 {
        format!("{hrs:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Format duration into a stack buffer with zero heap allocation (hot row path).
pub(crate) fn fmt_duration_buf(total_secs: u64, buf: &mut [u8; 16]) -> &str {
    let (hrs, mins, secs) = (total_secs / 3600, (total_secs % 3600) / 60, total_secs % 60);
    let len = if hrs > 0 {
        use std::io::Write;
        let mut cursor = std::io::Cursor::new(&mut buf[..]);
        let _ = write!(cursor, "{hrs}:{mins:02}:{secs:02}");
        cursor.position() as usize
    } else {
        let m1 = (mins / 10) as u8;
        let m0 = (mins % 10) as u8;
        let s1 = (secs / 10) as u8;
        let s0 = (secs % 10) as u8;
        if m1 > 0 {
            buf[0] = b'0' + m1;
            buf[1] = b'0' + m0;
            buf[2] = b':';
            buf[3] = b'0' + s1;
            buf[4] = b'0' + s0;
            5
        } else {
            buf[0] = b'0' + m0;
            buf[1] = b':';
            buf[2] = b'0' + s1;
            buf[3] = b'0' + s0;
            4
        }
    };
    std::str::from_utf8(&buf[..len]).unwrap_or("")
}

/// Fixed-width `HH:MM:SS` elapsed time for the live radio badge (stable width, no jitter).
pub fn format_elapsed_hms(total_secs: f64) -> String {
    let total = total_secs.max(0.0) as u64;
    let (hrs, mins, secs) = (total / 3600, (total % 3600) / 60, total % 60);
    format!("{hrs:02}:{mins:02}:{secs:02}")
}
