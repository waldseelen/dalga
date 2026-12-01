# TASKS.md — Dalga Roadmap (v0.5.0 → v0.6.0 → v0.7.0+)

Execution plan for the remaining multi-source player work. v0.1.0–v0.4.2 are shipped; their history lives in git, `CHANGELOG.md`, and `PROGRESS.md`. This file owns only open work, the locked decisions that still bind it, and non-goals.

Legend: `[ ]` open · `[x]` done. Every task ends with `verify:` checks that must pass before the box is ticked. Dates and gate outputs live only in `PROGRESS.md`.

---

## 0. Locked Decisions (still binding)

| ID | Decision |
| :--- | :--- |
| T3 | **Icons:** emoji and font-dependent Unicode glyphs are banned in UI. All icons are embedded Lucide SVGs rendered through `egui_extras` and tinted by theme. Flags follow the same rule: SVG only, never emoji. |
| U2 | **Status Ribbon:** the single surface for errors and action results. Radio, local, and video failures route through it; sticky errors until dismissed. |
| K1 | **Multi-source player:** YouTube Music, Radio, Local Files, Video are *sources*; YouTube Music is one of them. |
| K2 | **Radio:** Radio Browser API is the single source of truth. No bundled station seed, no RadioStack `stations.m3u` dependency. SQLite cache is a speed layer (24 h country, 7 d directory), not an offline fallback. Local M3U/M3U8/XSPF import/export stays. |
| K3 | **Video:** mpv in a separate borderless video window (YT Music video version, local video files); single mpv instance, no double playback. Embedded libmpv render is deferred. |
| K4 | **Local library:** watched folders, tags + embedded covers via `lofty` into SQLite, unified search box, drag-and-drop open, "Open with" registration, local playlists with M3U8 export (never mixed with YT Music playlists). |
| K5 | **Source abstraction first:** `MediaSource` + `PlayableItem` drive player, queue, session restore and MPRIS. `Track` stays YouTube-specific; saved sessions stay backward compatible via serde defaults. |
| K6 | **Dependencies not bundled:** mpv, yt-dlp, ffmpeg are detected by a first-run "System Check" screen (found/missing badges, per-platform install command, Recheck). |
| G1 | **Inherited gates:** `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, no `.rs` file > 400 lines, zero new `#[allow(...)]`, no emoji in UI strings. |

## 0.1 Radio Decisions (locked)

| ID | Decision |
| :--- | :--- |
| R1 | Radio is its own sidebar workspace and tab, not a Studio tool. |
| R2 | Default country is `TR`, persisted in config; switching country is one click. |
| R3 | Country selector shows 20×15 SVG flags from `flag-icons` (MIT), lazy-loaded and texture-cached. |
| R4 | Search is local-first over cache; global Radio Browser search only through an explicit "Search Radio Browser" row. 400 ms debounce, stale responses dropped by request ID. |
| R5 | Now Playing comes from mpv `media-title`. No ICY HTTP proxy, no metadata polling. |
| R6 | Stream failure: 2 retries (2 s, 5 s), then an Offline badge. The station stays selected; never auto-switch. |
| R7 | Request budget: 0 at startup, 0 until the Radio tab opens, max 500 stations per country, 50 search results, 8 s timeout, mirror rotation on failure. Click counter `/json/url/{uuid}` at most once per station per day, fire-and-forget. |
| R8 | Schema: radio tables take `v5`, local favorites take `v6`, download jobs take `v7`, and Phase 6 lyrics moves to `v8` (supersedes earlier numbering). |
| R9 | Globe is out of v0.5.0; deferred to v0.6.0 as an `Explore` view over the same data layer. |
| R10 | RadioStack is owner-authored; usable as reference/validation data, never vendored as a seed. |

## 0.2 v0.5.0 Non-Goals (avoid)

1. No bundled station seed, no 551-station m3u import, no RadioStack data dependency.
2. No globe, no 2D map, no custom projection in v0.5.0.
3. No background prefetch, polling, or startup requests; nothing before the Radio tab opens.
4. No separate ICY/metadata HTTP client or proxy.
5. No emoji flags, no eager download of all 225 flags, no flag fetch before a row is visible.
6. No auto-reconnect loops, no auto station switching, no unbounded retry.
7. No mirroring all 53k stations; cache per country on demand.
8. No hardcoded `watch_url` for radio, no second mpv instance.
9. No unvirtualized long lists, no per-frame `to_vec()` clones, no network calls on the UI thread.
10. No YouTube Music auth or cookies required for radio; Radio Browser needs none.

## 0.3 Worker Handoff — Do / Don't

> Handoff contract for the worker agent. Binding engineering invariants live in `CLAUDE.md` §2; this section defines execution discipline and scope only.

**Do**

1. Read `CLAUDE.md`, `ARCHITECTURE.md`, `SPEC.md`, `MEMORY.md`, `PROGRESS.md`, and this file before the first edit.
2. Work one task at a time; run that task's `verify:` command plus the G1 gates before ticking a box.
3. Record baseline and after numbers in `PROGRESS.md` for every performance change.
4. Split a module before it reaches 400 lines; a new feature starts in a new file.
5. Use fixtures and fake transports in tests; never hit the live network from a test.
6. Stop at the acceptance criteria, report, and propose follow-ups instead of expanding scope.

**Don't**

1. Don't edit files outside the task's listed scope or rename public APIs without approval.
2. Don't add dependencies, schema versions, config fields, or routes without explicit approval.
3. Don't run `git push`, create tags, or trigger CI workflows.
4. Don't suppress lints, leave `todo!()`, or ship silent fallbacks.
5. Don't copy third-party code; `.refs/` is reference only.
6. Don't optimize without a measured hotspot.

**First work item (before Task 27 UI):** measurement overlay plus baseline, repaint audit, virtualization of existing long lists, per-frame clone removal, artwork decode off the UI thread, and a bounded runtime. The Radio UI is then built on those rules from day one.

---

## Phase v0.5.0 — Multi-Source Player: Radio, Local Files, Video

### Task 26 — Source abstraction (K5)
- [x] **26.1 Domain model**
  - [x] `MediaSource` enum and `PlayableItem` (title, artist, duration, artwork, source); `YouTube { video_id }` and `Radio { stationuuid, url }` first, `LocalFile`/`Video` added by Tasks 28/29; `From<&Track>` for YouTube
  - [x] verify: unit tests for conversions and serde round-trip; `Radio` variant carries both `stationuuid` and resolved stream URL
- [x] **26.2 Player & queue migration**
  - [x] `PlayerController`/actor load URL or path from `MediaSource` (no hard-coded `watch_url`); `PlayQueue` holds `PlayableItem`; split `play_queue.rs` before adding variants
  - [x] verify: existing player/queue tests green; new fake-runtime test plays a `Radio` item
- [x] **26.3 Session & MPRIS**
  - [x] Playback session snapshot gains `source` with `#[serde(default)]` YouTube fallback; MPRIS metadata per source
  - [x] verify: test loads a pre-v0.5.0 session JSON fixture and restores it unchanged

### Task 27 — Radio core (Radio Browser)
- [x] **27.1 Station store & cache (schema v5)**
  - [x] Tables `radio_countries`, `radio_stations`, `radio_favorites`, `radio_recent`, `radio_cache_meta`; idempotent `v4 → v5` migration; per-country refresh replaces rows in one transaction; TTL 24 h country / 7 d directory
  - [x] verify: store tests for round-trip, TTL staleness, atomic replace (no partial country), favourites/recent caps
- [x] **27.2 Radio Browser client**
  - [x] Mirror discovery via `all.api.radio-browser.info` DNS + shuffle, descriptive User-Agent, 8 s timeout, max 2 mirror attempts; `RadioTransport` trait with fake transport; endpoints for countries, stations by country (`hidebroken=true`, `order=clickcount`, `limit=500`), name search (`limit=50`), top tags (`limit=100`), click counter; SSRF guard for user-supplied URLs and favicons
  - [x] verify: fixture parser tests; fake-transport tests for mirror failover, timeout, 429/5xx backoff; click never blocks playback
- [x] **27.3 Country browse & local search**
  - [x] Country list cached 7 d; per-country station cache; local filter over cache; explicit "Search Radio Browser" path; request IDs drop stale responses; debounce coalesces keystrokes
  - [x] verify: cached open issues zero requests; stale response ignored; local filter stays under 1 ms for 700 rows
- [x] **27.4 Playback, ICY & retry**
  - [x] Load `url_resolved` (fallback `url`) through `MediaSource::Radio`; observe `media-title`; retry state machine (`Playing → Retrying(1) → Retrying(2) → Offline`); offline badge; no auto-switch
  - [x] verify: fake-runtime tests for URL selection, retry transitions, no auto-switch; manual check with one MP3 and one HLS station including ICY title
- [x] **27.5 Radio workspace UI**
  - [x] Sidebar `Radio` item; Explore (country grid with flags + top tags), country list (virtualized), search results, detail strip; letter-avatar fallback; lazy favicon (2 concurrent, 3 s, 256 KB, SSRF guard); TR/EN strings
  - [x] verify: `show_rows` virtualization; frame budget under 4 ms with 700 rows; every new string has TR and EN; no emoji flags
- [x] **27.6 Import/export**
  - [x] M3U/M3U8/XSPF import and export; duplicate URLs merged; malformed lines reported, not fatal
  - [x] verify: round-trip tests; duplicate merge test

### Task 28 — Local library (K4)
- [x] **28.1 Scanner & tags**
  - [x] Watched folders setting; background scan with `lofty` (ID3/FLAC/Vorbis/MP4); embedded cover extraction into artwork cache
  - [x] verify: fixture audio files yield expected tags; unreadable files are reported, not fatal
- [x] **28.2 Index & watch**
  - [x] SQLite index (path, mtime, tags); incremental rescans and file-change watching (`notify`); removed files pruned
  - [x] verify: temp-dir test: add, modify, delete file updates the index
- [x] **28.3 Views & search**
  - [x] Albums/Artists/Songs views; local results appear in the global search dropdown under a "Local" group
  - [x] verify: search controller test returns local hits without network
- [x] **28.4 Open & playlists**
  - [x] Drag-and-drop file/folder open, desktop "Open with" entry, local playlists with M3U8 export
  - [x] verify: unit test for drop-path expansion; exported M3U8 re-imports identically

### Task 29 — Video window (K3)
- [x] **29.1 Video mode**
  - [x] Spawn/reuse mpv video output as a separate borderless window; toggle "Video" on player bar for YT Music tracks that have a video; local video files open the same way
  - [x] verify: command-builder unit tests (flags per mode); manual playback with controls and queue in sync
- [x] **29.2 Safety**
  - [x] Single mpv instance; closing the video window returns to audio-only without stopping the track; no double audio
  - [x] verify: fake-runtime test for mode switch preserving position and pause state

### Task 30 — System check & first run (K6)
- [x] **30.1 Dependency detector**
  - [x] Detect `mpv`, `yt-dlp`, `ffmpeg` (path + version) per platform; pure parser tests
  - [x] verify: unit tests with fake `--version` outputs
- [x] **30.2 System Check screen**
  - [x] Found/missing badges, per-platform install command with copy button, Recheck; shown on first run and from Settings
  - [x] verify: manual with `PATH` stripped of `yt-dlp` shows the missing badge and correct command
- [x] **30.3 Docs**
  - [x] README: dependency section, official Windows mpv link and SHA-256 note
  - [x] verify: links resolve (`curl -sI` returns 200/302)

### Task 31 — Release v0.5.0
- [x] **31.1 Verification**
  - [x] G1 gates; regression of v0.2.0–v0.4.0 flows; radio/local/video manual matrix on Linux; Windows build smoke by owner
  - [x] verify: all G1 commands exit 0; radio matrix covers MP3, HLS, ICY, offline badge, country switch, import/export
- [x] **31.2 Publish**
  - [x] Bump `0.5.0`, README (multi-source screenshots), tag, CI Linux + Windows, `SHA256SUMS.txt`
  - [x] verify: `gh release view v0.5.0 --json assets` (Linux + Windows archives + `SHA256SUMS.txt` present; CI run `46243521840` success)

---

## Phase 5.5 (v0.5.5) — Hotfix: Source Isolation, Radio/Local UX, Onboarding, Navigation

> Release name for the whole hotfix is **v0.5.5** (Cargo workspace version, README, CHANGELOG, RELEASE_NOTES, ARCHITECTURE/CLAUDE headers, packaging metadata, `.desktop`/installer strings). Lyrics v2 stays Phase 6.

> **Worker guide:** exact files, code skeletons, tests, and verify commands for every task in Phases 5.5 and 5.6 live in [`HANDOFF_v0.5.5.md`](HANDOFF_v0.5.5.md). Read it before implementing; it is the how, this file is the what.

### 5.5.0 Decisions (owner-confirmed + agent-chosen)

| ID | Decision | Origin |
| :--- | :--- | :--- |
| H-D1 | **Source isolation:** likes, add-to-playlist, and `SyncQueue` staging exist only for `MediaSource::YouTube`. Radio and Local never touch YT Music state. Guard lives in the `ToggleLike` handler (`is_remote_account()`), not only in the view. | Owner |
| H-D2 | **Local favorites:** radio favorites stay in `radio_favorites`; local music favorites go to new table `local_favorites` (keyed by path hash, survives rescans). **Schema `v6`** (idempotent `v5 → v6`). Phase 6 lyrics moves to `v7` (supersedes R8). | Owner |
| H-D3 | **Live stream bar:** radio is `is_live`; no seek slider, no duration, fixed-width `LIVE` badge plus elapsed monospace. mpv `duration` events are ignored for live sources. | Agent |
| H-D4 | **Radio next/prev** walk the *station context* (country / tag / favorites / search list) not the `PlayQueue`. Wraps at ends; never auto-skips on Offline (R6 stays). MPRIS and media keys use the same path. | Owner + Agent |
| H-D5 | **Flags only:** country selectors show a flag with the full name in a hover tooltip. No country code text, no station count on the button. | Owner |
| H-D6 | **Onboarding mode picker** on first run: Radio / Music Player (Local) / YouTube Music / Watch & Download (disabled until Phase 5.6). Stored in config, changeable in Settings. YT Music views show an empty-state "Connect account" card when unauthenticated; zero network and zero red ribbons in that state. | Owner |
| H-D7 | **Left rail is the product spine:** grouped navigation (Library: Radio, Local, YouTube Music; Studio tools nested under YouTube Music; Watch / Download slots reserved). Collapsible to icon rail. | Owner |
| H-D8 | **Dependencies:** `mpv`, `yt-dlp`, and `ffmpeg` are all system requirements (K6 reaffirmed). Detected, never bundled, never installed silently. | Owner |
| H-D9 | **Layout rule:** no full-width flat lists. Two-pane (narrow rail + virtualized list) with dense rows; responsive at 900×600 and 1280×720 without horizontal overflow. | Agent |
| H-D10 | **Ravn code reuse** is permitted (owner's own project, MIT/Apache-compatible); port to idiomatic Rust, do not shell out to Python. This is a documented exception to CLAUDE.md §1.7 for Ravn only. | Owner |

### Task 5.5.1 — Source isolation (H1)
- [x] `MediaSource::is_remote_account()`; hide/disable heart, `+ playlist`, and context-menu sync actions for non-YouTube items (`context_menu_model`, `context_menu`, `player_bar_left`, `player_bar_right`, `app_frame`)
- [x] `ToggleLike` guard: non-YouTube source never writes `sync_queue`; routes to local/radio favorite instead
- [x] Schema v6 `local_favorites` + store API; local library heart/favorites view
- [x] verify: test radio/local `ToggleLike` leaves `sync_queue.len() == 0`; non-YouTube context menu omits sync actions; favorites persist across restart; v5 DB migrates

### Task 5.5.2 — Live player bar (H2)
- [x] `PlayerSnapshot.is_live`; ignore mpv `duration` for live; hide slider; shared zero-alloc `LIVE` badge; `PlayerController::seek_absolute` ignores live streams
- [x] verify: unit test emits no `seek` for live; `duration` ignored for live; idle repaint budget unchanged

### Task 5.5.3 — Radio station context next/prev (H3)
- [x] `StationContext { stations: Arc<[RadioStation]>, idx }` set when a station is played from a list; next/prev wrap; works from bar, MPRIS, media keys
- [x] verify: unit tests for wrap, filter change, offline no-auto-skip

### Task 5.5.4 — Radio & Local layout (H4)
- [x] Radio: flag-only pinned countries (`H-D5`, no `TR` text, count in tooltip), searchable country list, tag chips, virtualized dense station list, bottom detail strip
- [x] Local: two-pane layout with virtualized Songs/Favorites/Albums/Artists (`ScrollArea::show_rows`), TR/EN i18n, cancellable `notify` folder watcher
- [x] Split `views/radio.rs`, `views/player_bar.rs`, `i18n_keys.rs`, and `context_menu_model.rs` (`<= 400` lines across all `.rs` files)
- [ ] verify: manual screenshots at 900×600 and 1280×720 on display host (automated `frame_budget --check` verified)

### Task 5.5.5 — First-run mode picker & no-account state (H5)
- [x] Mode picker card on first run + Settings entry; persisted `app_mode` (`WatchDownload` enabled)
- [x] Unauthenticated YT Music: empty-state card, startup worker lanes for YT skipped (disabled-feature zero side effects)
- [x] verify: unit/worker tests confirm 0 YT network/ribbon errors without `auth.json` and serde config persistence

### Task 5.5.6 — Grouped left rail (H6)
- [x] Grouped, collapsible navigation (`GuiTab` grouping, `Workspace` mapping, icon rail); Library includes Radio, Local Files, YouTube Music, Watch, Download; Studio tools grouped cleanly
- [x] verify: `workspace_of` / i18n TR+EN / active-tab highlight verified

### Task 5.5.7 — Windows 11 Production Stabilization & Full Rebrand (v0.6.0)
- [x] Phase 1: Full rebrand (`dalga` / `dalga-cli`, `build.rs` + `dalga.ico`, `dalga.sqlite` + legacy migration, `\\.\pipe\dalga-mpv-*`, `DALGA_*`, `release.yml`)
- [x] Phase 2: Portable line-flushed `logging.rs` (`dalga.log` beside exe, 5 MiB rotation, `dalga-crash.log`, panic hook, Win32 `MessageBoxW`, startup/HWND/first-frame/mpv/yt-dlp telemetry)
- [x] Phase 3: Single-instance Windows mutex (`single_instance.rs`, `Local\DalgaSingleInstanceMutex`, restore existing HWND) + secondary viewport startup audit
- [x] Phase 4: Native Win32 `ShowWindowAsync` reveal watchdog in `CreationContext` (`win_reveal.rs`), first-frame reveal guarantee, `-32000` coordinate sanitization
- [x] Phase 5: `process_util.rs` (`CREATE_NO_WINDOW`), 0 bare `Command::new` outside `process_util`/`ytm-media`, in-process `RegGetValueW` theme detect (30s interval, 0 `reg.exe`), `mpv` Win32 Job Object + `SpawnBackoff`, `ShellExecuteW` browser launch
- [x] Phase 6: Pure-Rust in-process `sevenz-rust`/`zip` portable dependency installer (`dep_installer.rs`, `shinchiro`/`gyan.dev`/`yt-dlp`, `"Install All Missing"`), live Windows Registry `Path` refresh on `Recheck`, `mpv.net` removed
- [ ] Phase 7: Windows 11 host runtime acceptance matrix + tag/push/CI only after explicit per-action user approval (`CLAUDE.md` §1.8)

---

## Phase 5.6 (consolidated in v0.6.0) — Watch & Download (pure Rust, yt-dlp + mpv + ffmpeg)

> Consolidated into **v0.6.0**. Ported cleanly from `/home/hp/Work/temp/ravn` yt-dlp patterns into pure Rust (zero Python, zero shell strings).

### 5.6.0 Decisions

| ID | Decision | Origin |
| :--- | :--- | :--- |
| W-D1 | New crate `ytm-media`; GUI and CLI depend on it; GUI never performs I/O (`WorkerCmd` / `WorkerEvent`). | Agent |
| W-D2 | yt-dlp is the only extractor/downloader protocol: probe (`--dump-single-json`), flat playlist, progress via `--newline` + `--progress-template`, structured error mapping. Typed arg builder, no shell. | Owner + Agent |
| W-D3 | **ffmpeg is a system requirement** (merge video+audio, mp3 extraction); we only pass flags to yt-dlp. **No** ffmpeg editing, filters, conversion UI, or normalization. | Owner |
| W-D4 | Two top-level rail items: **Watch** (stream via mpv + yt-dlp, quality picker, add to queue) and **Download** (queue, batch playlists, quality/format picker, progress/ETA/cancel/retry, open folder). | Owner |
| W-D5 | Formats: video mp4/webm/mkv with resolution presets; audio mp3/m4a/opus. Playlist batch with selectable entries and `--download-archive` skip. | Owner |
| W-D6 | Queue: bounded, default 2 concurrent, cancellable (`kill_on_drop`), persisted in SQLite (`download_jobs`, **schema `v7`**), resumes after restart. | Owner + Agent |
| W-D7 | Not ported from Ravn: converter/audio normalizer/mixers, torrent, aria2, plugin system, subtitle manager, Python/Vue layers. | Owner |
| W-D8 | Bottleneck rule: every stage bounded (jobs, progress throttled `<= 4/s`, stderr tail 50 lines); no per-frame work; idle means zero repaint. | Owner + Agent |

### Task 5.6.1 — `ytm-media` core
- [x] Typed arg builder (`--` barrier), `classify_stderr`, `parse_progress_line`, `probe` + offline fixtures, `presets_for`, bounded `JobQueue`, async `run_download` with `CREATE_NO_WINDOW`
- [x] verify: `cargo test -p ytm-media` 7/7 offline unit + fixture + fake-runner tests pass

### Task 5.6.2 — Queue & persistence (`schema v7`) + CLI
- [x] SQLite `download_jobs` (`v6 -> v7`) in `crates/ytm-store/src/download_jobs.rs`; CLI `dalga-cli dl <url>` (dry-run default, `--execute`)
- [x] verify: CLI arg-parse + store round-trip + `v6 -> v7` migration tests pass

### Task 5.6.3 — Download tab UI
- [x] URL paste → probe → format/quality → enqueue; batch playlist selector; virtualized job rows (`ScrollArea::show_rows`) with progress/speed/ETA/cancel/retry/open-folder; `worker_media_dl.rs`
- [x] verify: virtualized rows, TR/EN i18n, G1 gates pass

### Task 5.6.4 — Watch tab & mpv streaming
- [x] `views/watch.rs` URL + quality picker + Watch / Add to Queue; `MediaSource::Video` via single mpv instance; YT Music track context-menu `"Download"` action
- [x] verify: single mpv instance preserved; G1 gates pass

### Task 5.6.5 — Release v0.6.0
- [x] `ARCHITECTURE.md`, `CHANGELOG.md`, `RELEASE_NOTES.md`, `PROGRESS.md`, `TASKS.md` aligned to verified `v0.6.0` code; G1 gates green
- [ ] Tag `v0.6.0` and CI only after explicit per-action user approval (`CLAUDE.md` §1.8)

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

## Phase 7b — Core, Thread, CPU, Cache & Memory Optimization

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

## Phase 8 — Studio Tools: Smart Route (Cross-Playlist Distributor) & Dedupe v2

> Local-first playlist triage for large unsorted pools (2,000+ tracks) without relying on noisy external genre tags, plus an end-to-end UX and algorithmic overhaul of Dedupe.

### Locked Decisions (Phase 8)

| ID | Decision |
| :--- | :--- |
| S1 | **Placement:** New `SmartRoute` sub-tab inside `StudioTools` alongside `Dedupe`, `Sort`, `SetOps`, `Health`, and `GenreSplit`. |
| S2 | **Zero external API:** Matching runs purely in `ytm-ops` over locally cached playlists (`ytm-store` SQLite `playlist_cache`); no network calls during scan. |
| S3 | **Configurable match axes & threshold:** User toggles any combination of **Artist** (`browse_id` + normalized name), **Album** (`browse_id` + normalized name), and **Title** with selectable mode (**Normalized/Variant Exact** vs **Loose/Token Fuzzy**), plus user-selectable minimum target-playlist hit threshold `N` (`>= 1`, `>= 2`, `>= 3`, or custom `N`). |
| S4 | **Default action is Move:** Sending a track or artist/album group defaults to **Move** (add to target playlist + remove from source pool); **Copy** (add only) remains available as secondary action. |
| S5 | **Dedupe-on-Move:** If the exact track already exists in the chosen target playlist, **Move** skips re-adding, removes it from the source pool, and explicitly surfaces a `"Already in target — removed from source"` notice. |
| S6 | **Safety chain:** All Smart Route and Dedupe v2 mutations stage through `SyncQueue` (`StagedOp`) with pre-flight snapshot + dry-run preview before touching YouTube Music. |

### Task 39 — Smart Route Engine (`ytm-ops`)
- [x] **39.1 Pure cross-playlist matcher (`crates/ytm-ops/src/smart_route.rs`)**
  - [x] Build inverted indices across target playlists (artist `browse_id`/norm, album `browse_id`/norm, normalized title, token/fuzzy title, and exact `video_id`/canonical membership)
  - [x] Support configurable `min_matches: usize` (`>= 1`, `>= 2`, `>= 3`, custom), match-axis toggles (Artist / Album / Title), title match mode (`ExactNormalized` vs `LooseFuzzy`), and excluded target playlists
  - [x] Return deterministic ranked `RouteSuggestion` candidates per source track (with match counts, matched reasons, and `already_in_target: bool` flag) plus optional Artist/Album grouping summaries
  - [x] verify: table-driven unit tests covering threshold `1/2/3`, artist/album/title toggles, both title modes, `already_in_target` detection, and 2,000-track × 30-playlist benchmark `< 50 ms`
- [x] **39.2 Move & Dedupe-on-Move planner**
  - [x] Generate atomic `StagedOp` batches for single-track and group Move/Copy: skip `AddTracks` when `already_in_target == true`, stage `RemoveTracks` from source pool, and emit explicit already-present counters
  - [x] verify: unit tests asserting zero duplicate additions on Move and clean source-only removal when target already contains the track

### Task 40 — Smart Route Studio UI (`ytm-gui`)
- [x] **40.1 `SmartRoute` tab & two-pane triage layout (`crates/ytm-gui/src/views/smart_route.rs`)**
  - [x] Add `GuiTab::SmartRoute` under `Workspace::StudioTools` (`tab_bar.rs`, `tab_router.rs`, `i18n`)
  - [x] Top toolbar: source playlist indicator, threshold selector (`>= 1`, `>= 2`, `>= 3`, custom), match-axis toggles (Artist / Album / Title + Exact/Loose mode), search box (e.g., `"Daft Punk"`), quick filters (*Matched*, *Unmatched*, *Multi-target*, *Already in target*), and view mode toggle (*Track list* / *Group by Artist or Album*)
  - [x] Left/center virtualized list (`ScrollArea::show_rows` / `TableBuilder`) + right inspection drawer showing target playlist warnings/evidence (e.g., `Pop — 4 artist matches`), 1-click **Move** (default) / **Copy**, and bulk **Move All Matching Group** actions
  - [x] verify: zero per-frame `.to_vec()` / `Track` clones in view; TR/EN i18n complete; `<= 400` lines per file; G1 gates pass

### Task 41 — Dedupe v2 Overhaul (Engine + UI)
- [x] **41.1 Engine hardening (`crates/ytm-ops/src/dedupe.rs`, `normalize.rs`)**
  - [x] Add `preserve_variants: bool` option so `Live`, `Acoustic`, `Remix`, `Sped Up`, `Slowed`, and `Instrumental` versions are not falsely collapsed into studio tracks unless opted in
  - [x] Replace O(N²) all-pairs fuzzy scan with pre-bucketed candidate filtering + deterministic Union-Find clustering for 2,000+ track playlists
  - [x] verify: regression tests for variant preservation (`Studio` vs `Live`/`Remix`), Union-Find order invariance, and 2,000-track scan latency improvement
- [x] **41.2 Dedupe UI & ergonomics (`crates/ytm-gui/src/views/dedupe.rs`)**
  - [x] Allow **Swap Keeper** (promote any track in a cluster to `KEEP`) and per-track exclusion checkboxes inside multi-item clusters
  - [x] Add decision-critical columns (`#Pos`, `Duration`, `Album`, `Availability`, `Type`) plus clear cluster visual separation, cluster search/filter (*All / Exact / Fuzzy*), and *Select All / None*
  - [x] Eliminate per-frame `Track` and `String` clones by caching display rows on plan arrival; localize all controls/tooltips in TR/EN and replace raw `Debug` labels
  - [x] verify: unit tests for keeper swap & per-track exclusion staging; frame-allocation check; G1 gates (`fmt`, `check`, `clippy -D warnings`, `test --workspace`, `<= 400` lines) pass

---

## Deferred (v0.6.0+)

- **Radio Explore globe:** textured sphere (equirectangular dark/light map) + clustered markers over the existing radio data layer. Budget 8–12 h; must prove under 4 ms/frame while dragging before merge. No new data work.
- **Embedded libmpv render:** after video-window risk measurement.
- **Windows/Linux archive primary binary rename (packaging):** the end-user archives ship `ytm.exe` (CLI/TUI) and `ytm-gui` (egui desktop) side by side, which raises a "which one do I open?" question. The primary double-click binary is now branded **`dalga`** / **`dalga.exe`** inside the archives (CLI `ytm`/`ytm.exe` rides along in the same archive), and `SHA256SUMS.txt` carries exactly two lines (one Linux `.tar.gz`, one Windows `.zip`). Build/bin names and local install scripts are unchanged (packaging-only).
