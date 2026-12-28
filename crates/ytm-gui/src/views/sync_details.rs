//! Readable operation diff lines for `views::sync`.

use eframe::egui::{self, RichText};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::sync_queue::StagedOp;
use crate::theme::Palette;
use crate::views::tool_labels::privacy_label;

pub(super) fn op_badge(pal: &Palette, op: &StagedOp) -> (Icon, egui::Color32) {
    match op {
        StagedOp::AddTracks { .. } | StagedOp::CreatePlaylist { .. } => (Icon::Plus, pal.status_ok),
        StagedOp::RemoveTracks { .. } | StagedOp::DeletePlaylist { .. } => {
            (Icon::Minus, pal.status_err)
        }
        StagedOp::Reorder { .. }
        | StagedOp::UpgradeTracks { .. }
        | StagedOp::MoveTracks { .. }
        | StagedOp::MoveToNewPlaylist { .. }
        | StagedOp::RestoreSnapshot { .. } => (Icon::Sync, pal.text_muted),
        StagedOp::UpdatePlaylistMeta { .. } => (Icon::Edit, pal.status_warn),
        StagedOp::SetLikeStatus { .. } | StagedOp::SetLikeStatusBatch { .. } => {
            (Icon::Heart, pal.text_muted)
        }
    }
}

pub(super) fn render_op_diff_details(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    op: &StagedOp,
) {
    const MAX_PREVIEW_ROWS: usize = 25;
    match op {
        StagedOp::AddTracks {
            tracks,
            allow_duplicates,
            ..
        } => {
            if !allow_duplicates {
                let text = txt(
                    lang,
                    "Listede zaten olan şarkılar yeniden eklenmez.",
                    "Songs already in the playlist are not added again.",
                );
                ui.label(RichText::new(text).small().color(pal.text_subtle));
            }
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "+ {} — {}",
                            t.title,
                            t.primary_artist_name().unwrap_or("-")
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
                            "- {} — {}",
                            t.title,
                            t.primary_artist_name().unwrap_or("-")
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
        StagedOp::MoveTracks { tracks, .. } | StagedOp::MoveToNewPlaylist { tracks, .. } => {
            let text = txt(
                lang,
                "Önce yeni listeye eklenir. Yalnızca eklenebilen şarkılar eski listeden silinir.",
                "Songs are added first. Only those that were added are removed from the old playlist.",
            );
            ui.add(egui::Label::new(RichText::new(text).small().color(pal.text_muted)).wrap());
            for t in tracks.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "→ {} — {}",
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
                RichText::new(match lang {
                    ResolvedLang::Tr => format!(
                        "{} şarkıdan {} tanesi yer değiştirecek",
                        target_set_video_ids.len(),
                        moves.len()
                    ),
                    ResolvedLang::En => format!(
                        "{} of {} songs will change place",
                        moves.len(),
                        target_set_video_ids.len()
                    ),
                })
                .small()
                .color(pal.text_muted),
            );
        }
        StagedOp::CreatePlaylist {
            privacy, tracks, ..
        } => {
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} · {} {}",
                        privacy_label(lang, *privacy),
                        tracks.len(),
                        txt(lang, "şarkı", "songs")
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
                ui.label(RichText::new(format!("{} → {t}", txt(lang, "Ad", "Name"))).small());
            }
            if let Some(d) = description {
                ui.label(
                    RichText::new(format!("{} → {d}", txt(lang, "Açıklama", "Description")))
                        .small(),
                );
            }
            if let Some(p) = privacy {
                ui.label(
                    RichText::new(format!(
                        "{} → {}",
                        txt(lang, "Gizlilik", "Privacy"),
                        privacy_label(lang, *p)
                    ))
                    .small(),
                );
            }
        }
        StagedOp::DeletePlaylist { .. } => {
            ui.add(
                egui::Label::new(
                    RichText::new(txt(
                        lang,
                        "Silmeden önce yerel yedek alınır.",
                        "A local backup is saved before deletion.",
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
            if *preserve_position {
                let text = txt(
                    lang,
                    "Yeni şarkılar eskisinin yerine konur.",
                    "Each new song takes the place of the old one.",
                );
                ui.label(RichText::new(text).small().color(pal.text_subtle));
            }
            for (old, atv) in upgrades.iter().take(MAX_PREVIEW_ROWS) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} → {}", old.title, atv.title))
                            .small()
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            }
        }
        StagedOp::RestoreSnapshot { .. } => {
            ui.add(
                egui::Label::new(
                    RichText::new(txt(
                        lang,
                        "Geri yüklemeden önce şimdiki halin de yedeği alınır.",
                        "The current state is backed up before restoring.",
                    ))
                    .small()
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        }
        // The summary line above already says everything.
        StagedOp::SetLikeStatus { .. } => {}
        StagedOp::SetLikeStatusBatch { titles, .. } => {
            ui.add(egui::Label::new(RichText::new(titles.join(", ")).small()).wrap());
        }
    }
}
