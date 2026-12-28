# ARCHITECTURE.md

Architectural blueprint and code locator for **Dalga** (workspace `dalga`: binaries `dalga` and `dalga-cli`). Keep crate boundaries strict and source files `<= 400` lines.

---

## 1. Workspace Topology

```text
YTMUSICFY/
├── Cargo.toml                   # 7-crate workspace manifest & shared dependencies
├── CLAUDE.md                    # Binding rules & read order
├── SPEC.md / GLOSSARY.md        # Domain contracts & canonical terminology
├── TASKS.md                     # Active v0.6.0–v0.7.0+ roadmap & locked product decisions
├── PROGRESS.md                  # Dates, releases, and verified gate outputs
├── assets/brand/                # Dalga Concept A monochrome 3D PNGs, .ico, .desktop, drafts/
├── config/                      # config.example.toml, genres.example.toml
├── tests/fixtures/              # Sanitized InnerTube JSON payloads for deterministic tests
└── crates/
    ├── ytm-core/                # InnerTube HTTP/2 client, SAPISIDHASH auth, recursive parsers, FetchManifest
    ├── ytm-store/               # ProjectDirs paths, SQLite persistence (schema v8), snapshots, export/import
    ├── ytm-ops/                 # Pure deterministic planning (dedupe, LIS sort, set ops, health, smart route)
    ├── ytm-enrich/              # Rate-limited MusicBrainz / Last.fm / Deezer / ListenBrainz genre & year splitter
    ├── ytm-media/               # Pure-Rust yt-dlp + ffmpeg probe, arg builder, progress parser & bounded job queue
    ├── ytm-cli/                 # Clap CLI (`dalga-cli`, incl. `dl`) + Ratatui TUI
    └── ytm-gui/                 # eframe/egui desktop app (`dalga`), Tokio worker, mpv IPC player, MPRIS2/SMTC
```

---

## 2. Crate Dependency Graph & Layer Flow

```text
ytm-gui (`dalga` desktop + worker + mpv IPC + MPRIS2/SMTC) ──┐
ytm-cli (`dalga-cli` + Ratatui TUI)                        ──┼──> ytm-media  (yt-dlp + ffmpeg queue, zero sibling deps)
                                                             ├──> ytm-ops    (pure planners)
                                                             ├──> ytm-enrich -> ytm-store, ytm-core
                                                             ├──> ytm-store  -> ytm-core
                                                             └──> ytm-core   (zero sibling deps)
```

- **`ytm-core`**: zero sibling crate dependencies; owns `InnerTubeClientTrait`, `HttpTransport`, recursive JSON tree search, `PlaylistAccess`, `FetchManifest`, chunked playlist mutations (`<= 50` actions/POST).
- **`ytm-store`**: depends only on `ytm-core` models; owns `ProjectDirs::from("", "", "dalga")`, SQLite migrations (`schema v8`: `local_favorites` v6, `download_jobs` v7, `lyrics_meta` v8), `0600` secret file writes, atomic pre-mutation snapshots, `staged_ops`, `playlist_cache`, `playback_session`.
- **`ytm-ops`**: depends only on `ytm-core` models; pure deterministic algorithms with zero network/FS IO.
- **`ytm-enrich`**: checks `ytm-store` SQLite cache before rate-limited external metadata queries.
- **`ytm-media`**: zero sibling crate dependencies; typed `yt-dlp` probe/arg builder, progress parser, bounded `JobQueue`, and `CREATE_NO_WINDOW` async runner.
- **`ytm-cli`**: CLI subcommands (`--dry-run` default, including `dalga-cli dl`), pre-mutation snapshot guard, Ratatui TUI.
- **`ytm-gui`**: desktop UI (`dalga`), `Brand`, `Theme`, `mpv` IPC playback, `ArtworkCache`, Win32 stabilization (`logging`, `single_instance`, `win_reveal`, `process_util`), and Tokio worker lanes.

---

## 3. Code Locator (Where to Find Everything)

### `crates/ytm-core/src/`
- `models.rs`, `browse_models.rs`, `fetch_models.rs`, `error.rs`, `traits.rs`: core domain types (`Track`, `Playlist`, `PlaylistAccess`, `FetchManifest`, `SearchPage`, `BrowsePage`, `LyricsPayload`) and `InnerTubeClientTrait`.
- `auth.rs`, `http.rs`: `SAPISIDHASH` signing, Netscape cookie conversion, `ReqwestTransport` (`rustls-tls`) / `MockTransport`.
- `client.rs`, `client_playlist.rs`, `client_browse.rs`, `client_mutations.rs`: InnerTube endpoints and chunked POST execution.
- `parser/{tree,track,playlist,playlist_edit,browse,browse_cards,search}.rs`: anti-fragile recursive JSON extractors (never hardcode array indices).

### `crates/ytm-store/src/`
- `paths.rs`, `models.rs`, `traits.rs`, `error.rs`: `AppPaths`, `write_atomic`, `write_secret_file` (`0600` on Unix).
- `db.rs`, `offline_cache.rs`, `playlist_cache.rs`, `snapshot.rs`, `staged_ops.rs`, `playback_session.rs`, `export.rs`: SQLite schema (`v4`), snapshot store, JSON/CSV/M3U8 export/import.

### `crates/ytm-ops/src/`
- `models.rs`, `normalize.rs`, `dedupe.rs`, `sort.rs`, `set_ops.rs`, `health.rs`, `restore_plan.rs`: pure planners (`plan_dedupe`, `plan_sort` LIS minimal moves, `plan_set_op`, `scan_playlist_health`, `plan_restore_diff`).

### `crates/ytm-enrich/src/`
- `models.rs`, `error.rs`, `traits.rs`, `normalize.rs`, `rate_limit.rs`, `providers.rs`, `taxonomy.rs`, `genre_split.rs`, `splitter.rs`.

### `crates/ytm-cli/src/`
- `main.rs`, `lib.rs`, `cli.rs`, `config.rs`, `runner.rs`, `mutations.rs`, `restore.rs`, `render.rs`, `tui.rs`, `tui_render.rs`.

### `crates/ytm-gui/src/`
- **Interface language:** `i18n.rs` (`tr` keys, `txt` pairs), `notices.rs` + `notices_tr.txt` (Turkish for notices, errors and progress that the app and workers write in English; applied in `StatusBus` and where errors are drawn).
- **App Shell & Navigation:** `main.rs`, `lib.rs` (Wayland `vsync` guard + window icon), `app.rs` (`YtmGuiApp`), `app_frame.rs` (`sync_theme_and_input`, `finish_frame`), `frame_schedule.rs` (when an idle window wakes itself), `transport.rs` (play/pause, media keys), `system_status.rs` (areas in the status popup), `app_events.rs` (`apply_worker_event`), `tab_bar.rs`, `tab_router.rs`, `studio_router.rs` (Studio tools and the playlist picked inside one), `overlays.rs`, `confirm_modal.rs`, `navigation.rs`, `interaction.rs`, `shortcuts.rs`, `command_palette.rs`, `sidebar*.rs`.
- **V2 Shell & Navigation:** `app_shell.rs` (draws the top bar, sidebar, drawers and page, then the floating player), `top_bar.rs`, `studio_menu.rs`, `nav_history.rs` (Back/Forward with searches and local pages), `play_origin.rs` + `play_queue_origin.rs` (which list a queued track came from), `reveal*.rs` (from a title, artist or album to its place), `tokens.rs` + `theme_palette.rs` (metrics and colour roles).
- **Tray, Window Lifecycle & Mini Player:** `tray.rs` (`TrayBackend`, `TrayController`), `tray_linux.rs` (`ksni`), `tray_windows.rs` (`tray-icon`), `window_lifecycle.rs` (`resolve_close_request`), `mini_player.rs` (edge snap, monitor clamping, idle opacity).
- **Brand, Theme & Icons:** `brand.rs` (centralized `Dalga` strings & embedded Concept A logos), `contracts.rs` (`ThemeMode`, `AccentPalette`, `UiLang`, `MiniPlayerMode`, `CloseAction`, `StatusPriority`, `StatusMessage`), `theme.rs`, `icons.rs`.
- **Credentials & Config:** `auth_store.rs` (`0600` `auth.json` primary, `YTM_USE_SECRET_SERVICE=1` opt-in, `$XDG_RUNTIME_DIR` tmpfs `mpv` cookie jar).
- **Playback & OS Media:** `player.rs`, `player_actor.rs`, `player_process.rs`, `player_ipc.rs`, `player_ipc_channel.rs` (command pipe), `win_audio_session.rs` (icon in the Windows volume mixer), `win_hidden_pump.rs` (frames while hidden to the tray), `player_actor_fx.rs` (effects, sleep deadline), `player_sleep.rs`, `player_actor_play.rs` (ready / joined / fresh stream), `player_actor_types.rs`, `player_preload.rs` and `player_resolve.rs` (background resolves), `play_ahead.rs` (which row is about to be played), `last_view.rs` (reopen), `play_queue.rs`, `playback_ops.rs`, `media_controls.rs` (`souvlaki` MPRIS2 / Win32 `HWND` SMTC), `artwork.rs` (bounded HTTP + 50 MiB disk LRU).
- **State & Sync:** `state.rs`, `state_forms.rs`, `sync_queue.rs`, `sync_ops.rs`, `sync_op_text.rs` (what a change does, in plain words), `sync_draft.rs`, `draft_cache.rs`, `playlist_meta_modal.rs`.
- **3-Lane Async Worker (`worker*.rs`):**
  - `worker.rs`: `Interactive` / `BackgroundJob` / `MutationSerial` dispatcher.
  - `worker_msgs.rs` (commands), `worker_events.rs` (events): `WorkerCmd` & `WorkerEvent` contracts.
  - `ext_bridge.rs`: one-shot `127.0.0.1` listener for the `extension/` browser extension (random port, one-time key in the URL fragment, extension `Origin` only, 64 KiB body cap, 180 s window, one pending connect at a time, app-side cancel, `/import` and `/cancel` routes, non-terminal `/hello` capped at 4, 8 s no-answer report, no cap on rejected requests); received header text goes through the normal `ImportAuth` path.
  - `account_state.rs`: `SessionError` classification and the `ConnectStage` / `ConnectFailure` progress types.
  - `account_view.rs`: pure account state → label / message / action mapping and the connect actions; `views/account_strip.rs` (strip, top-bar button), `views/connect_account.rs` (first-run card).
  - `worker_auth.rs`: `yt-dlp` `0700` temp-dir browser import (`browser_import.rs`: 90 s bound, process tree killed on timeout or abort) + off-thread Wayland clipboard import (`wl-paste`).
  - `worker_media.rs`, `worker_lyrics*.rs` (lyrics sources, retiming, stale-answer dropping; `_local` for files on disk, `_remote` for YouTube Music and captions), `worker_jobs.rs`, `worker_plans.rs`, `worker_exec.rs`, `worker_sync.rs`, `worker_sync_ops.rs`, `worker_sync_move.rs` (add first, remove only what arrived), `worker_sync_create.rs` (new playlists, read back before the source is emptied).
- **Views (`views/`):**
  - Core & Home: `auth.rs`, `browse.rs`, `home_cards.rs`, `search.rs`, `search_dropdown.rs`, `queue_lyrics*.rs`, `lyrics_*.rs` (`_feed` requests and answers, `_panel` + `_render` + `_layout` drawing, `_menu`, `_states`, `_strip` for the Mini Player), `player_bar.rs`, `mini_player_view.rs` (window and its height), `mini_player_contents.rs`, `mini_player_search.rs`, `menu_layout.rs` (menu sections and scrolling), `settings.rs`, `components.rs`, `context_menu.rs`, `context_menu_model.rs`.
  - Shared V2 widgets: `buttons.rs`, `track_row*.rs` (one row for every track list), `metadata_links.rs`, `tool_frame.rs` + `setting_row.rs` (Studio tools and settings rows), `playlist_picker.rs`, `tool_labels.rs` (plain names for sort fields, problems, backup reasons), `player_bar_*.rs` (floating player), `search_*.rs` (sections of the one search), `home_*.rs`, `radio_*.rs`, `local_library_*.rs`, `settings_*.rs`.
  - Library & Repertoire: `inspect.rs`, `inspect_toolbar.rs`, `inspect_helpers.rs`, `inspect_rows.rs`, `inspect_actions.rs`, `inspect_sort.rs`, `repertoire_tree.rs`, `repertoire_target.rs`, `repertoire_batch.rs`, `split_diff.rs`, `split_pane.rs`.
  - Studio & Safety: `dedupe*.rs`, `smart_route*.rs` (`_stage` turns choices into pending changes), `sort.rs`, `set_ops.rs`, `health.rs`, `genre_split*.rs`, `genres_snapshots.rs`, `sync.rs`, `sync_confirm.rs`.

---

## 4. Runtime & Cross-Platform Invariants

- **3-Lane Worker:** UI never blocks on HTTP, `yt-dlp`, `wl-paste`, or SQLite writes; `MutationSerial` enforces `Snapshot -> Pre-flight Drift Check -> Chunked POST -> Read-Back FetchManifest`.
- **Runtime tools:** `dep_paths.rs` (system `PATH` first, then the newer of the managed and the shipped copy; `PATH` for child processes), `dep_check.rs` (versions), `dep_probe.rs`, `dep_installer.rs`. `packaging/windows-tools.json` pins what `scripts/package-windows.ps1` puts into the Windows archive.
- **Wayland Safety:** `lib.rs` disables blocking GL `vsync` on Linux Wayland (`WAYLAND_DISPLAY`) so `eglSwapBuffers` never stalls Hyprland `xdg_wm_base.ping` on hidden workspaces; `app_events.rs` & `player_ipc.rs` throttle `time-pos` repaints (`200ms` active -> `1500ms` unfocused/minimized).
- **Credential Safety:** `auth_store.rs` reads/writes `0600` `auth.json` directly and never spawns `secret-tool` unless `YTM_USE_SECRET_SERVICE=1` is set (avoids GNOME Keyring modal prompts on autologin desktops).

---

## 5. External Services

| Service | Purpose | Constraints / Pacing |
| :--- | :--- | :--- |
| YouTube Music InnerTube (`music.youtube.com/youtubei/v1/`) | Canary, browse, search, watch-next/lyrics, mutations | `SAPISIDHASH`, `<= 50` actions/POST, 600ms pacing, jittered backoff |
| MusicBrainz / Last.fm / Deezer / ListenBrainz | Genre & release-year enrichment | `>= 1.1s` MusicBrainz interval; SQLite cached |
| Local `mpv` + `yt-dlp` | Audio playback & browser cookie import | JSON IPC (`UnixStream` / Named Pipe), `0600` runtime cookie jar |
