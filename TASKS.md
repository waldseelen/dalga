# TASKS.md — Dalga Roadmap (v0.6.0 Release → v0.7.0+)

Execution plan for open Dalga work. `v0.1.0–v0.5.0` and `v0.6.0` implementation (Phases 5.5, 5.6, 8, and Windows 11 stabilization) are complete; their history lives in git, `CHANGELOG.md`, and `PROGRESS.md`. This file owns only open work, pending release verification, and the locked decisions that still bind future phases.

Legend: `[ ]` open · `[x]` done. Every task ends with `verify:` checks that must pass before the box is ticked. Dates and gate outputs live only in `PROGRESS.md`.

---

## 0. Locked Decisions (still binding)

| ID | Decision |
| :--- | :--- |
| T3 | **Icons:** emoji and font-dependent Unicode glyphs are banned in UI. All icons are embedded Lucide SVGs rendered through `egui_extras` and tinted by theme. Flags follow the same rule: SVG only, never emoji. |
| U2 | **Status Ribbon:** the single surface for errors and action results. Radio, local, video, and download failures route through it; sticky errors until dismissed. |
| K1 | **Multi-source player:** YouTube Music, Radio, Local Files, Video are *sources*; YouTube Music is one of them. |
| K2 | **Radio:** Radio Browser API is the single source of truth. SQLite cache is a speed layer (24 h country, 7 d directory). Local M3U/M3U8/XSPF import/export stays. |
| K3 | **Video:** mpv in a separate borderless video window (YT Music video version, local video files, Watch URLs); single mpv instance, no double playback. Embedded libmpv render is deferred. |
| K4 | **Local library:** watched folders, tags + embedded covers via `lofty` into SQLite, unified search box, drag-and-drop open, "Open with" registration, local playlists with M3U8 export (never mixed with YT Music playlists). |
| K5 | **Source abstraction first:** `MediaSource` + `PlayableItem` drive player, queue, session restore and MPRIS. `Track` stays YouTube-specific; saved sessions stay backward compatible via serde defaults. |
| K6 | **Dependencies not bundled:** `mpv`, `yt-dlp`, `ffmpeg` are all required system dependencies, detected by System Check (with pure-Rust in-app portable install on Windows). |
| G1 | **Inherited gates:** `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, no `.rs` file > 400 lines, zero new `#[allow(...)]`, no emoji in UI strings. |
| H-D1 | **Source isolation:** likes, add-to-playlist, and `SyncQueue` staging exist only for `MediaSource::YouTube`. Radio and Local never touch YT Music state. |
| H-D2 | **Schema sequence:** radio tables `v5`, `local_favorites` `v6`, `download_jobs` `v7`, Phase 6 Lyrics v2 `v8`. |
| H-D3 | **Live stream bar:** radio is `is_live`; no seek slider, no duration, fixed-width `LIVE` badge plus elapsed monospace; `seek_absolute` ignores live sources. |
| H-D5 | **Flags only:** pinned country selectors show a flag with full name + count in hover tooltip (no country code text). |
| H-D10 | **Ravn code reuse:** permitted (owner's own project, MIT/Apache-compatible); port to idiomatic Rust, never shell out to Python. |

---

## v0.6.0 — Pending Manual & Release Verification

> Code, unit/integration tests (`284/284`), `frame_budget`, Linux `clippy -D warnings`, and `x86_64-pc-windows-gnu` `clippy -D warnings` are all green. `v0.6.0` is tagged, pushed, and published (CI run `46645367662`). Only the host-runtime checks below remain.

- [ ] **5.5.4 / Display verify:** manual screenshots at `900×600` and `1280×720` on Linux display host confirming zero horizontal overflow
- [ ] **Windows 11 host matrix (Spec Phase 7):**
  - [ ] Extract `dalga-v0.6.0-windows-x86_64.zip` (`dalga.exe` + `dalga-cli.exe`), double-click `dalga.exe` opens visible window `< 2s` (`IsWindowVisible = True`)
  - [ ] `dalga.log` created beside `dalga.exe` with flushed startup/HWND/first-frame/dep telemetry
  - [ ] 60s idle ETW trace shows `0` `reg.exe`, `0` `conhost.exe`, `0` `cmd.exe` spawns
  - [ ] Second `dalga.exe` launch restores & focuses existing window without duplicate process
  - [ ] System Check `Auto Install` / `Install All Missing` provisions `mpv.exe`, `yt-dlp.exe`, `ffmpeg.exe`; `Recheck` detects live Registry `Path`; audio plays cleanly and `mpv.exe` exits with `dalga.exe`
- [x] **Publish `v0.6.0`:** `git push`, `git tag v0.6.0`, and GitHub Actions release dispatch (`CLAUDE.md` §1.8) — run `46645367662`, release published `2026-12-01`

---

## v0.7.0 — Windows 11 Stabilization, Playback Preload, Tray/Mini-Player, UI Consistency & Explorer-Style Columns

- [x] **Wave 1 (P0 — Playback & Preload):** `PreloadCache` (`player_preload.rs`) background `yt-dlp -g` next-track pre-resolution on `Playing`, `mpv` cache/readahead/`ytdl_hook-ytdl_path` + `request_log_messages`, `core-idle` `PlayerState::Buffering`, 2× automatic YouTube transient retry, and spinner instead of `Reload` icon during loading/buffering (`player_bar_transport.rs`, `mini_player_view.rs`).
- [x] **Wave 2 (P0 — Windows Core, Tray & Mini Player):** `win_reveal.rs` `MAIN_HWND` + `SW_RESTORE`/`SetWindowPos`/`AllowSetForegroundWindow` + `[150, 400, 900, 1800]` ms watchdog; `single_instance.rs` `EnumWindows` (`WS_CAPTION` + `"Dalga"`); `tray_windows.rs` direct Win32 `"Show Dalga"` & `"Quit Dalga"` with 350ms exit watchdog + `app.player.shutdown()`; Mini Player Win32 `HWND_TOPMOST` enforcement, full-header native drag, and `main_ctx` restore fix; `status_ribbon.rs` 30fps repaint cap.
- [x] **Wave 3 (P1 — Notifications, Cookies & Deno):** `StatusCategory` auto-clearing on Playback/Auth/Dependencies/Radio/Network recovery + `"Clear All"` popup button; permanent `config/cookies.txt` with temp migration; Win32 `OpenOptionsExt::share_mode(0x7)` open-browser Chromium cookie staging (`win_cookie_stage.rs`) + `yt-dlp` stderr logging; `DepKind::Deno` (`deno.exe`) in parallelized `dep_check.rs` and one-click `Auto Install` in `dep_installer.rs`.
- [x] **Wave 4 (P1 — YTM UX & Explorer Columns):** Unified direct-song search rows (`views/search.rs`) onto `views/browse_rows.rs::render_track_row`; left-sidebar playlist double-click immediate Shuffle playback (`sidebar_playlists.rs`, `playback_favorites.rs`, `app_events.rs`); Explorer-style `ColumnPreferences` (`views/inspect_columns.rs`, `gui_config.rs`) with show/hide, drag-resize, left/right reorder, header right-click menu, toolbar `"Columns"` picker, and TOML persistence.
- [ ] **Windows 11 host verification (`v0.7.0`):** verify single-click launch (`now_visible=1`), tray `Show Dalga` & `Quit Dalga` while hidden, Mini Player drag & `Always on Top`, 15s playback stability + instant `Next` preload, open-Brave cookie import, `deno.exe` Auto Install, sidebar double-click shuffle, and Explorer column resize/hide persistence.

---

## Phase 6 (v0.7.0+) — Dalga Lyrics v2: Multi-Provider Sync Engine (`better-lyrics` Inspired)

> Zero-CAPTCHA / zero-Turnstile native Rust pipeline. Inspired by `/tmp/better-lyrics` (`selection.ts`, `providerPin.ts`, `segmentMap.ts`, `translation.ts`, `lyricsDock/`), adapted strictly to Dalga's Rust + SQLite + `egui` architecture.

### Task 32 — Lyrics Contracts, Parsers & Compatibility
- [ ] **32.1 Rich domain contracts & SQLite `schema v8`**
  - [ ] Extend `LyricsPayload` (`ytm-core`) backward-compatibly (`Rich(RichLyrics)` with word/syllable `TimedWord` parts, `is_instrumental`, `source_provider`, `#[serde(default)]` fields) so existing `lyrics_cache` JSON continues to deserialize
  - [ ] Add `lyrics_meta` table in `ytm-store` (`video_id PRIMARY KEY, offset_ms, pinned_provider, translation_lang, translated_json, updated_at`) via idempotent `v7 -> v8` migration
  - [ ] verify: round-trip + legacy `v3`/`v4` `lyrics_cache` fixture deserialization & SQLite migration test in `ytm-store/tests`
- [ ] **32.2 Pure Rust LRC / Enhanced LRC / TTML & YouTube Captions (`fmt=json3`) parsers**
  - [ ] Implement fixture-tested LRC (`[mm:ss.xx]`), Enhanced LRC (`<mm:ss.xx>` word timings), TTML (`<p begin end><span>`), and YouTube manual `fmt=json3` caption parsers in `ytm-core` (skipping `[auto-generated]` ASR captions)
  - [ ] verify: table-driven parser tests in `ytm-core/tests` covering all-caps normalization, music-note trimming, and malformed lines

### Task 33 — Multi-Provider Race, Quiet-Window Selection & Pinning
- [ ] **33.1 Zero-Turnstile provider clients**
  - [ ] Implement LRCLIB REST client (`lrclib.net/api/get` exact duration+artist+title -> `/api/search` fuzzy fallback using `segment`/duration bounds) and local `.lrc`/`.ttml` override loader alongside native YouTube Music & YouTube Captions
  - [ ] verify: mock HTTP transport tests for exact hit, fuzzy fallback, instrumental flag, and timeout isolation
- [ ] **33.2 `LyricsSelection` quiet-window arbiter & per-track pinning**
  - [ ] Port `selection.ts` quiet-window coordinator (`Pending | Rejected | Displayable`, upgrade-only on higher-ranked provider arrival, quiet coalescing window) + `providerPin.ts` per-`video_id` pinning & 1-click source cycler
  - [ ] verify: deterministic state-machine unit tests (faster low-rank provider waits `quietMs`; slow top-rank provider upgrades seamlessly; pinned provider prioritized)

### Task 34 — Timeline Sync, `segmentMap`, Offset & Translation
- [ ] **34.1 `segmentMap` ATV ↔ OMV retiming & instrumental intermissions**
  - [ ] Extract `segmentMap` timing deltas (when present) to shift ATV lyrics onto OMV playback (`retime_to_segment_map`) and inject instrumental break rows for gaps > `5000 ms` with remaining countdown
  - [ ] verify: unit tests in `ytm-core` asserting copy-on-shift immutability and gap-coalescing boundaries
- [ ] **34.2 Per-track `+/- ms` timing offset & on-demand Translation/Romanization**
  - [ ] Add persisted per-track offset (`-500ms` / `-100ms` / `+100ms` / `+500ms` / `Reset`) applied at render time without re-fetching
  - [ ] Add opt-in, button-triggered Translation & non-Latin Romanization (off by default, zero network calls until clicked, cached in `lyrics_meta`)
  - [ ] verify: unit tests for non-Latin script detection, offset math, and disabled-by-default zero-network guarantee

### Task 35 — Lyrics UI v2 & Mini Player Lyrics Strip
- [ ] **35.1 Interactive drawer (`queue_lyrics.rs`)**
  - [ ] Click-to-Seek on any timed line, smart auto-scroll that pauses on manual wheel/drag and surfaces a `"Resume Scroll"` button, word-level highlight sweep, source badge + cycler, offset toolbar, and translate/romanize toggle
  - [ ] verify: manual check + unit tests for auto-scroll pause/resume state reducer
- [ ] **35.2 Mini Player synced strip**
  - [ ] Optional 1–2 line current/next synced lyric preview inside `mini_player_view.rs`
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
