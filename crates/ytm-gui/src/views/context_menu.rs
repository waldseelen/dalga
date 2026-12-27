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

/// Optional Queue-specific extras (Move Up, Move Down, Remove) appended to queue context menus.
pub struct QueueContextExtras<'a> {
    pub idx: usize,
    pub len: usize,
    pub move_pair: &'a mut Option<(usize, usize)>,
    pub remove_idx: &'a mut Option<usize>,
}

/// Attach the single shared context menu builder to `resp` for any `ContextTarget`.
///
/// `target` only runs while the menu is open: a queue snapshot per row per frame is what made long
/// lists slow.
/// Attach the shared context menu to BOTH right-click on `resp` and an explicit `open_now` trigger
/// (e.g. clicking a track row's `…` button).
pub fn attach_context_menu_ex(
    ui: &mut egui::Ui,
    resp: &egui::Response,
    open_now: bool,
    target: impl FnOnce() -> ContextTarget,
    mut env: ContextMenuEnv<'_>,
    mut extras: Option<InspectorContextExtras<'_>>,
    mut queue_extras: Option<QueueContextExtras<'_>>,
) {
    let popup_id = resp.id.with("row_more_popup");
    if open_now {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    let popup_open = ui.memory(|m| m.is_popup_open(popup_id));
    if popup_open {
        let mut target_once = Some(target);
        egui::popup_below_widget(
            ui,
            popup_id,
            resp,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(180.0);
                if let Some(build) = target_once.take() {
                    render_menu_body(
                        ui,
                        build(),
                        &mut env,
                        extras.as_mut(),
                        queue_extras.as_mut(),
                    );
                }
            },
        );
        return;
    }

    resp.context_menu(|ui| {
        crate::interaction::mark_context_menu_open(ui.ctx());
        render_menu_body(
            ui,
            target(),
            &mut env,
            extras.as_mut(),
            queue_extras.as_mut(),
        );
    });
}

pub fn attach_context_menu(
    resp: &egui::Response,
    target: impl FnOnce() -> ContextTarget,
    mut env: ContextMenuEnv<'_>,
    mut extras: Option<InspectorContextExtras<'_>>,
) {
    resp.context_menu(|ui| {
        crate::interaction::mark_context_menu_open(ui.ctx());
        render_menu_body(ui, target(), &mut env, extras.as_mut(), None);
    });
}

#[path = "context_menu_extras.rs"]
mod extras;
use extras::{render_inspector_extras, render_queue_extras};

pub(super) fn close_any_menu(ui: &mut egui::Ui) {
    ui.close_menu();
    ui.memory_mut(|m| m.close_popup());
}

fn render_menu_body(
    ui: &mut egui::Ui,
    target: ContextTarget,
    env: &mut ContextMenuEnv<'_>,
    mut extras: Option<&mut InspectorContextExtras<'_>>,
    mut queue_extras: Option<&mut QueueContextExtras<'_>>,
) {
    let lang = env.lang;
    let playlists = env.playlists;
    let sync_queue = &mut *env.sync_queue;
    let toast = &mut *env.toast;
    let actions = &mut *env.actions;

    menu_layout::scroll(ui, |ui| {
        let has_editable = playlists
            .iter()
            .any(|p| p.access() == PlaylistAccess::EditableOwned);
        let specs = build_menu_spec(&target, has_editable);
        for spec in &specs {
            render_menu_item(
                ui,
                spec.id,
                spec.enabled,
                &target,
                lang,
                playlists,
                sync_queue,
                toast,
                actions,
            );
        }

        if let Some(extra) = extras.as_mut()
            && let ContextTarget::Track { track, .. } = &target
        {
            render_inspector_extras(ui, lang, track, playlists, extra);
        }
        if let Some(q) = queue_extras.as_mut() {
            render_queue_extras(ui, lang, q);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_menu_item(
    ui: &mut egui::Ui,
    id: ContextActionId,
    enabled: bool,
    target: &ContextTarget,
    lang: ResolvedLang,
    playlists: &[PlaylistSummary],
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    actions: &mut Vec<PlayAction>,
) {
    match id {
        ContextActionId::PlayNow => {
            if let ContextTarget::Track {
                queue_list,
                row_idx,
                ..
            } = target
                && icon_text_button(ui, Icon::Play, tr(lang, Key::CtxPlayNow), 13.0, true).clicked()
            {
                actions.push(PlayAction::PlayFromList {
                    tracks: queue_list.to_vec(),
                    start_idx: *row_idx,
                });
                close_any_menu(ui);
            }
        }
        ContextActionId::PlayNext => {
            if let ContextTarget::Track { track, .. } = target
                && icon_text_button(ui, Icon::Next, tr(lang, Key::CtxPlayNext), 13.0, true)
                    .clicked()
            {
                actions.push(PlayAction::PlayNext(track.clone()));
                close_any_menu(ui);
            }
        }
        ContextActionId::AddQueue => {
            if let ContextTarget::Track { track, .. } = target
                && icon_text_button(ui, Icon::Plus, tr(lang, Key::CtxAddQueue), 13.0, true)
                    .clicked()
            {
                actions.push(PlayAction::AppendQueue(track.clone()));
                close_any_menu(ui);
            }
        }
        ContextActionId::StartRadio => {
            if let ContextTarget::Track { track, .. } = target
                && !track.video_id.is_empty()
                && icon_text_button(ui, Icon::Radio, tr(lang, Key::CtxStartRadio), 13.0, true)
                    .clicked()
            {
                actions.push(PlayAction::StartRadio(track.clone()));
                close_any_menu(ui);
            }
        }
        ContextActionId::ToggleLike => {
            if let ContextTarget::Track { track, .. } = target
                && !track.video_id.is_empty()
                && icon_text_button(ui, Icon::Heart, tr(lang, Key::CtxToggleLike), 13.0, true)
                    .clicked()
            {
                actions.push(PlayAction::ToggleLike(track.clone()));
                close_any_menu(ui);
            }
        }
        ContextActionId::AddToPlaylist => {
            if let ContextTarget::Track { track, .. } = target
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
                                format!("{staged} '{}' -> '{}'", track.title, dest.title),
                                Some(eid),
                            ));
                            close_any_menu(ui);
                        }
                    }
                });
            }
        }
        ContextActionId::OpenBrowse => {
            let bid = match target {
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
                close_any_menu(ui);
            }
        }
        ContextActionId::GoToArtist => {
            if let Some((name, bid)) = target.artist_browse()
                && ui
                    .button(format!("{}: {name}", tr(lang, Key::CtxGoToArtist)))
                    .clicked()
            {
                actions.push(PlayAction::OpenBrowse(bid));
                close_any_menu(ui);
            }
        }
        ContextActionId::GoToAlbum => {
            if let Some((name, bid)) = target.album_browse()
                && ui
                    .button(format!("{}: {name}", tr(lang, Key::CtxGoToAlbum)))
                    .clicked()
            {
                actions.push(PlayAction::OpenBrowse(bid));
                close_any_menu(ui);
            }
        }
        ContextActionId::AllOfArtist => {
            let artist = target.artist_browse();
            let clicked = ui
                .add_enabled(
                    enabled && artist.is_some(),
                    egui::Button::new(tr(lang, Key::CtxAllOfArtist)),
                )
                .clicked();
            if clicked && let Some((artist_name, artist_id)) = artist {
                actions.push(PlayAction::HarvestArtist {
                    artist_id,
                    artist_name,
                });
                close_any_menu(ui);
            }
        }
        ContextActionId::OpenInYtm => {
            if ui.button(tr(lang, Key::OpenInYtm)).clicked() {
                let _ = crate::browser_launch::open_url_in_browser(&target.ytm_url(), None);
                close_any_menu(ui);
            }
        }
        ContextActionId::SearchOnYoutube => {
            if ui.button(tr(lang, Key::SearchOnYoutube)).clicked() {
                let _ = crate::browser_launch::open_url_in_browser(&target.yt_search_url(), None);
                close_any_menu(ui);
            }
        }
        ContextActionId::CopyLink => {
            if icon_text_button(ui, Icon::Copy, tr(lang, Key::CopyLink), 13.0, true).clicked() {
                ui.ctx().copy_text(target.ytm_url());
                *toast = Some(ToastState::info(true, tr(lang, Key::LinkCopiedToast)));
                close_any_menu(ui);
            }
        }
        ContextActionId::DownloadMedia => {
            if let ContextTarget::Track { track, .. } = target
                && !track.video_id.is_empty()
                && icon_text_button(ui, Icon::Download, tr(lang, Key::DlTitle), 13.0, true)
                    .clicked()
            {
                actions.push(PlayAction::OpenDownloadUrl(target.ytm_url()));
                close_any_menu(ui);
            }
        }
    }
}
