# Changelog

All notable changes to **Dalga** (`ytm-architect`) are documented in this file.
`.github/workflows/release.yml` extracts the matching `## [vX.Y.Z]` section directly into GitHub Release notes.

## [v0.7.0] — 2026-12-01

**Windows 11 Stabilization, Playback Preload, Tray/Mini-Player Fixes, UI Consistency & Explorer-Style Columns.**

### Added

- **Background Next-Track Preload (`player_preload.rs`, `player_actor.rs`, `playback_ops.rs`):** `PreloadCache` pre-resolves the next queued YouTube track's direct audio stream URL via `yt-dlp -g` as soon as the current track enters `Playing`, making `Next` and auto-advance transitions near-instantaneous.
- **Deno Runtime Support (`dep_check.rs`, `dep_installer.rs`):** Added `DepKind::Deno` (`deno.exe`) to parallelized System Check and one-click `Auto Install` into `data/bin` so modern `yt-dlp` solves YouTube EJS challenges reliably.
- **Open-Browser Cookie Staging & Persistence (`win_cookie_stage.rs`, `auth_store.rs`, `worker_auth.rs`):** Cookies persist in `config/cookies.txt` (migrating legacy temp files) and Windows Chromium profiles are staged via `OpenOptionsExt::share_mode(0x7)` so browser import succeeds even while Brave/Chrome/Edge is open.
- **Explorer-Style List Columns (`views/inspect_columns.rs`, `views/inspect.rs`, `views/inspect_rows.rs`, `gui_config.rs`):** Show/hide columns (including `Type` and `Status`), drag column borders to resize, move columns left/right via header right-click menu or toolbar `"Columns"` picker, and persist layout in `config.toml`.
- **Sidebar Playlist Double-Click Shuffle (`sidebar_playlists.rs`, `playback_favorites.rs`, `app_events.rs`):** Double-clicking any YouTube Music playlist in the left sidebar immediately starts playing it in Shuffle mode.
- **Smart Route Bulk Selection & 3-Layer Zero-Duplicate Routing (`views/smart_route_bulk.rs`, `views/smart_route_table.rs`, `views/smart_route.rs`):** Added multi-select checkboxes (`Select All / Clear`) in `Tracks`, a right-drawer Bulk Route summary card with per-target counts and 1-click `Move Selected / Move All Matched / Copy`, and 3-layer duplicate protection (SQLite `already_in_target` + batch `video_id` dedupe + RAM cache + live YouTube check before POST).
- **Categorized Auto-Clearing Notifications (`contracts.rs`, `status_bus.rs`, `status_ribbon.rs`):** `StatusCategory` automatically clears stale Playback, Auth, Dependencies, Radio, and Network errors upon recovery, with a `"Clear All"` popup action.

### Improved & Fixed

- **Playback Buffering & Reconnect (`player.rs`, `player_ipc.rs`, `player_process.rs`, `player_bar_transport.rs`, `mini_player_view.rs`):** Added `PlayerState::Buffering` (`core-idle`), `mpv` cache/readahead + `stream-lavf-o` HTTP reconnect flags, 2× automatic YouTube transient retry, and a loading spinner instead of a misleading `Reload` icon while buffering.
- **Windows 11 Reveal, Tray & Mini Player (`win_reveal.rs`, `single_instance.rs`, `tray_windows.rs`, `window_lifecycle.rs`, `mini_player_view.rs`):** Fixed `WS_VISIBLE = 0` launch reveal (`SW_RESTORE` + `AllowSetForegroundWindow` + `SetWindowPos`), `EnumWindows` single-instance activation, direct Win32 `"Show Dalga"` / `"Quit Dalga"` tray actions while hidden, Mini Player `HWND_TOPMOST` + smooth header drag, and `status_ribbon` 30fps repaint cap.
- **UI Consistency & Settings/Auth Layout (`views/search.rs`, `views/settings.rs`, `views/auth.rs`, `views/layout_helpers.rs`, `studio_menu.rs`, `tab_bar.rs`):** Unified direct-song search rows onto `render_track_row`, removed the redundant top-nav `Settings` tab, centered `Settings | Auth` sub-tabs and `Auth` view, and fixed `centered_container` height + two-row Settings header so `System Check` never overlaps sub-tabs.

## [v0.6.0] — 2026-12-01

**Windows 11 Production Stabilization, Full Dalga Rebrand, Quality Hardening & Watch/Download (`ytm-media`).**

### Added

- **Full Dalga Rebrand & Windows PE Metadata:** primary desktop binary `dalga` (`dalga.exe`) with embedded `dalga.ico` + PE VersionInfo (`build.rs`), CLI `dalga-cli`, single-level `%APPDATA%\dalga` / `%LOCALAPPDATA%\dalga`, `dalga.sqlite` with automatic one-time legacy DB migration, `\\.\pipe\dalga-mpv-*`, and `DALGA_*` env vars.
- **Portable File Logging & Fatal Crash Dialog (`logging.rs`):** line-flushed `dalga.log` next to `dalga.exe` (5 MiB rotation, fallback to `%LOCALAPPDATA%\dalga\logs`), `dalga-crash.log`, panic hook + Win32 `MessageBoxW`, and startup/HWND/first-frame/dependency/mpv/yt-dlp telemetry.
- **Single-Instance Guard (`single_instance.rs`):** Windows `Local\DalgaSingleInstanceMutex` restores and focuses the existing Dalga window instead of opening duplicate instances.
- **Win32 Visibility Watchdog (`win_reveal.rs`):** extracts native `HWND` inside `eframe::CreationContext` and invokes `ShowWindowAsync(SW_SHOW)` if stuck at `WS_VISIBLE = 0`, plus `-32000` minimized coordinate sanitization.
- **Zero-Flash Subprocess Layer (`process_util.rs`):** every child process spawns with `CREATE_NO_WINDOW`; `theme_detect.rs` reads `AppsUseLightTheme` in-process via `RegGetValueW` (zero `reg.exe` spawns, 30s interval); `mpv.exe` attaches to a Win32 Job Object (`KILL_ON_JOB_CLOSE`); `browser_launch.rs` uses `ShellExecuteW`.
- **Self-Contained Dependency Provisioning (`dep_installer.rs`, `dep_check.rs`, `views/system_check.rs`):** pure-Rust in-process `sevenz-rust` / `zip` downloads for standalone `mpv.exe` (`shinchiro` / `zhongfly`), `yt-dlp.exe` (SHA-256 + PE check), and `ffmpeg.exe`/`ffprobe.exe` (`gyan.dev`), `"Install All Missing"` button, live Windows Registry `Path` refresh on `Recheck`, and complete removal of `winget install mpv.net`.
- **Watch & Download (`crates/ytm-media`, `schema v7`, `dalga-cli dl`, `views/watch.rs`, `views/download.rs`):** pure-Rust `yt-dlp` + `ffmpeg` probe, typed arg builder (`--` barrier), progress parser, bounded `JobQueue` (`max_concurrent=2`, `cap=500`), SQLite `download_jobs` persistence (`v6 -> v7`), dry-run-by-default `dalga-cli dl`, Watch & Download workspaces (up to 8K 4320p / 4K 2160p / 2K 1440p + Audio Only streaming; MP4/MKV/WEBM/MOV video & FLAC/WAV/MP3/M4A/OPUS/AAC/Vorbis audio downloads), native `rfd` Browse folder picker, enabled Mode Picker card, and YouTube track context-menu `"Download"` shortcut.
- **Settings Diagnostics & Native Folder Picker (`views/settings_diagnostics.rs`, `logging.rs`, `worker_local.rs`):** Settings `Changelog & Version` + live `Runtime Logs` sub-tabs with configurable maintenance log directory and one-click bundle export; async `rfd` native folder picker for Local Files `+ Add Folder` and Download output directory.
- **Branded Startup Splash (`views/splash.rs`):** single-window cross-platform (Windows & Linux) startup splash with centered Dalga logo, version, and smooth accent sweep bar.

### Improved & Fixed

- **`flat-dense` UI/UX Overhaul & Dynamic Accent Hygiene (`theme.rs`, `studio_menu.rs`, `views/`):**
  - Declared `flat-dense` preset with crisp `surface-raised` cards, `1px` input/button seams, `2px` focus rings, and WCAG AA contrast across Dark and Light modes while preserving dynamic album-art/radio accent on live state signals (progress bar, active row, selected nav indicator, Player Bar top rule).
  - Moved primary workspace navigation to a centered top horizontal bar (`primary_workspace_nav`); the left playlist sidebar now auto-hides on Radio, Local Files, Watch, Download, and Settings.
  - Replaced Local Files double sidebar with horizontal segmented tabs and a full-width 4-column virtualized table (`28–30px` fixed rows, Lucide `Icon::Play`); centered Settings (`960px`), Watch (`880px`), and 2-column Download (`1180px`); expanded YouTube Music Home `Song mixes` to full width with right-aligned hover actions.
  - Added sticky **Staged Action Bar** directly above the Player Bar (`[Undo] [Review] [Apply Now (Ctrl+Shift+Enter)]`) for 1-click Sync execution, fixed Player Bar transport symmetry (`66px` height, centered `34px` circular Play button), and grouped the Heart button next to track info.

- **Strict Source Isolation (`H-D1`):** closed `SyncQueue` leaks in `context_menu_model.rs`, `context_menu.rs`, `player_bar_right.rs`, and `app_frame.rs` so Radio/Local items never expose YouTube playlist/radio/link actions.
- **Frame Loop & Live Radio:** eliminated double per-frame `PlayQueue` clone in `player_bar_left.rs`, removed per-frame `favorites`/`recent` clones in `radio.rs`, virtualized `Local` Albums/Artists via `ScrollArea::show_rows`, deduplicated the zero-alloc `LIVE` badge, guarded `PlayerController::seek_absolute` for live streams, enforced `H-D5` flag-only pinned countries in `radio_rail.rs`, and added cancellable `notify` folder watchers.
- **400-Line Cap & i18n:** split `i18n_keys.rs` (`i18n_keys_list.rs`) and `context_menu_model.rs` (`context_menu_model_tests.rs`) so zero `.rs` files exceed 400 lines; localized remaining Radio, Local, Player, Watch, and Download strings in TR & EN.

## [v0.5.5] — 2026-11-29

Dalga grows up as a **daily driver**: the interface is rebuilt around how the app is actually used (Radio and local files first, YouTube Music when an account exists), playback stops lying about live radio, and the two things that used to leak across sources — likes and the queue — are now strictly isolated.

### Added

- **First-run mode picker (`gui_config.rs`, `views/mode_picker.rs`, `views/settings.rs`):**
  - A persisted `app_mode` (`Radio` / `LocalMusic` / `YouTubeMusic` / `WatchDownload`) is chosen on first launch from a four-card dialog; Watch & Download is marked "Soon" until Phase 5.6. The choice sets the initial tab, survives restarts, and can be re-opened from a new Settings row.
  - Old `config.toml` files without `app_mode` load as `None` (serde default) and are treated as first run.
- **No-account state (`views/connect_account.rs`, `tab_router.rs`, `worker_auth.rs`):**
  - Missing `auth.json` now emits `WorkerEvent::AuthMissing` instead of a session error: `session`/`library` stay `Idle`, **zero ribbon messages**, and every YouTube-backed tab renders a connect card with `Connect account` / `Use Radio`.
  - Radio and Local modes skip credential reads, cookie sweeps, cache hydration, session verification, and library loading entirely (`WorkerEvent::YtStartupSkipped`) — a disabled feature has zero side effects.
- **Grouped, collapsible left rail (`studio_menu.rs`, `sidebar.rs`, `sidebar_playlists.rs`, `tab_bar.rs`):**
  - Navigation is grouped **Library** (Radio / Local Files / YouTube Music) → **Studio** (Studio Tools / Safety & History) → **System** (Settings); a chevron collapses the rail to a 48 px icon strip with hover labels and persists `nav_collapsed`.
  - YouTube playlist tools (filter, `Index All`, new-playlist staging) are hidden on Radio / Local / Settings / Auth workspaces; the playlist row renderer moved into `sidebar_playlists.rs` so `sidebar.rs` stays at 206 lines.
- **Radio station context (`radio_context.rs`, `app_events*.rs`):**
  - Playing a station from a list records `StationContext { list_id, stations, idx }`, so next/previous (player bar, MPRIS, media keys) walk the visible list with wraparound, survive filter changes, and never auto-skip an Offline station.
- **Local favorites (`ytm-store/local_favorites.rs`, schema v6):** local tracks get their own `local_favorites` table (capped, `MAX_LOCAL_FAVORITES`) with a heart in the player bar that never touches YouTube Music.

### Improved

- **Radio & Local layout rework (`views/radio*.rs`, `flags.rs`, `theme.rs`):**
  - The country rail is now 8 pinned flag+code shortcuts plus a framed search over the full country list; unsupported country codes paint a text badge through the egui painter (the SVG `<text>` fallback never rendered, which produced ~225 blank gray chips).
  - Station rows have a single play affordance (artwork = play, hover ▶ / active ❚❚), row click selects, double-click plays, and the favourite star sits in a fixed 30 px right column so it can never clip at the window edge.
  - Search fields are framed boxes with a magnifier and a clear button; the M3U8/XSPF path field uses the same frame; the bottom detail strip reserves its height so the virtualized list cannot push it off-screen.
- **Player bar (`views/player_bar_left.rs`, `player_bar_right.rs`, `player_bar_transport.rs`):**
  - The left block is LTR with a reserved 64 px action column, so the title truncates instead of pushing heart/plus out of the bar; `YT` / `FX` text buttons collapsed into one `•••` menu; the codec badge only shows in wide mode.
  - The seek bar is a custom 4 px rail with accent fill, 4.5/6 px knob, hover/drag time preview, and click-and-drag seek; slider rails and scrollbar handles use `border_subtle` so they are visible against the panel.
- **Live radio playback (`player.rs`, `views/player_bar*.rs`):** `PlayerSnapshot.is_live` hides the seek slider and duration for radio streams, so the bar no longer shows a fake duration or flickers on ICY metadata updates.
- **Dependencies:** `ffmpeg` is now a **required** runtime dependency (all `DepKind`s are required); `mpv` and `yt-dlp` remain required for playback and library sync.

### Fixed

- Radio station rows no longer overlap under `ScrollArea::show_rows` virtualization (in-row vertical spacing zeroed).
- The player-bar title no longer clips to `"usic | Cyberpunk 2077"` at 1310 pt logical width.

## [v0.5.0] — 2026-11-29

Dalga becomes a true **multi-source player**: YouTube Music is now one source among Radio, Local Files, and Video, all driven by a single source abstraction that flows through the player, queue, session restore, and MPRIS. This release also lands the **Smart Route** Studio tool, a **Dedupe v2** overhaul, and a measured performance pre-flight (off-thread artwork decode, bounded runtimes, per-frame clone removal).

### Added

- **Multi-Source Player Foundation (`media_source.rs`, `play_queue.rs`, `play_queue_types.rs`, `media_controls.rs`):**
  - Introduced `MediaSource` (internally-tagged serde enum) and `PlayableItem { title, artist, duration_sec, artwork, source }` with `YouTube { video_id }`, `Radio { stationuuid, url }`, `LocalFile`, and `Video` variants; `From<&Track>` preserves full YouTube metadata (artists, album, `set_video_id`) losslessly.
  - `PlayQueue` now stores `PlayableItem`; the `Track`-typed API converts at the boundary so ~20 view/action call sites stayed unchanged. The player loads a URL or path from the source (no hard-coded `watch_url`); `ActorCmd::Play { source }` and `Reload` re-issue the current source.
  - Playback session snapshots gained a `source` field with `#[serde(default)]` YouTube fallback, so pre-v0.5.0 session JSON restores unchanged; MPRIS2/SMTC metadata is formatted per source, including live Radio ICY `media-title` updates.
- **Radio Workspace — Radio Browser (`ytm-core/radio_*`, `ytm-store/radio*`, `ytm-gui/radio_state.rs`, `flags.rs`, `worker_radio.rs`, `views/radio*.rs`):**
  - A standalone `Radio` sidebar workspace and tab (its own workspace, not a Studio tool). Radio Browser is the single source of truth; the SQLite cache (`schema v5`: `radio_countries`, `radio_stations`, `radio_favorites`, `radio_recent`, `radio_cache_meta`) is a speed layer with 24 h country / 7 d directory TTL and atomic per-country transaction replace.
  - Client does DNS mirror discovery (`all.api.radio-browser.info`) + shuffle, descriptive User-Agent, 8 s timeout, max 2 mirror attempts, and 429/5xx/timeout failover; an SSRF guard protects user-supplied stream URLs and favicons; the daily click counter is fire-and-forget and never blocks playback.
  - **Zero startup requests** — nothing is fetched until the Radio tab opens. Country list (default `TR`, persisted) shows 20×15 SVG flags (emoji banned) with letter-avatar fallback and lazy favicon (2 concurrent, 3 s, 256 KB, SSRF-guarded). Station list is virtualized (`show_rows`); global search is debounced 400 ms with request-ID staleness dropping.
  - Playback loads `url_resolved` (fallback `url`) through `MediaSource::Radio`, observes ICY `media-title`, and runs a `Playing → Retrying(1) → Retrying(2) → Offline` state machine (2 s / 5 s backoff) with an Offline badge and **no auto-switch**. M3U/M3U8/XSPF import/export merges duplicate URLs and reports malformed lines without failing.
- **Local Library (`ytm-store/local_library.rs`, `local_scanner.rs`, `ytm-gui/local_state.rs`, `worker_local.rs`, `views/local_library.rs`):**
  - Watched folders with a `lofty` tag reader (ID3/FLAC/Vorbis/MP4) and embedded-cover extraction into the artwork cache; a SQLite index (`local_tracks`, `local_playlists`, `local_playlist_items`) with incremental mtime rescans, a `notify` file watcher, and pruning of removed files.
  - Songs/Albums/Artists/Playlists views; local results appear in the global search dropdown under a zero-network `"Local"` group; drag-and-drop file/folder open, desktop/CLI "Open with" registration, and local playlists with M3U8 export (never mixed with YouTube Music playlists).
- **Video Window (`player_process.rs`, `player_actor.rs`, `player.rs`, `views/player_bar_right.rs`):**
  - A pure `build_mpv_args` per audio/video mode spawns/reuses mpv video output as a separate borderless window (`--no-border --force-window=yes --vid=auto`) for YT Music tracks with video and local video files. A single mpv instance switches mode via `SetVideoMode`, preserving position and pause state with zero double audio; a player-bar Video toggle drives it.
- **System Check & First Run (`dep_check.rs`, `views/system_check.rs`, `views/settings.rs`):**
  - Detects `mpv`, `yt-dlp`, and `ffmpeg` (path + version) per platform with pure parser tests; a first-run and Settings-accessible System Check screen shows Found/Missing badges, per-platform install commands with a Copy button, and Recheck. README documents the (unbundled) runtime dependencies and Windows SHA-256 verification.
- **Studio Tools — Smart Route (`ytm-ops/smart_route*.rs`, `ytm-gui/views/smart_route*.rs`):**
  - A new `GuiTab::SmartRoute` under `Workspace::StudioTools` for local-first triage of large unsorted pools (2,000+ tracks) with **zero external API calls**. An inverted-index matcher scores target playlists across Artist / Album / Title axes (`ExactNormalized` vs `LooseFuzzy`), a user-selectable `min_matches` threshold (`>=1 / >=2 / >=3 / custom`), and Artist/Album grouping.
  - Default action is **Move** (add to target + remove from source pool) with **Copy** as secondary; **Dedupe-on-Move** skips re-adding when the track is already in the target, removes it from the source, and surfaces an explicit "Already in target — removed from source" notice. All mutations stage through `SyncQueue` with a pre-flight snapshot and dry-run preview.
- **New dependencies:** `lofty` (tag/cover reading), `notify` (filesystem watching), `sha2` (local-library integrity).

### Improved

- **Performance pre-flight (§0.3), each backed by a before/after number in `PROGRESS.md`:**
  - Artwork decode (`image::load_from_memory` + downscale) moved off the UI thread via `tokio::task::spawn_blocking` with `FilterType::Triangle`; artwork blocking pool capped at `max_blocking_threads(4)`; the worker Tokio runtime is now bounded (`worker_threads(4)`, `max_blocking_threads(8)`) instead of unbounded core-count/512 defaults.
  - Per-frame heap clones removed from the right-click path: `ContextTarget::Track.queue_list` is now `Arc<[Track]>`, built once per frame and refcount-cloned per row, with the heavy `Vec` materialized only inside the click branch. Measured `44832 → 1402 allocs/frame` (~32×) and `5.03 MB → 0.31 MB/frame` (~16×) for the context-menu queue list.
  - New headless `frame_budget` harness (`bin/frame_budget.rs`) with a counting allocator and real `egui` frame loop: 700-row list `0.185 ms/frame` (< 4 ms budget), idle `25 allocs/frame`; `--check` enforces the budgets so regressions fail loudly.
- **Dedupe v2 (`ytm-ops/dedupe.rs`, `normalize.rs`, `ytm-gui/views/dedupe*.rs`):**
  - `preserve_variants` guard so `Live`, `Acoustic`, `Remix`, `Sped Up`, `Slowed`, and `Instrumental` versions are not falsely collapsed into studio tracks unless opted in; the O(N²) all-pairs fuzzy scan is replaced by pre-bucketed candidate filtering + deterministic Union-Find clustering for 2,000+ track playlists.
  - UI gains **Swap Keeper** (promote any track in a cluster to `KEEP`) and per-track exclusion checkboxes, decision-critical columns (`#Pos`, `Duration`, `Album`, `Availability`, `Type`), cluster search/filter, and cached display rows (zero per-frame `Track`/`String` clones) with full TR/EN localization.
- **Engineering rules & roadmap:** `CLAUDE.md` gained a Performance & Sustainability Invariants section (§2); `TASKS.md` advanced to the `v0.5.0 → v0.6.0` roadmap.

### Fixed

- **Windows release packaging (`.github/workflows/release.yml`):** `Compress-Archive` now uses `-Path "$root/*"` so the Windows zip contains the binaries/config at the archive root instead of a nested folder.
- **Repository metadata (`Cargo.toml`):** corrected the `repository` URL to `https://github.com/waldseelen/dalga`.

## [v0.4.2] — 2026-11-27

### Fixed
- **Zero-Overlap Bottom Player Bar (`bar_layout.rs`, `player_bar.rs`, `player_bar_left.rs`, `player_bar_right.rs`):**
  - Switched the player bar to compact `26x22` button metrics and `4px` spacing, pinned Heart & `+` via `right_to_left` before truncating track title & subtitle, dynamically measured monospace duration width (`01:01:52` etc.) for the seek bar, enforced hard `clip_rect` boundaries on all three bar zones, and collapsed secondary tools (`Radio`, `YT`, `FX`, `Quick-Add`, live codec info) into a crisp `•••` overflow menu on narrow/medium widths so buttons and timestamps never overlap or clip.
- **Resilient Playlist Create & `browse/edit_playlist` Guardrails (`client_mutations.rs`, `worker_sync.rs`, `worker_sync_ops.rs`):**
  - Added a post-`playlist/create` server propagation wait (`>= 1200ms`), `FAILED_PRECONDITION` backoff retries, and recursive chunk bisection in `append_post_create_chunks` so 50+ track playlist creations recover cleanly even if an individual video is restricted/unaddable.
  - Verified `set_video_id`s against live tracks in `resolve_remove_pairs`, deduplicated/bisected `MoveTracks` target additions via `collect_add_ids` + `add_tracks_resilient`, and blocked mutations against Liked Songs (`LM`) or non-owned playlists before issuing `browse/edit_playlist`.
- **Deleted Playlist Pruning Across Startup, Auth & RAM (`playlist_cache.rs`, `worker_exec.rs`, `worker.rs`, `worker_auth.rs`, `worker_index.rs`, `app_events.rs`):**
  - Shared `sync_library_cache` across bootstrap, auth import, `RefreshLibrary`, and `IndexAllPlaylists` so playlists deleted remotely on YouTube Music are immediately pruned from both SQLite `playlist_cache` and in-memory `app.playlist_cache`/`playlist_manifests` (while preserving indexed `MPRE...` saved albums separately via `prune_missing_cached_albums`) and never linger in Library Search results.

## [v0.4.1] — 2026-11-27

### Added
- **Direct Genre Split Workspace (`views/genre_split.rs`, `genre_split_ops.rs`):** Added an in-view source playlist picker, preset minimum bucket thresholds (`1 | 3 | 5`), Copy vs. Split/Move mode (with mandatory pre-sync snapshots), expandable genre buckets with per-track tag/source breakdown, individual track/bucket exclusion checkboxes, small-bucket inclusion toggle, and one-click **`Split & Apply Now...`** execution.
- **Full Personal Library Search & Direct Playlist Creation (`worker_index.rs`, `repertoire_tree.rs`, `repertoire_target.rs`, `repertoire_batch.rs`):**
  - Expanded local repertoire indexing (`Index Missing (Playlists + Albums)`) to scan saved YouTube Music albums (`FEmusic_liked_albums` / `MPRE...`) alongside all personal playlists and Liked Songs (`LM`).
  - Added field scope filtering (`All | Song | Artist | Album`), **Group by Album** view, one-click `Select All` / per-group `Select Group` toggles, and inline **`Create & Add Track(s) Now...`** / `+ Stage New` playlist creation right inside Library Search results.
  - Added a direct `"Search personal playlists & saved albums"` shortcut to the top-bar search dropdown (`search_dropdown.rs`) and `Search My Library` button in catalog Search (`search.rs`).
- **Expanded Genre Taxonomy (`taxonomy.rs`, `config/genres.example.toml`):** Added `cyberpunk`, `darksynth`, `retrowave`, `vaporwave`, `industrial`, `lo-fi`, `phonk`, `R&B`, `Soundtrack` (`video game music`, `game ost`), and `Folk` rules to the built-in default taxonomy.

### Fixed & Polished
- **Genre Worker & Enrichment Reliability (`worker_jobs.rs`, `worker_plans.rs`, `ytm-enrich`):** Moved `PlanGenreSplit` out of the main worker loop into cancellable `tokio::spawn` tasks with per-track progress (`emit_progress`), capped empty-tag `"Other"` negative cache entries to 24h retry instead of 30d lockout, and added a Deezer `artist + album` fallback query when track titles fail to match.
- **Auto-Refresh Newly Created Playlists (`worker_sync.rs`):** `CreatePlaylist` sync outcomes now push the returned `playlist_id` into reload targets so new playlists load into cache immediately.
- **Apple / Linear Desktop UI & UX Polish (`ytm-gui`, `assets/brand/dalga-launcher.svg`):**
  - Simplified navigation into a unified 4-item primary sidebar (`Home & Explore`, `Studio Tools`, `Safety & History`, `Settings`) with contextual sub-tabs, removed the duplicate top workspace strip and fake `Library` header, centered top-bar search, moved accent controls out of the top bar into Settings, removed the unused `Stop` button from the player bar, and added track/cover right-click context menus to the player bar.
  - Defaulted startup to **Home & Explore** with a top-bar one-click `Import Session` button when unauthenticated, upgraded Lightbox & thumbnails to high-res (`=s1024` / `hqdefault`, Lanczos3 `<= 800px`) with aspect-preserving `cover_crop_uv`, un-squished `112x112` circular Artist avatars + `<= 660px` collapsible bios, hid raw `browse_id` strings, and added a high-contrast `#14181F` Dalga launcher icon.

## [v0.4.0] — 2026-11-27

### Added
- **All of Artist (`ytm-core`, `ytm-ops`, `ytm-gui`):** Harvests full artist discographies (Albums, Singles, Appears On + continuations + "See all" sub-pages), deduplicates preferring official `ATV` over `UGC`, lets you filter features/compilations in a preview modal, and stages tracks safely into `SyncQueue` with pre-mutation snapshots.
- **Playlist Quick-Add:** Select a favourite target playlist in Settings and stage the currently playing track with one click from the bottom player bar (`allow_duplicates = false`).
- **Audio Power Tools (`audio_fx.rs`):** `mpv` equalizer presets (`Flat`, `Bass Boost`, `Vocal`, custom 5/10-band chains), pitch-corrected playback speed (`0.75x`–`1.5x` via `scaletempo`), and a fade-out Sleep Timer integrated with the Status Ribbon.
- **Play History & Notifications:** Persistent SQLite `play_history` table (capped at 500 rows) + recently played tracking, and opt-in track-change desktop notifications via `notify-send` on Linux (disabled by default).
- **Accessibility:** Configurable `font_scale` (`0.8`–`2.0`), high-contrast WCAG-AA palette toggle (`high_contrast`), and 2px active focus rings.
- **Discovery & Last.fm Scrobble (Opt-In):** "Similar songs" / radio discovery via `WatchNextResult` and an opt-in Last.fm scrobbler (`lastfm.rs`) with 50% / 4-minute threshold and zero network activity when disabled.

### Fixed & Hardened
- **Responsive Top & Player Bars (`bar_layout.rs`, `top_bar.rs`, `player_bar.rs`, `player_bar_right.rs`):** Eliminated horizontal overlap across narrow/tiled windows and `font_scale` zoom levels via `effective_width` breakpoints; centered 3-column Player Bar with prominent `Prev`/`Play-Pause`/`Next` controls and automatic 2-row compact mode below `780px`.
- **Wheel & Touchpad Scrubbing:** Scrolling over the seek bar (`±5s`, `Shift` = `±1s`) or volume control (`±5%`, `Shift` = `±1%`) adjusts playback position or volume smoothly.
- **Apple/Linear Visual Polish & Non-Compounding Font Scale (`theme.rs`, `navigation.rs`):** Fixed compounding `font_scale` in `apply_palette`, refined base typography (`14px` body, `12px` small, `19px` heading) and borderless pill spacing, and raised `Ctrl++` zoom cap to `2.0x` with `560x480` min window size.
- **Dalga Desktop Identity (`lib.rs`, `tray_linux.rs`, `assets/brand/dalga.desktop`, `scripts/install-desktop-linux.sh`):** Switched Wayland `app_id`, Linux tray ID, and `StartupWMClass` from `ytm-architect` to `dalga`, enlarged the top-left logo to `28x28`, and added a Linux desktop/icon installer script.
- Split `>400`-line source/test modules (`player_bar`, `playback_ops`, `worker`, `worker_sync`, `db`, `worker_exec_tests`, `store_integration_test`) to satisfy `CLAUDE.md` size limits, ran `cargo fmt`, and automated per-tag changelog extraction in `.github/workflows/release.yml`.

## [v0.3.0] — 2026-11-27

### Added
- **System Tray & Close-to-Tray:** Theme-aware tray icon (`ksni` on Linux, `tray-icon` on Windows) with Show/Hide, Play/Pause, Next, Previous, Mini Player toggle, and Quit; closing the window hides to tray while audio keeps playing.
- **Borderless Mini Player (`Ctrl+M`):** Always-on-top secondary viewport with Compact & Expanded live search modes, screen-edge snapping, per-monitor position persistence, corner resize, and optional idle opacity dimming.
- **Home Shelves & Continue Listening:** Live personalized Home shelves (`Listen Again`, `Mixed for you`, `New releases`, `Quick picks`), skeleton loaders, a `Continue Listening` card from saved sessions, and offline `browse_cache` hydration.
- **Unified Context Menu & Shortcuts Registry:** Shared `ContextTarget` right-click menu across Home, Search, Browse, Inspector, and Queue, plus a deduplicated `SHORTCUTS` registry displayed in Settings.

## [v0.2.0] — 2026-11-27

### Added
- **Dalga Brand & Vector Icons:** Concept A ribbon-wave SVG/PNG branding, 53 monochrome Lucide SVG icons (`egui_extras`), and zero-emoji UI rendering.
- **Adaptive Theme Engine & Dynamic Accent:** Ultra-Dark & Apple-style Light surfaces following OS theme (`System | Dark | Light`), Emerald/Gold/YTM Pink accents, and off-thread dominant cover accent extraction (`WCAG AA >= 4.5:1`).
- **Live TR/EN i18n & Chrome Redesign:** Instant Turkish/English switching, top-bar Back/Forward + search + Status Ribbon ticker (priority preemption & 50-item history), collapsible Studio Tools sidebar, separate Queue/Lyrics drawer, and Album Artwork Lightbox.
- **Typeahead Search, Session Refresh & Offline Cache:** Debounced InnerTube suggestions (100ms/250ms) with stale-request cancellation, one-click Browser Session Refresh, SQLite `schema v3` offline library/lyrics cache, and `Ctrl+O` / `Ctrl+Shift+O` YouTube Music links.

### Fixed
- Uppercase normalization for InnerTube `gl` region codes (`ClientConfig::normalized_gl`), preventing HTTP 400 `INVALID_ARGUMENT` on localized configs (`gl = "tr"`).
- Fixed sidebar scroll snap-back, `+ Create` playlist UX, `AddTracks` pre-flight deduplication/bisection, and Linux `basictext`-first browser cookie import.

## [v0.1.1] — 2026-11-26

### Fixed
- Fixed `yt-dlp` Brave cookie extraction (`0700` runtime temp dir + `about:blank` + Linux keyring fallbacks) and off-thread Wayland clipboard import (`wl-paste`/`xclip`/`xsel`).

## [v0.1.0] — 2026-11-26

### Added
- Initial 6-crate pure-Rust release (`ytm-core`, `ytm-store`, `ytm-ops`, `ytm-enrich`, `ytm-cli`, `ytm-gui`) with `Configure -> Preview -> Verified POST`, SQLite snapshots, LIS minimal-move sort, fuzzy dedupe, set algebra, health upgrades, and headless `mpv` IPC playback.
