//! Calm Backups (Snapshots) view (V1 / V6 / V9 / V12).
//!
//! Lists date, playlist, reason, and track count in a virtualized list. Restoring always stages
//! `StagedOp::RestoreSnapshot` into Changes so the user previews and confirms before any POST.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText, ScrollArea, Stroke};
use ytm_core::Playlist;
use ytm_ops::plan_restore_diff;
use ytm_store::{Snapshot, SnapshotMetadata};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
pub use crate::views::genre_split::show_genre_split;
use crate::views::layout_helpers::centered_container;
use crate::views::tool_frame::{
    calm_card, current_lang, current_palette, empty_state, error_state, loading_state, page_title,
    player_clearance, section_heading,
};
use crate::views::tool_labels::backup_reason;

const ROW_H: f32 = 48.0;

pub fn show_snapshots(
    ui: &mut egui::Ui,
    snapshots_state: &AsyncState<Vec<SnapshotMetadata>>,
    detail_state: &mut AsyncState<Snapshot>,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let lang = current_lang(ui.ctx());
    let pal = current_palette(ui);

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        ScrollArea::vertical()
            .id_salt("snapshots_page_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_LG;

                page_title(
                    ui,
                    &pal,
                    GuiTab::Snapshots.label(lang),
                    Some(txt(
                        lang,
                        "Dalga her değişiklikten önce listenin yedeğini bu bilgisayara kaydeder. Geri yüklemek için bir yedeği inceleyin.",
                        "Dalga saves a copy of the playlist on this computer before every change. View a backup to restore it.",
                    )),
                );

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                    if let Some(snap) = detail_state.data()
                        && buttons::primary(
                            ui,
                            &pal,
                            Some(Icon::ArrowLeft),
                            txt(lang, "Bu yedeği geri yükle…", "Restore this backup…"),
                            true,
                        )
                        .clicked()
                    {
                        let eid = sync_queue.push(StagedOp::RestoreSnapshot {
                            snapshot_id: snap.metadata.id.clone(),
                            playlist_id: snap.playlist.id.clone(),
                            playlist_title: snap.playlist.title.clone(),
                        });
                        *toast = Some(ToastState::staged(
                            match lang {
                                ResolvedLang::Tr => format!(
                                    "'{}' için geri yükleme Değişiklikler'e eklendi.",
                                    snap.playlist.title
                                ),
                                ResolvedLang::En => format!(
                                    "Added the restore of '{}' to Changes.",
                                    snap.playlist.title
                                ),
                            },
                            Some(eid),
                        ));
                    }
                    if buttons::secondary(
                        ui,
                        &pal,
                        Some(Icon::Sync),
                        txt(lang, "Yenile", "Refresh"),
                        true,
                    )
                    .clicked()
                    {
                        let _ = cmd_tx.send(WorkerCmd::RefreshSnapshots);
                    }
                });

                render_snapshot_list(ui, lang, &pal, snapshots_state, detail_state, cmd_tx);

                if let Some(snap) = detail_state.data() {
                    render_snapshot_detail(ui, lang, &pal, snap, playlist_cache);
                }

                player_clearance(ui);
            });
    });
}

fn render_snapshot_list(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    snapshots_state: &AsyncState<Vec<SnapshotMetadata>>,
    detail_state: &mut AsyncState<Snapshot>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let Some(snaps) = snapshots_state.data() else {
        match snapshots_state {
            AsyncState::Failed(err) => error_state(
                ui,
                pal,
                err,
                txt(
                    lang,
                    "Yenile düğmesiyle yerel yedekleri yeniden okuyun.",
                    "Click Refresh to reload local backups.",
                ),
            ),
            _ => loading_state(
                ui,
                pal,
                txt(lang, "Yerel yedekler yükleniyor…", "Loading local backups…"),
            ),
        }
        return;
    };
    if snaps.is_empty() {
        empty_state(
            ui,
            pal,
            Icon::Layers,
            txt(lang, "Henüz yedek yok", "No backups yet"),
            txt(
                lang,
                "Bir liste değişikliğini uyguladığınızda Dalga otomatik olarak buraya yedek kaydeder.",
                "When you apply a playlist change, Dalga automatically saves a backup here.",
            ),
        );
        return;
    }

    let list_h = (snaps.len() as f32 * ROW_H).clamp(ROW_H, 340.0);
    calm_card(ui, pal, |ui| {
        ScrollArea::vertical()
            .id_salt("snapshots_list_scroll")
            .max_height(list_h)
            .auto_shrink([false, true])
            .show_rows(ui, ROW_H, snaps.len(), |ui, range| {
                for idx in range {
                    let s = &snaps[idx];
                    let selected = detail_state.data().is_some_and(|d| d.metadata.id == s.id);
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), ROW_H),
                        egui::Sense::hover(),
                    );
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(tokens::RADIUS_CONTROL),
                            pal.selection_bg,
                        );
                    }
                    if idx + 1 < snaps.len() {
                        ui.painter().hline(
                            rect.x_range(),
                            rect.bottom() - 0.5,
                            Stroke::new(1.0_f32, pal.border_subtle),
                        );
                    }
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(egui::vec2(tokens::SPACE_SM, tokens::SPACE_XS)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            let info_w = (ui.available_width() - 96.0).max(80.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(info_w, rect.height() - tokens::SPACE_MD),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(info_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&s.playlist_title)
                                                .color(pal.text_primary),
                                        )
                                        .truncate(),
                                    );
                                    let date = s.created_at.format("%Y-%m-%d %H:%M");
                                    let unit = txt(lang, "şarkı", "tracks");
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{date} · {} {unit} · {}",
                                                s.item_count,
                                                backup_reason(lang, &s.reason)
                                            ))
                                            .small()
                                            .color(pal.text_subtle),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if buttons::quiet(
                                        ui,
                                        pal,
                                        None,
                                        txt(lang, "İncele", "Inspect"),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        *detail_state = AsyncState::Loading(
                                            txt(lang, "Yedek yükleniyor…", "Loading backup…")
                                                .to_string(),
                                        );
                                        let _ = cmd_tx.send(WorkerCmd::LoadSnapshot(s.id.clone()));
                                    }
                                },
                            );
                        },
                    );
                }
            });
    });
}

fn render_snapshot_detail(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    snap: &Snapshot,
    playlist_cache: &HashMap<String, Playlist>,
) {
    section_heading(
        ui,
        pal,
        &format!(
            "{} · {}",
            txt(lang, "Önizleme", "Preview"),
            snap.playlist.title
        ),
    );
    calm_card(ui, pal, |ui| {
        let date = snap.metadata.created_at.format("%Y-%m-%d %H:%M");
        ui.label(
            RichText::new(format!(
                "{date} · {} {} · {}",
                snap.playlist.tracks.len(),
                txt(lang, "şarkı", "tracks"),
                backup_reason(lang, &snap.metadata.reason)
            ))
            .small()
            .color(pal.text_muted),
        );
        if let Some(live) = playlist_cache.get(&snap.playlist.id) {
            let diff = plan_restore_diff(live, &snap.playlist);
            ui.horizontal_wrapped(|ui| {
                let added = txt(lang, "geri gelecek", "will come back");
                ui.label(
                    RichText::new(format!("+{} {added}", diff.added_tracks.len()))
                        .small()
                        .color(pal.status_ok),
                );
                let removed = txt(lang, "silinecek", "will be removed");
                ui.label(
                    RichText::new(format!("-{} {removed}", diff.removed_tracks.len()))
                        .small()
                        .color(pal.status_err),
                );
            });
            if diff.added_tracks.is_empty() && diff.removed_tracks.is_empty() {
                ui.label(
                    RichText::new(txt(
                        lang,
                        "Listede şimdi de aynı şarkılar var. Yalnızca sıra farklı olabilir.",
                        "The playlist has the same songs now. Only the order may differ.",
                    ))
                    .small()
                    .color(pal.text_subtle),
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("snap_diff_scroll")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for t in &diff.added_tracks {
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
                        for t in &diff.removed_tracks {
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
                    });
            }
        } else {
            ui.add(
                egui::Label::new(
                    RichText::new(txt(
                        lang,
                        "Farkları görmek için önce bu listeyi kitaplıktan açın.",
                        "Open this playlist from your library to see the differences.",
                    ))
                    .small()
                    .color(pal.text_subtle),
                )
                .wrap(),
            );
        }
    });
}
