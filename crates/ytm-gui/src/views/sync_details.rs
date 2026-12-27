//! Readable operation diff lines for `views::sync`.

use eframe::egui::{self, RichText};

use crate::icons::Icon;
use crate::sync_queue::StagedOp;
use crate::theme::Palette;

pub(super) fn op_badge(pal: &Palette, op: &StagedOp) -> (Icon, egui::Color32) {
    match op {
        StagedOp::AddTracks { .. } | StagedOp::CreatePlaylist { .. } => (Icon::Plus, pal.status_ok),
        StagedOp::RemoveTracks { .. } | StagedOp::DeletePlaylist { .. } => {
            (Icon::Minus, pal.status_err)
        }
        StagedOp::Reorder { .. }
        | StagedOp::UpgradeTracks { .. }
        | StagedOp::MoveTracks { .. }
        | StagedOp::RestoreSnapshot { .. } => (Icon::Sync, pal.text_muted),
        StagedOp::UpdatePlaylistMeta { .. } => (Icon::Edit, pal.status_warn),
        StagedOp::SetLikeStatus { .. } | StagedOp::SetLikeStatusBatch { .. } => {
            (Icon::Heart, pal.text_muted)
        }
    }
}

pub(super) fn render_op_diff_details(ui: &mut egui::Ui, pal: &Palette, op: &StagedOp) {
    const MAX_PREVIEW_ROWS: usize = 25;
    match op {
        StagedOp::AddTracks {
            tracks,
            allow_duplicates,
            ..
        } => {
            ui.label(
                RichText::new(format!(
                    "Allow duplicates: {allow_duplicates} · Tracks (+{}):",
                    tracks.len()
                ))
                .small()
                .color(pal.text_subtle),
            );
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "+ {} — {} [{}]",
                            t.title,
                            t.primary_artist_name().unwrap_or("-"),
                            t.video_id
                        ))
                        .small()
                        .color(pal.status_ok),
                    )
                    .wrap(),
                );
            }
            if tracks.len() > MAX_PREVIEW_ROWS {
                ui.label(
                    RichText::new(format!("... +{}", tracks.len() - MAX_PREVIEW_ROWS))
                        .small()
                        .color(pal.text_subtle),
                );
            }
        }
        StagedOp::RemoveTracks { tracks, .. } => {
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "- {} — {} [{}]",
                            t.title,
                            t.primary_artist_name().unwrap_or("-"),
                            t.set_video_id.as_deref().unwrap_or("MISSING")
                        ))
                        .small()
                        .color(pal.status_err),
                    )
                    .wrap(),
                );
            }
            if tracks.len() > MAX_PREVIEW_ROWS {
                ui.label(
                    RichText::new(format!("... +{}", tracks.len() - MAX_PREVIEW_ROWS))
                        .small()
                        .color(pal.text_subtle),
                );
            }
        }
        StagedOp::MoveTracks {
            source_playlist_title,
            target_playlist_title,
            tracks,
            ..
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "Add to '{target_playlist_title}' -> Verify -> Remove from '{source_playlist_title}'"
                    ))
                    .small()
                    .color(pal.text_muted),
                )
                .wrap(),
            );
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "-> {} — {}",
                            t.title,
                            t.primary_artist_name().unwrap_or("-")
                        ))
                        .small()
                        .color(pal.text_primary),
                    )
                    .wrap(),
                );
            }
        }
        StagedOp::Reorder {
            moves,
            target_set_video_ids,
            ..
        } => {
            ui.label(
                RichText::new(format!(
                    "Target items: {} · Planned moves: {}",
                    target_set_video_ids.len(),
                    moves.len()
                ))
                .small()
                .color(pal.text_muted),
            );
        }
        StagedOp::CreatePlaylist {
            title,
            description,
            privacy,
            tracks,
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "'{title}' · {privacy:?} · '{description}' · {} tracks",
                        tracks.len()
                    ))
                    .small()
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        }
        StagedOp::UpdatePlaylistMeta {
            title,
            description,
            privacy,
            ..
        } => {
            if let Some(t) = title {
                ui.label(RichText::new(format!("title -> '{t}'")).small());
            }
            if let Some(d) = description {
                ui.label(RichText::new(format!("description -> '{d}'")).small());
            }
            if let Some(p) = privacy {
                ui.label(RichText::new(format!("privacy -> {p:?}")).small());
            }
        }
        StagedOp::DeletePlaylist {
            playlist_id,
            playlist_title,
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "Permanent delete '{playlist_title}' ({playlist_id}) after local backup."
                    ))
                    .small()
                    .color(pal.status_err),
                )
                .wrap(),
            );
        }
        StagedOp::UpgradeTracks {
            upgrades,
            preserve_position,
            ..
        } => {
            ui.label(
                RichText::new(format!("Preserve track position: {preserve_position}"))
                    .small()
                    .color(pal.text_subtle),
            );
            for (old, atv) in upgrades.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} -> {} (ATV)", old.title, atv.title))
                            .small()
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            }
        }
        StagedOp::RestoreSnapshot {
            snapshot_id,
            playlist_title,
            ..
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "Restore '{snapshot_id}' onto '{playlist_title}' (new backup saved first)."
                    ))
                    .small()
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        }
        StagedOp::SetLikeStatus {
            video_id,
            title,
            liked,
        } => {
            ui.label(
                RichText::new(format!(
                    "{} '{title}' ({video_id})",
                    if *liked { "Like" } else { "Remove like" }
                ))
                .small(),
            );
        }
        StagedOp::SetLikeStatusBatch {
            video_ids,
            titles,
            liked,
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} {} track(s): {}",
                        if *liked { "Like" } else { "Remove like" },
                        video_ids.len(),
                        titles.join(", ")
                    ))
                    .small(),
                )
                .wrap(),
            );
        }
    }
}
