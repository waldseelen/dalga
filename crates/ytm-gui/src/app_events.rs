use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::state::{AsyncState, DispatchEntryOutcome, WorkerCmd, WorkerEvent};

pub(crate) use crate::app_frame::finish_frame;

/// Apply a single background worker event onto `YtmGuiApp` state.
pub(crate) fn apply_worker_event(app: &mut YtmGuiApp, evt: WorkerEvent) {
    match evt {
        WorkerEvent::SessionLoaded(res) => crate::app_events_browse::session_loaded(app, res),
        WorkerEvent::AuthMissing => {
            // No credentials at all: an empty state, never a red banner.
            app.session = AsyncState::Idle;
            app.library = AsyncState::Idle;
            app.no_account = true;
        }
        WorkerEvent::YtStartupSkipped => {
            // Radio/Local modes: no session, no library, no error — just stay idle.
            app.session = AsyncState::Idle;
            app.library = AsyncState::Idle;
        }
        WorkerEvent::LibraryCacheHydrated(list) => {
            if !matches!(app.library, AsyncState::Ready(_)) && !list.is_empty() {
                app.library = AsyncState::Ready(list);
            }
        }
        WorkerEvent::LibraryLoaded(res) => {
            if let Ok(mut list) = res {
                app.offline_mode = false;
                let live_ids: std::collections::HashSet<&str> =
                    list.iter().map(|s| s.id.as_str()).collect();
                app.playlist_cache.retain(|id, _| {
                    id.starts_with("MPRE")
                        || id.eq_ignore_ascii_case("LM")
                        || live_ids.contains(id.as_str())
                });
                app.playlist_manifests
                    .retain(|id, _| live_ids.contains(id.as_str()));
                app.draft_cache.invalidate_all();
                for s in &mut list {
                    if s.track_count.is_none()
                        && let Some(cached) = app.playlist_cache.get(&s.id)
                    {
                        s.track_count = Some(cached.tracks.len());
                    }
                }
                if let Some(sel) = &app.selected_playlist_id
                    && !sel.eq_ignore_ascii_case("LM")
                    && !list.iter().any(|s| &s.id == sel)
                {
                    app.selected_playlist_id = None;
                }
                app.library = AsyncState::Ready(list);
                crate::last_view::library_loaded(app);
            } else if let Err(e) = res {
                if app.library.data().is_some() {
                    app.offline_mode = true;
                    let now = app.now_ms();
                    let msg = tr(app.lang(), Key::OfflineUsingCache).to_string();
                    app.status_bus.push_hint(msg, now);
                } else {
                    app.library = AsyncState::Failed(e);
                }
            }
        }
        WorkerEvent::PlaylistFirstPage {
            playlist_id,
            playlist,
        } => {
            if app.loading_playlists.contains(&playlist_id)
                && !app.playlist_cache.contains_key(&playlist_id)
            {
                app.draft_cache.set_preview(playlist_id, playlist);
            }
        }
        WorkerEvent::PlaylistLoaded {
            playlist_id,
            result,
        } => {
            app.loading_playlists.remove(&playlist_id);
            app.finish_preview(&playlist_id, result.as_ref().ok());
            match result {
                Ok(pl) => {
                    app.playlist_errors.remove(&playlist_id);
                    if pl.id.eq_ignore_ascii_case("LM") {
                        app.play_queue.seed_liked_from_tracks(&pl.tracks);
                    }
                    if let AsyncState::Ready(list) = &mut app.library
                        && let Some(sum) = list.iter_mut().find(|s| s.id == pl.id)
                    {
                        sum.track_count = Some(pl.tracks.len());
                    }
                    app.draft_cache.invalidate_playlist(&pl.id);
                    let pl_id = pl.id.clone();
                    let tracks_for_shuffle =
                        if app.pending_shuffle_playlist_id.as_deref() == Some(pl_id.as_str()) {
                            app.pending_shuffle_playlist_id = None;
                            Some(pl.tracks.clone())
                        } else {
                            None
                        };
                    crate::reveal::on_playlist_loaded(app, &pl_id, Ok(&pl));
                    app.playlist_cache.insert(pl_id.clone(), pl);
                    if let Some(tracks) = tracks_for_shuffle {
                        crate::playback_ops::dispatch_play_actions(
                            vec![crate::playback_ops::PlayAction::PlayPlaylistShuffledFrom {
                                tracks,
                                origin: crate::play_origin::ListOrigin::YouTubePlaylist {
                                    playlist_id: pl_id,
                                },
                            }],
                            app,
                        );
                    }
                }
                Err(e) => {
                    if !app.playlist_cache.contains_key(&playlist_id) {
                        app.draft_cache.invalidate_playlist(&playlist_id);
                    }
                    crate::reveal::on_playlist_loaded(app, &playlist_id, Err(&e));
                    app.playlist_errors.insert(playlist_id, e);
                }
            }
        }
        WorkerEvent::SearchResults(res) => {
            app.search_results = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::SearchSuggestionsLoaded { req_id, result } => {
            if let Ok(items) = result {
                let now = app.now_ms();
                app.search_controller.apply_suggestions(req_id, items, now);
            }
        }
        WorkerEvent::InstantLiveLoaded { req_id, result } => match result {
            Ok(page) => {
                app.search_controller.apply_live_results(req_id, page);
            }
            Err(err) => {
                app.search_controller.apply_live_error(req_id, err);
            }
        },
        WorkerEvent::Progress {
            done,
            total,
            message,
        } => {
            app.batch_progress = if done >= total {
                None
            } else {
                Some((done, total, message))
            };
        }
        WorkerEvent::DedupePlanned(res) => {
            app.dedupe_ui.reset_for_new_plan();
            app.dedupe_plan = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::SmartRoutePlanned(res) => app.smart_route_state.on_plan(res),
        WorkerEvent::SortPlanned(res) => {
            app.batch_progress = None;
            app.sort_plan = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::SetOpPlanned(res) => {
            app.set_plan = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::HealthScanned(res) => {
            app.batch_progress = None;
            app.health_report = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::GenreSplitPlanned(res) => {
            app.batch_progress = None;
            app.genre_plan = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::ArtistHarvested(res) => match res {
            Ok(harvest) => {
                let now = app.now_ms();
                app.status_bus.push_info(
                    true,
                    format!(
                        "Harvested {} track candidates from {}.",
                        harvest.tracks.len(),
                        harvest.artist_name
                    ),
                    now,
                );
                app.artist_harvest_modal = Some(
                    crate::views::artist_harvest::ArtistHarvestModal::new(harvest),
                );
            }
            Err(err) => {
                let now = app.now_ms();
                app.status_bus
                    .push_info(false, format!("Artist harvest failed: {err}"), now);
            }
        },
        WorkerEvent::SnapshotsLoaded(res) => {
            app.snapshots = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::SnapshotDetailLoaded(res) => {
            app.snapshot_detail = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::StatusToast { ok, message } => {
            crate::app_events_browse::status_message(app, ok, message, None);
        }
        WorkerEvent::AuthNotice { ok, message } => {
            let category = Some(crate::contracts::StatusCategory::Auth);
            crate::app_events_browse::status_message(app, ok, message, category);
        }
        WorkerEvent::SyncEntryFinished { entry_id, outcome } => {
            if matches!(outcome, DispatchEntryOutcome::Succeeded { .. }) {
                app.sync_queue.remove_entries(&[entry_id]);
                app.draft_cache.invalidate_all();
            }
        }
        WorkerEvent::LikeStatusResult {
            video_id,
            liked,
            result,
        } => match result {
            Ok(()) => {
                for lm_id in ["LM", "VLLM"] {
                    if let Some(lm) = app.playlist_cache.get_mut(lm_id) {
                        if !liked {
                            lm.tracks.retain(|t| t.video_id != video_id);
                            lm.track_count = lm.tracks.len();
                        }
                        app.draft_cache.invalidate_playlist(lm_id);
                    }
                }
                let msg = if liked {
                    "Added track to Liked Songs."
                } else {
                    "Removed track from Liked Songs."
                };
                let now = app.now_ms();
                app.status_bus.push_info(true, msg, now);
            }
            Err(err) => {
                app.play_queue.set_liked(&video_id, !liked);
                let now = app.now_ms();
                app.status_bus
                    .push_info(false, format!("Like update failed: {err}"), now);
            }
        },
        WorkerEvent::MutationFinished {
            ok,
            message,
            reload_ids,
        } => {
            app.batch_progress = None;
            let now = app.now_ms();
            app.status_bus.push_info(ok, message, now);
            if ok {
                for id in reload_ids {
                    if id == "__LIBRARY__" {
                        app.draft_cache.invalidate_all();
                        let _ = app.cmd_tx.send(WorkerCmd::RefreshLibrary);
                    } else {
                        app.playlist_cache.remove(&id);
                        app.draft_cache.invalidate_playlist(&id);
                        if app.loading_playlists.insert(id.clone()) {
                            let _ = app.cmd_tx.send(WorkerCmd::LoadPlaylist(id));
                        }
                    }
                }
            }
        }
        WorkerEvent::BrowseCacheHydrated(page) => {
            crate::app_events_browse::browse_cache_hydrated(app, page);
        }
        WorkerEvent::BrowseLoaded { browse_id, result } => {
            crate::app_events_browse::browse_loaded(app, browse_id, result);
        }
        WorkerEvent::WatchNextLoaded {
            video_id,
            seed_radio,
            result,
        } => crate::app_events_browse::watch_next_loaded(app, &video_id, seed_radio, result),
        WorkerEvent::LyricsLoaded(res) => crate::app_events_browse::lyrics_loaded(app, res),
        WorkerEvent::AudioConfigUpdated {
            cookie_jar,
            quality,
            preferred_browser,
        } => {
            crate::app_events_browse::audio_config_updated(
                app,
                cookie_jar,
                quality,
                preferred_browser,
            );
        }
        WorkerEvent::PlaylistCacheHydrated(cached) => {
            for pl in cached {
                if pl.id.eq_ignore_ascii_case("LM") {
                    app.play_queue.seed_liked_from_tracks(&pl.tracks);
                }
                if let AsyncState::Ready(list) = &mut app.library
                    && let Some(sum) = list.iter_mut().find(|s| s.id == pl.id)
                    && sum.track_count.is_none()
                {
                    sum.track_count = Some(pl.tracks.len());
                }
                app.playlist_cache.entry(pl.id.clone()).or_insert(pl);
            }
            app.draft_cache.invalidate_all();
        }
        WorkerEvent::PlaylistManifestLoaded {
            playlist_id,
            manifest,
        } => {
            app.playlist_manifests.insert(playlist_id, manifest);
        }
        WorkerEvent::StagedOpsLoaded(entries) => {
            app.sync_queue.load_entries(entries);
            app.mark_staged_persisted();
            app.draft_cache.invalidate_all();
        }
        WorkerEvent::MutationPolicyLoaded(policy) => {
            app.mutation_policy = policy;
        }
        WorkerEvent::JobStarted { job_id, label } => {
            app.active_job_id = Some(job_id);
            app.batch_progress = Some((0, 1, label));
        }
        WorkerEvent::JobEnded(job_id) => {
            if app.active_job_id == Some(job_id) {
                app.active_job_id = None;
                app.batch_progress = None;
            }
        }
        WorkerEvent::CatalogSearchResults { query, filter, .. }
            if !app.search_controller.is_current_catalog(&query, filter) => {}
        WorkerEvent::CatalogSearchResults { append, result, .. } => match result {
            Ok(page) => {
                app.search_controller.catalog_started = false;
                app.search_controller.catalog_more = false;
                if append && let AsyncState::Ready(existing) = &mut app.catalog_results {
                    existing.tracks.extend(page.tracks);
                    existing.cards.extend(page.cards);
                    existing.continuation = page.continuation;
                } else {
                    app.catalog_results = AsyncState::Ready(page);
                }
            }
            // The page on screen stays, and the button can be pressed again.
            Err(e) if append => {
                app.search_controller.catalog_more = false;
                let now = app.now_ms();
                app.status_bus
                    .push_info(false, format!("Search load more failed: {e}"), now);
            }
            Err(e) => {
                app.search_controller.catalog_started = false;
                app.catalog_results = AsyncState::Failed(e);
            }
        },
        WorkerEvent::BrowseContinuationLoaded { browse_id, result } => match result {
            Ok(more) => {
                if let AsyncState::Ready(page) = &mut app.browse_state
                    && page.browse_id == browse_id
                {
                    page.sections.extend(more.sections);
                    page.tracks.extend(more.tracks);
                    page.continuation = more.continuation;
                }
            }
            Err(e) => {
                let now = app.now_ms();
                app.status_bus
                    .push_info(false, format!("Browse load more failed: {e}"), now);
            }
        },
        WorkerEvent::LyricsPayloadLoaded {
            video_id,
            provider,
            result,
        } => crate::views::lyrics_panel::payload_loaded(app, &video_id, provider, result),
        WorkerEvent::LyricsMetaLoaded {
            video_id,
            offset_ms,
            pin,
        } => crate::views::lyrics_panel::meta_loaded(app, &video_id, offset_ms, pin),
        WorkerEvent::PlaybackSessionLoaded(raw_json) => {
            if let Ok(snap) =
                serde_json::from_str::<crate::play_queue::PlayQueueSnapshot>(&raw_json)
            {
                // Files opened from the command line, or a queue already in use, win.
                if app.play_queue.current_track().is_none() {
                    app.play_queue.restore_from_snapshot(&snap);
                    crate::play_ahead::restored(app);
                }
                app.player.set_volume(snap.volume);
            }
        }
        WorkerEvent::SystemThemeChanged(dark) => {
            app.theme_state.os_dark = dark;
        }
        other => crate::app_events_media::apply_media_event(app, other),
    }
}
