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
use crate::state::{AsyncState, GuiTab, SetOpsForm, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;
use crate::views::buttons;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::playlist_picker::{PickerOptions, PlaylistSource, playlist_picker};
use crate::views::tool_frame::{
    ToolFrameConfig, current_lang, current_palette, empty_state, player_clearance, status_notice,
    tool_frame,
};
use crate::views::tool_labels;

#[path = "set_ops_table.rs"]
mod table;
use table::render_set_ops_table;

const FP_SALT: &str = "set_ops_plan_fp";
const TITLE_SALT: &str = "set_ops_new_title";

fn title_of<'a>(playlists: &'a [PlaylistSummary], id: &'a str) -> &'a str {
    playlists
        .iter()
        .find(|p| p.id == id)
        .map_or(id, |p| p.title.as_str())
}

/// Label + shared picker writing the chosen id into `value`.
fn labelled_picker(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    label: &str,
    value: &mut String,
    source: (&str, &[PlaylistSummary]),
    options: PickerOptions<'_>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).small());
        let picked = playlist_picker(
            ui,
            lang,
            &PlaylistSource {
                id_salt: source.0,
                playlists: source.1,
                selected: Some(value.as_str()),
            },
            options,
        );
        if let Some(id) = picked {
            *value = id;
        }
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
    let blocked = if form.playlist_a.is_empty() || form.playlist_b.is_empty() {
        Some(txt(lang, "İki liste seçin.", "Choose two playlists."))
    } else if form.playlist_a == form.playlist_b {
        Some(txt(
            lang,
            "A ve B aynı liste. Farklı iki liste seçin.",
            "A and B are the same playlist. Choose two different ones.",
        ))
    } else {
        None
    };

    let is_loading = loading.is_some();
    let mut stage_insert = false;
    let mut stage_new = false;
    let plan_data = plan_state.data();
    let has_add =
        !form.target_playlist.is_empty() && plan_data.is_some_and(|p| !p.add_video_ids.is_empty());
    let has_results = plan_data.is_some_and(|p| !p.result_tracks.is_empty());

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_set_ops",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: GuiTab::SetOps.label(lang),
        summary: txt(
            lang,
            "İki listeyi birleştirir, ortak şarkılarını veya yalnızca birinde olanları bulur. Sonucu yeni liste yapabilirsiniz.",
            "Combines two playlists, or finds what they share or what only one has. You can save the result as a new playlist.",
        ),
        source: None,
        blocked,
        primary_label: txt(lang, "Sonucu önizle", "Preview result"),
        loading,
        error,
        error_hint: txt(
            lang,
            "İki farklı liste seçip tekrar deneyin.",
            "Choose two different playlists and try again.",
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
                        txt(lang, "Yalnızca A'da olanlar", "Only in A"),
                    );
                    ui.radio_value(
                        &mut form.op,
                        SetAlgebraOp::Intersect,
                        txt(lang, "İkisinde de olanlar", "In both"),
                    );
                    ui.radio_value(
                        &mut form.op,
                        SetAlgebraOp::Merge,
                        txt(lang, "Hepsi", "Everything"),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
                    let options = PickerOptions {
                        enabled: !is_loading,
                        ..Default::default()
                    };
                    let a = (txt(lang, "Liste A", "Playlist A"), "set_pl_a");
                    let b = (txt(lang, "Liste B", "Playlist B"), "set_pl_b");
                    for ((label, salt), value) in
                        [(a, &mut form.playlist_a), (b, &mut form.playlist_b)]
                    {
                        labelled_picker(ui, lang, label, value, (salt, playlists), options);
                    }
                });
            });
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.checkbox(
                &mut form.fuzzy,
                txt(
                    lang,
                    "Aynı şarkının farklı videolarını eşle",
                    "Match different videos of the same song",
                ),
            );
            labelled_picker(
                ui,
                lang,
                txt(lang, "Var olan listeye ekle", "Add to an existing playlist"),
                &mut form.target_playlist,
                ("set_pl_target", playlists),
                PickerOptions {
                    enabled: !is_loading,
                    editable_only: true,
                    none_label: Some(txt(lang, "Yok", "None")),
                },
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt(lang, "Yeni liste adı", "New playlist name")).small());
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
                    txt(lang, "Henüz sonuç yok", "No result yet"),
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
                        "Seçimler değişti. Devam etmek için yeniden önizleyin.",
                        "Your choices changed. Preview again to continue.",
                    ),
                );
            } else if has_add && !target_editable {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_err,
                    txt(
                        lang,
                        "Seçtiğiniz listeye şarkı eklenemiyor.",
                        "Songs cannot be added to the playlist you chose.",
                    ),
                );
            }
            let count = plan.result_tracks.len();
            if count == 0 {
                let title = txt(lang, "Sonuç boş", "Nothing found");
                let detail = txt(
                    lang,
                    "Bu iki liste için seçtiğiniz işlem hiç şarkı vermedi.",
                    "This choice gives no songs for these two playlists.",
                );
                empty_state(ui, &pal, Icon::Check, title, detail);
                player_clearance(ui);
                return;
            }
            ui.label(
                RichText::new(match lang {
                    ResolvedLang::Tr => format!("Sonuçta {count} şarkı var"),
                    ResolvedLang::En => format!("{count} songs in the result"),
                })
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
                    txt(lang, "Var olan listeye ekle", "Add to the playlist"),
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
                    txt(lang, "Yeni liste yap", "Make a new playlist"),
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
                "Listeler karşılaştırılıyor…",
                "Comparing the playlists…",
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
            match lang {
                ResolvedLang::Tr => {
                    format!("'{target_title}' için {count} şarkı Değişiklikler'e eklendi.")
                }
                ResolvedLang::En => {
                    format!("Added {count} song(s) for '{target_title}' to Changes.")
                }
            },
            Some(eid),
        ));
    } else if stage_new && let Some(plan) = plan_state.data() {
        let title = if custom_title.trim().is_empty() {
            tool_labels::set_result_title(
                lang,
                form.op,
                title_of(playlists, &form.playlist_a),
                title_of(playlists, &form.playlist_b),
            )
        } else {
            custom_title.trim().to_string()
        };
        let eid = sync_queue.push(StagedOp::CreatePlaylist {
            title: title.clone(),
            description: crate::brand::APP_NAME.to_string(),
            privacy: PlaylistPrivacy::Private,
            tracks: plan.result_tracks.clone(),
        });
        *toast = Some(ToastState::staged(
            match lang {
                ResolvedLang::Tr => format!("Yeni liste '{title}' Değişiklikler'e eklendi."),
                ResolvedLang::En => format!("Added new playlist '{title}' to Changes."),
            },
            Some(eid),
        ));
    }
    actions
}
