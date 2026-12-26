use eframe::egui;
use ytm_core::{PlaylistAccess, PlaylistSummary, Track};

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, icon_text_button};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::sync_queue::{StagedOp, SyncQueue};
pub use crate::views::context_menu_model::ContextTarget;
use crate::views::context_menu_model::{ContextActionId, build_menu_spec};
use crate::views::menu_layout;

/// Shared environment required to render any context menu across Dalga views.
pub struct ContextMenuEnv<'a> {
    pub lang: ResolvedLang,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub actions: &'a mut Vec<PlayAction>,
}

/// Optional Inspector-specific playlist editing extras appended to track context menus.
pub struct InspectorContextExtras<'a> {
    pub pl_id: &'a str,
    pub editable: bool,
    /// How many tracks `selection` yields.
    pub selection_len: usize,
    /// Tracks a batch action applies to; only called when one is picked.
    pub selection: &'a dyn Fn() -> Vec<Track>,
    pub batch_copy_move: &'a mut Option<(String, String, Vec<Track>, bool)>,
    pub remove_single: &'a mut Option<Track>,
    pub filter_artist: &'a mut Option<String>,
}

/// Attach the single shared context menu builder to `resp` for any `ContextTarget`.
///
/// `target` only runs while the menu is open: a queue snapshot per row per frame is what made long
/// lists slow.
pub fn attach_context_menu(
    resp: &egui::Response,
    target: impl FnOnce() -> ContextTarget,
    env: ContextMenuEnv<'_>,
    mut extras: Option<InspectorContextExtras<'_>>,
) {
    let lang = env.lang;
    let playlists = env.playlists;
    let sync_queue = env.sync_queue;
    let toast = env.toast;
    let actions = env.actions;

    resp.context_menu(|ui| {
        menu_layout::scroll(ui, |ui| {
            let target = target();
            let has_editable = playlists
                .iter()
                .any(|p| p.access() == PlaylistAccess::EditableOwned);
            let specs = build_menu_spec(&target, has_editable);
            for spec in &specs {
                match spec.id {
                    ContextActionId::PlayNow => {
                        if let ContextTarget::Track {
                            queue_list,
                            row_idx,
                            ..
                        } = &target
                            && icon_text_button(
                                ui,
                                Icon::Play,
                                tr(lang, Key::CtxPlayNow),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::PlayFromList {
                                tracks: queue_list.to_vec(),
                                start_idx: *row_idx,
                            });
                            ui.close_menu();
                        }
                    }
                    ContextActionId::PlayNext => {
                        if let ContextTarget::Track { track, .. } = &target
                            && icon_text_button(
                                ui,
                                Icon::Next,
                                tr(lang, Key::CtxPlayNext),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::PlayNext(track.clone()));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::AddQueue => {
                        if let ContextTarget::Track { track, .. } = &target
                            && icon_text_button(
                                ui,
                                Icon::Plus,
                                tr(lang, Key::CtxAddQueue),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::AppendQueue(track.clone()));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::StartRadio => {
                        if let ContextTarget::Track { track, .. } = &target
                            && !track.video_id.is_empty()
                            && icon_text_button(
                                ui,
                                Icon::Radio,
                                tr(lang, Key::CtxStartRadio),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::StartRadio(track.clone()));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::ToggleLike => {
                        if let ContextTarget::Track { track, .. } = &target
                            && !track.video_id.is_empty()
                            && icon_text_button(
                                ui,
                                Icon::Heart,
                                tr(lang, Key::CtxToggleLike),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::ToggleLike(track.clone()));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::AddToPlaylist => {
                        if let ContextTarget::Track { track, .. } = &target
                            && !track.video_id.is_empty()
                        {
                            menu_layout::section(ui, tr(lang, Key::CtxStageAdd), |ui| {
                                for dest in playlists
                                    .iter()
                                    .filter(|p| p.access() == PlaylistAccess::EditableOwned)
                                {
                                    if ui.button(&dest.title).clicked() {
                                        let eid = sync_queue.push(StagedOp::AddTracks {
                                            playlist_id: dest.id.clone(),
                                            playlist_title: dest.title.clone(),
                                            tracks: vec![track.clone()],
                                            allow_duplicates: false,
                                        });
                                        let staged = txt(lang, "Beklemeye alındı", "Staged");
                                        *toast = Some(ToastState::staged(
                                            format!(
                                                "{staged} '{}' -> '{}'",
                                                track.title, dest.title
                                            ),
                                            Some(eid),
                                        ));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    }
                    ContextActionId::OpenBrowse => {
                        let bid = match &target {
                            ContextTarget::Album { browse_id, .. }
                            | ContextTarget::Artist { browse_id, .. } => Some(browse_id.clone()),
                            ContextTarget::Playlist { browse_id, .. } => browse_id.clone(),
                            ContextTarget::Track { .. } => None,
                        };
                        if let Some(bid) = bid
                            && icon_text_button(
                                ui,
                                Icon::ExternalLink,
                                tr(lang, Key::OpenInYtm)
                                    .split_whitespace()
                                    .next()
                                    .unwrap_or("Open"),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::OpenBrowse(bid));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::GoToArtist => {
                        if let Some((name, bid)) = target.artist_browse()
                            && ui
                                .button(format!("{}: {name}", tr(lang, Key::CtxGoToArtist)))
                                .clicked()
                        {
                            actions.push(PlayAction::OpenBrowse(bid));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::GoToAlbum => {
                        if let Some((name, bid)) = target.album_browse()
                            && ui
                                .button(format!("{}: {name}", tr(lang, Key::CtxGoToAlbum)))
                                .clicked()
                        {
                            actions.push(PlayAction::OpenBrowse(bid));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::AllOfArtist => {
                        let artist = target.artist_browse();
                        let clicked = ui
                            .add_enabled(
                                spec.enabled && artist.is_some(),
                                egui::Button::new(tr(lang, Key::CtxAllOfArtist)),
                            )
                            .clicked();
                        if clicked && let Some((artist_name, artist_id)) = artist {
                            actions.push(PlayAction::HarvestArtist {
                                artist_id,
                                artist_name,
                            });
                            ui.close_menu();
                        }
                    }
                    ContextActionId::OpenInYtm => {
                        if ui.button(tr(lang, Key::OpenInYtm)).clicked() {
                            let _ =
                                crate::browser_launch::open_url_in_browser(&target.ytm_url(), None);
                            ui.close_menu();
                        }
                    }
                    ContextActionId::SearchOnYoutube => {
                        if ui.button(tr(lang, Key::SearchOnYoutube)).clicked() {
                            let _ = crate::browser_launch::open_url_in_browser(
                                &target.yt_search_url(),
                                None,
                            );
                            ui.close_menu();
                        }
                    }
                    ContextActionId::CopyLink => {
                        if icon_text_button(ui, Icon::Copy, tr(lang, Key::CopyLink), 13.0, true)
                            .clicked()
                        {
                            ui.ctx().copy_text(target.ytm_url());
                            *toast = Some(ToastState::info(true, tr(lang, Key::LinkCopiedToast)));
                            ui.close_menu();
                        }
                    }
                    ContextActionId::DownloadMedia => {
                        if let ContextTarget::Track { track, .. } = &target
                            && !track.video_id.is_empty()
                            && icon_text_button(
                                ui,
                                Icon::Download,
                                tr(lang, Key::DlTitle),
                                13.0,
                                true,
                            )
                            .clicked()
                        {
                            actions.push(PlayAction::OpenDownloadUrl(target.ytm_url()));
                            ui.close_menu();
                        }
                    }
                }
            }

            if let Some(extra) = extras.as_mut()
                && let ContextTarget::Track { track, .. } = &target
            {
                render_inspector_extras(ui, lang, track, playlists, extra);
            }
        });
    });
}

fn render_inspector_extras(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    track: &Track,
    playlists: &[PlaylistSummary],
    extra: &mut InspectorContextExtras<'_>,
) {
    ui.separator();
    if let Some(artist) = track.artists.first()
        && ui
            .button(format!(
                "{}: {}",
                txt(lang, "Sanatçıya göre süz", "Filter by Artist"),
                artist.name
            ))
            .clicked()
    {
        *extra.filter_artist = Some(artist.name.clone());
        ui.close_menu();
    }
    let batch_cnt = extra.selection_len;
    let copy = txt(lang, "Listeye kopyala", "Copy to Playlist");
    menu_layout::section(ui, format!("{copy} ({batch_cnt})"), |ui| {
        for dest in playlists {
            if !dest.owned || dest.id.eq_ignore_ascii_case("LM") || dest.id == extra.pl_id {
                continue;
            }
            if ui.button(&dest.title).clicked() {
                *extra.batch_copy_move = Some((
                    dest.id.clone(),
                    dest.title.clone(),
                    (extra.selection)(),
                    false,
                ));
                ui.close_menu();
            }
        }
    });
    ui.add_enabled_ui(extra.editable, |ui| {
        let moved = txt(lang, "Listeye taşı", "Move to Playlist");
        menu_layout::section(ui, format!("{moved} ({batch_cnt})"), |ui| {
            for dest in playlists {
                if !dest.owned || dest.id.eq_ignore_ascii_case("LM") || dest.id == extra.pl_id {
                    continue;
                }
                if ui.button(&dest.title).clicked() {
                    *extra.batch_copy_move = Some((
                        dest.id.clone(),
                        dest.title.clone(),
                        (extra.selection)(),
                        true,
                    ));
                    ui.close_menu();
                }
            }
        });
    });
    if ui
        .add_enabled(
            extra.editable,
            egui::Button::new(txt(
                lang,
                "Parçayı kaldır (beklemeye al)",
                "Remove Track (Stage)",
            )),
        )
        .clicked()
    {
        *extra.remove_single = Some(track.clone());
        ui.close_menu();
    }
}
