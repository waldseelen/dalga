//! Draws the Studio tools that read playlists, and opens the playlist picked inside one.

use eframe::egui;
use ytm_core::Playlist;

use crate::app::YtmGuiApp;
use crate::playback_ops::PlayAction;
use crate::state::GuiTab;
use crate::views;

pub(crate) fn show(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    active_playlist: Option<&Playlist>,
) -> Vec<PlayAction> {
    let lang = app.lang();
    let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let selected = app.selected_playlist_id.as_deref();
    let manifest = selected.and_then(|id| app.playlist_manifests.get(id));
    let (actions, picked) = match app.active_tab {
        GuiTab::Dedupe => views::dedupe::show(
            ui,
            views::dedupe::DedupeViewCtx {
                lang,
                active_playlist,
                manifest,
                playlists,
                selected_playlist_id: selected,
                form: &mut app.dedupe_form,
                plan_state: &mut app.dedupe_plan,
                ui_state: &mut app.dedupe_ui,
                sync_queue: &mut app.sync_queue,
                toast: &mut app.toast,
                cmd_tx: &app.cmd_tx,
            },
        ),
        GuiTab::SmartRoute => views::smart_route::show(
            ui,
            views::smart_route::SmartRouteViewCtx {
                lang,
                active_playlist,
                manifest,
                playlists,
                selected_playlist_id: selected,
                playlist_cache: &app.playlist_cache,
                state: &mut app.smart_route_state,
                sync_queue: &mut app.sync_queue,
                toast: &mut app.toast,
                cmd_tx: &app.cmd_tx,
            },
        ),
        GuiTab::Sort => {
            let picked = views::sort::show(
                ui,
                playlists,
                active_playlist,
                manifest,
                selected,
                &mut app.sort_form,
                &mut app.sort_plan,
                &app.playlist_cache,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
            (Vec::new(), picked)
        }
        GuiTab::SetOps => {
            let actions = views::set_ops::show(
                ui,
                playlists,
                &app.playlist_manifests,
                &mut app.set_form,
                &mut app.set_plan,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
            (actions, None)
        }
        GuiTab::Health => views::health::show(
            ui,
            playlists,
            active_playlist,
            manifest,
            selected,
            &mut app.health_form,
            &mut app.health_report,
            &mut app.sync_queue,
            &mut app.toast,
            &app.cmd_tx,
        ),
        GuiTab::GenreSplit => {
            let picked = views::genre_split::show_genre_split(
                ui,
                views::genre_split::GenreSplitViewCtx {
                    playlists,
                    selected_playlist_id: selected,
                    form: &mut app.genre_form,
                    plan_state: &mut app.genre_plan,
                    batch_progress: app.batch_progress.as_ref(),
                    sync_queue: &mut app.sync_queue,
                    pending_modal: &mut app.pending_modal,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
            (Vec::new(), picked)
        }
        _ => (Vec::new(), None),
    };
    if let Some(id) = picked {
        crate::sidebar_playlist_menu::select_playlist(
            id,
            &mut app.selected_playlist_id,
            &app.playlist_cache,
            &mut app.loading_playlists,
            &app.cmd_tx,
        );
    }
    actions
}

#[cfg(test)]
#[path = "studio_router_tests.rs"]
mod tests;
