use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::state::{AsyncState, WorkerCmd, WorkerEvent};

/// The stand-in artist of a file without tags, in the interface language.
fn local_file_label(lang: crate::i18n::ResolvedLang, artist: &str) -> Option<&'static str> {
    (artist == crate::media_source::LOCAL_FILE_ARTIST[0]).then(|| {
        crate::i18n::txt(
            lang,
            crate::media_source::LOCAL_FILE_ARTIST[1],
            crate::media_source::LOCAL_FILE_ARTIST[0],
        )
    })
}

/// Play the walked drag-and-drop files (Task 28.4), unless a newer choice replaced them.
fn open_dropped(app: &mut YtmGuiApp, seq: u64, mut items: Vec<crate::media_source::PlayableItem>) {
    if !app.local_lib.drops.accept(seq, app.play_queue.generation()) {
        return;
    }
    let lang = app.lang();
    for artist in items.iter_mut().flat_map(|item| &mut item.artists) {
        if let Some(name) = local_file_label(lang, &artist.name) {
            artist.name = name.to_string();
        }
    }
    let count = items.len();
    if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
        crate::playback_ops::start_playing_item(&cur, app);
        let now = app.now_ms();
        app.status_bus
            .push_info(true, format!("Opened {count} media file(s)."), now);
    }
}

impl YtmGuiApp {
    /// Play files and folders from the OS (dropped, or passed on the command line).
    pub(crate) fn open_paths(&mut self, paths: Vec<std::path::PathBuf>) {
        let seq = self.local_lib.drops.begin(self.play_queue.generation());
        let _ = self.cmd_tx.send(WorkerCmd::ExpandDrop { seq, paths });
    }

    /// The whole list arrived: drop the first-page preview and, if the queue was started from
    /// it, add the tracks that were not there yet.
    pub(crate) fn finish_preview(&mut self, playlist_id: &str, full: Option<&ytm_core::Playlist>) {
        let Some(preview) = self.draft_cache.take_preview(playlist_id) else {
            return;
        };
        let same_queue = preview.queue_list == Some(self.play_queue.list_id())
            && !self.play_queue.tracks().is_empty();
        if let Some(full) = full
            && same_queue
        {
            // Add what the page did not have, counted per song: the list may have changed since
            // its first page was read, and a playlist may hold a song twice.
            let mut queued = std::collections::HashMap::<&str, usize>::new();
            for track in &preview.playlist.tracks {
                *queued.entry(&track.video_id).or_default() += 1;
            }
            for track in &full.tracks {
                match queued.get_mut(track.video_id.as_str()) {
                    Some(left) if *left > 0 => *left -= 1,
                    _ => {
                        self.play_queue.append(track.clone());
                    }
                }
            }
        }
    }

    /// A Radio/Local start reads nothing from YouTube; the first YouTube tab shown does.
    pub(crate) fn open_youtube_if_shown(&mut self) {
        let skipped = self.gui_config.app_mode.is_some_and(|m| !m.yt_enabled())
            && matches!(self.session, AsyncState::Idle)
            && matches!(self.library, AsyncState::Idle)
            && !self.no_account;
        if skipped
            && (self.active_tab.requires_account() || self.search_controller.has_unsent_catalog())
            && self.cmd_tx.send(WorkerCmd::OpenYouTube).is_ok()
        {
            let loading = tr(self.lang(), Key::BrowseLoading).to_string();
            self.session = AsyncState::Loading(loading.clone());
            self.library = AsyncState::Loading(loading);
        }
    }
}

/// Apply settings and multi-source worker events (Radio, Local Library) without growing `app_events.rs` past 400 lines.
pub(crate) fn apply_media_event(app: &mut YtmGuiApp, ev: WorkerEvent) {
    match ev {
        WorkerEvent::GuiConfigLoaded(cfg) => {
            // The view left open, else the saved mode, picks the first tab. Only the first config
            // has no mode before it.
            if app.gui_config.app_mode.is_none()
                && let Some(mode) = cfg.app_mode
            {
                if !mode.yt_enabled() {
                    app.catalog_filter = ytm_core::SearchFilter::Top;
                }
                crate::last_view::open(app, mode, cfg.last_view.as_deref());
            }
            app.mutation_policy = cfg.mutation_policy;
            app.audio_quality = cfg.audio_quality;
            app.ui_scale = crate::gui_config::sanitize_ui_scale(cfg.ui_scale);
            app.search_controller.load_recent(&cfg.recent_searches);
            app.tray_ctrl
                .set_enabled(cfg.tray_enabled, app.egui_ctx.clone());
            if cfg.app_mode.is_none() {
                app.mode_picker_open = true;
            } else if !cfg.system_check_done {
                // First-run system check waits until a mode has been chosen.
                let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
            }
            if !cfg.watched_folders.is_empty() {
                request_local_index_and_favorites(app);
            }
            app.gui_config = cfg;
            crate::last_view::watch(app);
        }
        WorkerEvent::GuiConfigSaved { folders_changed } => {
            app.tray_ctrl
                .set_enabled(app.gui_config.tray_enabled, app.egui_ctx.clone());
            // First run: the system check follows the mode choice.
            if app.gui_config.app_mode.is_some() && !app.gui_config.system_check_done {
                let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
            }
            if folders_changed {
                request_local_index_and_favorites(app);
            }
        }
        WorkerEvent::RadioCountriesLoaded(res) => {
            app.radio.countries = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::RadioTopTagsLoaded(res) => {
            app.radio.top_tags = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::RadioCountryStationsLoaded {
            req_id,
            country_code,
            result,
        } => {
            if result.is_ok() {
                app.status_bus
                    .clear_category(crate::contracts::StatusCategory::Radio);
            }
            app.radio
                .apply_country_stations(req_id, &country_code, result);
        }
        WorkerEvent::RadioGlobalSearchLoaded { req_id, result } => {
            if result.is_ok() {
                app.status_bus
                    .clear_category(crate::contracts::StatusCategory::Radio);
            }
            app.radio.apply_global_search(req_id, result);
        }
        WorkerEvent::RadioFavoritesLoaded(favs) => {
            app.radio.favorites = favs;
            app.favorite_ids.retain(|k| !k.starts_with("radio:"));
            for s in &app.radio.favorites {
                app.favorite_ids.insert(format!("radio:{}", s.stationuuid));
            }
        }
        WorkerEvent::RadioStreamVetted { token, result } => {
            crate::radio_vet::on_vetted(app, token, result);
        }
        WorkerEvent::RadioRecentLoaded(recent) => {
            app.radio.recent = recent;
        }
        WorkerEvent::LocalLibraryLoaded { tracks, playlists } => {
            app.local_lib.tracks = std::sync::Arc::from(tracks);
            app.local_lib.playlists = playlists;
            app.local_lib.scanning = false;
        }
        WorkerEvent::DropExpanded { seq, items } => open_dropped(app, seq, items),
        WorkerEvent::AuthFilePicked(path) => {
            app.auth_import_error = None;
            let _ = app.cmd_tx.send(WorkerCmd::ImportAuthFile(
                path.to_string_lossy().into_owned(),
            ));
        }
        WorkerEvent::ExtensionAuthReceived(raw) => {
            app.auth_import_error = None;
            let _ = app.cmd_tx.send(WorkerCmd::ImportAuth(raw));
        }
        WorkerEvent::AuthImported(status) => {
            let lang = app.lang();
            let label = if matches!(
                app.session,
                AsyncState::Ready(_)
                    | AsyncState::Failed(crate::account_state::SessionError::Expired(_))
            ) {
                crate::i18n::txt(lang, "Yeniden bağlandı", "Reconnected")
            } else {
                crate::i18n::txt(lang, "Oturum içe aktarıldı", "Session imported")
            };
            let message = match status.account_name.as_deref().map(str::trim) {
                Some(name) if !name.is_empty() => format!("{label}: {name}"),
                _ => label.to_owned(),
            };
            crate::app_events_browse::session_loaded(app, Ok(status));
            app.on_connect_progress(crate::account_state::ConnectStage::Done);
            crate::app_events_browse::status_message(
                app,
                true,
                message,
                Some(crate::contracts::StatusCategory::Auth),
            );
            if let Some(ctx) = app.egui_ctx.clone() {
                crate::window_lifecycle::set_main_window_visible(&ctx, app, true);
            }
        }
        WorkerEvent::ConnectProgress(stage) => app.on_connect_progress(stage),
        WorkerEvent::AuthImportFailed(message) => app.auth_import_error = Some(message),
        WorkerEvent::LocalFolderPicked(path) => {
            let folder = path.to_string_lossy().into_owned();
            if !folder.is_empty() && !app.gui_config.watched_folders.contains(&folder) {
                app.gui_config.watched_folders.push(folder);
                app.local_lib.scanning = true;
                let folders: Vec<std::path::PathBuf> = app
                    .gui_config
                    .watched_folders
                    .iter()
                    .map(std::path::PathBuf::from)
                    .collect();
                let _ = app.cmd_tx.send(WorkerCmd::LocalScanFolders(folders));
            }
        }
        WorkerEvent::LocalScanFinished(res) => {
            app.local_lib.scanning = false;
            let ok = res.is_ok();
            let (Ok(summary) | Err(summary)) = res;
            app.local_lib.last_report =
                Some(crate::notices::localize(app.lang(), &summary).into_owned());
            let now = app.now_ms();
            app.status_bus.push_info(ok, summary, now);
        }
        WorkerEvent::LocalFavoritesLoaded(favs) => {
            app.favorite_ids.retain(|k| !k.starts_with("file:"));
            for p in &favs {
                app.favorite_ids.insert(format!("file:{p}"));
            }
        }
        WorkerEvent::DepStatuses(statuses) => {
            app.dep_statuses = statuses;
            finish_first_run_check(app);
        }
        WorkerEvent::DependencyInstalled { kind, result } => {
            app.dep_installing = None;
            let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
            let now = app.now_ms();
            match result {
                Ok(path) => {
                    app.status_bus
                        .clear_category(crate::contracts::StatusCategory::Dependencies);
                    app.status_bus.push_info(
                        true,
                        format!("Installed {} into {path}", kind.binary_name()),
                        now,
                    );
                }
                Err(err) => {
                    app.status_bus.push_info(
                        false,
                        format!("{} install failed: {err}", kind.binary_name()),
                        now,
                    );
                }
            }
            if let Some(next) = app.dep_install_queue.pop() {
                app.dep_installing = Some(next);
                let _ = app.cmd_tx.send(WorkerCmd::InstallDependency(next));
            }
        }
        WorkerEvent::MediaProbed(url, _) if url != app.media_dl.probed_url => {}
        WorkerEvent::MediaProbed(_, res) => match res {
            Ok(info) => {
                app.media_dl.selected_entries =
                    info.entries.iter().map(|e| e.url.clone()).collect();
                app.media_dl.probe_state = AsyncState::Ready(info);
            }
            Err(err) => {
                let now = app.now_ms();
                app.status_bus.push_info(false, err.clone(), now);
                app.media_dl.probe_state = AsyncState::Failed(err);
            }
        },
        WorkerEvent::MediaJobsUpdated(jobs) => {
            app.media_dl.jobs = jobs;
        }
        WorkerEvent::MediaTorrentRejected(reason) => {
            app.media_dl.torrent_notice = Some(reason);
        }
        WorkerEvent::MediaFolderPicked(path) => {
            let folder = path.to_string_lossy().into_owned();
            if !folder.is_empty() {
                app.media_dl.out_dir = folder;
            }
        }
        WorkerEvent::WatchResolved { item, add_to_queue } => {
            app.watch_ui.resolving = false;
            if add_to_queue {
                let title = item.title.clone();
                if app.play_queue.append_item(item.clone()) {
                    crate::playback_ops::start_playing_item(&item, app);
                }
                let now = app.now_ms();
                app.status_bus
                    .push_info(true, format!("Queued video: {title}"), now);
            } else {
                app.play_queue.start_with_items(vec![item.clone()], 0, 1);
                crate::playback_ops::start_playing_item(&item, app);
            }
        }
        _ => {}
    }
}

/// Request the local library index and favorites together (used from `GuiConfigLoaded`).
pub(crate) fn request_local_index_and_favorites(app: &YtmGuiApp) {
    let _ = app.cmd_tx.send(WorkerCmd::LocalLoadIndex);
    let _ = app.cmd_tx.send(WorkerCmd::LocalLoadFavorites);
}

/// First run: show the System Check only when a required tool is missing.
fn finish_first_run_check(app: &mut YtmGuiApp) {
    if app.gui_config.system_check_done || app.gui_config.app_mode.is_none() {
        return;
    }
    if app
        .dep_statuses
        .iter()
        .any(|d| d.kind.required() && !d.found)
    {
        app.system_check_open = true;
    } else {
        app.gui_config.system_check_done = true;
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dep_check::{DepKind, DepStatus};

    #[test]
    fn first_run_opens_system_check_only_when_a_required_tool_is_missing() {
        for (missing, opens) in [
            (None, false),
            (Some(DepKind::Aria2c), false),
            (Some(DepKind::Mpv), true),
        ] {
            let (tx, _keep_tx) = std::sync::mpsc::channel();
            let (_keep_rx, rx) = std::sync::mpsc::channel();
            let mut app = YtmGuiApp::init_with_channels(tx, rx, "./backups".into(), None);
            app.gui_config.app_mode = Some(crate::state::AppMode::YouTubeMusic);
            app.dep_statuses = DepKind::ALL
                .into_iter()
                .map(|kind| DepStatus {
                    kind,
                    found: missing != Some(kind),
                    path: None,
                    from_system: false,
                    version: None,
                    update: crate::dep_check::DepUpdate::Unavailable,
                    install_cmd: "",
                })
                .collect();
            finish_first_run_check(&mut app);
            assert_eq!(app.system_check_open, opens, "{missing:?}");
            assert_eq!(app.gui_config.system_check_done, !opens, "{missing:?}");
        }
    }
}
