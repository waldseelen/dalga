//! Set Algebra (Combine Playlists) Studio tool using the shared calm [`tool_frame`].

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{FetchManifest, PlaylistAccess, PlaylistPrivacy, PlaylistSummary};
use ytm_ops::{DiffPlan, MatchMode, SetAlgebraOp};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, SetOpsForm, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;
use crate::views::buttons;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::tool_frame::{
    ToolFrameConfig, current_lang, current_palette, empty_state, player_clearance, status_notice,
    tool_frame,
};

#[path = "set_ops_table.rs"]
mod table;
use table::render_set_ops_table;

const FP_SALT: &str = "set_ops_plan_fp";
const TITLE_SALT: &str = "set_ops_new_title";

fn playlist_picker(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    value: &mut String,
    playlists: &[PlaylistSummary],
    lang: ResolvedLang,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).small());
        let selected_label = playlists
            .iter()
            .find(|p| &p.id == value)
            .map_or_else(|| value.as_str(), |p| p.title.as_str());
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(if selected_label.is_empty() {
                txt(lang, "Seç...", "Select...")
            } else {
                selected_label
            })
            .show_ui(ui, |ui| {
                for pl in playlists {
                    ui.selectable_value(value, pl.id.clone(), &pl.title);
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    playlists: &[PlaylistSummary],
    manifests: &HashMap<String, FetchManifest>,
    form: &mut SetOpsForm,
    plan_state: &mut AsyncState<DiffPlan>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let lang = current_lang(ui.ctx());
    let pal = current_palette(ui);

    let title_id = egui::Id::new(TITLE_SALT);
    let mut custom_title: String = ui
        .ctx()
        .memory(|m| m.data.get_temp::<String>(title_id))
        .unwrap_or_default();

    let form_sig = hash_form(&(
        format!("{:?}", form.op),
        &form.playlist_a,
        &form.playlist_b,
        form.fuzzy,
        &form.target_playlist,
    ));
    let current_fp = make_fingerprint(&form.playlist_a, sync_queue.revision(), form_sig);
    let plan_is_fresh = load_plan_fingerprint(ui.ctx(), FP_SALT).as_ref() == Some(&current_fp);
    let target_editable = !form.target_playlist.is_empty()
        && playlists
            .iter()
            .any(|p| p.id == form.target_playlist && p.access() == PlaylistAccess::EditableOwned)
        && !manifests
            .get(&form.target_playlist)
            .is_some_and(|m| m.completeness.is_mutation_locked());

    let (loading, error) = match &*plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    let ready =
        !form.playlist_a.is_empty() && !form.playlist_b.is_empty() && !plan_state.is_loading();
    let target_summary = (!form.playlist_a.is_empty() || !form.playlist_b.is_empty()).then(|| {
        let a = playlists
            .iter()
            .find(|p| p.id == form.playlist_a)
            .map_or("—", |p| p.title.as_str());
        let b = playlists
            .iter()
            .find(|p| p.id == form.playlist_b)
            .map_or("—", |p| p.title.as_str());
        format!("{a}  /  {b}")
    });

    let mut stage_insert = false;
    let mut stage_new = false;
    let plan_data = plan_state.data();
    let has_add =
        !form.target_playlist.is_empty() && plan_data.is_some_and(|p| !p.add_video_ids.is_empty());
    let has_results = plan_data.is_some_and(|p| !p.result_tracks.is_empty());

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_set_ops",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: txt(lang, "Listeleri birleştir", "Combine playlists"),
        summary: txt(
            lang,
            "İki listenin farkını, kesişimini veya birleşimini önizleyip yeni bir liste ya da mevcut hedefe ekleyin.",
            "Compare two playlists (difference, intersection, or union) and preview the result before applying.",
        ),
        target_label: target_summary.as_deref(),
        primary_label: txt(lang, "Sonucu önizle", "Preview result"),
        primary_enabled: ready,
        loading,
        error,
        error_hint: txt(
            lang,
            "İki farklı liste seçip tekrar deneyin.",
            "Select both Playlist A and Playlist B and try again.",
        ),
    };

    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
                    ui.radio_value(
                        &mut form.op,
                        SetAlgebraOp::Diff,
                        txt(lang, "Yalnız A'da", "Only in A"),
                    );
                    ui.radio_value(
                        &mut form.op,
                        SetAlgebraOp::Intersect,
                        txt(lang, "Her ikisinde", "In both"),
                    );
                    ui.radio_value(
                        &mut form.op,
                        SetAlgebraOp::Merge,
                        txt(lang, "Birleşim", "Merge"),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
                    playlist_picker(
                        ui,
                        "set_pl_a",
                        txt(lang, "Liste A:", "Playlist A:"),
                        &mut form.playlist_a,
                        playlists,
                        lang,
                    );
                    playlist_picker(
                        ui,
                        "set_pl_b",
                        txt(lang, "Liste B:", "Playlist B:"),
                        &mut form.playlist_b,
                        playlists,
                        lang,
                    );
                });
            });
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.checkbox(
                &mut form.fuzzy,
                txt(lang, "Benzer eşleşme", "Fuzzy normalized"),
            );
            playlist_picker(
                ui,
                "set_pl_target",
                txt(lang, "Hedef liste:", "Target (--into):"),
                &mut form.target_playlist,
                playlists,
                lang,
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt(lang, "Yeni liste adı:", "New playlist name:")).small());
                ui.add(
                    egui::TextEdit::singleline(&mut custom_title)
                        .desired_width(180.0)
                        .hint_text(txt(lang, "Otomatik ad", "Auto name")),
                );
            });
        }),
        |ui| {
            let Some(plan) = plan_data else {
                empty_state(
                    ui,
                    &pal,
                    Icon::GitCompare,
                    txt(lang, "Karşılaştırma hazır değil", "No result yet"),
                    txt(
                        lang,
                        "Liste A ve B'yi seçip Sonucu önizle düğmesine basın.",
                        "Select Playlist A and B and press Preview result.",
                    ),
                );
                player_clearance(ui);
                return;
            };
            if !plan_is_fresh {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_warn,
                    txt(
                        lang,
                        "Girdiler değişti — eklemek için yeniden önizleyin.",
                        "Inputs changed — preview again to add to changes.",
                    ),
                );
            } else if has_add && !target_editable {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_err,
                    txt(
                        lang,
                        "Hedef liste salt-okunur veya kilitli.",
                        "Target playlist is read-only or locked.",
                    ),
                );
            }
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    txt(lang, "Sonuç şarkı", "Result tracks"),
                    plan.result_tracks.len()
                ))
                .small()
                .color(pal.text_subtle),
            );
            render_set_ops_table(ui, lang, &pal, plan, &mut actions);
            player_clearance(ui);
        },
        |ui| {
            if has_add
                && buttons::secondary(
                    ui,
                    &pal,
                    None,
                    txt(lang, "Hedefe ekle", "Add to changes"),
                    plan_is_fresh && target_editable,
                )
                .clicked()
            {
                stage_insert = true;
            }
            if has_results
                && buttons::secondary(
                    ui,
                    &pal,
                    None,
                    txt(lang, "Yeni liste olarak ekle", "Add as new playlist"),
                    plan_is_fresh,
                )
                .clicked()
            {
                stage_new = true;
            }
        },
    );

    ui.ctx()
        .memory_mut(|m| m.data.insert_temp(title_id, custom_title.clone()));

    if out.primary_clicked {
        store_plan_fingerprint(ui.ctx(), FP_SALT, current_fp);
        *plan_state = AsyncState::Loading(
            txt(
                lang,
                "Karşılaştırma hesaplanıyor…",
                "Computing set operation…",
            )
            .to_string(),
        );
        let target = (!form.target_playlist.is_empty()).then(|| form.target_playlist.clone());
        let _ = cmd_tx.send(WorkerCmd::PlanSetOp {
            op: form.op,
            mode: if form.fuzzy {
                MatchMode::FuzzyNormalized
            } else {
                MatchMode::ExactVideoId
            },
            playlist_a: form.playlist_a.clone(),
            playlist_b: form.playlist_b.clone(),
            target,
        });
    } else if stage_insert && let Some(plan) = plan_state.data() {
        let target_title = playlists
            .iter()
            .find(|p| p.id == form.target_playlist)
            .map_or_else(|| form.target_playlist.clone(), |p| p.title.clone());
        let want_ids: HashSet<&str> = plan.add_video_ids.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        let tracks: Vec<_> = plan
            .result_tracks
            .iter()
            .filter(|t| want_ids.contains(t.video_id.as_str()) && seen.insert(t.video_id.clone()))
            .cloned()
            .collect();
        let count = tracks.len();
        let eid = sync_queue.push(StagedOp::AddTracks {
            playlist_id: form.target_playlist.clone(),
            playlist_title: target_title.clone(),
            tracks,
            allow_duplicates: false,
        });
        *toast = Some(ToastState::staged(
            format!("Added +{count} tracks for '{target_title}' to Changes."),
            Some(eid),
        ));
    } else if stage_new && let Some(plan) = plan_state.data() {
        let title = if custom_title.trim().is_empty() {
            format!("Set {:?} ({})", form.op, plan.result_tracks.len())
        } else {
            custom_title.trim().to_string()
        };
        let eid = sync_queue.push(StagedOp::CreatePlaylist {
            title: title.clone(),
            description: "Generated by dalga Set Algebra".to_string(),
            privacy: PlaylistPrivacy::Private,
            tracks: plan.result_tracks.clone(),
        });
        *toast = Some(ToastState::staged(
            format!("Added new playlist '{title}' to Changes."),
            Some(eid),
        ));
    }
    actions
}
