# TASKS.md — Dalga Roadmap (v0.6.0 Release → v0.7.0+)

Execution plan for open Dalga work. `v0.1.0–v0.5.0` and `v0.6.0` implementation (Phases 5.5, 5.6, 8, and Windows 11 stabilization) are complete; their history lives in git, `CHANGELOG.md`, and `PROGRESS.md`. This file owns only open work, pending release verification, and the locked decisions that still bind future phases.

Legend: `[ ]` open · `[x]` done. Every task ends with `verify:` checks that must pass before the box is ticked. Dates and gate outputs live only in `PROGRESS.md`.

---

## 0. Locked Decisions (still binding)

| ID | Decision |
| :--- | :--- |
| T3 | **Icons:** emoji and font-dependent Unicode glyphs are banned in UI. All icons are embedded Lucide SVGs rendered through `egui_extras` and tinted by theme. Flags follow the same rule: SVG only, never emoji. |
| U2 | **Status Ribbon:** the single surface for errors and action results. Radio, local, video, and download failures route through it; sticky errors until dismissed. Account connection state may also show in its own strip on YouTube tabs; auth errors also go to the ribbon (connect/import failures expire after 30 s, since the strip keeps the state). |
| K1 | **Multi-source player:** YouTube Music, Radio, Local Files, Video are *sources*; YouTube Music is one of them. |
| K2 | **Radio:** Radio Browser API is the single source of truth. SQLite cache is a speed layer (24 h country, 7 d directory). Local M3U/M3U8/XSPF import/export stays. |
| K3 | **Video:** mpv in a separate borderless video window (YT Music video version, local video files, Watch URLs); single mpv instance, no double playback. Embedded libmpv render is deferred. |
| K4 | **Local library:** watched folders, tags + embedded covers via `lofty` into SQLite, unified search box, drag-and-drop open, "Open with" registration, local playlists with M3U8 export (never mixed with YT Music playlists). |
| K5 | **Source abstraction first:** `MediaSource` + `PlayableItem` drive player, queue, session restore and MPRIS. `Track` stays YouTube-specific; saved sessions stay backward compatible via serde defaults. |
| K6 | **Dependencies not bundled:** `mpv`, `yt-dlp`, `ffmpeg` are all required system dependencies, detected by System Check (with pure-Rust in-app portable install on Windows). |
| G1 | **Inherited gates:** `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, no `.rs` file > 400 lines, zero new `#[allow(...)]`, no emoji in UI strings. |
| H-D1 | **Source isolation:** likes, add-to-playlist, and `SyncQueue` staging exist only for `MediaSource::YouTube`. Radio and Local never touch YT Music state. |
| H-D2 | **Schema sequence:** radio tables `v5`, `local_favorites` `v6`, `download_jobs` `v7`, Phase 6 Lyrics v2 `v8`. |
| H-D3 | **Live stream bar:** radio is `is_live`; no seek slider, no duration, fixed-width `LIVE` badge plus elapsed time in fixed-width digits; `seek_absolute` ignores live sources. |
| H-D5 | **Flags only:** pinned country selectors show a flag with full name + count in hover tooltip (no country code text). |
| H-D10 | **Ravn code reuse:** permitted (owner's own project, MIT/Apache-compatible); port to idiomatic Rust, never shell out to Python. |

---

## v0.6.0 — Pending Manual & Release Verification

> Code, unit/integration tests (`284/284`), `frame_budget`, Linux `clippy -D warnings`, and `x86_64-pc-windows-gnu` `clippy -D warnings` are all green. `v0.6.0` is tagged, pushed, and published (CI run `46645367662`). Only the host-runtime checks below remain.

- [ ] **5.5.4 / Display verify:** manual screenshots at `900×600` and `1280×720` on Linux display host confirming zero horizontal overflow
- [ ] **Windows 11 host matrix (Spec Phase 7):**
  - [ ] Extract `dalga-v0.6.0-windows-x86_64.zip` (`dalga.exe` + `dalga-cli.exe`), double-click `dalga.exe` opens visible window `< 2s` (`IsWindowVisible = True`) — partial: a source-built release exe was visible at ~0.2 s; the published zip was not extracted or launched
  - [ ] `dalga.log` created beside `dalga.exe` with flushed startup/HWND/first-frame/dep telemetry — partial: observed on a source-built release exe, not on the zip artifact
  - [ ] 60s idle ETW trace shows `0` `reg.exe`, `0` `conhost.exe`, `0` `cmd.exe` spawns — partial: a 75 s `Win32_Process` descendant poll found 0 children in Radio mode; no ETW trace was taken and YouTube-mode/playback paths are unobserved (a poll can miss short-lived processes)
  - [ ] Second `dalga.exe` launch restores & focuses existing window without duplicate process — partial: the second process exited 0 and the first stayed alive with 0 children; restore and focus themselves were not verified on screen
  - [ ] System Check `Auto Install` / `Install All Missing` provisions `mpv.exe`, `yt-dlp.exe`, `ffmpeg.exe`; `Recheck` detects live Registry `Path`; audio plays cleanly and `mpv.exe` exits with `dalga.exe`
- [x] **Publish `v0.6.0`:** `git push`, `git tag v0.6.0`, and GitHub Actions release dispatch (`CLAUDE.md` §1.8) — run `46645367662`, release published `2026-12-01`

---

## v0.7.0 — Windows 11 Stabilization, Playback Preload, Tray/Mini-Player, UI Consistency & Explorer-Style Columns

- [x] **Wave 1 (P0 — Playback & Preload):** `PreloadCache` (`player_preload.rs`) background `yt-dlp -g` next-track pre-resolution on `Playing`, `mpv` cache/readahead/`ytdl_hook-ytdl_path` + `request_log_messages`, `core-idle` `PlayerState::Buffering`, 2× automatic YouTube transient retry, and spinner instead of `Reload` icon during loading/buffering (`player_bar_transport.rs`, `mini_player_view.rs`).
- [x] **Wave 2 (P0 — Windows Core, Tray & Mini Player):** `win_reveal.rs` `MAIN_HWND` + `SW_RESTORE`/`SetWindowPos`/`AllowSetForegroundWindow` + `[150, 400, 900, 1800]` ms watchdog; `single_instance.rs` `EnumWindows` (`WS_CAPTION` + `"Dalga"`); `tray_windows.rs` direct Win32 `"Show Dalga"` & `"Quit Dalga"` with 350ms exit watchdog + `app.player.shutdown()`; Mini Player Win32 `HWND_TOPMOST` enforcement, full-header native drag, and `main_ctx` restore fix; `status_ribbon.rs` 30fps repaint cap.
- [x] **Wave 3 (P1 — Notifications, Cookies & Deno):** `StatusCategory` auto-clearing on Playback/Auth/Dependencies/Radio/Network recovery + `"Clear All"` popup button; permanent `config/cookies.txt` with temp migration; Win32 `OpenOptionsExt::share_mode(0x7)` open-browser Chromium cookie staging (`win_cookie_stage.rs`) + `yt-dlp` stderr logging; `DepKind::Deno` (`deno.exe`) in parallelized `dep_check.rs` and one-click `Auto Install` in `dep_installer.rs`.
- [x] **Wave 4 (P1 — YTM UX & Explorer Columns):** Unified direct-song search rows (`views/search.rs`) onto `views/browse_rows.rs::render_track_row`; left-sidebar playlist double-click immediate Shuffle playback (`sidebar_playlists.rs`, `playback_favorites.rs`, `app_events.rs`); Explorer-style `ColumnPreferences` (`views/inspect_columns.rs`, `gui_config.rs`) with show/hide, drag-resize, left/right reorder, header right-click menu, toolbar `"Columns"` picker, and TOML persistence.
- [ ] **Windows 11 host verification (`v0.7.0`):** verify single-click launch (`now_visible=1`), tray `Show Dalga` & `Quit Dalga` while hidden, Mini Player drag & `Always on Top`, 15s playback stability + instant `Next` preload, open-Brave cookie import, `deno.exe` Auto Install, sidebar double-click shuffle, and Explorer column resize/hide persistence.

- [ ] **Hardening follow-ups (found while verifying the host items):**
  - [ ] Windows host: observe YouTube-mode startup, real mpv playback (console/conhost windows, orphan `mpv.exe`/`yt-dlp.exe` after exit), tray `Quit`, and Mini Player on a live session (the saved session on the test host was expired, so no authenticated path was exercised)
  - [ ] Measure idle CPU while a track plays and while the window is hidden to tray (only Radio-mode idle was measured)
  - [x] Bound `PreloadCache` `yt-dlp -g` with a timeout and cancel it on skip (`process_util::run_bounded`, 30 s, cancelled on skip / config change)
  - [x] Wire `SpawnBackoff` into mpv respawn (`SpawnGate`: 500/1500/3000 ms, then a 30 s cool-down)
  - [x] Replace the Windows clipboard import (`powershell Get-Clipboard` spawn) with the Win32 clipboard API (`win_clipboard.rs`)
  - [x] `radio_ssrf.rs`: `0.0.0.0/8`, `192.0.0.0/24`, `240.0.0.0/4`, documentation ranges, NAT64 and 6to4 (embedded IPv4 judged by the IPv4 rules); playback also vets the URL (`player_target::vet_radio_source`)
  - [x] `radio_ssrf.rs`: resolution-time check for stream URLs (any blocked answer rejects the host)
  - [ ] `radio_ssrf.rs`: DNS-rebind window after the check (mpv resolves again, follows redirects, HLS segments are unvetted) needs a pinning proxy or mpv-side address pinning; station artwork/favicons only get the literal-host check
  - [ ] Settings: expose `notifications_enabled`, `font_scale`, `high_contrast`, and persist the Download output folder (not verified end to end)
  - [x] i18n: Download, System Check and Auth are localised in the TR/EN key tables (35 keys); Browse/Home view strings ("Explore", "History", "Play All", ...) and sidebar/inspector toolbar labels are still hardcoded English
  - [ ] i18n: owner review of the new TR strings (catalog is ASCII-only, no diacritics; decide whether to adopt Turkish diacritics)
  - [x] A11y: Esc closes System Check and Artist Harvest, Reduced Motion zeroes egui easing, nav collapses to icons at narrow widths (900x600 at UI scale 1.25 no longer wraps the nav)
  - [x] A11y: UI scale is persisted in `config.toml` (90-125 % in Settings)
  - [ ] A11y: at 900x600 and 125% the page keeps little height when the staging ribbon and the two-row player bar are both shown; no automated focus-order test (`YtmGuiApp` needs an eframe `CreationContext`, so egui cannot drive Tab traversal headlessly); manual checklist in `PROGRESS.md`
  - [x] Visual: inspector toolbar clipping, duplicate "Home" labels, Lists panel width at 900x600, invisible Download nav icon, sidebar growing every frame
  - [x] Visual: Browse has one primary and one contextual row; Settings shows "Not chosen yet (all sources available)" instead of a bare dash
  - [x] Window: the X button after hide-to-tray + second-launch restore did nothing; quit now hides first and exits within a 5 s deadline (`shutdown_guard.rs`)
  - [x] Torrent / magnet downloads via optional `aria2c` (live transfer unverified)
  - [ ] Window: the tray menu label can stay on "Show" after a second launch restored the window (app flag not reconciled with the OS; reconciling races the tray click); mini player open / modal / download-probe close scenarios were reviewed in code, not driven
  - [ ] Linux: all of this session's changes are UNVERIFIED on Linux (Windows host only; CI builds Linux)

---

## Phase 6 (v0.7.0+) — Dalga Lyrics v2: Multi-Provider Sync Engine (`better-lyrics` Inspired)

> Zero-CAPTCHA / zero-Turnstile native Rust pipeline. Inspired by `/tmp/better-lyrics` (`selection.ts`, `providerPin.ts`, `segmentMap.ts`, `translation.ts`, `lyricsDock/`), adapted strictly to Dalga's Rust + SQLite + `egui` architecture.

### Task 32 — Lyrics Contracts, Parsers & Compatibility
- [x] **32.1 Rich domain contracts & SQLite `schema v8`**
  - [x] Extend `LyricsPayload` (`ytm-core`) backward-compatibly (`Rich(RichLyrics)` with word/syllable `TimedWord` parts, `is_instrumental`, `source_provider`, `#[serde(default)]` fields) so existing `lyrics_cache` JSON continues to deserialize
  - [x] Add `lyrics_meta` table in `ytm-store` (`video_id PRIMARY KEY, offset_ms, pinned_provider, translation_lang, translated_json, updated_at`) via idempotent `v7 -> v8` migration
  - [x] verify: round-trip + legacy `v3`/`v4` `lyrics_cache` fixture deserialization & SQLite migration test in `ytm-store/tests`
- [x] **32.2 Pure Rust LRC / Enhanced LRC / TTML & YouTube Captions (`fmt=json3`) parsers**
  - [x] Implement fixture-tested LRC (`[mm:ss.xx]`), Enhanced LRC (`<mm:ss.xx>` word timings), TTML (`<p begin end><span>`), and YouTube manual `fmt=json3` caption parsers in `ytm-core` (skipping `[auto-generated]` ASR captions)
  - [x] verify: table-driven parser tests in `ytm-core/tests` covering all-caps normalization, music-note trimming, and malformed lines

### Task 33 — Multi-Provider Race, Quiet-Window Selection & Pinning
- [ ] **33.1 Zero-Turnstile provider clients**
  - [ ] Implement LRCLIB REST client (`lrclib.net/api/get` exact duration+artist+title -> `/api/search` fuzzy fallback using `segment`/duration bounds) and local `.lrc`/`.ttml` override loader alongside native YouTube Music & YouTube Captions — partial: core client, race, local dispatch and caption parsing/track selection are done and tested; LRCLIB, YouTube Music and local `<data dir>/lyrics/<video_id>.lrc|.ttml` files are wired in the worker (one client per service); YouTube captions are not
  - [x] verify: mock HTTP transport tests for exact hit, fuzzy fallback, instrumental flag, and timeout isolation
- [x] **33.2 `LyricsSelection` quiet-window arbiter & per-track pinning**
  - [x] Port `selection.ts` quiet-window coordinator (`Pending | Rejected | Displayable`, upgrade-only on higher-ranked provider arrival, quiet coalescing window) + `providerPin.ts` per-`video_id` pinning & 1-click source cycler
  - [x] verify: deterministic state-machine unit tests (faster low-rank provider waits `quietMs`; slow top-rank provider upgrades seamlessly; pinned provider prioritized)

### Task 34 — Timeline Sync, `segmentMap`, Offset & Translation
- [ ] **34.1 `segmentMap` ATV ↔ OMV retiming & instrumental intermissions**
  - [ ] Extract `segmentMap` timing deltas (when present) to shift ATV lyrics onto OMV playback (`retime_to_segment_map`) and inject instrumental break rows for gaps > `5000 ms` with remaining countdown — partial: pure retime, interlude injection and `parse_watch_next` extraction done (fixture shape is a guess, unverified live); not yet applied in the app or rendered
  - [x] verify: unit tests in `ytm-core` asserting copy-on-shift immutability and gap-coalescing boundaries
- [ ] **34.2 Per-track `+/- ms` timing offset & on-demand Translation/Romanization**
  - [ ] Add persisted per-track offset (`-500ms` / `-100ms` / `+100ms` / `+500ms` / `Reset`) applied at render time without re-fetching — done: toolbar, worker command and `lyrics_meta` persistence
  - [ ] Add opt-in, button-triggered Translation & non-Latin Romanization (off by default, zero network calls until clicked, cached in `lyrics_meta`) — partial: translation core, script detection and cache table done; no button/worker; backend endpoint is an owner decision
  - [ ] verify: unit tests for non-Latin script detection, offset math, and disabled-by-default zero-network guarantee — partial: script, offset and aligned-translation tests exist; the zero-network check is API-level only until the worker exists

### Task 35 — Lyrics UI v2 & Mini Player Lyrics Strip
- [ ] **35.1 Interactive drawer (`queue_lyrics.rs`)**
  - [ ] Click-to-Seek on any timed line, smart auto-scroll that pauses on manual wheel/drag and surfaces a `"Resume Scroll"` button, word-level highlight sweep, source badge + cycler, offset toolbar, and translate/romanize toggle — partial: click-to-seek, auto-scroll pause/resume (wheel), word-level sweep, source badge + cycler with per-track pin and offset toolbar done; translate toggle not started (owner decision on the service)
  - [ ] verify: manual check + unit tests for auto-scroll pause/resume state reducer
- [ ] **35.2 Mini Player synced strip**
  - [x] Optional 1–2 line current/next synced lyric preview inside `mini_player_view.rs` (shown whenever timed lyrics exist; no off switch yet)
  - [ ] verify: G1 gates green; `wc -l <= 400` across all modified files

---

## Phase 7b (v0.7.0+) — Core, Thread, CPU, Cache & Memory Optimization

> Data-driven runtime efficiency pass targeting observed hot spots (`worker.rs`, `artwork.rs`, `views/*.rs`, `ytm-store`), bracketed by measurable before/after metrics in `PROGRESS.md`.

### Task 36 — Thread & Runtime Consolidation
- [ ] **36.1 Bounded shared runtime & bridge elimination**
  - [ ] Cap worker Tokio runtime (`worker_threads`, `max_blocking_threads`) instead of unbounded core-count/512 defaults; remove dedicated `std::sync::mpsc` -> `tokio_mpsc` forwarding thread by sending directly to `tokio_mpsc`
  - [ ] Unify `artwork.rs` and background helpers onto shared bounded pool, offload `image::load_from_memory` + `FilterType::Triangle` downscaling to `spawn_blocking`, and avoid spawning background threads inside headless unit tests
  - [ ] verify: thread-count check via `/proc/self/status` before/after + zero regression in unit/integration suite

### Task 37 — CPU & Zero-Clone Frame Loop
- [ ] **37.1 Eliminate per-frame heap clones**
  - [ ] Replace hot UI per-frame `.to_vec()` calls (`views/queue_lyrics.rs`, `views/home_cards.rs`, `views/browse.rs`, `views/sync.rs`, `views/radio_list.rs`) with borrowed slices or `Arc<[T]>` snapshots; defer payload clones until click/action frames
  - [ ] Gate `ctx.request_repaint_after` strictly to active timed-lyrics / ticker / audio animation needs so idle/paused frames consume near-zero CPU
  - [ ] verify: headless render loop micro-benchmark comparing frame allocations and idle CPU before/after logged in `PROGRESS.md`

### Task 38 — Memory & Cache Budgets
- [ ] **38.1 Bounded RAM LRU for `playlist_cache` & GPU textures**
  - [ ] Bound in-memory `playlist_cache` with LRU eviction backed cleanly by SQLite `playlist_cache` (re-hydrating transparently on select) and enforce explicit byte + count budget on `ArtworkCache` GPU textures
  - [ ] verify: store/cache unit tests confirming LRU eviction preserves SQLite persistence and bounds peak RAM across 50 synthetic playlists
- [ ] **38.2 SQLite prepared statement & batch optimization**
  - [ ] Adopt `prepare_cached` and transactional batching in `ytm-store` (`offline_cache.rs`, `playlist_cache.rs`, `radio.rs`, `enrichment`)
  - [ ] verify: store micro-benchmark measuring bulk cache write/read latency reduction + G1 gates (`fmt`, `check`, `clippy -D warnings`, `test --locked`, `<= 400` lines) green

---

## Deferred (v0.7.0+)

- **Radio Explore globe:** textured sphere (equirectangular dark/light map) + clustered markers over the existing radio data layer. Budget 8–12 h; must prove under 4 ms/frame while dragging before merge. No new data work.
- **Embedded libmpv render:** after video-window risk measurement.
- **Torrent downloads:** not implemented; needs a new dependency and a product decision (see `PROGRESS.md` > Needs owner for the scoped proposal).
