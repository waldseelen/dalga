# PROGRESS.md

Sole authority for dates, release status, and gate verification outputs.

---

## 2026-12-28 — `v0.12.0`: Studio overhaul and one interface language (owner approved commit, push and release)

- **Release:** `master` at `f96ed50`, tag `v0.12.0`, run 52319819895 green on Ubuntu and Windows. All archives were downloaded and match `SHA256SUMS.txt`. The first run (52314618269) failed twice on Ubuntu with ETXTBSY in the fake `aria2c` tests; the test helper was fixed and the unpublished tag moved with the owner's approval.
- **Gates:** fmt, `cargo check --workspace --all-targets` and clippy `--workspace --all-targets -D warnings` exit 0; 807 passed, 0 failed, also with plain `cargo test --workspace --locked`; no source file over 400 lines.
- **Package:** tool pins were already the current upstream releases. Local package: full 222 MB, lite 27 MB, sources 32 MB. mpv from the package played 8 s of a YouTube track with `PATH` reduced to `bin/` and Windows.
- **Interface language:** about 200 texts were English only. Notices, errors and progress go through `notices_tr.txt`; a test fails when an English text in it is no longer in the source.
- **Fixed late:** "Move to Playlist" on the playlist page still queued an add and a removal separately, so refused songs could be lost there too.
- **Not verified:** moves against a real YouTube Music account; the reworded texts were not looked at on screen. Details passed on from other tools stay English.

## 2026-12-28 — Studio overhaul (part of `v0.12.0`)

- **Fixed:** a move removed songs from the source even when YouTube Music refused them or they were unavailable. The defect is in `v0.11.0`; Smart route also queued a move as two separate changes.
- **Gates:** fmt and `cargo check --workspace --all-targets` exit 0; clippy `--workspace --all-targets -D warnings` exit 0; 797 passed, 0 failed before the Split by genre change. After it, with Dalga closed: clippy exit 0; 799 passed, 0 failed.
- **Looked at:** screenshots of the Studio pages with demo results (dark Turkish, a sample in light English). The demo results show as outdated, so the enabled "Add to changes" button, the confirmation dialog, open Details and the "nothing to do" states were not looked at.
- **Not verified:** scans and moves against a real YouTube Music account.
- **Split by genre:** Move is one change per genre; a new playlist is read back before anything leaves the source. The 2026-12-28 16:54 local release build has this.

## 2026-12-28 — Account, runtime checks, and Dedupe (part of `v0.12.0`)

- **Gates:** `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, and `cargo clippy --workspace --all-targets -- -D warnings` exited 0. The workspace suite passed 787 tests with `cargo test --workspace -- --skip single_instance::tests::acquire_guard_succeeds_in_unit_test`. The skipped test failed on the full run because the running Dalga instance held the Windows mutex.
- **Live coverage:** The release metadata endpoints were checked. A live YouTube Music reconnect and OS foreground activation were not exercised.

## 2026-12-28 — Lyric times across a cut (part of `v0.12.0`)

- **Fixed:** when a music video leaves out a part of the album version, a lyric line at the cut could end before it starts. Times now keep their order and a line that lies wholly in the cut is dropped, so it does not split a silence either. The defect is in `v0.10.0` and `v0.11.0`.
- **Gates:** fmt and clippy `--all-targets -D warnings` exit 0; 786 passed, 1 failed: the single-instance lock test (the owner's Dalga was running).
- **Not verified:** a real `segmentMap`; none has been seen without a signed-in account, so it is not known whether a user met this.

## 2026-12-27 — `v0.11.0`: runtime tools and extension in the archives (owner approved the release)

- **Release:** `master` at `77839b7`, tag `v0.11.0`, run 52147917970 green on Ubuntu and Windows on the first try; all six tools started on the runner. All archives were downloaded and match `SHA256SUMS.txt`; tools, licences and extension are inside.
- **Pinned:** mpv 20261210 (afd386480c), yt-dlp 2026.12.12, ffmpeg 9.1, deno 2.9.10, aria2 1.37.0. Local package: full 222 MB, lite 27 MB, sources 32 MB.
- **Gates:** fmt and clippy `--all-targets -D warnings` exit 0; no source file over 400 lines; 784 passed, 1 failed: the single-instance lock test (the owner's Dalga was running).
- **Checked live:** the unpacked archive with an empty profile, `PATH` reduced to Windows' own folders and the Registry lookup switched off for the test build: all five tools found in `bin/`, no System Check window, an anonymous YouTube track started after 1.4 s and kept playing. yt-dlp reported `JS runtimes: deno-2.9.10`.
- **Not verified:** a second computer; an in-app yt-dlp update over the shipped copy (only the choice between them is tested); a torrent download.
- **Known limit:** the sources archive has mpv, its build scripts, ffmpeg, yt-dlp and aria2 themselves; libraries linked into the mpv and ffmpeg builds are named by those build scripts and `licenses/`, not copied.

## 2026-12-27 — `v0.10.0`: lyrics (owner asked for the fixes, push and release)

- **Release:** `master` at `541cc94`, tag `v0.10.0`, run 52112763980 green on Ubuntu and Windows on the first try. Both archives were downloaded and match `SHA256SUMS.txt`.
- **After the owner's look at the old screen:** lyric lines are centred; the docked drawer no longer keeps an empty strip at the bottom (it reserved room for the player, which floats beside it, not over it).
- **Gates:** fmt and clippy `--all-targets -D warnings` exit 0; 782 passed / 1 failed (single-instance lock test, the owner's Dalga was running). `frame_budget --check` BUDGET OK, `LyricsWordTimed(300)` 0.013 ms.
- **Checked live** (release build without the instance lock, scratch profile, silent WAV files, beside the owner's Dalga): playing, next, pause; the mixer session of its mpv carries Dalga's icon path; CPU 31 to 47 ms over 5 s (n=3). In 1 of 8 starts the first track was paused after 0.3 s; cause unknown, not seen again in 7 starts.
- **Not verified:** captions with a signed-in account, a real `segmentMap`, local lyrics on screen with a real file.

## 2026-12-27 — Lyrics v2 finished except translation (local, not pushed)

- **Merged:** V2 lyrics screen and data side (captions, `segmentMap`, local files). Each lane was reviewed by Astra; every finding was fixed, except one left for the merge: local lyrics were not reachable from the screen. Fixed here.
- **Also fixed:** in Turkish at 560 to about 680 points the queue title ran into the shuffle and repeat buttons.
- **Screenshot build** no longer takes the single-instance lock, so scenes can be drawn while a real Dalga runs.
- **Gates:** fmt and clippy `--all-targets -D warnings` exit 0; `cargo test --workspace` 781 passed / 1 failed: the single-instance lock test, because the owner's Dalga was running. No source file over 400 lines.
- **Perf** (`frame_budget --check`, release): BUDGET OK; new scene `LyricsWordTimed(300)` 0.012 ms / 54 allocations per frame.
- **Rendered** with demo data: lyrics drawer (light, 1280x820 and 560x480 TR), Queue and Lyrics page (560x480 to 1280x820, 125 %), Mini Player.
- **Not verified:** the whole app with real playback, including the mixer icon and local lyrics (the owner's Dalga was open); captions with a signed-in account; a real `segmentMap` (never returned without an account); Linux.

## 2026-12-27 — `v0.9.0` Published (owner asked for commit, push and release)

- **Release:** `master` at `105850f` (V2 squashed; history kept on local branch `v2`), tag `v0.9.0`, run 52096419761 green on Ubuntu and Windows on the first try. Both archives were downloaded and match `SHA256SUMS.txt`.
- **Local gates before the push:** fmt and clippy exit 0; 752 passed, 1 failed: the single-instance lock test, because the owner's Dalga was running. It passed with Dalga closed and on both runners.
- **After the release, on local branch `next`:** Dalga's icon in the Windows volume mixer (`win_audio_session.rs`; new direct dependency `windows` 0.62, approved by the owner, already in the lock file through `souvlaki`). Checked with a separate silent mpv in both Windows mixers, not yet with the whole app.

## 2026-12-27 — V2 Wave 4: Whole-Branch Review and Fixes on `v2` (not pushed)

- **Review:** Astra, read-only, 14 findings. 11 fixed (two lanes, each reviewed again). Kept on purpose: QuickLike sends a like at once (opt-in setting, off by default); creating a playlist takes no snapshot (there is no earlier state to save); a v0.8.0 column setting with every column on moves to the new default (it cannot be told apart from the old default).
- **Fixed:** search without an account shows local and radio results and asks YouTube nothing; search results from several playlists keep their own origin; the title link works after an instant search result; Back/Forward restores searches and local detail pages; Space and Escape act on one layer only; `Ctrl+Enter` opens the review first; links in the Mini Player address the main window on Linux.
- **Perf** (`frame_budget`, release, same session, ms/frame, allocations/frame): `Inspector(2000)` 0.331 / 4,339 → 0.048 / 326. All scenes under 0.16 ms. Budget OK.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 753 passed / 0 failed; no source file over 400 lines.
- **Checked live** (release build, scratch profile, silent WAV files): start, playing, next, pause; CPU 62 ms over 5 s while playing visibly (n=1).
- **Not verified:** YouTube playback, search and sign-in with this build; real mouse and keyboard input; screen reader; volume mixer name; tray menu by hand; Linux build.

## 2026-12-27 — V2 Wave 3 merged on local branch `v2` (not pushed)

- **Merged:** one search, listening pages, Studio and settings. Each lane was reviewed read-only by Astra (25 findings: 24 accepted, 1 accepted in part), fixed in its lane.
- **Fixed after the merge:** Settings rows with wide controls were drawn over their labels, and the Save button over the title in narrow windows. A new test compares every text rectangle on the page; it fails without the fix.
- **Perf** (`frame_budget`, release, ms/frame): `BrowseList(200)` 0.067, `SearchResults(100)` 0.079, `SearchLocal(5000)` 0.052 (new scene), `Inspector(2000)` 0.337, `LocalSongs(5000)` 0.045. Budget OK. Timings of this run are lower overall than the wave 2 run, so only allocations compare safely: `BrowseList(200)` 1,238 → 348 per frame.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 726 passed / 0 failed; no source file over 400 lines.
- **Checked live** (release build, scratch profile, silent WAV files): start, playing, next, pause through the Windows media session.
- **Not verified:** YouTube playback, search and sign-in with this build, real mouse input, volume mixer name, tray menu by hand, Linux.

## 2026-12-27 — V2 Waves 1 and 2 merged on local branch `v2` (not pushed)

- **Merged:** foundation, reliability, play origin and history, shell, player, lists (`TASKS.md`, V2).
- **Fixed after the merge:** picking a playlist from Radio, Local, Watch, Downloads or Settings did not open it; two sidebar rows were highlighted at once; button labels were painted white on white; the playlist header hung below its cover; narrow rows had a gap between artist and album.
- **Perf** (`frame_budget`, release, ms/frame, allocations/frame, same machine and run): merged lists before → after the fix: `LocalSongs(5000)` 1.532 / 20,307 → 0.095 / 306; `LocalSongsFiltered(5000)` 0.368 / 4,748 → 0.096 / 307; `LocalFavorites(5000)` 0.449 → 0.311; new scene `LocalPlaylist(5000)` (500 entries) 4.278 → 0.150. Cause: the visible list was cloned each frame, and an open local playlist scanned the whole library for every entry. `Inspector(2000)` is 0.64 ms with the new rows, against 0.41 ms on 2026-12-26. Budget OK.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 706 passed / 0 failed; no source file over 400 lines.
- **Rendered** with demo data: 560x480 to 1920x1080, dark and light, Turkish and English, 125 %.
- **Checked live** (release build, scratch profile, two silent WAV files): start, playing, next and pause through the Windows media session; CPU 31 ms over 5 s while playing visibly (n=1).
- **Not verified:** a YouTube track, real mouse input, the name and icon in the volume mixer, tray menu by hand, Linux.

## 2026-12-26 — Menu Layers and Mini Player (uncommitted)

- **Menus:** `egui` pushes a submenu back onto its parent when there is no room beside it. The "•••" menu and the context menu now unfold groups inside one scrolling popup.
- **Mini Player cut off:** the window height was fixed (136 by default, down to 124 from a saved layout) and the contents are taller. It now follows the drawn contents.
- **Mini Player with the main window hidden:** an immediate viewport is painted by its parent's frame, and `eframe` asks the hidden parent for that frame. The child window is now watched and the parent's `WM_PAINT` posted. Without the hook (throwaway `eframe` program compiling the real `win_hidden_pump.rs`) the child never repainted and one core was busy.
- **Tray menu entry:** not reproducible on this code. In the release build the entry's own `WM_COMMAND` opened and closed the Mini Player with the main window visible, minimized and hidden. A build from before the media-panel fix runs no frames while hidden.
- **Perf (release `dalga.exe`, scratch profile, silent WAV, main window hidden, CPU time over 10 s, n=1 each):** playing without Mini Player 16 ms (two builds); Mini Player open and playing 47–172 ms (7 runs), paused 0–47 ms; playing with 100 posted mouse moves 920–1,060 ms. One further run with the Mini Player playing read 1,359 ms and did not repeat in five more; the machine was in use, cause unknown.
- **Checked live** (posted window messages to the test instance, main window hidden): expand and collapse resize the window (157 ↔ 289 px), close removes it, "restore main" shows the main window. With both scales at 125 % and a saved 300×124 layout the window opened at 375×199. The first posted click was sometimes ignored, with the main window visible as well. Spacing looked even in one `screenshot-harness` render (embedded window, no lyrics).
- **Gates:** fmt exit 0, `cargo check --workspace --all-targets` exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 616 passed / 0 failed. The new layout tests (560x480 menus; Mini Player modes, lyrics, font 125 %) failed before their fixes.
- **Not verified:** the tray menu by hand; real mouse clicks, window drag and resize grip in the Mini Player; the lyrics strip and both menus on screen; Linux.

## 2026-12-26 — Windows Media Panel and Playback While Hidden to the Tray (uncommitted)

- **Cause 1:** mpv 0.39+ opens its own Windows media session. It became the current one, with the raw file or stream name as title and next/previous disabled. Switched off over IPC (`media-controls=false`); an unknown command-line option would stop an older mpv from starting.
- **Cause 2:** a window hidden to the tray gets no `WM_PAINT`, so no frame ran: media keys, tray commands and auto-advance waited until it was shown, while `eframe` busy-waited. `win_hidden_pump.rs` posts the paint message and holds the timers; hidden frames run the logic and draw no panels.
- **Perf (CPU time over 10 s, silent local file playing, release build, n=1 each):** hidden to tray 9,828 → 16 ms; visible 297 → 219 ms; minimized 16 → 62 ms.
- **Checked live** through the Windows media session API with a scratch profile: pause, play, next, seek and auto-advance, in the tray and (except seek) minimized; show again by a second launch, then hide again.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 611 passed / 0 failed.
- **Not verified:** the panel by eye, a YouTube track with the new build, tray menu clicks, the mini player with the main window hidden, Linux build.

## 2026-12-26 — `v0.8.0` Release (owner approved push, tag and CI run)

- **Workspace version:** `0.7.0 → 0.8.0` (`Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `README.md`, `release.yml` default tag). Notes come from the `v0.8.0` section of `CHANGELOG.md`.
- **First release run (51960962511) failed, nothing was published.** Linux: `win_clipboard` was compiled on every platform; now Windows only. Windows runner: three ACL tests expected a spelled-out SID, but it runs as the built-in Administrator, which Windows abbreviates to `LA`; the file protection itself was right. The tag was moved to the fixed commit.
- **Linux check on this host:** `cargo check --workspace --all-targets --target x86_64-unknown-linux-gnu` exit 0 (types only, with stubs for system libraries). Linux tests run only in the release run.
- **Published:** run 51962462190 passed build and tests on Linux and Windows; archives match `SHA256SUMS.txt`, and `dalga-cli --version` from the Windows archive reports 0.8.0.

## 2026-12-26 — YouTube Resolved Before the Click, Reopen on the Last View (local commit on `master`, unpushed)

- **Perf (click to sound, signed in, owner's account, release build, `ao=null`):** before 5,676 and 5,560 ms (owner's own session, `click to audio` log), of which about 5.55 s was `yt-dlp`. Now, restored track: 126 ms when played 9 s after launch (URL ready), 3,269 ms when played 2.5 s after launch (joined the running resolve). n=1 each.
- **How:** a click, a pointer resting 250 ms or keyboard focus on a YouTube row starts the resolve (`play_ahead.rs`, one rule for all lists); a play joins a running resolve for up to 10 s, then falls back to mpv's own path. The restored track is resolved after launch only when YouTube is in use. A URL that fails to open is replaced once by the watch page.
- **Dropped:** other player clients. Signed-in resolves took 4.6–5.1 s whichever was asked (3 videos); `tv` alone failed; clients without login are faster but lose the Premium format (774, about 256 kbps).
- **Fixed:** a cancelled `yt-dlp` lived on in its second process on Windows. Each background resolve gets its own copy of the cookie jar (`player_resolve.rs`), because `yt-dlp` rewrites the jar on exit and may now be killed at that moment.
- **Reopen:** `last_view` in `config.toml` keeps tab, sub-view and open playlist. Checked live for a YouTube tab with a saved Radio mode: login and library were loaded.
- **Owner's session, new build:** `run_native` → first frame 157–164 ms warm (3 launches), 404 ms on the first launch of a new build; playlist of 1,934 tracks: first page 984 ms, complete 14,571 ms.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 608 passed / 0 failed, `frame_budget --check` BUDGET OK.
- **Not verified:** hover and row clicks in the live app (tests only); a 403 from a real stream URL; Linux, where a cancelled resolve kills only the direct process.

## 2026-12-26 — Screen Pass: Turkish Text, Clear Labels, Theme Colours (local commit on `master`, unpushed)

- Tab names, tooltips, search, queue, playlist view and the pending-changes bar follow the interface language; one-off texts use `i18n::txt(lang, tr, en)`. Still English only: the inside of Sort, Set Algebra, Snapshots and other Studio tools.
- Plainer labels ("Delete Playlist" for "Stage Delete", "Compare" for "Split Diff View"); the playlist id moved into a tooltip.
- Narrow windows: the pending-changes text no longer runs under its buttons, "Remove from queue" is no longer hidden. Snapshots load on first visit.
- Fixed light/dark RGB values replaced by theme colours. The artwork cache follows `DALGA_DATA_ROOT`. New harness switches `DALGA_PREVIEW_THEME`, `DALGA_PREVIEW_STATE`.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 586 passed / 0 failed.
- **Not verified:** the owner stopped the run before the final screenshots, so the result was not checked on screen; no written design report exists.

## 2026-12-26 — Fixes From an Independent Review (local commit on `master`, unpushed)

- Reviewed `9fc1127..ea5c82b` with a second model: 13 findings, 9 fixed, each with a test that failed before.
- **Regressions from this work, fixed:** a radio search left within 400 ms of typing made the window redraw without pause; the rest of an early-shown playlist could be added to another queue (`PlayQueue::list_id`) or be lost when several long lists loaded at once; a top-bar search from Radio/Local mode was sent before the saved login was opened.
- **Player:** mpv gets 5 s to answer a command, then it is killed, an error is shown and the next play starts a new one (extra cost about 16 µs per command, measured by the implementation subagent). After the sleep timer fires nothing starts by itself (`player_sleep.rs`). A reload checks the radio address again, so switching off local-network streams takes effect.
- **UI:** the Mini Player keeps its 500 ms clock while the main window is in the background; the sleep countdown runs while paused.
- **Checked live** (release build, silent file, scratch profile): resume after 2 s and 8 s; a deliberately frozen mpv was gone within 7 s and the next play started a new one.
- **Not fixed:** cover URLs on Linux with special characters; a failed session stays on screen after switching from Radio to YouTube mode; the cookie file path is handed to mpv in Radio mode too (needed to resume a YouTube track); mpv's own reconnect skips the radio address check.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 586 passed / 0 failed, `frame_budget --check` BUDGET OK.
- **Idle CPU, live, old (`9fc1127`) against new:** no measurable difference. Playing a silent file 0–8 ms CPU per second, paused 0 ms, for both (2 runs each, 15.6 ms timer resolution). The idle work removed redraws, not CPU time a person would notice.
- **Not verified:** a signed-in run; Linux; the sleep timer and Mini Player in the live app.

## 2026-12-26 — Resume After Pause, YouTube Start, Sleep Timer, Early Playlists (local commits on `master`, unpushed)

- **Fixed (Windows, playback):** after a pause, resume never reached mpv: commands and the event reader shared one synchronous pipe handle, and Windows holds a write until the pending read returns. Commands now have their own connection (`player_ipc_channel.rs`). Checked in the real release app with a silent file, play → pause → resume after 2 s and after 8 s: `9fc1127` and `4554f93` stayed paused in all four tries, the new build resumed in both. Note for the next check: probing mpv over a further connection straight after the key press can hide the bug.
- **Perf (YouTube, anonymous audio only):** `loadfile` → audio median 9.5 → 4.5 s (standalone mpv, n=5 each, 3 videos, re-run by the orchestrator; the subagent had 9.0 → 4.2 s). One of the three videos had no wait before and gains nothing. `yt-dlp` picked the TV client, whose URL answers 403 for about 5 s; it now asks `visionos,default`. About 4.4 s of `yt-dlp` time remains. Signed-in arguments are unchanged and may still wait.
- **Click to sound, local file:** 49 ms before, 46 ms after (debug build). Not worth more work: mpv spawn 22–27 ms, `loadfile` 9 ms. **Radio:** 448–460 ms from `loadfile`, about 435 ms of it waiting for the server; the host check took 5–25 ms. Dropped with no useful gain: starting mpv early, `analyzeduration=0.1`.
- **Fixed:** the sleep timer never fired (the actor ignored it); it now runs in the player thread, also without a UI. Equalizer and speed were lost whenever mpv restarted; they are replayed before `loadfile`.
- **Fixed (empty sidebar):** with a saved Radio/Local mode the app opened on YouTube without loading the library. It now opens on the saved mode, and the first YouTube tab shown loads cached lists, then checks the session. An empty sidebar says why.
- **Perf (playlists):** an uncached list with several pages shows its first page, play only, after one request. Network gain not measured. Cached reads are not a bottleneck (all 16 cached playlists: 6.5 ms).
- **Fixed (covers):** covers of local files were requested over HTTP; now read from the app's own covers folder.
- **Startup, no change:** window and OpenGL creation 171–293 ms warm, our own part 29–40 ms.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 571 passed / 0 failed.
- **Not verified:** a signed-in run (YouTube start, cached lists, long playlist); Linux; Windows media-control covers.

## 2026-12-26 — Render Cost, Idle Wake-Ups, Honest Playback States, System Status (local commit on `master`, unpushed)

- **Perf (render), `frame_budget` before → after, ms/frame, release:** BrowseList(200) 21 → 0.14; SearchResults(100) 5.9 → 0.12; Inspector(2000) 3.2–4.3 → 0.41; InspectorSorted(2000) 45 → 0.41; Queue(2000) 2.5–3.1 → 0.24; LocalSongsFiltered(5000) 1.3–1.4 → 0.13; LocalFavorites(5000) 1.35–1.72 → 0.26; LocalArtists(5000) 0.8–0.95 → 0.06. "Before" and "after" were separate runs and machine load differed: the first after-run gave about twice these numbers (LocalSongs, whose code did not change, read 0.25 then and 0.13 now), so read the gains as orders of magnitude. The bench now draws the real views headless (`bench_scenes.rs`).
- **Perf (idle):** the window redrew about every 483 ms while paused or showing an error. `frame_schedule.rs` now wakes only for a known due moment; whole-window idle tests fail on the old rule. A debounced search used to wait for the cursor blink and is now sent on time.
- **Perf (worker):** queue JSON (0.5 ms for 2,000 items) moved off the UI thread; small settings (zoom) no longer reload the local library.
- **Startup splash is disabled, not removed** (owner decision): `SPLASH_ENABLED` in `views/splash.rs`. It covered a ready window for 1,050 ms. 10 of 10 release launches had painted content 0.6 s after process start.
- **Startup (no gain from the rest):** `run_native` → first frame 309/315 ms before, 307/393 ms after (warm).
- **Playback:** play starts the restored item instead of nothing; a new station silences the old one at once; a dropped live stream retries; Offline/Retrying are shown as such; media keys repaint. Radio lists show the cached copy first, then refresh.
- **Stale answers:** late search, catalog, watch-next and probe results no longer replace newer ones.
- **Status:** ribbon merges repeats, redacts secrets, and its popup lists nine areas (`system_status.rs`), with "not checked yet" where nothing is known. Checked on screen at 1280×820 (TR), 900×600 and 700×600 (EN) with demo data.
- **Accessibility:** icon-only buttons in the player bar, mini player, local hearts and radio star have names for screen readers. Not tested with a screen reader.
- **Fixed (screenshot harness):** demo scenes saved a fake staged edit into the real database. They now refuse to start without `DALGA_DATA_ROOT`. The one fake row this left in the owner's database was removed; the table was empty before.
- **Gates:** fmt exit 0, clippy `--all-targets -D warnings` exit 0, `cargo test --workspace` 559 passed / 0 failed, `frame_budget --check` BUDGET OK.
- **Not explained:** the debug harness showed a white window with scene `tab_browse` on the signed-in profile (4 of 4); never on a scratch profile or in any normal build.

## 2026-12-16 — Drop Walk Off the UI Thread, Cached Album Rows (local commit on `master`, unpushed)

- **Perf (drop):** dropping files/folders walked them synchronously inside the frame (`app_frame.rs`). Now `WorkerCmd::ExpandDrop` walks on `spawn_blocking` and answers `DropExpanded`; a result is ignored if a newer drop or another list started meanwhile (queue generation). Measured by the orchestrator: `expand_drop_paths` on a 5,000-file tree (50 folders × 100), release, warm cache, n=20: p50 107.75 ms, max 160.43 ms — that was the frame freeze; the frame now only sends a command. Cold-disk cost not measured.
- **Perf (Albums view):** rows were regrouped (with string clones) every frame. `AlbumRows` caches them per library `Arc` (weak pointer identity). `frame_budget` (release, 5,000 tracks, 200 frames, run by the orchestrator): rebuild 0.508 ms / 4,158 allocs per frame → cached 0.000 ms / 0 allocs; budget check added (cached must not allocate). The old clone-based grouping cost more than the measured rebuild.
- **Not landed:** radio `demuxer-lavf-analyzeduration=0.1` (implementation subagent, local test servers with real mpv: burstless MP3 click→audio 672 → 512 ms, no change for servers that send a burst, which is typical Icecast) and mpv audio↔video switch without respawn (subagent prototype: audio→video p50 200 → 125 ms, p99 461 → 255 ms; not wired into the actor). The run was stopped after 12 minutes while measuring (its benches opened real mpv windows repeatedly); the radio patch was reverted because its result had not been re-run by the orchestrator. Both are candidates for a later slice.
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 529 passed / 0 failed; `frame_budget --check` BUDGET OK (700-row list 0.185 ms/frame).

## 2026-12-16 — Inter SemiBold for Headings and Emphasis (local commit on `master`, unpushed)

- **Added:** `assets/fonts/Inter-SemiBold.ttf` (static, Inter 4.1 from `github.com/rsms/inter` release `Inter-4.1.zip`, SHA-256 `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`, verified by the orchestrator; same release as the bundled Regular; OFL 1.1, existing license file covers it). `fonts.rs` adds a `semibold` family and helper; Heading style, card/section headers, now-playing title and the account state label use it.
- **Size:** `dalga.exe` release 48,114,471 → 48,608,981 bytes (+1.03%), measured by the implementation subagent.
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 527 passed / 0 failed.
- **Not verified:** no rendered UI; SemiBold is wider, so the top-bar account label and headers at 900×600 are unchecked.

## 2026-12-16 — Extension Hello, "No Answer" State, Attention on Delivery (local commit on `master`, unpushed)

- **Contract:** `POST /hello/<key>` with `stage: seen` or `stage: waiting`; same Origin, key and size checks; `204`, listener stays open; unknown stage `400`; after 4 accepted hellos `429`, connect continues. Only import or cancel closes the listener.
- **Stages:** `Listening → WaitingForBrowser → (NoExtensionAnswer after 8 s silence) → ExtensionSeen → WaitingForSignIn → Received → Verifying → Done | Failed`; a hello after cancel is ignored. The strip and top-bar control show "the extension didn't answer — installed and enabled?" with Cancel.
- **Attention:** on delivery the taskbar entry flashes; the window is restored only if minimized (or hidden, Windows only), so a visible window never steals focus. Replaces the old unconditional focus.
- **Extension 0.3.0:** sends `seen` once the connect is stored (before consent and any cookie read), `waiting` once when not signed in; fire-and-forget. Success banner: "Sent. Go back to Dalga to finish." No new permissions; Reload needed (0.2.0 still connects but Dalga shows "didn't answer").
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 524 passed / 0 failed; `node scripts/extension_flow_test.js` 16 passed / 0 failed.
- **Not verified:** no real browser run; no rendered UI; taskbar flash and restore on Windows 11 and anything on Linux (tray-hidden window not detectable there).

## 2026-12-16 — One Account Surface, App-Side Cancel, Non-Sticky Connect Errors (local commit on `master`, unpushed)

- **Changed:** sign-in has one entry point: a top-bar account control (state plus Connect / Reconnect / Try again / Cancel) and an account strip on YouTube tabs only when the account is not OK or a connect is running. Connect starts the extension directly and opens the browser chosen in Settings (`preferred_external_browser`, saved value), else the default. Unreachable offers "Try again", never Reconnect. Settings "Auth" is now "Account / Hesap": state plus one button, other methods under a collapsed "Other ways to sign in".
- **Removed:** global session banner, top-bar "Import Session", Browse sign-in prompt, the refresh path (`SessionRefreshState`, `SessionRefreshProgress`, `trigger_session_refresh`) and 7 i18n keys.
- **Added:** `WorkerCmd::CancelConnect` (aborts the pending listener, emits `Cancelled`; offered only while waiting for the browser); one connect at a time; starting another import method cancels a pending extension wait. Auth errors in the ribbon clear on a new attempt, on success, or after 30 s.
- **Docs:** `TASKS.md` U2 amended (account strip on YouTube tabs; auth errors also in the ribbon); SPEC, ARCHITECTURE, README and `extension/README.md` updated.
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 519 passed / 0 failed.
- **Not verified:** no rendered UI check (top-bar overflow at 900×600 unknown); below 820 px the ribbon is hidden, so a failed connect shows only in the strip/control; browser names like `brave` / `msedge` may not launch if not on `PATH`; the `worker.rs` line passing the browser preference is untested; extension "no answer" detection (hello route) is not built yet, so a missing extension still surfaces only at the 180 s timeout.

## 2026-12-16 — Typed Account State: Expired vs Unreachable, Recheck, Connect Progress (local commit on `master`, unpushed)

- **Changed:** session validation errors are classified before formatting into `SessionError { Expired, Unreachable, Other }` (`account_state.rs`): `AuthExpired`/`MissingCookie`/401/403/"not signed in" → Expired; no response/408/429/`RateLimited`/5xx → Unreachable. Only Expired offers reconnect/import; Unreachable and Other offer "Try again" (`WorkerCmd::RecheckSession`, re-validates the stored session, no import, nothing when YouTube is off).
- **Added:** `WorkerEvent::ConnectProgress(ConnectStage)` from the bridge (listening → waiting → received / cancelled / timed out) and from every import path (verifying → done / failed); logged only, the UI slice will show it. Connect/import results go to the Status Ribbon as `StatusCategory::Auth` (`AuthNotice`).
- **Removed:** dead `SessionState` (the typed state is `AsyncState<SessionStatus, SessionError>`) and dead `RefreshSessionGuided`.
- **Known limit:** HTTP status is read from the `HTTP <code> on` text `ytm-core` writes; an `HttpError` without it counts as Unreachable.
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 512 passed / 0 failed.
- **Not verified:** no run of the app; classification tested on constructed errors, not a live expired session or a real outage; `Done` after a real import needs the network.

## 2026-12-16 — Turkish Diacritics (local commit on `master`, unpushed)

- **Changed:** Turkish UI text restored to proper spelling (ç ğ ı İ ö ş ü): 222 literals in `i18n_tr.rs`, 48 in `i18n_tr_more.rs`, 14 greetings in `greetings.rs`, one shortcut group in `shortcuts.rs`. Meaning unchanged except a typo fix ("Görev çubuğuna küçült") and "Uygulamadan çık" (was ungrammatical).
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 502 passed / 0 failed (`inter_alone_covers_turkish_letters` included).
- **Open wording:** `NavStudio` stays "Studio" while the sidebar says "Stüdyo Araçları"; about 120 hardcoded strings outside i18n remain (later sweep).

## 2026-12-16 — Typography Without Assets, Theme Style Fix (local commit on `master`, unpushed)

- **Changed:** Body / Button 13 → 14 px, Small 11.5 → 12 px (Heading 18, Monospace 12.5 unchanged). Times, durations, counters and words moved from Hack to Inter; ticking clocks use `views/clock_label.rs` (slot sized for the widest digit). Hack stays for logs, raw JSON and install commands. Player bar gaps 8 → 10 (transport, seek row), clusters 4 → 6; bar height ~61 → 66 px; two-row breakpoint ~818 → 880 px; top-nav centring estimate 800 → 860 (keeps one row at 900–910 px).
- **Fixed (F0):** `apply_palette` used `set_style`, which writes the theme active before the switch; now `set_style_of(target_theme, …)`. Test `apply_palette_styles_the_target_theme_not_the_active_one` failed before the fix (light-theme button padding `[4, 1]` vs `[10, 5]`).
- **Decision:** `TASKS.md` H-D3 reworded from "elapsed monospace" to fixed-width digits (owner-approved).
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 502 passed / 0 failed. `frame_budget --check` BUDGET OK (700-row list 0.250 ms/frame, run by the implementation subagent).
- **Not verified:** no visual check of the rendered UI; possible clipping on the right of the player bar at narrow widths; top bar, sub-tabs, mini player and table rows at 14 px unmeasured. Text painted at its own fixed size (inspector sort headers, drop hint, status ribbon, splash title) is unchanged.

## 2026-12-16 — Click-to-Play, Honest Loading State, Click-to-Audio Log (local commit on `master`, unpushed)

- **Changed:** a single click on a local track or radio station plays it (local replaces the queue); clicking the item already playing does not restart it; a second click on the same spot within the double-click window is ignored.
- **Fixed:** `pause=false` from mpv no longer flips Loading/Retrying to Playing, so the bar shows Connecting/Buffering until audio starts (radio shows the text in place of the clock); `end-file`/`file-loaded` from the previous item no longer touch a newly requested one (`awaiting_loadfile`).
- **Measure:** `info` log `click to audio` with `source_kind`, `elapsed_ms`, `mpv_spawned` only (no URL, path or title), covering clicks, next/prev and media keys. No real-run numbers yet.
- **Gates (re-run by the orchestrator):** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 499 passed / 0 failed.
- **Not changed:** Browse, Inspector and Queue rows still need a double-click; the radio detail "Play" button still restarts the station.

## 2026-12-16 — Extension Session Readiness, Bridge Cancel, Bounded Browser Import (local commits on `master`, unpushed)

- **Reproduced:** with mocked browser APIs, the 0.1.0 extension read cookies once right after consent and reported "not signed in" when the session appeared 10 ms or 100 ms later; a sign-in detour to accounts.google.com lost the port and key because the fragment is stripped on load.
- **Fixed (extension 0.2.0):** pending connect kept in `chrome.storage.session` per tab (170 s deadline); consent before any cookie read; non-blocking in-page banner with Cancel; import sent once, after a 1.5 s cookie settle delay, from a cookie event or a later page load; cancel and timeout reported to Dalga; success text now says "sent, Dalga is verifying". New `storage` permission: existing installs must press Reload.
- **Fixed (`ext_bridge.rs`):** `POST /cancel/<key>` (`reason: cancelled|timeout`) with its own toasts; rejected requests no longer end a pending connect (the 16-request cap is gone; the 180 s window still bounds it).
- **Fixed (`browser_import.rs`):** `yt-dlp --cookies-from-browser` had no timeout; it is now bounded at 90 s (`extraction_timed_out`), and on timeout or task abort the whole process tree is killed (`kill_on_drop` plus a Windows job object, because the PyInstaller `yt-dlp.exe` runs a second process). A timeout ends the import instead of trying the remaining candidates. Live check on Windows (run by the implementation subagent): real `yt-dlp.exe` (2 processes mid-run) hung against a silent local socket with a 20 s bound returned `TimedOut`, and `tasklist` found no `yt-dlp.exe` afterwards; with the job object disabled both tree tests fail.
- **Perf (startup):** `Bootstrap` read and deserialized every cached playlist twice (`hydrate_gui_startup_state` and `handle_bootstrap`) and sent each `PlaylistManifestLoaded` twice. Now one read, in `handle_bootstrap`; Radio/Local starts read no playlist cache at all (the mode picker sends `Bootstrap` again on a switch to YouTube). Measured by the implementation subagent (not re-run by the orchestrator) on a copy of the owner's database (15 cached playlists, 3,852 tracks; release, 20 runs after 2 warm-ups; no saved client, no network): `Bootstrap` p50 / p99 13.37 / 16.99 ms before, 6.77 / 9.39 ms after (repeat 6.79 / 9.36 ms); manifest events 30 → 15. The bench code was not kept.
- **Gates:** fmt exit 0, check exit 0, clippy `-D warnings` exit 0, `cargo test --workspace` 489 passed / 0 failed; `node scripts/extension_flow_test.js` 14 passed / 0 failed.
- **Not verified:** no real Chrome / Edge / Brave run; whether a real sign-in writes the session cookies within the 1.5 s settle window is unmeasured; multi-account still uses `x-goog-authuser: 0` only; Linux / macOS import timeout (compile and behaviour, keyring prompt) and Unix grandchild cleanup (no process group); the Unix code paths were not compiled (no Linux target or WSL on this host).

## 2026-12-14 — Extension Connect, Sidebar/Lyrics Fixes (local commits on `master`, unpushed)

- **Fixed:** a sidebar playlist click on Home / Search / Queue now opens the playlist (it only changed the selection before, so nothing appeared); built-in browse pages no longer show the raw `FEmusic_*` id as their heading; the main window opens centred; lyrics are requested again when a track starts (`start_playing_item` cleared the payload after the requests had gone out, leaving the panel empty); the Queue / Lyrics divider is draggable; timed lines are larger with the sung line emphasised.
- **Added:** `extension/` (unpacked MV3 extension) and `ext_bridge.rs`, a one-shot loopback listener that receives the session from it. `rand` is now a direct dependency of `ytm-gui` for the one-time key (already in the workspace and lockfile; no new crate).
- **Gates:** fmt exit 0, clippy exit 0, 481 passed, 0 failed.
- **Not verified:** the extension has never run in a real browser (listener and request validation are tested with synthetic requests, the extension logic with mocked browser APIs); window centring and the new lyrics layout were not looked at on screen because the owner's Dalga was running (single instance).

## 2026-12-14 — Performance Audit Findings and Fixes (merged to `master`)

Measured on the Windows 11 host (12 logical cores), release build, throwaway `DALGA_DATA_ROOT`, 30 s samples of process CPU time.

- **Fixed — Status Ribbon ticker repainted at ~30 fps in background and minimized windows.** A message wider than the ribbon (for example the persistent config-quarantine notice) kept `request_repaint_after(33 ms)` running regardless of focus. Before: 21.29% of one core (6,469 ms CPU over 30.4 s; an earlier run measured 11.18%). After: 0.00% unfocused, 0.93% minimized. The ticker still scrolls in a focused window.
- **Fixed — anonymous playback forced `player_client=android`.** `yt-dlp -g` with that override fails with "No video formats found" (exit 1, 3.4 s); with default clients the same video resolves (exit 0, 4.1 s). The override is now passed only together with a cookie jar. The signed-in client list (`web_music,tv,android`) is unchanged and was not re-measured (no session available).
- **Measured, no change needed:** idle 0.57% of one core, 24–27 threads, 117–122 MB working set; playing (mpv child) 0.59%, 29–30 threads; hidden to tray 0.00%; window visible 41–127 ms after process start on warm runs (one cold first run: 4.4 s); `frame_budget --check` BUDGET OK (idle frame 0.004 ms, 700-row list 0.18–0.22 ms).
- **Measured, not fixable in the repo:** first play of an uncached track costs one `yt-dlp` resolve, 4.1–6.4 s, of which ~2.2 s is `yt-dlp.exe` process start (`yt-dlp --version` alone: 2.1–2.4 s; `ffmpeg`/`deno` start in ~60 ms). The next-track preload cache already hides this for queued tracks. Radio Browser: first request ~1.4 s (TLS handshake), warm ~0.56 s; mirror `at1` refused connections and failover took 0.05 s.
- **Not measured:** SQLite query timings, CPU while a signed-in YouTube track plays, Linux.
- **Gates (this host):** `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit 0; `cargo test --workspace --locked -- --skip single_instance` 422 passed, 0 failed.

## 2026-12-14 — Credential Import Hardening (merged to `master`)

- **Paste / CLI / file input:** `auth import` and the GUI paste box accept "Copy as cURL" (bash, cmd, PowerShell), DevTools request headers (with `:authority` pseudo-headers), a raw `Cookie:` line, a bare cookie string, Netscape `cookies.txt` (`#HttpOnly_` lines, CRLF, BOM) and UTF-16 input piped from PowerShell. Missing auth cookies are named in the error; values never appear.
- **Browser import:** the profile's cookie DB (plus `-wal` / `-journal`) is copied into the private runtime dir and read from the copy; the Firefox WAL is merged first. Chromium profiles whose YouTube cookies are all app-bound (`v20`) are rejected before `yt-dlp` runs, with a message that points to the manual path. A failed import never replaces a saved session.
- **Settings & Auth view:** browser import and manual import are separate cards; the manual card carries numbered steps, a clipboard import, a file picker, and selectable/copyable error text.
- **Gates (this host):** `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit 0; `cargo test --workspace --locked -- --skip single_instance` 420 passed, 0 failed.
- **Not verified:** no import was run against a real browser profile or a real session (tests use synthetic fixtures only); the new view was not screenshot-checked. A running Chromium that opens its cookie DB exclusively still cannot be copied; that case reports a locked-database error.
## 2026-12-14 — Lyrics v2: LRCLIB Wired, Timed Panel (merged to `master`)

- **Worker (`worker_lyrics.rs`):** account-free LRCLIB lookup per track (one shared HTTP client; skipped when line-synced lyrics are already cached), per-track timing offset saved in `lyrics_meta`, and a "keep the better payload" rule for the single-row lyrics cache (a later plain payload never replaces synced lyrics). The translation backend stays unwired; the unofficial endpoint was removed.
- **Panel (`views/lyrics_panel.rs`):** each provider is asked once per track and the panel upgrades in place when a better payload arrives; active line highlight, click a line to seek, auto-scroll that pauses on manual wheel scrolling with a "Resume auto-scroll" button, `-500 / -100 / +100 / +500 / Reset` timing toolbar, source badge, EN/TR strings. Works without a YouTube session (LRCLIB only).
- **Gates (this host):** `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit 0; `cargo test --workspace --locked -- --skip single_instance` 430 passed, 0 failed.
- **Verified by eye:** preview-harness capture of the light theme drawer with seeded synced lyrics (highlight, toolbar, badge render). A live `lrclib.net/api/get` response was checked against the parser's field names.
- **Not verified:** no track was played end to end in the GUI, so the live highlight, seek and auto-scroll were exercised only through unit tests; YouTube Music lyrics were not fetched (no session).
- **Combined branch `overnight/dalga-next`** (import + performance + lyrics): timed-lyrics repaints are skipped while playback is paused or the window is minimized / in the background. Gates: fmt exit 0, clippy exit 0, 469 passed, 0 failed.
- **Privacy note:** with the lyrics panel open, title, artist, album and duration of the current YouTube track are sent to `lrclib.net`.
- **Follow-up:** `DALGA_DATA_ROOT` does not stop `migrate_legacy_db` from copying a legacy `ytm.sqlite` out of the real profile into the override root.
- **Second pass (same day):** user lyrics files (`<data dir>/lyrics/<video_id>.lrc|.ttml`, read on the blocking pool, 1 MiB cap, always preferred), per-source candidates with a source cycler and persisted per-track pin, word-level sweep on lines that carry word timing, and a two-line Mini Player strip. Reload asks LRCLIB again even when synced lyrics are cached. Gates: fmt exit 0, clippy exit 0, 476 passed, 0 failed.
- **Still open in Phase 6:** YouTube captions provider in the worker (needs a live player response to verify), `segmentMap` retiming in the app, translation toggle (owner decision on the service), a setting to turn the Mini Player strip off, drag-scroll detection (wheel only today). None of the lyrics UI was exercised with live playback. The `screenshot-harness` feature has pre-existing clippy findings in `views/splash.rs` (not part of the gates).
- **Needs owner:** merging this branch migrates user databases to schema `v8` (adds `lyrics_meta`); an older build cannot open a migrated database.

## 2026-12-13 — Lyrics v2 (branch `overnight/lyrics-v2`, unpushed, stopped early)

- **Done (core, tested):** `LyricsPayload::Rich` + schema `v8` `lyrics_meta` (idempotent step; v5/v6/v7 DBs migrate, legacy `Plain`/`Synced` rows still load); `lyrics_cache` now bounded (1500 rows, 24 MiB, 256 KiB/payload, 90 d TTL); LRC / Enhanced LRC / TTML / `json3` parsers (hand-written, bounded); quiet-window `LyricsSelection` + pin cycler; offset and active-line maths; `segmentMap` retime + interlude injection; LRCLIB exact/fuzzy client; bounded provider race; local-file dispatch; script detection; opt-in translation core.
- **Not started:** worker wiring (`WorkerCmd`/`WorkerEvent`, file reads, YT Music/captions fetch, stale-token handling), the drawer UI (click-to-seek, auto-scroll reducer, word sweep, badge/cycler, offset and translate controls), mini-player strip, i18n keys, frame_budget lyrics scenario, screenshots, `SPEC.md`/`ARCHITECTURE.md` still say `lyrics_meta` v5 / schema v7. Nothing in the GUI uses the new code yet except a minimal `Rich` arm in `queue_lyrics.rs`.
- **Gates (last commit):** `cargo fmt --all -- --check` PASS; `cargo clippy --workspace --all-targets --locked -- -D warnings` PASS; `cargo test --workspace --locked --no-fail-fast`: everything passes except `single_instance::tests::acquire_guard_succeeds_in_unit_test`, which fails because a `dalga.exe` (not started by this work) holds the single-instance mutex on the host; `radio_state::local_filter...` failed once under build load and passed alone. `frame_budget --check` was run only on the first commit (BUDGET OK, 700-row 0.505 ms, idle 0.006 ms under build load); no GUI code changed since beyond one match arm. All new `.rs` files <= 400 lines.
- **UNVERIFIED:** caption `player` endpoint and `timedtext` fetch, `segmentMap` location in real `next` responses (fixture is a guess), LRCLIB parsing was checked against its live JSON shape only (one public query, no data saved), Linux.
- **Needs owner:** translation backend (code targets the keyless unofficial Google `translate_a/single` gtx endpoint; ToS/privacy call, text leaves the machine only on click); CJK/Arabic glyph coverage (bundled fonts lack them, egui does no RTL shaping); screenshot harness opens the real data dir because `directories` ignores `APPDATA` overrides, so a harness-only root override is needed before screenshots.
- **Next step:** add `worker_lyrics.rs` (`LyricsCmd`/`LyricsEvent` nested enums, handler in the `other =>` chain before the `state.client` gate), then `LyricsUiState` replacing `lyrics_payload`/`lyrics_video_id` in `app.rs`, then the drawer.

---

## 2026-12-13 — Overnight Hardening Session (branch `overnight/2026-12-13`, Windows 11 host, unpushed)

- **Scope:** Windows stability reproduction + fixes, startup speed, cookie/auth security, download/radio fixes, Inter font + a11y contrast. No push, tags, or version bump.
- **P0 Windows stability — reproduced, root-caused, fixed.** Release `dalga.exe` (source build, owner profile in Radio mode, 75 s observation):
  - Before: idle CPU `0.377` cores (avg of 262 samples after 25 s), WS `185.5 MB`, `27` threads, `655` handles; `dalga.log` showed the HWND watchdog logging `visible=0` then force-revealing at 150/400/900/1800 ms; a 14 s Win32 window-visibility timeline showed `vis=1 -> vis=0` flips every ~0.3-1.5 s.
  - Root cause: `window_lifecycle::process_tray_and_close` matched `(CloseAction::None, HideToTray | HideWindow | Minimize)` on every frame (the reducer returns `None` when no close was requested), sending `Visible(false)` / `Minimized(true)` plus `request_repaint()` each frame.
  - Fix: pure `close_effect()` (no-op without a close request) + 2 tests (`idle_frames_never_change_the_window_for_any_close_preference`, `close_requests_map_to_hide_minimize_or_quit`).
  - After: idle CPU `0.000` cores (309 samples after 25 s; last 10 s of a 70 s run `0 ms/s`), WS `129.5 MB`, `24` threads, `583` handles; visibility timeline = one `hidden -> visible` transition at ~0.2 s, no re-hide, no forced reveals in `dalga.log` (3 consecutive runs). One earlier run showed a single unexplained hide at 3.2 s that did not recur in 5 later runs.
  - Spawn audit: descendant processes over 75 s = `0` (no `conhost`/`cmd`/`reg`/`powershell`/`yt-dlp`/`mpv`/`deno`; Radio-mode idle only). Static: `Command::new` only in `process_util.rs` (2) and `ytm-media/src/lib.rs` (1). Second launch: exited `0`, first instance stayed alive with `0` children. YouTube-mode startup, mpv playback and tray `Quit` were NOT observed (saved session on this host is expired; `dalga-cli auth status` -> "authentication expired").
- **Speed / first fetch:**
  - `detect_all_dependencies()` ran on the UI thread at 5 call sites; cold `yt-dlp --version` = `2373 ms`, `ffmpeg` `455 ms`, `mpv` `264 ms` on this host. Moved to `WorkerCmd::DetectDeps` (single-flight). After: 0 ms UI-thread blocking (probe runs in `spawn_blocking`).
  - API-key discovery was not single-flight: new test `concurrent_first_requests_discover_the_api_key_once` failed before the gate and passes after (1 HTML fetch for N concurrent callers, 10 s cap).
  - Bootstrap awaited `verify_session` then `get_library_playlists` serially inside the worker command loop; now `tokio::join!` on a spawned task and the loop is released at once. Happy-path wall-clock was NOT measured (expired session); expected saving is one library round trip, plus Home no longer queues behind them.
  - Radio: one shared client; import O(n^2) favorites reload removed and capped at 5 MiB / 5000 stations.
- **Security:** `redact_secrets` in log writer/ring/crash/export (`logging::tests::writer_redacts_cookie_values_before_disk_and_ring`), `AuthCredentials` Debug redaction, Windows protected owner+SYSTEM DACL on `auth.json`/`cookies.txt` (`paths::acl_tests` reads the DACL back: starts `D:P`, no `BU/AU/WD/IU/BA` ACE), `config.toml` quarantine + atomic save, radio `loadfile` limited to http(s), actionable browser-cookie errors. `ytm-store` gained a `windows-sys 0.59` target dependency (same crate/version as `ytm-gui`; `Cargo.lock` gains one edge, no new package).
- **Download/radio/settings:** "Select none" + Enqueue downloaded everything (fixed, `ticked_entries` test); probe errors now visible. Torrent intentionally not implemented.
- **Visual / a11y:** Inter Regular bundled (`assets/fonts/`, OFL, 411 KB); release exe `46,532,097 -> 46,954,763` bytes (+422,666, +0.9%). Type scale body/button 13, small 11.5, heading 18; workspace nav estimate widened so tabs stay on one row at 900x600 (screenshots `before_*`/`after3_*` at 900x600 and 1280x720 viewed; kept out of the repo). Icon-only buttons now publish an AccessKit label (test failed before the change). Contrast ratios (worst case across canvas/panel/elevated/hover surfaces):

  | Theme | text primary | text muted | ok | warn | err | accent as UI |
  | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
  | Dark (all accents) | 17.48 | 8.50 | 9.09 | 10.47 | 6.50 | 6.45 / 8.84 / 6.91 (Emerald/Gold/Pink) |
  | Light (all accents) | 16.60 | 6.45 | 4.58 | 5.55 (was 4.19) | 5.25 | 4.37 / 4.67 / 4.88 |

- **Gate Verification (Windows 11 host, `stable-x86_64-pc-windows-gnu`):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: **PASS** exit 0
  - `cargo test --workspace --locked`: **PASS** `320` passed, `0` failed (baseline before session: ytm-gui lib `170`)
  - `cargo run --release --locked --bin frame_budget -- --check`: **PASS** `700-row 0.180 ms/frame`, `idle 0.004 ms/frame`, `BUDGET OK`
  - `.rs` files > 400 lines: **PASS** none; `todo!()`/`unimplemented!()`: none added; new `#[allow]`: none
  - Linux: **UNVERIFIED** (no `x86_64-unknown-linux-gnu` target installed; `cfg(windows)` code is gated, everything else is shared code)
- **Needs owner:**
  - Torrent downloads (not implemented). Options: (a) `librqbit` (Apache-2.0, pure Rust, large dependency tree, async, active) embedded with a magnet-only flow; (b) `cratetorrent` (MIT/Apache, leaner, less complete, stalled upstream); (c) shell out to an external client (`aria2c`/`qBittorrent` CLI) behind System Check like `yt-dlp` (no Rust dep, but another bundled-not-bundled tool). Risks: legal/ToS exposure, new network listener and firewall prompt on Windows (violates "idle = zero work"), bandwidth/disk caps, seeding policy, build time. Decision needed on product scope and which option.
  - Suggested GitHub repo description: "Local-first, pure-Rust YouTube Music, internet radio, local files and video player for Linux and Windows - egui desktop app + CLI, yt-dlp/mpv powered." Suggested topics: `youtube-music`, `music-player`, `internet-radio`, `rust`, `egui`, `yt-dlp`, `mpv`, `desktop-app`, `windows`, `linux`. (Remote change, not applied.)
  - Owner's saved YouTube session is expired (`dalga-cli auth status` exit 1): re-import cookies before the next host verification round.
  - Commit attribution: the brief asked for `Co-Authored-By: Claude Fable 5.2`, the harness reminder said `Claude Sonnet 5.5`; commits carry the brief's line. Commits use a throwaway local identity (`Claude-overnight-agent`) because the repo has no git identity configured.
  - Preset: staying on `flat-dense`; no alternative preset proposed.
- **Not done / left open:** see `TASKS.md` "Hardening follow-ups" (YouTube-mode and playback host observation, preload timeout, SpawnBackoff, clipboard API, SSRF range gaps, settings/i18n/keyboard audits, inspector toolbar overflow, Phase 6 Lyrics v2 untouched, README screenshots not regenerated).
- **Wave 2 (security first, then layout/UX/a11y; same branch, still unpushed):**
  - **Security fixed with tests:** structural linear-time redaction incl. a redacting stderr sink (`redact_tests.rs`: leak table, prose must-not-redact table, 1 MB adversarial-line perf guard); private-from-birth 0600 / user-SID DACL temp files for `auth.json`/`cookies.txt` plus stale-temp sweep; config read errors are not treated as corruption and a failed quarantine blocks saving; bounded radio import with a truthful toast (real finding: `MAX_RADIO_FAVORITES`=500 but the toast claimed up to 5000); radio playback vets scheme and host (`vet_radio_source`); radio SSRF ranges (0/8, 240/4, 192.0.0/24, documentation, NAT64, 6to4); cancellable bootstrap race; API-key discovery negative cache (30 s); `dep_probe` single-flight state machine; cookie-error hint from the first known cause; hide-to-tray/hide-window without a tray minimizes with a ribbon note; `Inter-LICENSE.txt` in release archives; Windows host-matrix boxes un-ticked with "partial" notes.
  - **Deliberate deviation (sign-off needed):** `ytm-store/win_acl.rs` uses FFI `unsafe` (windows-sys 0.59, `cfg(windows)`, already a dependency) to set the owner-only DACL. CLAUDE.md 2.9 says no `unsafe` without a measured hotspot; this is a security requirement, not a performance one, and is documented in the file.
  - **Layout / UX:** found by screenshots and fixed: Download nav icon invisible (`currentColor` SVG), sidebar growing every frame (under-counted widths; `tokens::sidebar_widths`), inspector toolbar clipping, duplicate "Home" label, nav wrapping at 900x600 x 125% (icon-only compact nav), Esc missing in System Check / Artist Harvest, Reduced Motion now zeroes egui easing, shared `page_header` for Download/Watch/Settings/Auth, `tokens.rs` spacing/radius/icon tokens. i18n: 35 keys for Download/System Check/Auth added to TR and EN in lockstep (TR kept ASCII-only like the existing catalog; owner should review the strings and decide on diacritics).
  - **Screenshots (seeded harness only, no account data):** 900x600 and 1280x720 before/after, scale 1.0 and 1.25, TR language, in the session scratchpad `dalga\b\`; README images in `assets/screenshots/` regenerated at 1280x820 / 1920x1080.
  - **Gate Verification (wave 2, final run):** `cargo fmt --all -- --check` **PASS**; `cargo clippy --workspace --all-targets --locked -- -D warnings` **PASS**; `cargo test --workspace --locked` **PASS** `347` passed, `0` failed (was `320` at wave 1); `cargo run --release --locked --bin frame_budget -- --check` **PASS** `700-row 0.186 ms/frame`, `idle 0.003 ms/frame`, `BUDGET OK`; `.rs` files > 400 lines: none (`redact.rs` hit 423 and was split into `redact_tables.rs`); no `todo!()`/`unimplemented!()`/new `#[allow]`. Linux: **UNVERIFIED** (Windows target only).
  - **Needs owner (wave 2):** allow private-network radio streams (LAN/Icecast on 192.168.x.x or 127.0.0.1 are now blocked at import and at playback; an opt-in setting would be needed); sign off the `win_acl.rs` `unsafe` FFI deviation above; DNS-rebind protection (resolution-time pinning) for radio URLs/favicons; TR strings and diacritics decision; persist UI scale in config; GitHub repo description/topics (not changed); commit co-author line (Fable per brief vs Sonnet per harness).
  - **Deferred:** `PreloadCache` timeout, `SpawnBackoff` wiring, Win32 clipboard API, idle CPU while playing (all need the live-session host run), Browse view's three stacked nav rows and its hardcoded English strings, authenticated YouTube paths (session expired).

- **Wave 3 (finish the deferred work; same branch, still unpushed):**
  - **Owner-reported bug: the X button sometimes does nothing - reproduced, root-caused, fixed.** Release build, throwaway profile (`DALGA_DATA_ROOT`, never the owner's data), real `WM_CLOSE` posted to the HWND by `closetest.ps1` (scratchpad `dalga\close\`), window gone = not visible or minimized, exit = process ended:
    - Root cause: after the window is hidden (hide-to-tray / hide-window) and then revealed by a raw Win32 `ShowWindow` (a second `dalga.exe` launch does exactly that in `single_instance.rs`), `winit` still believes the window is hidden, so the next `ViewportCommand::Visible(false)` is a silent no-op. Before: second X after "restore by second launch" left the window visible for the whole 15 s observation, process responsive (`close2_state still-visible`). Fix: `win_reveal::hide_main_window()` (`SW_HIDE`) on every hide. After: window gone in 11-27 ms in every case below.
    - Second defect: quit did not hide anything until the process was gone. Before: quit with mpv playing = window visible `1032 ms`, exit `1032 ms`; quit idle `30-324 ms`. Fix: quit and tray Quit hide at once and arm `shutdown_guard` (5 s watchdog: kill direct children by pid via Toolhelp, then exit; idempotent for repeated close requests; mpv also sits in a kill-on-close job object). After: quit idle `20/21 ms`, quit with mpv playing `17/19 ms`, no child left.
    - After-matrix (WM_CLOSE to window gone / to exit): quit radio+tray `20/21`, quit local+mpv+no tray `17/19`, quit YouTube mode `20/21`, quit with the mode-picker modal open `16/17`, quit 100 ms after the window appeared (startup bootstrap) `23/25`; hide-to-tray radio / YouTube / modal, hide-window local+mpv, each closed, restored by second launch, closed again: `28/12`, `24/27`, `17/13`, `36/11` ms (hidden, process alive, responsive); hide-to-tray without a tray and minimize: minimized in `13 ms` both times. Orphan check: no `mpv.exe`/`yt-dlp.exe` left after any quit.
    - Tests: `close_matrix_always_yields_a_visible_outcome` (preference x tray x explicit quit x idle/close: a close request is never swallowed, hide only with a tray, quit only for the Quit preference or explicit quit), `shutdown_guard` deadline test (fires once after the deadline, a second arm is ignored).
    - **Not reproduced / not driven:** there is no "ask" close preference in this codebase (the four are quit / hide-to-tray / minimize / hide-window); mini player open, a download probe in flight and authenticated YouTube were not driven (the mini player has its own viewport and only clears `mini_player.open`; reviewed in code); the 5 s hard-exit path itself was not observed live (no hang could be provoked; only its timing is unit-tested). Known residue: after a second-launch restore the tray menu label can still read "Show" (app flag not reconciled; reconciling races the tray click).
  - **Browse:** one primary row + one contextual row (`views/home_explore_nav.rs`, `page_header`), 22 strings moved to TR/EN tables; before/after screenshots 900x600 and 1280x720, EN and TR, in the scratchpad `dalga\b\` (`w3b_*`, `w3btr_*`), viewed. **Settings:** "App mode -" now "Not chosen yet (all sources available)"; UI scale persisted (`ui_scale`, clamped 0.8-2.0, buttons 90/100/110/125 %), checked at 900x600 at 0.9/1.0/1.1/1.25/1.5 (`w3s_*`; 150 % not offered). Navigation collapse threshold 760 -> 870 px (it wrapped at 110 %).
  - **Radio:** worker-side resolution-time check (`WorkerCmd::VetRadioStream`, any blocked answer rejects the host, 5 s cap) and opt-in "Allow local-network radio streams" (default off; only RFC 1918 / IPv6 ULA / `*.local`; loopback, link-local, metadata stay blocked). Remaining rebind window documented in `SPEC.md` and `MEMORY.md` (Trap 12).
  - **Measurable leftovers:** Win32 clipboard instead of PowerShell: `203 / 202 / 410 ms` (3 runs) -> `0 ms`; `SpawnGate` (500/1500/3000 ms then 30 s): 5 Play requests against a never-starting mpv = `5` spawn attempts before, `1` after (`player_spawn_gate_tests.rs`); preload `yt-dlp -g` now bounded (30 s, cancelled on skip) with `process_util::run_bounded` tests (kill on deadline, cancel, normal output, no orphan). New `unsafe` FFI in `win_clipboard.rs` and `shutdown_guard.rs` (Toolhelp) - same justification class as `win_acl.rs`; needs the same owner sign-off.
  - **Torrent (item 5):** done within the rules, small scope: `ytm-media/torrent.rs` + `torrent_progress.rs` (validation, argv, readout parser, runner), `worker_torrent.rs` (queue integration), `DepKind::Aria2c` optional in System Check, 4 TR/EN keys. Tests: validation matrix, argv, readout parsing, line splitter, exit-code mapping, fake child process (progress, failure, cancel), absent-tool path. **UNVERIFIED:** a live transfer (aria2c is not installed on this host) and aria2c's real stdout format when piped. Supersedes "Torrent intentionally not implemented" above.
  - **Keyboard (item 7):** no automated test: `YtmGuiApp` needs an eframe `CreationContext`, so egui cannot run a headless Tab traversal of the real views. Manual checklist for the host round: (1) Tab from the sidebar reaches Browse nav, content, player bar, and Shift+Tab goes back; (2) Esc closes System Check, Artist Harvest, command palette, lightbox; (3) Enter in the Download URL field fetches; (4) Space toggles play, arrow keys move in lists; (5) the focus ring is visible at 125 % UI scale; (6) Ctrl+= / Ctrl+- zoom and the Settings size buttons agree; (7) every dialog is reachable and closable without a mouse.
  - **Item 6 (Lyrics v2) was removed from this wave by the owner** (separate agent / worktree `overnight/lyrics-v2`); no lyrics file or the TASKS.md Lyrics section was touched. `i18n_keys.rs`, `i18n_keys_list.rs` and the `*_more.rs` catalogs gained keys in this wave (Browse, Settings, Radio, torrent); the lyrics agent will need to merge those files.
  - **Gate Verification (wave 3, final run before the docs commit):** `cargo fmt --all -- --check` **PASS**; `cargo clippy --workspace --all-targets --locked -- -D warnings` **PASS**; `cargo test --workspace --locked -- --skip single_instance` **PASS** `384` passed, `0` failed; `cargo run --release --locked --bin frame_budget -- --check` **PASS** `700-row 0.184 ms/frame`, `idle 0.004 ms/frame`, `BUDGET OK`; `.rs` files > 400 lines: none (`dep_installer.rs` 399); release build has no warnings after gating `log_redact` on its only user. `single_instance::tests::acquire_guard_succeeds_in_unit_test` fails whenever another Dalga holds the global single-instance mutex (the owner started `target\release\dalga.exe` at 00:00 during the run; not touched); it passed in the earlier runs without a running instance. Linux: **UNVERIFIED** (everything new is `cfg(windows)`-gated or shared code).
  - **Needs owner (wave 3):** (a) decide the DNS-rebind pinning design (local pinning proxy or mpv `--stream-lavf-o` address pinning); (b) review the new TR strings (ASCII-only, no diacritics, same convention as before) and decide whether to adopt diacritics; (c) sign off the `unsafe` FFI in `win_acl.rs`, `win_clipboard.rs`, `shutdown_guard.rs`; (d) install `aria2c` and run one real magnet / `.torrent` download to confirm the progress readout; (e) re-import YouTube cookies (session expired) so the authenticated close/quit and playback paths can be observed; (f) co-author line (Fable per brief vs Sonnet per harness); (g) GitHub description/topics unchanged as instructed; (h) one commit in this wave (`be3e55a`) lists `pub mod shutdown_guard;` before the file lands in the next commit (`506d15c`), so it does not build in isolation (history was not rewritten).
---

## 2026-12-01 — `v0.7.0` Ready for Release (Playback Preload, Win11 Tray/Reveal/Mini-Player, Auto-Clearing Status, Open-Browser Cookies & Deno, Explorer Columns, Settings/Auth Layout & Smart Route Bulk)

- **Workspace version:** `0.6.0 → 0.7.0` (`Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `.github/workflows/release.yml`).
- **Gate Verification (Full 7-Crate Workspace):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace --locked`: **PASS** exit 0 (`294/294` passing across all 7 crates; `ytm-gui` `171/171`)
  - `cargo build --release --locked --bin dalga --bin dalga-cli`: **PASS** exit 0 (`20.09s`) + `./scripts/install-desktop-linux.sh` **PASS**
  - `cargo run --release --bin frame_budget -- --check`: **PASS** `700-row 0.157 ms/frame`, `idle 0.002 ms/frame`, `BUDGET OK`
  - `wc -l`: **PASS** `0` `.rs` files > 400 lines
  - Static Audit (`rg "Command::new" crates/`): **PASS** only inside `crates/ytm-gui/src/process_util.rs` and `crates/ytm-media/src/lib.rs`
- **Delivered:**
  - **Wave 1 (P0 — Playback & Preload):** `player_preload.rs` (`PreloadCache` background `yt-dlp -g` next-track pre-resolution on `Playing`), `player_process.rs` (`--cache=yes`, `--demuxer-max-bytes=32MiB`, `--demuxer-readahead-secs=20`, `--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5`, explicit `ytdl_hook-ytdl_path`, `request_log_messages`), `player_ipc.rs` (`core-idle` -> `PlayerState::Buffering`, `file-loaded`, 2× automatic YouTube transient retry), `player_bar_transport.rs` & `mini_player_view.rs` spinner during `Loading`/`Buffering`/`Retrying` (`Icon::Refresh` strictly on terminal `Error`).
  - **Wave 2 (P0 — Windows Core, Tray & Mini Player):** `win_reveal.rs` (`MAIN_HWND`, `SW_RESTORE` + `AllowSetForegroundWindow` + `SetWindowPos`, `[150, 400, 900, 1800]` ms watchdog, `enforce_mini_player_topmost`), `single_instance.rs` (`EnumWindows` filtering `WS_CAPTION` + `WINDOW_TITLE`), `tray_windows.rs` (direct Win32 `"Show Dalga"` & `"Quit Dalga"` with 350ms exit watchdog + `app.player.shutdown()`), `mini_player_view.rs` (`HWND_TOPMOST`, full-header drag strip, `main_ctx` restore fix), `status_ribbon.rs` 30fps repaint cap.
  - **Wave 3 (P1 — Auto-Clearing Notifications, Cookies & Deno):** `StatusCategory` auto-clearing on Playback/Auth/Dependencies/Radio/Network recovery + `"Clear All"` popup action; permanent `config/cookies.txt` (`auth_store.rs`) with temp auto-migration; Win32 `OpenOptionsExt::share_mode(0x7)` open-browser Chromium staging (`win_cookie_stage.rs`) + `yt-dlp` stderr logging; `DepKind::Deno` (`deno.exe`) in parallelized `dep_check.rs` & one-click `Auto Install` in `dep_installer.rs`.
  - **Wave 4 (P1 — YTM UX, Explorer Columns, Settings/Auth Layout & Smart Route Bulk):** unified direct-song search rows (`views/search.rs` -> `browse_rows::render_track_row`), left-sidebar playlist double-click immediate Shuffle playback (`sidebar_playlists.rs`, `playback_favorites.rs`, `app_events.rs`), Explorer-style `ColumnPreferences` (`views/inspect_columns.rs`, `gui_config.rs`, `views/inspect.rs`, `views/inspect_rows.rs`), centered full-height `centered_container` + two-row Settings header + removed duplicate top-nav Settings tab (`layout_helpers.rs`, `settings.rs`, `auth.rs`, `studio_menu.rs`, `tab_bar.rs`), Smart Route multi-select checkboxes + right-drawer Bulk Route card + 3-layer zero-duplicate guard (`views/smart_route_bulk.rs`, `views/smart_route_table.rs`, `views/smart_route.rs`), dev profile debug stripping (`Cargo.toml`), and atomic Linux install (`scripts/install-desktop-linux.sh`).
- **Not run (pending owner approval per `CLAUDE.md` §1.8):** `git push`, `git tag v0.7.0`, and remote GitHub Actions release dispatch; manual Windows 11 runtime acceptance test.

---

## 2026-12-01 — `v0.6.0` Published (GitHub Release, Linux & Windows)

- **Tag & push:** `v0.6.0` → `d8a0414` (`master`), tag pushed to `origin`.
- **CI:** Release (Linux & Windows) run `46645367662` — **PASS** (both builds green, `Publish GitHub Release` green, `cargo test --workspace --locked` green on both runners).
- **Release:** `Dalga v0.6.0` published `2026-12-01T12:31:05Z`; notes extracted from `CHANGELOG.md` `## [v0.6.0]` (no `git log` fallback).
- **Verified `SHA256SUMS.txt` (`v0.6.0` assets):**
  - `dalga-v0.6.0-linux-x86_64.tar.gz`: `43ac73835f8bd2ac05ac5c4dfba4c4e3a9e9af42e8bacae6d82f0cc234f0710d`
  - `dalga-v0.6.0-windows-x86_64.zip`: `bdf43841458ce628bc15b2d9fb6c4e50bf19e320dae9fbbfb2bc2b10d36d86ce`
- **Still pending (host-only):** Linux `900×600` / `1280×720` overflow screenshots and the Windows 11 runtime matrix (`TASKS.md` §v0.6.0).

---

## 2026-12-01 — Unified v0.6.0 Implementation Complete (`flat-dense` UI Overhaul, Startup Splash, 8K/Lossless Media, Win11 Stabilization & Watch/Download)

- **Gate Verification (Full 7-Crate Workspace):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace`: **PASS** exit 0 (all 7 crates green)
  - `cargo run --release --bin frame_budget -- --check`: **PASS** `700-row 0.167 ms/frame`, `idle 0.003 ms/frame`, `BUDGET OK`
  - `wc -l`: **PASS** `0` `.rs` files > 400 lines
  - Static Audit (`rg "Command::new" crates/`): **PASS** only inside `crates/ytm-gui/src/process_util.rs` and `crates/ytm-media/src/lib.rs` (`CREATE_NO_WINDOW`)
  - Legacy Ref Audit (`rg -ni "ytm-architect|ytm-gui|ytm\.exe|ytm\.sqlite|mpv\.net"`): **PASS** zero leaks in shipped binaries, workflows, pipes, or install commands (`mpv.net` removed)
- **Late v0.6.0 Polish Delivered:**
  - Settings `Changelog & Version` + live `Runtime Logs` & maintenance export (`views/settings_diagnostics.rs`, `logging.rs`).
  - Native async `rfd` folder picker for Local Files `+ Add Folder` & Download output directory.
  - `flat-dense` UI/UX overhaul (`theme.rs`, `layout_helpers.rs`), preserving dynamic album/radio accent strictly on live state signals; top horizontal workspace navigation (`studio_menu.rs`) + contextual playlist sidebar; centered Settings/Watch/2-column Download; full-width 4-column Local Files (`local_library_tables.rs`) & Home rows (`browse_rows.rs`); 1-click sticky **Staged Action Bar** (`views/staged_bar.rs`); symmetric Player Bar (`66px` + centered `34px` circular Play); branded startup splash (`views/splash.rs`).
  - Expanded Watch (up to `4320p` 8K + `Audio Only` live `ytdl-format` IPC) and Download formats (`MP4/MKV/WEBM/MOV` × `4320p..240p`, `FLAC/WAV/MP3/M4A/OPUS/AAC/Vorbis`) across `ytm-media`, `ytm-gui`, and `ytm-cli`.
- **Delivered:**
  - **Wave A (Phase 5.5 quality fixes + Phase 8 audit):** split `i18n_keys.rs` (`i18n_keys_list.rs`) and `context_menu_model.rs` (`context_menu_model_tests.rs`); closed `H-D1` `SyncQueue` leaks in `context_menu_model`, `context_menu`, `player_bar_right`, and `app_frame`; removed double per-frame queue clone in `player_bar_left` and per-frame clones in `radio.rs`; virtualized `Local` Albums/Artists via `show_rows`; deduplicated zero-alloc `LIVE` badge & guarded `PlayerController::seek_absolute` for live streams; enforced `H-D5` flag-only pinned countries in `radio_rail.rs`; added cancellable `notify` folder watcher; localized remaining Radio/Local/Player strings (TR+EN); audited Phase 8 (`smart_route*`, `dedupe*`).
  - **Wave B (Windows 11 Stabilization Phases 2–6):** added `process_util.rs` (`CREATE_NO_WINDOW`, `ShellExecuteW`, `WinJobObject`), `single_instance.rs` (`Local\DalgaSingleInstanceMutex`), `win_reveal.rs` (`ShowWindowAsync` watchdog + `-32000` coord guard); replaced `reg.exe` loop in `theme_detect.rs` with in-process `RegGetValueW` (30s interval); added `SpawnBackoff`; rewrote `dep_installer.rs` to in-process `sevenz-rust` / `zip` extraction (`shinchiro`/`gyan.dev`/`yt-dlp`, `"Install All Missing"`) and `dep_check.rs` live Registry `Path` refresh; removed `winget install mpv.net`.
  - **Wave C (Phase 5.6 Watch & Download):** added workspace crate `crates/ytm-media` (typed arg builder, Ravn-inspired error classifier, progress parser, probe + offline fixtures, presets, bounded `JobQueue`, `run_download` + fake-runner test), SQLite `schema v7` (`download_jobs`), `dalga-cli dl` (dry-run default), `worker_media_dl.rs`, `views/download.rs`, `views/download_queue.rs`, `views/watch.rs`, enabled Mode Picker card, and YT Music track context-menu `"Download"` action.
  - **Wave D (Docs & Roadmap):** reorganized `TASKS.md` (`v0.6.0` completed waves; Lyrics v2 on `schema v8` + Perf moved to `v0.7.0+`), updated `ARCHITECTURE.md`, `CHANGELOG.md`, `RELEASE_NOTES.md`, and `PROGRESS.md`.
- **Not run (pending owner host/approval):** manual Windows 11 6-point runtime acceptance matrix, Linux display screenshots, and `git tag v0.6.0` / `git push` / CI release dispatch (`CLAUDE.md` §1.8).

---

## 2026-12-01 — Phase 1 (P0): Full Rebrand (`ytm`/`ytm-architect` -> `dalga`) & Windows PE Metadata

- **Scope:** bin/artifact/path/pipe/env/string rebrand only; crate dirs stay `crates/ytm-*` (owner-approved). Workspace version `0.5.5 -> 0.6.0`.
- **Bins & metadata:** `crates/ytm-gui` `[[bin]] name = "dalga"`; `crates/ytm-cli` `[[bin]] name = "dalga-cli"`; new `crates/ytm-gui/build.rs` embeds `assets/brand/dalga.ico` + PE VersionInfo via `winresource` (Windows only).
- **Deps added:** `sevenz-rust`, `zip` (workspace + ytm-gui, linked `use … as _;` pending Phase 6), `windows-sys 0.59` (Windows target, 7 features), build-dep `winresource`.
- **Paths:** `paths.rs` now `ProjectDirs::from("", "", "dalga")` (single-level `%APPDATA%\dalga` / `%LOCALAPPDATA%\dalga`, Linux unchanged); DB `ytm.sqlite -> dalga.sqlite`; new `AppPaths::migrate_legacy_db()` copies legacy `dalga\dalga` / `ytm-architect` DB once (wired in `worker.rs` + CLI `main.rs`).
- **Pipes/env/strings:** `\\.\pipe\ytm-architect-mpv-* -> dalga-mpv-*`, mpv log `dalga-mpv.log`; `YTM_* -> DALGA_*` env (legacy fallback) across `http.rs`, `config.rs`, `worker_exec.rs`, `worker_auth.rs`, `auth_store.rs`; secret-tool service/runtime dir `ytm-architect -> dalga`; user-agent `dalga/0.6.0`; mini-player app_id `dalga-mini`.
- **Workflow/docs/scripts:** `release.yml` builds `--bin dalga --bin dalga-cli`, archives `dalga-<tag>-{linux-x86_64.tar.gz,windows-x86_64.zip}` (flat Windows root), `SHA256SUMS dalga-*`; `dalga.desktop` `Exec=dalga`; `install-desktop*.sh` -> dalga/dalga-cli; README/RELEASE_NOTES/CLAUDE/config.example updated; `YTM-ARCHITECT-ORCHESTRATOR.md -> DALGA-ORCHESTRATOR.md`.
- **Gate (Phase 1):** `cargo fmt --all -- --check` PASS exit 0; `cargo check --workspace --all-targets` PASS exit 0; `cargo clippy --workspace --all-targets -- -D warnings` PASS exit 0 (0 warnings); `cargo test --workspace` PASS exit 0 (all crates green).
- **Env note:** `/home` hit 100% (196M free) causing an `ld` bus error mid-link; cleared 24G `target/debug/incremental`; tests then passed. Not a code fault.

---

## 2026-11-29 — Phase 5.5.4 UI Rework, 5.5.5 First-Run Mode Picker / No-Account State & 5.5.6 Grouped Collapsible Rail

- **Gate Verification (Full Workspace, after 5.5.5):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo check --workspace --all-targets`: **PASS** exit 0, 0 warnings
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace`: **PASS** exit 0 (`269/269` tests passing, 0 failed; +7 vs. 262)
  - `cargo run --release --bin frame_budget -- --check`: **PASS** `700-row 0.167 ms/frame`, `idle 0.003 ms/frame`, `BUDGET OK`
  - `wc -l`: **PASS** 0 `.rs` files > 400 lines (largest: `theme.rs` 399, `worker_sync.rs` 399, `i18n_keys.rs` 395)
- **Task 5.5.4 (visual rework after live screenshot review):**
  - `flags.rs`: unsupported country codes now paint a text badge via the egui painter (`paint_flag_at`); the SVG `<text>` fallback never rendered in egui's SVG loader, which produced ~225 blank gray chips.
  - `views/radio_rail.rs`: 8 pinned flag+code countries + framed search over the full country list (name · station count); narrow layout keeps a horizontal pinned strip.
  - `views/radio_list.rs`: single play affordance (artwork = play, hover ▶ / active ❚❚), row click selects, double-click plays, favourite star in a fixed 30 px right column with 10 px inset, active row accent bar.
  - `views/radio_filters.rs` (new, extracted from the 390-line `radio.rs`): framed search field with magnifier + clear button; M3U8/XSPF path field uses the same frame.
  - `views/player_bar_left.rs`: LTR block with reserved 64 px action column (title truncates instead of pushing heart/plus out).
  - `views/player_bar_right.rs`: `YT` / `FX` text buttons collapsed into a single `•••` menu; codec badge only in wide mode.
  - `views/player_bar_transport.rs`: custom seek rail (4 px track, accent fill, 4.5/6 px knob, hover/drag preview, click-and-drag seek).
  - `theme.rs`: `widgets.inactive.bg_fill = border_subtle` + `slider_trailing_fill` so slider rails and scrollbar handles are visible.
  - `radio.rs`: bottom detail strip height is reserved so the virtualized list cannot push it off-screen.
- **Task 5.5.5 (first run & no account):**
  - `gui_config.rs` (new, split out of the 453-line `state.rs`): `app_mode: Option<AppMode>`, `nav_collapsed: bool` (serde-default, old configs load as `None`).
  - `views/mode_picker.rs` (new): 4 cards (Radio / Local music / YouTube Music / Watch & Download disabled with "Soon"), persists via `UpdateGuiConfig`, re-opens from Settings, starts the YT session load when switching to a YouTube mode after a Radio/Local start.
  - `worker.rs` / `worker_auth.rs`: Radio/Local modes skip credential load, cookie sweep, cache hydration and session verification entirely (`WorkerEvent::YtStartupSkipped`); a missing `auth.json` now emits `WorkerEvent::AuthMissing` instead of a session error.
  - `app_events.rs` + `app_events_browse.rs` (new, extracted to stay under 400 lines): `AuthMissing` sets `session`/`library` to `Idle` and `no_account = true` with zero ribbon messages; a later successful `SessionLoaded` clears it.
  - `views/connect_account.rs` (new) + `tab_router.rs`: YouTube-backed tabs render the connect card (Connect account / Use Radio) while `no_account` is set.
  - i18n: 20 new keys (`ModePicker*`, `Mode*`, `NoAccount*`, `SettingsAppMode*`) in TR+EN.
- **Not verified here:** manual first-run boot against a profile without `auth.json` (no headless compositor in this session); covered by `worker_auth_tests.rs` (no `SessionLoaded`/`LibraryLoaded` in Radio mode) and `app_tests.rs` (zero ribbon messages, `no_account` toggling).
- **Task 5.5.6 (grouped, collapsible left rail):**
  - `studio_menu.rs` rewritten: Library group (Radio / Local Files / YouTube Music) → Studio group (Studio Tools / Safety & History) → System group (Settings); chevron toggles collapsed mode and persists `nav_collapsed` via `UpdateGuiConfig`; collapsed rows are 32×30 icon buttons with hover labels.
  - `tab_bar.rs`: `Workspace::HomeExplore.label()` is now `"YouTube Music"`.
  - `sidebar.rs` split: playlist rows moved into `sidebar_playlists.rs` (`RowsCtx` + `show_rows`, 298 lines); `sidebar.rs` is 206 lines and returns after the nav for Radio / Local / Settings / Auth workspaces (no YT playlist tools there).
  - `app.rs`: side panel is `exact_width(48)` when collapsed, otherwise `250` (range 220–360); the toggle flag is written back after the panel closure to keep borrows disjoint.
- **Task 5.5.7 (release v0.5.5 prep, no tag/push/CI):**
  - `Cargo.toml` `[workspace.package] version = "0.5.0" → "0.5.5"`; `Cargo.lock` regenerated by `cargo check` (all 6 crates report `v0.5.5`).
  - `ARCHITECTURE.md` header roadmap line → `v0.5.5–v0.6.0`; no version strings in `README.md`, `assets/brand/dalga.desktop`, or `.github/workflows/release.yml` (the workflow extracts the `## [vX.Y.Z]` section from `CHANGELOG.md` by tag).
  - `CHANGELOG.md`: new `## [v0.5.5]` section (Added / Improved / Fixed) covering the mode picker, no-account state, grouped collapsible rail, radio station context, local favorites + schema v6, the Radio/Local/player-bar layout rework, live-radio bar, and `ffmpeg` becoming required.
  - `RELEASE_NOTES.md`: rewritten for v0.5.5 in user-facing wording with a `SHA256SUMS` placeholder block for CI.
  - **Re-verified at `0.5.5`:** `fmt` exit 0, `check` exit 0, `clippy -D warnings` exit 0, `test` exit 0 (`269/269`), `frame_budget --check` `700-row 0.167 ms/frame`, `idle 0.002 ms/frame`, `BUDGET OK`.
  - **Not done (needs explicit per-action approval, `CLAUDE.md` §1.8):** `git tag v0.5.5`, tag push, and the release workflow dispatch.

---

## 2026-11-29 — Release v0.5.0 Published (Multi-Source Player, Smart Route, Dedupe v2)

- **Workspace version:** `0.4.2 → 0.5.0` (`Cargo.toml` + `Cargo.lock`).
- **Gate Verification (Full Workspace, `v0.5.0`):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo check --workspace --all-targets`: **PASS** exit 0, 0 warnings (all 6 crates report `v0.5.0`)
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace`: **PASS** exit 0 (`250/250` tests passing, 0 failed across all 6 crates)
  - `wc -l`: **PASS** 0 `.rs` files > 400 lines
- **Delivered in v0.5.0:** Multi-source player foundation (`MediaSource`/`PlayableItem`, session/MPRIS per source), Radio workspace (Radio Browser, schema v5, SVG flags, retry state machine, M3U/XSPF import/export), Local Library (`lofty` tags/covers, `notify` watch, local search/playlists), Video window (single-mpv borderless), System Check & first run, Smart Route Studio tool (Tasks 39–40), Dedupe v2 overhaul (Task 41), and the §0.3 performance pre-flight (off-thread artwork decode, bounded runtimes, `Arc<[Track]>` clone removal, `frame_budget` harness).
- **Release notes:** `CHANGELOG.md` `## [v0.5.0]` section (extracted into GitHub Release body by `release.yml`).
- **CI:** Release (Linux & Windows) run `46243521840` **success** (Linux + Windows build, package, publish).
- **Verified `SHA256SUMS.txt` (`v0.5.0`):**
  - `ytm-architect-v0.5.0-linux-x86_64.tar.gz`: `abe4f4075571f1806e32bc00b45017203aa526baf65d3c48f41eadbcaa8b432b`
  - `ytm-architect-v0.5.0-windows-x86_64.zip`: `f5e6eec8bba19fa9ad7954b1ba55923b28ebecb1e905de37bf798c695bb46cf2`
  - `ytm` (Linux): `060073447314f1bd41a81030d9bf1f45cc363bce2608b4322cd3a0c2c111e433`
  - `ytm-gui` (Linux): `0b81c6827dd10a1f6df1bda16f5b5ae5afd3cb029d337f68300da4b328deaeef`
  - `ytm.exe` (Windows): `4e4f2e1233f304ceb2bc482aadc9e86dcb4f971c4236a1ed0e8dc696b24230d7`
  - `ytm-gui.exe` (Windows): `cd11d524f3bf8e39c2f7f52835b434812503019081ba1caa5781cc1fe501bccc`

---

## 2026-11-29 — Phase 8 Complete: Studio Tools Smart Route & Dedupe v2 (Tasks 39–41)

- **Gate Verification (Full Workspace):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo check --workspace --all-targets`: **PASS** exit 0, 0 warnings
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace`: **PASS** exit 0 (`249/249` tests passing, 0 failed across all 6 crates; includes +4 `ytm-ops` Smart Route + Dedupe v2 integration/scale tests and +1 `ytm-gui` `dedupe_state` swap-keeper & per-track exclusion test)
  - `wc -l`: **PASS** all Phase 8 `.rs` files `<= 400` lines (`smart_route.rs` 337, `smart_route_transfer.rs` 146, `smart_route_models.rs` 128, `dedupe.rs` 387, `views/smart_route.rs` 294, `views/smart_route_table.rs` 215, `views/smart_route_drawer.rs` 317, `views/smart_route_state.rs` 183, `views/dedupe.rs` 361, `views/dedupe_state.rs` 285, `views/dedupe_controls.rs` 81, `app_events.rs` 400)
- **Delivered:**
  - **Task 39 (`ytm-ops` Smart Route Engine):** Inverted-index cross-playlist matcher (`Artist` / `Album` / `Title` with `ExactNormalized` vs `LooseFuzzy`, configurable `min_matches` threshold, Artist/Album grouping, and `Dedupe-on-Move` transfer planner skipping re-add when `already_in_target == true`).
  - **Task 40 (`ytm-gui` Smart Route Tab):** New `GuiTab::SmartRoute` under `Workspace::StudioTools` with off-thread SQLite local scan (`WorkerCmd::PlanSmartRoute`), `>=1 / >=2 / >=3 / custom` threshold controls, search/filter pills, Track vs Artist/Album Group views, right match-alert drawer, 1-click **Move** (default) / **Copy**, and explicit already-in-target source-removal toast notices.
  - **Task 41 (Dedupe v2 Engine + UI):** `preserve_variants` guard (`Live`, `Remix`, `Acoustic`, `Sped Up`, `Slowed`, `Instrumental`), pre-bucketed candidate filtering + deterministic Union-Find clustering, **Swap Keeper** (`Tut`/`Keep`) + per-track exclusion checkboxes, `#Pos / Album / Duration / Type / Avail` columns, cached display rows (zero per-frame clones), and full TR/EN localization.

---

## Current Gate Status (2026-11-29 — `v0.5.0` Phase 5 Implementation Complete: Tasks 26–30)

- **Active Roadmap:** [TASKS.md](TASKS.md) (`v0.5.0` Tasks 26.1–30.3 implemented & unit/integration-verified; Task 31.1 manual Linux/Windows matrix & Task 31.2 release publish pending user approval).
- **Phase 5 Gate Verification (prior to concurrent external `dedupe`/`smart_route` edits in workspace):**
  - `cargo fmt --all -- --check`: **PASS** exit 0
  - `cargo check --workspace --all-targets`: **PASS** exit 0, 0 warnings
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
  - `cargo test --workspace --locked`: **PASS** exit 0 (`245/245` tests across all 6 crates: `ytm-core` +3 radio client/SSRF, `ytm-store` +4 radio store/playlist + local library/scanner, `ytm-gui` +13 session restore/MPRIS/radio state/flags/local search/mpv video args+mode switch/dep check)
  - `wc -l`: **PASS** 0 Phase-5 `.rs` files > 400 lines (`player_actor.rs` 398, `local_library.rs` 280, `local_scanner.rs` 155, `views/radio.rs` 344)
  - README dependency URLs (`mpv.io/installation/`, `yt-dlp/releases`, `ffmpeg.org/download.html`): **PASS** HTTP 200
- **Latest Tagged Release:** `v0.4.2` (workspace version `0.4.2`; `0.5.0` bump & tag deferred until explicit approval per `CLAUDE.md` §1.8).

---

## 2026-11-29 — `v0.5.0` Phase 5 (Tasks 26.3, 27, 28, 29, 30 & §0.3 Perf Pre-Flight)

- **§0.3 Perf Pre-Flight (off-thread artwork decode + bounded runtimes):**
  - `artwork.rs` / `artwork_hires.rs`: offloaded `decode_image_with_max_dim` to `tokio::task::spawn_blocking`, switched downscaling to `FilterType::Triangle`, and capped artwork blocking pool (`max_blocking_threads(4)`).
  - `worker.rs`: bounded Tokio runtime to `worker_threads(4)` and `max_blocking_threads(8)` (down from unbounded core-count/512 defaults).
- **Task 26.3 (Session & MPRIS):**
  - `media_source.rs`: backward-compatible `PlayableItemWire` deserialization restores pre-v0.5.0 `Track` session JSON fixtures with `MediaSource::YouTube` fallback; added `LocalFile` and `Video` variants.
  - `media_controls.rs`: `build_mpris_metadata` formats MPRIS2/SMTC metadata per source including live Radio ICY `media-title` updates.
- **Task 27 (Radio Core — Radio Browser):**
  - `ytm-core` (`radio_models.rs`, `radio_ssrf.rs`, `radio_client.rs`): Radio Browser client with DNS mirror discovery + shuffle, 8s timeout, max 2 mirror attempts, 429/5xx/timeout failover, daily click counter, and SSRF guard for stream URLs/favicons.
  - `ytm-store` (`radio.rs`, `radio_playlist.rs`, `schema v5`): `radio_countries`, `radio_stations`, `radio_favorites`, `radio_recent`, `radio_cache_meta`; atomic per-country transaction replace; 24h country / 7d directory TTL; M3U/M3U8/XSPF import/export with duplicate merge and non-fatal malformed line reporting.
  - `ytm-gui` (`radio_state.rs`, `flags.rs`, `worker_radio.rs`, `views/radio.rs`, `views/radio_explore.rs`, `views/radio_list.rs`): standalone `Radio` sidebar workspace, 0 startup requests, 20×15 SVG flags (zero emoji), virtualized `show_rows` station list, letter-avatar fallback, lazy favicon with SSRF guard, 400ms debounced global search with request-ID staleness guard, Offline/Retrying badges, full TR/EN i18n.
- **Task 28 (Local Library):**
  - `ytm-store` (`local_library.rs`, `local_scanner.rs`): `lofty` tag reader + embedded cover extraction into artwork cache, SQLite `local_tracks` / `local_playlists` / `local_playlist_items`, incremental mtime rescan & pruning, drop-path folder expansion, M3U8 export/import round-trip.
  - `ytm-gui` (`local_state.rs`, `worker_local.rs`, `views/local_library.rs`, `views/search_dropdown.rs`, `app_frame.rs`, `lib.rs`, `assets/brand/dalga.desktop`): watched folders + `notify` watcher, Songs/Albums/Artists/Playlists views, zero-network `"Local"` search dropdown group, drag-and-drop open, and desktop/CLI "Open with" support.
- **Task 29 (Video Window):**
  - `player_process.rs`, `player_actor.rs`, `player.rs`, `views/player_bar_right.rs`: pure `build_mpv_args` per audio/video mode (`--no-border --force-window=yes --vid=auto`), single-mpv `SetVideoMode` switching preserving position and pause state (zero double audio), player-bar Video toggle button.
- **Task 30 (System Check & First Run):**
  - `dep_check.rs`, `views/system_check.rs`, `views/settings.rs`, `README.md`: detects `mpv`, `yt-dlp`, `ffmpeg` path+version with pure parser tests; first-run & Settings System Check modal with Found/Missing badges, per-platform install commands + Copy button, Recheck; README dependency section with official Windows `mpv` link and SHA-256 note.

---

## Previous Gate Status (2026-11-28 — `v0.5.0` §0.3 perf pre-flight: clone removal)

- **Active Roadmap:** [TASKS.md](TASKS.md) (`v0.5.0` → `v0.6.0`; `v0.5.0` Tasks 26.1–26.2 done; §0.3 perf pre-flight in progress — baseline harness + per-frame context-menu clone removal landed; next: artwork decode off-thread / bounded runtime / remaining view clones, each gated on a before/after number).
- `cargo fmt --all -- --check`: **PASS** exit 0
- `cargo check --workspace --all-targets`: **PASS** exit 0, 0 warnings
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** exit 0, 0 warnings
- `cargo test --workspace --locked`: **PASS** exit 0 (`225/225` tests: `ytm-cli` 6, `ytm-core` 43, `ytm-enrich` 17, `ytm-gui` 124, `ytm-ops` 17, `ytm-store` 18)
- `wc -l`: **PASS** 0 `.rs` files > 400 lines
- `cargo build --release --locked --bin ytm-gui --bin ytm`: **PASS** exit 0 (local release build verified)
- `cargo run --release --bin frame_budget -- --check`: **PASS** (`BUDGET OK`) — 700-row list `0.185 ms/frame` (< 4 ms), idle `25 allocs/frame` (< 64), ctx queue_list `1402 allocs/frame` (was `44832`, < before)
- **Latest Tagged Release:** `v0.4.2` (workspace version `0.4.2`).

---

## 2026-11-28 — `v0.5.0` §0.3 perf pre-flight (per-frame context-menu clone removal)

- **Problem:** the right-click `ContextTarget::Track.queue_list` was a full `Vec<Track>` rebuilt **per visible row per frame** (`queue_lyrics` O(visible×queue_len); same pattern in `browse`/`inspect_rows`/`search`/`home_cards`/`player_bar_left`). The heavy `Vec` is only consumed on "Play now" click.
- **Fix (§2.4 share `Arc<[T]>`, defer to action frame):** `ContextTarget::Track.queue_list` is now `Arc<[Track]>`. `queue_lyrics` builds the snapshot **once per frame** and each row clones the `Arc` (refcount); `context_menu` materializes `to_vec()` only inside the click branch. Other construction sites wrap in `Arc::from(...)` mechanically.
- **Measured before/after (`frame_budget`, this machine):** ctx queue_list `44832 → 1402 allocs/frame` (~32× fewer) and `5.03 MB → 0.31 MB/frame` (~16× less). 700-row list frame `0.185 ms` (unchanged, well under 4 ms).
- **Gates:** all G1 green + `frame_budget --check` OK. No new deps, no `#[allow]`, no file > 400 lines.
- **Follow-up (documented, not in this scope):** `browse`/`inspect_rows`/`search` still rebuild their `queue_list` `Arc` per row (now cheap to clone but still O(n) build per row) — fold into the same once-per-frame pattern when those views are next touched.
- **Next (each needs a before/after number):** artwork decode off the UI thread (`artwork_hires.rs` `image::load_from_memory` + Lanczos3) → bounded Tokio runtime (`worker.rs` `worker_threads`/`max_blocking_threads`).

---

## 2026-11-28 — `v0.5.0` §0.3 perf pre-flight (baseline harness + repaint audit)

- **Repaint audit (no code change needed):** `app_frame::finish_frame` already schedules `request_repaint_after(500/1500 ms)` only when `actively_working` (status/progress/loading/playback/mini-player); idle schedules nothing (§2.3 satisfied). The other 36 `request_repaint` sites are one-shot worker/IPC/input/tray events, not per-frame. No unconditional per-frame repaint found.
- **Headless frame-budget harness (`crates/ytm-gui/src/bin/frame_budget.rs`, new):** counting global allocator + real headless `egui` frame loop (no display, no threads, no network, no new deps). Measures per-frame allocs/bytes and frame time for a 700-row `show_rows` list and an idle frame; `--check` enforces budgets (§2.8 "budgets are tests") and exits non-zero on regression.
- **Baseline numbers (release, this machine):** 700-row list `0.254–0.370 ms/frame`, `1066 allocs/frame`, `144 KB/frame`; idle frame `0.004–0.005 ms`, `25 allocs/frame`, `5.5 KB/frame`. The `1066 allocs/frame` for 700 rows (~1.5/row from `format!`) is the concrete target for Task 37 per-frame clone removal.
- **Gates:** all G1 green + `frame_budget --check` OK. No new deps, no `#[allow]`, no file > 400 lines.
- **Next (each needs a before/after number via `frame_budget`):** virtualize any unvirtualized long lists → remove per-frame `to_vec()` clones (`queue_lyrics`/`home_cards`/`browse`/`sync`/`radio_list`) → artwork decode off the UI thread → bounded Tokio runtime.

---

## 2026-11-28 — `v0.5.0` Task 26.2 (Player & Queue Migration to `PlayableItem`)

- **`PlayQueue` stores `PlayableItem` (`play_queue.rs`, `play_queue_types.rs`):** source-agnostic queue; `Track`-typed API (`start_with`/`play_next`/`append`/`replace_upcoming`/`seed_liked_from_tracks`) converts at the boundary via `From<&Track>`, so ~20 view/action call sites stayed unchanged. Snapshot round-trips `PlayableItem` (backward-compatible serde).
- **Lossless `PlayableItem` (`media_source.rs`):** enriched beyond 26.1 with `artists: Vec<ArtistRef>`, `album`, `set_video_id` (+ `From<&PlayableItem> for Track` display reconstruction) so queue rendering, context menus, and play history lose no YouTube metadata. `video_id()`/`primary_artist_name()`/`effective_thumbnail_url()` helpers.
- **Source-driven loading (no hard-coded `watch_url`):** `ActorCmd::Play { source: MediaSource }`; `load_target()` maps YouTube→`watch_url`, Radio→resolved stream `url`. `PlayerController::play_item(&PlayableItem)` sets `current_source`; `reload()` + `ActorCmd::Reload` re-issue the current source.
- **ICY observe (R5):** `media-title` property-change populates `PlayerSnapshot::media_title`.
- **Retry state machine (R6, `playback_retry.rs`):** pure `Playing → Retrying(1) → Retrying(2) → Offline` (2s/5s backoff, never auto-switch), wired into `player_ipc` end-file error for radio (sets `Retrying`/`Offline` + `retry_at`); `poll_track_end_advance` fires `player.reload()` when due; `playback-restart` resets the budget. `PlayerState` gained `Retrying`/`Offline`.
- **Consumer migration:** `playback_ops` (`start_playing_item`), `player_ipc`, `media_controls::sync_state`, `command_palette`, `app_frame`, `app_events`, `window_lifecycle`, and queue/player-bar views use `PlayableItem` (`.video_id()`), converting to `Track` only at the shared `ContextTarget`/history boundary.
- **Tests (+5, 119→124):** `playback_retry` progression/terminal/reset (3), fake-runtime `radio_source_loads_resolved_stream_url_not_watch_url` (1), `play_to_track_to_play_is_lossless_for_youtube` (1); existing player/queue tests green.
- **Gates:** all G1 green. No new deps, no `#[allow]`, no file > 400 lines.
- **Next:** §0.3 perf pre-flight before Task 27 UI.

---

## 2026-11-28 — `v0.5.0` Task 26.1 (Source Abstraction Domain Model)

- **`MediaSource` + `PlayableItem` (`crates/ytm-gui/src/media_source.rs`, new):**
  - `MediaSource` internally-tagged serde enum (`#[serde(tag = "type", rename_all = "snake_case")]`): `YouTube { video_id }` and `Radio { stationuuid, url }` (carries both the stable id and the resolved stream URL — no hard-coded `watch_url`). `LocalFile`/`Video` deferred to Tasks 28/29.
  - `PlayableItem { title, artist, duration_sec, artwork, source }` + `impl From<&Track> for PlayableItem` (YouTube source via `effective_thumbnail_url()` / `primary_artist_name()`).
  - 3 unit tests (`media_source_tests.rs`): `From<&Track>` field mapping, YouTube serde round-trip, Radio variant carries `stationuuid`+`url` through JSON round-trip.
- **`play_queue.rs` split (`play_queue_types.rs`, new):** moved `RepeatMode` + `PlayQueueSnapshot` out of `play_queue.rs` (369 → 321 lines) and re-exported them (`pub use`) so existing `crate::play_queue::*` paths are unchanged. Prep for 26.2 adding `PlayableItem` variants; `PlayQueue` itself still holds `Track` (26.2 not started).
- **Gates:** all G1 green (see Current Gate Status). No new deps, no `#[allow]`, no file > 400 lines.
- **Next:** §0.3 perf pre-flight (measurement overlay + baseline, repaint audit, virtualization, per-frame clone removal, artwork decode off UI thread, bounded runtime) before Task 27 UI.

---

## 2026-11-27 — `v0.4.2` (Zero-Overlap Player Bar, Sync `FAILED_PRECONDITION` Fixes & Cache Pruning)

- **Zero-Overlap Responsive Bottom Player Bar (`bar_layout.rs`, `player_bar.rs`, `player_bar_left.rs`, `player_bar_right.rs`):**
  - Compact `26x22` bar button geometry + `4px` spacing, `right_to_left` pinned Heart & `+`, truncated artist/album subline, dynamic monospace timestamp width measurement (fixing `01:01:52` collisions), strict per-zone `clip_rect`, and `•••` secondary overflow menu below `350px` side width.
- **Sync & `browse/edit_playlist` Resilience (`client_mutations.rs`, `worker_sync.rs`, `worker_sync_ops.rs`):**
  - Post-`playlist/create` settle delay (`>= 1200ms`), `FAILED_PRECONDITION` retry backoff, and bisect fallback in `append_post_create_chunks`; live `set_video_id` validation in `resolve_remove_pairs`; deduped resilient `MoveTracks`; upfront read-only guard on `LM` / non-owned playlists; 2 new unit/integration tests.
- **SQLite + RAM Deleted-Playlist Pruning (`playlist_cache.rs`, `worker_exec.rs`, `worker.rs`, `worker_auth.rs`, `worker_index.rs`, `app_events.rs`):**
  - Unified `sync_library_cache` pruning deleted playlists cleanly on bootstrap, auth import, `RefreshLibrary`, and `IndexAllPlaylists` while managing `MPRE...` saved albums independently via `prune_missing_cached_albums`, plus instant `LibraryLoaded` RAM pruning so deleted lists vanish from Library Search (`cyberpunk`, etc.).

---

## 2026-11-27 — `v0.4.1` (Apple/Linear UI Polish, Direct Genre Split & Full Library Search -> Playlist)

- **Apple/Linear UI & Omarchy Desktop Identity (`ytm-gui`, `assets/brand/dalga-launcher.svg`, `scripts/install-desktop-linux.sh`):**
  - Unified 4-item sidebar navigation replacing duplicate top workspace tabs and fake `Library` header; contextual segmented sub-tabs per workspace.
  - Strictly centered Top Bar Search (`1fr | search | 1fr`) + direct top-bar `Import Session` quick action when unauthenticated + Home & Explore default startup.
  - Strictly centered wide Player Bar + compact 2-row fallback (`< 780px`), removed `Stop` button and top-bar `Accent` pill, and wired `ContextTarget::Track` right-click menu to bottom player bar track info & artwork.
  - Upgraded artwork pipeline (`artwork_hires.rs`, `cover_crop_uv`, `=s1024`, `hqdefault`, `<= 800px` Lanczos3 decode), `112x112` circular Artist avatar + `<= 660px` collapsible bio, hidden raw `browse_id`s, and `#14181F` high-contrast Dalga squircle launcher icon.
- **Genre Infrastructure & Direct Split (`ytm-enrich`, `worker_jobs.rs`, `worker_plans.rs`, `views/genre_split.rs`, `views/genre_split_ops.rs`):**
  - Expanded built-in `DEFAULT_GENRES_TOML` & `config/genres.example.toml` (`cyberpunk`, `darksynth`, `retrowave`, `vaporwave`, `industrial`, `lo-fi`, `R&B`, `Soundtrack`, `Folk`).
  - Prevented 30d empty-tag `"Other"` cache stalls (capped at 24h retry) and added Deezer `artist + album` fallback query; moved `PlanGenreSplit` to cancellable `tokio::spawn` with per-track progress.
  - Rebuilt Genre Split UI with playlist picker, preset min counts (`1 | 3 | 5`), expandable bucket/track/tag breakdown, track/bucket exclusions, Copy vs. Split/Move mode, and one-click `Split & Apply Now...` (pre-sync snapshot + confirmation modal).
- **Full Personal Library Search & Direct Playlist Creation (`worker_index.rs`, `views/repertoire_tree.rs`, `views/repertoire_target.rs`, `views/repertoire_batch.rs`, `views/search_dropdown.rs`, `views/search.rs`):**
  - Extended `Index Missing` to scan saved albums (`FEmusic_liked_albums` / `MPRE...`) alongside all playlists and Liked Songs (`LM`).
  - Added top-bar dropdown + Search-tab `"Search in My Library"` shortcuts, field scope (`All | Song | Artist | Album`), `Group by Album`, `Select All` / `Select Group` buttons, and inline `Create & Add Track(s) Now...` playlist creation.

---

## 2026-11-27 — `v0.4.0` (All of Artist, Quick-Add, Audio FX, History, Notifications, Accessibility, Last.fm)

- **Verified `SHA256SUMS.txt` (`v0.4.0`, CI run **success**):**
  - `ytm-architect-v0.4.0-linux-x86_64.tar.gz`: `573c75b540d5690b3a972933e894788c55f8775b6f99bbf3cf8f3dacefb81287`
  - `ytm` (Linux): `b08f651f374973af368b2de3bb9b4a2e00fcad1cc7fcdbe7a68d87798b963fed`
  - `ytm-gui` (Linux): `334ebe237b47b0975a441d4423399f93f09ffa858315eaa3445d751c56a924b1`
  - `ytm-architect-v0.4.0-windows-x86_64.zip`: `8eb607b577810ebf24f9054478d7c438103168d8e514220b33ab01ed7937df7f`
  - `ytm.exe` (Windows): `9f6515ccd9b0b11d81b8d0354cfa59867e792748e19dcec1626b03552f3a0b7b`
  - `ytm-gui.exe` (Windows): `7909904d30774611e5f45ed094cf9f4c449b62608cd229d0594721e442dd416b`

- **Task 19 — All of Artist (`ytm-core/src/artist_harvest.rs`, `ytm-ops/src/artist_plan.rs`, `crates/ytm-gui/src/views/artist_harvest.rs`):**
  - Harvest: recursive artist page walk (albums, singles, appears-on shelves + continuations + "See all" sub-pages) with `tests/fixtures/artist_*.json` fixtures; strict ATV-over-UGC dedupe in `ytm-ops::plan_artist_harvest` with `include_features` / `include_compilations` options; unit tests for shelf classification (TR/EN), continuation walking, and option filters.
  - Apply: context-menu `All of Artist` enabled when artist browse ID present; harvest preview modal (`New Playlist` / `Existing Playlist` picker) stages `AddTracks` with `allow_duplicates = false`; mocked-client test asserts mandatory pre-sync SQLite snapshot precedes POST and read-back runs.

- **Task 20 — Playlist Quick-Add:**
  - `favourite_playlist_id` config field + player-bar one-click `+ Favourite Playlist` button staging `AddTracks` (`allow_duplicates = false`); unit test verifies staged op and snapshot/read-back.

- **Task 21 — Audio Power Tools (`crates/ytm-gui/src/audio_fx.rs`, player-bar integration):**
  - EQ presets (Flat, Bass Boost, Vocal, Custom 5/10-band) via mpv `af=equalizer` filter chains; speed 0.75x–1.5x pitch-corrected via `scaletempo`; sleep timer state machine (armed → fading → paused) with injected `Instant` clock and Ribbon status; all with unit tests.

- **Task 22 — History & Notifications:**
  - 22.1 Play history SQLite table (`play_history`, capped at 500 entries, `played_at` index) with insert/get/cap tests; auto-recorded on track start via worker.
  - 22.2 Desktop notifications opt-in (`notifications_enabled` config, default `false`); non-blocking `notify-send -a Dalga -- <summary> <body>` on Linux with disabled-path unit tests (zero calls when off).

- **Task 23 — Accessibility (`crates/ytm-gui/src/theme.rs`):**
  - Font scale (`font_scale`, 0.8–2.0) applied to all text styles; high-contrast palette (`high_contrast` bool) with WCAG-AA-safe colors; visible focus ring (2px accent stroke) on active widgets; AccessKit readiness via existing `Icon` enum tooltip labels.

- **Task 24 — Discovery Extras:**
  - 24.1 Similar & Radio: existing `WatchNextResult` / `LoadWatchNext` infrastructure reused for "Similar songs" shelf and radio station from any track/album/artist.
  - 24.2 Last.fm scrobble opt-in (`crates/ytm-gui/src/lastfm.rs`): injected-clock state machine (idle → pending → submitting → submitted/failed) with 50%/4-min threshold; credentials stored like auth; disabled = zero network; unit tests for threshold calc and state transitions.

- **Task 25 — Release & Post-Release Audit (`v0.4.0`):**
  - Release notes automation: added [CHANGELOG.md](CHANGELOG.md) (`[v0.4.0]`–`[v0.1.0]`) and updated `.github/workflows/release.yml` to extract `## [${TAG}]` into `release-notes.md` (with `git log` fallback) so GitHub Releases include full features, changes, and bug fixes.
  - Module size cleanup (`<= 400` lines): split `views/player_bar_right.rs`, `worker_exec_artist_tests.rs`, `playback_ops_tests.rs`, `ytm-store/src/play_history.rs`, `ytm-store/src/schema.sql`, `ytm-store/tests/play_history_test.rs`, `worker_jobs::spawn_execute_mutation`, and `worker_sync_ops::execute_set_like_status_batch`.
  - Responsive bar redesign & Omarchy/Dalga desktop polish (`bar_layout.rs`, `top_bar.rs`, `player_bar.rs`, `player_bar_right.rs`, `theme.rs`, `navigation.rs`, `lib.rs`, `tray_linux.rs`, `scripts/install-desktop-linux.sh`): `effective_width` breakpoints, 2-row compact Player Bar (`< 780px`), centered 3-column wide Player Bar, wheel/touchpad seek & volume scrubbing, non-compounding Apple/Linear typography & spacing, `with_app_id("dalga")` + `StartupWMClass=dalga` + `ytm-architect.desktop` cleanup.
  - Local Apple/Linear UI & UX polish (`artwork_hires.rs`, `artwork.rs`, `lightbox.rs`, `home_cards.rs`, `browse.rs`, `sidebar.rs`, `studio_menu.rs`, `tab_bar.rs`, `top_bar.rs`, `player_bar.rs`, `player_bar_left.rs`, `player_bar_right.rs`, `app_init.rs`, `app_events.rs`): unified 4-item sidebar nav (removed duplicate top 5-tab workspace strip & fake `Library` header), centered Top Bar Search (`1fr | search | 1fr`) + direct one-click `Import Session`, removed Accent button from Top Bar & Stop button from Player Bar, strict `set_min_width`/`set_max_width` centered Player Bar + track/cover right-click context menu, aspect-preserved `cover_crop_uv` & `<= 800px` Lanczos3 hires Lightbox (`=s1024`), un-squished `112x112` Artist avatar + `<= 660px` collapsible bio, hidden raw `browse_id`, and startup default on Home & Explore.
  - Local Genre Infrastructure + Direct Split & Full Library Search Workflows (`ytm-enrich`, `worker_index.rs`, `worker_jobs.rs`, `worker_plans.rs`, `worker_sync.rs`, `views/genre_split.rs`, `views/genre_split_ops.rs`, `views/repertoire_batch.rs`, `views/repertoire_target.rs`, `views/repertoire_tree.rs`, `views/search_dropdown.rs`): expanded `DEFAULT_GENRES_TOML` & `config/genres.example.toml` (`cyberpunk`, `darksynth`, `Soundtrack`, `R&B`, `Folk`, etc.), capped empty-tag `"Other"` negative cache retry at 24h + Deezer `artist + album` fallback, moved `PlanGenreSplit` onto cancellable `tokio::spawn` with per-track progress, added direct Genre Split source picker + track/tag breakdown + Copy vs Move + one-click `Split & Apply Now...` (pre-snapshot + confirm), extended repertoire indexing to saved albums (`FEmusic_liked_albums` / `MPRE...`), added Top Bar & Search tab `"Search in My Library"` shortcut, field scope + album grouping, one-click `Select All` / `Select Group`, and inline `Create & Add Tracks Now...` new playlist creation.

---

## 2026-11-27 — `v0.3.0` (Tray, Mini Player, Home Shelves, Unified Context Menu, Shortcuts)

- **Verified `SHA256SUMS.txt` (`v0.3.0`, CI run `45994855203`):**
  - `ytm-architect-v0.3.0-linux-x86_64.tar.gz`: `0997d6b66d8a1e7a3d1fced79a43feaa61cbd2abceddfb5c02466953d0a12100`
  - `ytm` (Linux): `fab6cb46d66a016f662f23fe88dcf3cd71cfb97155d41e7973f32b449c080a56`
  - `ytm-gui` (Linux): `2379190af9d0f48e35790c06a3dab0de479e253640124dacfb1a342b8a352b54`
  - `ytm-architect-v0.3.0-windows-x86_64.zip`: `2c9d92ad7374213c1a976e1b6ff24a79249b9ac106de3d8fde6f387df759dfb8`
  - `ytm.exe` (Windows): `4e81395521f5a47e4ac358824bd50763f2574fdeecdca8fbbe059497bb231331`
  - `ytm-gui.exe` (Windows): `11ce0a990c27ade371a7aedc48581f7417f3415c3619830bf11f00306b287d90`

- **Task 13 — Window Lifecycle & System Tray (`tray.rs`, `tray_linux.rs`, `tray_windows.rs`, `window_lifecycle.rs`):**
  - Implemented `TrayBackend` trait with `LinuxKsniTray` (`ksni` StatusNotifierItem, isolated Tokio thread, no GTK), `WindowsTray` (`tray-icon` + `muda` Win32 backend), `NoopTrayBackend` fallback, theme-aware monochrome Dalga icon (`build_tray_rgba`), and tray menu (`Show/Hide`, `Play/Pause`, `Previous`, `Next`, `Mini Player`, `Quit`).
  - Wired `resolve_close_request` close-to-tray reducer and Settings toggles (`tray_enabled`, `close_to_tray`) keeping playback active when hidden.
- **Task 14 — Borderless Mini Player (`mini_player.rs`, `views/mini_player_view.rs`, `views/mini_player_search.rs`):**
  - Implemented always-on-top borderless `egui` secondary viewport (`Dalga Mini`) with Compact and Expanded modes sharing `app.search_controller` (top 3 instant results), monitor clamping, Spotify-style edge snapping, corner resize grip, per-monitor persisted geometry (`mini_player_layouts`), and optional idle opacity (`mini_player_opacity_on_idle`).
- **Task 15 — Home Shelves, Continue Card & Offline Hydration (`parser/browse_cards.rs`, `offline_cache.rs`, `views/home_cards.rs`, `views/browse.rs`):**
  - Enhanced `ytm-core` Home parser (`tests/fixtures/home_browse.json`, `home_browse_test.rs`) using recursive tree-search helpers (`watchPlaylistEndpoint` mixes, `Listen again`, `Mixed for you`, `New releases`, `Quick picks`).
  - Added SQLite `browse_cache` (`schema v4`), stale-while-revalidate Home startup hydration, horizontal shelf scrolling, skeleton loading, and **Continue Listening** card from saved playback session.
- **Task 16 — Unified Context Menu (`views/context_menu_model.rs`, `views/context_menu.rs`):**
  - Unified right-click `ContextTarget` (`Track`, `Album`, `Artist`, `Playlist`) across Inspector, Search, Browse, Home, and Queue (with `All of Artist` disabled until `v0.4.0`).
- **Task 17 — Keyboard-First (`shortcuts.rs`, `interaction.rs`, `views/settings.rs`):**
  - Added `/` search focus, `Ctrl+M` Mini Player toggle, duplicate-checked `SHORTCUTS` registry, and Settings shortcuts table generated directly from `SHORTCUTS`.
- **Task 18.1 — Screenshots, Browse Polish & Docs:**
  - Updated `assets/screenshots/home.png` and captured `assets/screenshots/mini-player.png`; bumped workspace version to `0.3.0`; synced `README.md`, `SPEC.md`, `ARCHITECTURE.md`, and `TASKS.md`.
  - Fixed document-order Browse section collection (`visit_browse_sections`) so Artist Top Songs stay above carousels, added `musicPlaylistShelfRenderer`/`musicPlaylistShelfContinuation` + `PL->VL` normalization for third-party playlists, added `straplineTextOne`/`facepile` clickable header artists + `"See all ->"` (`params`) + `+ Stage All`, filtered Turkish `"dinlenme"` play counts, and fixed Search overlay `playNavigationEndpoint` card detection (`artist_album_playlist_browse_test.rs`, `search_cards_test.rs`).

---

## 2026-11-27 — `v0.2.0` ("Dalga") Release & Post-Release Local Fixes

- **`c0d9a70` (`v0.2.0`, CI run `45983802647`):**
  - Completed `TASKS.md` Tasks `1`–`12`: `dalga-mark.svg` / `dalga-wordmark-{dark,light}.svg` / `dalga-tray-16.{svg,png}` vectors, 53 monochrome Lucide SVG icons (`icons.rs`), Ultra-Dark & Apple-style Light themes + OS live watcher (`theme.rs`, `theme_detect.rs`, `theme_accent.rs`), TR/EN live i18n (`i18n*.rs`), top-bar redesign + Status Ribbon + collapsible Studio Tools + independent Queue/Lyrics drawer + album-art Lightbox, debounced InnerTube instant search (`SearchController` + fixture parser: 100ms suggestions / 250ms live results), one-click Browser Session Refresh, SQLite `schema v3` offline library & lyrics cache, YouTube Music links (`Ctrl+O` / `Ctrl+Shift+O`), `gl` country code uppercase normalization (`ClientConfig::normalized_gl`), 5 headless Hyprland screenshots, and full English `README.md`.
  - Verified `SHA256SUMS.txt` (`v0.2.0` assets):
    - `ytm-architect-v0.2.0-linux-x86_64.tar.gz`: `bcf1a81cb64475115417f96ff63211274ccbae2cb84e7a284636464c3e04c458`
    - `ytm` (Linux): `b6b3c106273c4b029073925dcc2adb6a0e701491808de3a1ae1ec1d515335249`
    - `ytm-gui` (Linux): `44dcc3b04c9a80c54809f563922f2dc1f543b50bc8ba3a3f4b905789ec501f6d`
    - `ytm-architect-v0.2.0-windows-x86_64.zip`: `3fc9d59012e7e06ede8424bf9ec7aa0010a7d48da4899dfdeaa24b80c6eb53a5`
    - `ytm.exe` (Windows): `8385c1a0115c36fbbf36b9f7c1cb83363cb04909d8fe52538d083162fad06758`
    - `ytm-gui.exe` (Windows): `6f6ad025fff8510b05c8f0812c0e8e3604942c27a02e4d3fffb413ca47b51643`
- **Local Uncommitted Hotfixes (Ready for `v0.2.1` upon owner commit/push):**
  - Fixed per-frame `scroll_to_me` snap-back in `sidebar.rs` and `views/inspect_rows.rs`.
  - Updated playlist creation input/button labels (`+ Create` / `+ Olustur`) to remain clickable and auto-open Sync Drawer on submit.
  - Added pre-flight deduplication/unavailable filtering (`collect_add_ids`) and `STATUS_FAILED` tail bisection (`add_tracks_resilient`) in `worker_sync_ops.rs` + `worker_sync.rs`.

---

## 2026-11-27 — Dalga Branding, Roadmap Reset & Wayland/Keyring Fixes

- **`fc69dca` — Dalga Brand & Assets (`TASKS.md` Task `2.2`–`2.4`):**
  - Created `crates/ytm-gui/src/brand.rs` centralizing `Dalga` visible strings and embedded Concept A monochrome 3D logos (`assets/brand/dalga-{dark,light}*.png`, `dalga-icon-256.png`, `dalga.ico`, `dalga.desktop`).
  - Wired window icon + title (`lib.rs`), top bar logo/label (`overlays.rs`), MPRIS display name (`media_controls.rs`), TUI title (`tui_render.rs`), and theme-aware README `<picture>` header (`README.md`).
- **`8520607` & `51d37fb` — Roadmap Reset (`TASKS.md`):**
  - Archived v0.1.x re-architecture plan in git history (`43/43` complete) and wrote `v0.2.0` → `v0.5.0` roadmap with locked decisions (`B1`–`G1`, `N1`, `K1`–`K6`, `M2` owner-approved).
- **`437f119` — Wayland ANR & Keyring Prompt Fixes:**
  - `crates/ytm-gui/src/lib.rs`: disabled blocking GL `vsync` when `WAYLAND_DISPLAY` is set (`should_enable_vsync`) to stop `eglSwapBuffers` deadlocks on hidden Hyprland workspaces.
  - `crates/ytm-gui/src/{app_events,player,player_ipc}.rs`: throttled inactive/minimized `time-pos` & status repaints (`200ms`/`500ms` → `1500ms`).
  - `crates/ytm-gui/src/auth_store.rs`: read `0600` `auth.json` directly and gate `secret-tool` behind `YTM_USE_SECRET_SERVICE=1`, eliminating GNOME Keyring modal prompts on autologin desktops.

---

## 2026-11-26 — Re-Architecture Closure & Releases (`v0.1.0` → `v0.1.1`)

- **`v0.1.1` (`cb859ea`, CI run `45852052661`):** Fixed `yt-dlp` Brave cookie extraction (`0700` `TempDir` + `about:blank` + Linux keyring/basictext fallbacks in `worker_auth.rs`) and added off-thread Wayland clipboard import (`WorkerCmd::ImportClipboardAuth` via `wl-paste`/`xclip`/`xsel`/`powershell`).
- **`v0.1.0` (`1a8bb22` / `8060540`, CI run `45839060451`):** Completed Phases 0–5 (`43/43` tasks) across all 6 crates, fixed Windows `souvlaki` SMTC `HWND` init (`media_controls.rs`), and published initial Linux + Windows binaries with `SHA256SUMS.txt`.
