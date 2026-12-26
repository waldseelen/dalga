use eframe::egui;

use crate::sync_queue::StagedOp;

pub(super) fn render_op_diff_details(ui: &mut egui::Ui, op: &StagedOp) {
    const MAX_PREVIEW_ROWS: usize = 25;
    match op {
        StagedOp::AddTracks {
            tracks,
            allow_duplicates,
            ..
        } => {
            ui.small(format!(
                "Allow duplicates: {} | Tracks (+{}):",
                allow_duplicates,
                tracks.len()
            ));
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.colored_label(
                    crate::theme::ok_color(ui.visuals()),
                    format!(
                        "+ {} — {} [{}]",
                        t.title,
                        t.primary_artist_name().unwrap_or("-"),
                        t.video_id
                    ),
                );
            }
            if tracks.len() > MAX_PREVIEW_ROWS {
                ui.weak(format!("... and {} more", tracks.len() - MAX_PREVIEW_ROWS));
            }
        }
        StagedOp::RemoveTracks { tracks, .. } => {
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!(
                        "- {} — {} [setVideoId: {}]",
                        t.title,
                        t.primary_artist_name().unwrap_or("-"),
                        t.set_video_id.as_deref().unwrap_or("MISSING")
                    ),
                );
            }
            if tracks.len() > MAX_PREVIEW_ROWS {
                ui.weak(format!("... and {} more", tracks.len() - MAX_PREVIEW_ROWS));
            }
        }
        StagedOp::MoveTracks {
            source_playlist_title,
            target_playlist_title,
            tracks,
            ..
        } => {
            ui.small(format!(
                "Atomic Move: Add to '{target_playlist_title}' -> Verify -> Remove from '{source_playlist_title}'"
            ));
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.colored_label(
                    ui.visuals().selection.stroke.color,
                    format!(
                        "-> {} — {} [{}]",
                        t.title,
                        t.primary_artist_name().unwrap_or("-"),
                        t.video_id
                    ),
                );
            }
        }
        StagedOp::Reorder {
            moves,
            target_set_video_ids,
            ..
        } => {
            ui.small(format!(
                "Target items: {} | Planned LIS moves: {} (recomputed against live setVideoIds at dispatch)",
                target_set_video_ids.len(),
                moves.len()
            ));
        }
        StagedOp::CreatePlaylist {
            title,
            description,
            privacy,
            tracks,
        } => {
            ui.small(format!(
                "Title: '{title}' | Privacy: {privacy:?} | Desc: '{description}' | Tracks: {}",
                tracks.len()
            ));
        }
        StagedOp::UpdatePlaylistMeta {
            title,
            description,
            privacy,
            ..
        } => {
            if let Some(t) = title {
                ui.label(format!("title -> '{t}'"));
            }
            if let Some(d) = description {
                ui.label(format!("description -> '{d}'"));
            }
            if let Some(p) = privacy {
                ui.label(format!("privacy -> {p:?}"));
            }
        }
        StagedOp::DeletePlaylist {
            playlist_id,
            playlist_title,
        } => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!(
                    "PERMANENT DELETE '{playlist_title}' ({playlist_id}) after mandatory SQLite snapshot."
                ),
            );
        }
        StagedOp::UpgradeTracks {
            upgrades,
            preserve_position,
            ..
        } => {
            ui.small(format!("Preserve original position: {preserve_position}"));
            for (old, atv) in upgrades.iter().take(MAX_PREVIEW_ROWS) {
                ui.colored_label(
                    ui.visuals().selection.stroke.color,
                    format!("{} ({}) -> {} (ATV)", old.title, old.video_id, atv.title),
                );
            }
        }
        StagedOp::RestoreSnapshot {
            snapshot_id,
            playlist_title,
            ..
        } => {
            ui.label(format!(
                "Restore snapshot '{snapshot_id}' onto '{playlist_title}' (pre-restore snapshot saved first)."
            ));
        }
        StagedOp::SetLikeStatus {
            video_id,
            title,
            liked,
        } => {
            ui.label(format!(
                "{} '{title}' ({video_id})",
                if *liked { "Like" } else { "Remove Like" }
            ));
        }
        StagedOp::SetLikeStatusBatch {
            video_ids,
            titles,
            liked,
        } => {
            ui.label(format!(
                "{} {} track(s) in Liked Music: {}",
                if *liked { "Like" } else { "Remove Like" },
                video_ids.len(),
                titles.join(", ")
            ));
        }
    }
}
