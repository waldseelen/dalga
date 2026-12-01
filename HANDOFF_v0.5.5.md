# HANDOFF_v0.5.5.md — Worker Implementation Guide (Phase 5.5 + Phase 5.6)

Audience: a small/cheap worker model. Follow literally. Do NOT improvise architecture. If a step says "read X first", read it before editing. Owner-level decisions live in `TASKS.md` (H-D1…H-D10, W-D1…W-D8). This file only says **what to edit and how**.

All paths are relative to repo root. GUI crate = `crates/ytm-gui/src/` (written `gui/` below).

---

## 0. Rules (violating any = task failed)

1. Read `CLAUDE.md` fully first. Tier-A actions (edits are approved only after the owner says "başla"; **never** `git push`, tags, `gh workflow run`, `git rm`).
2. One task = one commit-sized change. After **every** task run, and paste real output of:
   ```bash
   cargo fmt --all -- --check
   cargo check --workspace --all-targets
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Cap output with `| tail -n 40`. Never claim a pass without running it.
3. No `.rs` file over 400 lines. Files near the limit: `gui/views/radio.rs` (343), `gui/views/player_bar.rs` (362), `gui/sidebar.rs` (396), `gui/play_queue.rs` (359), `gui/views/queue_lyrics.rs` (333). **Split first** (move a cohesive block to a new file + `mod`), run gates, then add code.
4. No `#[allow(...)]`, no `todo!()`, no `unwrap()` on user/IO data, no emoji or unicode icons in UI (icons = `crate::icons::Icon`, flags = SVG via `flags.rs`).
5. Every new UI string needs TR **and** EN: add a `Key` variant in `gui/i18n_keys.rs`, text in `gui/i18n_en.rs` and `gui/i18n_tr.rs`, use `tr(lang, Key::X)`.
6. UI thread never does I/O. Views read state and emit `WorkerCmd`; results return as `WorkerEvent` (`gui/worker_msgs.rs`). Never `.clone()` a collection every frame; clone only on a click frame. Never `ctx.request_repaint()` unless something visibly changed.
7. Surgical: touch only what the task lists. Don't reformat or "improve" other code. Update tests that your change legitimately breaks; never delete a test to make it green.
8. Existing patterns to copy (read before coding): radio favorites = `crates/ytm-store/src/radio.rs` + `gui/worker_radio.rs` (`RadioToggleFavorite`) + `gui/views/radio_list.rs`; modal = `gui/views/system_check.rs`.
9. Stop when the task's `verify:` passes. Report; do not start the next task unasked.

---

## STEP 0 — Prep (do first, own commit)

**0.1 ffmpeg becomes required (H-D8).**
- `gui/dep_check.rs` line ~33: `required()` currently `matches!(self, Self::Mpv | Self::YtDlp)` → change to `true` for all three (`const fn required(self) -> bool { true }` — clippy may want `_self`; keep the `match` form `matches!(self, Self::Mpv | Self::YtDlp | Self::Ffmpeg)` if clippy complains).
- Update the dep_check tests that assert ffmpeg is optional, and `gui/views/system_check.rs` text/badge ("Optional" → required styling). Update README dependency section ("ffmpeg required").
- verify: unit test `DepKind::ALL.iter().all(|k| k.required())`; gates.

---

## PHASE 5.5

### Task 5.5.1 — Source isolation + local favorites

**Why:** heart in the player bar (`gui/views/player_bar_left.rs` ~L105-121) calls `PlayAction::ToggleLike(Track::from(track))` for ANY item. For radio/local `video_id` is empty, so it stages a bogus YT op in `sync_queue`.

**A. `gui/media_source.rs`** — add in `impl MediaSource`:
```rust
/// `true` only for sources that belong to the signed-in YouTube Music account.
#[must_use]
pub const fn is_remote_account(&self) -> bool {
    matches!(self, Self::YouTube { .. })
}
```
Test in `media_source_tests.rs`: YouTube → true; Radio/LocalFile/Video → false.

**B. Hard guard** — `gui/playback_ops.rs`, first lines of `handle_toggle_like` (L356):
```rust
if track.video_id.is_empty() {
    return; // radio/local items must never touch the YT Music account or SyncQueue
}
```
Test in `playback_ops_tests.rs`: call with `Track` whose `video_id == ""` and an empty `SyncQueue`; assert `sync_queue.len() == 0` for both `StrictLock` and `QuickLike`, and that no `WorkerCmd` was sent (use an `mpsc::channel`, `try_recv().is_err()`).

**C. View guard** — `player_bar_left.rs`: wrap the `+` playlist menu and the heart button in `if track.source.is_remote_account() { ... } else { <local heart, see E> }`. Same in `gui/views/mini_player_view.rs` (~L276-295) and `gui/views/context_menu.rs` (ToggleLike action ~L101: only push it when the item is YouTube — read how `track` is typed there).

**D. Store — schema v6** (`crates/ytm-store`):
- New file `src/local_favorites.rs` (copy the structure of `radio.rs` favorites):
```rust
const LOCAL_FAVORITES_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS local_favorites (
    path TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL
);"#;
pub const MAX_LOCAL_FAVORITES: usize = 5000;
impl SqliteStore {
    pub fn toggle_local_favorite(&self, path: &str, now: i64) -> Result<bool, StoreError> { /* SELECT 1; DELETE or INSERT; trim to MAX by added_at DESC; return now_favorite */ }
    pub fn load_local_favorites(&self) -> Result<Vec<String>, StoreError> { /* ORDER BY added_at DESC LIMIT MAX */ }
}
```
  `now` is a parameter (injectable time, CODE.md §3.4).
- Register the module in `lib.rs`; create the table where `radio.rs` creates its tables (read how `migrate_radio` is called from `db.rs`); in `offline_cache.rs` change `LATEST_SCHEMA_VERSION` from `5` to `6`. Fix any existing test asserting version 5.
- Tests: toggle on/off round trip; cap enforced; opening a DB with `user_version = 5` ends at 6 without data loss (copy an existing migration test).

**E. Worker + state** (mirror `RadioToggleFavorite`):
- `gui/worker_msgs.rs`: `WorkerCmd::LocalToggleFavorite { path: String }`, `WorkerCmd::LocalLoadFavorites`, `WorkerEvent::LocalFavoritesLoaded(Vec<String>)`.
- `gui/worker_local.rs`: handle both (tokio::spawn, `store.toggle_local_favorite(&path, chrono::Utc::now().timestamp())`, then send `LocalFavoritesLoaded`).
- `gui/app.rs` + `app_init.rs`: field `favorite_ids: std::collections::HashSet<String>` holding `MediaSource::stable_id()` strings (`radio:{uuid}`, `file:{path}`). Rebuild it in `app_events` on `RadioFavoritesLoaded` (from `app.radio.favorites`: `format!("radio:{}", s.stationuuid)`) and on `LocalFavoritesLoaded` (`format!("file:{p}")`). Send `LocalLoadFavorites` together with `LocalLoadIndex` (in `GuiConfigLoaded`, app_events.rs ~L387).
- `PlayerBarOutcome` (player_bar.rs): add `pub toggle_local_favorite: Option<MediaSource>`. Heart draws filled color when `favorite_ids.contains(&track.source.stable_id())` (pass `&HashSet<String>` into the left-block fn).
- Dispatch in `playback_ops.rs` where `out.*` is handled:
  - `MediaSource::Radio{stationuuid,..}` → find the `RadioStation` in `app.radio.selected_station` (if uuid matches) else `app.radio.favorites` / `app.radio.recent`; send `WorkerCmd::RadioToggleFavorite(station)`.
  - `MediaSource::LocalFile{path}` → `WorkerCmd::LocalToggleFavorite{path}`.
- Local library view (`gui/views/local_library.rs`): add a heart column per row using the same set; add a "Favorites" sub-view (`LocalSubView::Favorites` in `local_state.rs`) filtering `tracks` where `favorite_ids.contains(&format!("file:{}", t.path))` (confirm the `LocalTrack.path` field name in `crates/ytm-store/src/local_library.rs`).

verify: tests above; manual: play a radio station → heart toggles radio favorite, `sync_queue` badge stays 0; restart → favorite persists.

---

### Task 5.5.2 — Live player bar (no fake duration, no flicker)

**Cause:** mpv sends a growing `duration` for streams (`gui/player_ipc.rs` ~L303), and `player_bar.rs` (~L313-356) draws a seek slider from it.

1. `gui/player.rs`: add `pub is_live: bool` to `PlayerSnapshot` (+ `false` in `Default`). In `play_item` (L~150): `snap.is_live = matches!(item.source, MediaSource::Radio { .. });` and keep `snap.duration_sec = 0.0` for live. Import `MediaSource` if needed.
2. `gui/player_ipc.rs` `"duration"` arm: add `if snap.is_live { return false; }` before assigning (the fn returns "should repaint"). Add a test in `player_ipc_tests.rs` following the existing property-change tests: live snapshot + `duration=35.0` ⇒ `duration_sec` stays `0.0`.
3. `gui/views/player_bar.rs` progress row: at the top of the `ui.horizontal(|ui| { ... })` block add
```rust
if snap.is_live {
    let w = ui.fonts(|f| f.layout_no_wrap("00:00:00".into(), egui::TextStyle::Monospace.resolve(ui.style()), ui.visuals().text_color()).size().x);
    ui.allocate_ui_with_layout(egui::vec2(w, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.monospace(format_elapsed_hms(snap.position_sec));
    });
    ui.label(egui::RichText::new("LIVE").small().strong().color(egui::Color32::from_rgb(34, 197, 94)));
    return;
}
```
   (`format_elapsed_hms` = tiny pure fn `h:mm:ss` placed in `inspect_helpers.rs` next to `format_duration`, with a unit test.) The fixed `w` prevents width jitter. Do the same in `gui/views/mini_player_view.rs` progress area. Also hide the scroll-seek (`scroll_seek_target`) when live.
4. verify: test that live never yields `seek_to`; manual: radio playing → no slider, no changing layout, `LIVE` badge; YouTube track → unchanged.

---

### Task 5.5.3 — Radio next/prev inside the station list

**Today:** `play_radio_station` (`gui/views/radio.rs` L337) does `play_queue.start_with_items(vec![item],0,1)` → queue has 1 item → next/prev do nothing.

1. New file `gui/radio_context.rs` (add `mod radio_context;` in `lib.rs`):
```rust
use std::sync::Arc;
use ytm_core::RadioStation;

/// The station list a user is browsing; next/prev walk it (H-D4).
#[derive(Debug, Clone)]
pub struct StationContext { stations: Arc<[RadioStation]>, idx: usize }

impl StationContext {
    #[must_use]
    pub fn new(stations: Arc<[RadioStation]>, start_uuid: &str) -> Option<Self> {
        let idx = stations.iter().position(|s| s.stationuuid == start_uuid)?;
        Some(Self { stations, idx })
    }
    pub fn step(&mut self, forward: bool) -> Option<&RadioStation> {
        let n = self.stations.len();
        if n == 0 { return None; }
        self.idx = if forward { (self.idx + 1) % n } else { (self.idx + n - 1) % n };
        self.stations.get(self.idx)
    }
}
```
   Unit tests: wrap forward at end, wrap backward at start, unknown uuid → `None`, single item stays.
2. `gui/app.rs` + `app_init.rs`: field `radio_ctx: Option<StationContext>` = `None`.
3. Build the context on the click frame. Find where `RadioListAction::Play` is handled in `views/radio.rs`. The list passed to `show_station_rows` is `&[&RadioStation]` (filtered view). On Play: `let list: Arc<[RadioStation]> = visible.iter().map(|s| (*s).clone()).collect::<Vec<_>>().into();` then `app.radio_ctx = StationContext::new(list, &station.stationuuid);` then call existing `play_radio_station`. Favorites/Recent/Search lists: same. Cap list at 500 (R7).
4. `gui/playback_ops.rs`: add helper
```rust
/// Returns `true` if a radio station step was handled (caller then skips the PlayQueue).
fn step_radio(app: &mut YtmGuiApp, forward: bool) -> bool {
    let is_radio = matches!(app.player.snapshot().current_source, Some(MediaSource::Radio { .. }));
    if !is_radio { return false; }
    let Some(station) = app.radio_ctx.as_mut().and_then(|c| c.step(forward)).cloned() else { return false; };
    crate::views::radio::play_radio_station(station, app); // make it pub(crate)
    true
}
```
   Use it in 3 places before touching `play_queue`: `out.previous` / `out.next` (L239-250) and `MediaKeyEvent::Next/Previous` (L326-335). E.g. `if out.next && !step_radio(app, true) { /* existing advance code */ }`.
5. In `start_playing_item`: if `!matches!(item.source, MediaSource::Radio{..})` then `app.radio_ctx = None;` (stale context never leaks to YouTube playback). Note `play_radio_station` sets ctx before calling it, so set ctx **after** `start_playing_item` runs or make the clearing conditional — simplest: clear in `start_playing_item` only for non-radio, as above.
6. verify: unit tests above + manual: open Turkey → play station → next/prev moves through the visible list, wraps; Offline station does NOT auto-skip; YouTube track afterwards uses normal queue.

---

### Task 5.5.4 — Radio & Local layout (viewport use)

**Split first:** move `QUICK_COUNTRIES` + the country row from `views/radio.rs` into new `views/radio_rail.rs`; move player-bar transport row into `views/player_bar_transport.rs` if you need space.

**Flags only.** Add to `gui/flags.rs`:
```rust
/// Clickable flag button; `name` shown as tooltip only. Returns the response.
pub fn flag_button(ui: &mut egui::Ui, code: &str, name: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), egui::Sense::click());
    if selected || resp.hovered() {
        ui.painter().rect_stroke(rect, 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    let flag_rect = egui::Rect::from_center_size(rect.center(), Vec2::new(20.0, 15.0));
    // draw the same Image as paint_country_flag but at flag_rect:
    egui::Image::from_bytes(format!("bytes://dalga-flag-{}.svg", code.trim().to_ascii_uppercase()), flag_svg_bytes(&code.trim().to_ascii_uppercase()))
        .fit_to_exact_size(Vec2::new(20.0, 15.0)).corner_radius(2.0).paint_at(ui, flag_rect);
    resp.on_hover_text(name)
}
```
(egui 0.31: verify `rect_stroke` signature with `cargo check`; adjust `StrokeKind` if the compiler says so.)

**Radio screen** (`views/radio.rs`) becomes two panes using `egui_extras::StripBuilder`:
```rust
StripBuilder::new(ui).size(Size::exact(176.0)).size(Size::remainder()).horizontal(|mut strip| {
    strip.cell(|ui| show_rail(ui, app));      // left: tag chips + all-country flag grid (ScrollArea::vertical, horizontal_wrapped of flag_button)
    strip.cell(|ui| show_main(ui, app, ...)); // right: search bar, sub-view tabs, virtualized station list, detail strip
});
```
- Rail country list: **remove `take(60)`**, show all countries; borrow, never clone. Pattern (avoids borrow clash):
```rust
let mut picked: Option<String> = None;
if let AsyncState::Ready(cs) = &app.radio.countries {
    ui.horizontal_wrapped(|ui| for c in cs.iter() {
        if flag_button(ui, &c.code, &format!("{} · {}", c.name, c.station_count), app.radio.selected_country == c.code).clicked() { picked = Some(c.code.clone()); }
    });
}
if let Some(code) = picked { app.radio.sub_view = RadioSubView::Country; select_country(app, &code, false); }
```
- Same for tag chips (`small_button(&tag.name)` only, count in tooltip), `take(24)` → keep, borrow not clone.
- Quick-countries row in `radio.rs` L210-218: replace `selectable_label(active, code)` with `flag_button`. No "TR" text anywhere.
- Station list is already virtualized (`show_rows`, `radio_list.rs`). Make rows denser: `ROW_HEIGHT` 44 → 40; right pane takes full remaining width; detail strip stays at bottom via `egui::TopBottomPanel::bottom` inside the pane or `ui.with_layout(bottom_up)`.
- Responsive: if `ui.available_width() < 700.0` collapse the rail into a top flag strip (single `horizontal_wrapped`, `ScrollArea::horizontal`).

**Local** (`views/local_library.rs`): same two-pane (left 176 px: Songs/Albums/Artists/Playlists/Favorites selector + folders; right: virtualized list, fixed row height 36, heart column). Albums/Artists render as grids of cards ≥ 3 per row at 1280 px.

verify: no "TR"/count text on flag buttons; `cargo test` frame-budget tests still pass; manual at 900×600 and 1280×720: no horizontal scrollbar, list fills width; i18n TR/EN for new labels.

---

### Task 5.5.5 — First-run mode picker + no-account state

1. `gui/state.rs` `GuiAppConfig` (L~290-326) add:
```rust
#[serde(default)]
pub app_mode: Option<AppMode>,
#[serde(default)]
pub nav_collapsed: bool,
```
   and in `Default` → `app_mode: None, nav_collapsed: false`. Define in `state.rs` (or new `app_mode.rs`):
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppMode { Radio, LocalMusic, YouTubeMusic, WatchDownload }
```
   Serde-default keeps old configs loading (add a test that parses a config JSON without the field).
2. `gui/app.rs`: `pub(crate) mode_picker_open: bool`. In `GuiConfigLoaded` (app_events.rs ~L381): `if cfg.app_mode.is_none() { app.mode_picker_open = true; }` (system-check modal then should show AFTER mode picker: only set `system_check_open` when `app_mode.is_some()`; otherwise open it after the pick).
3. New `gui/views/mode_picker.rs` (copy the modal frame from `system_check.rs`), 4 cards: Radio, Local music, YouTube Music, Watch & Download (disabled, label "Coming next", until Phase 5.6). On pick: set `gui_config.app_mode`, set `active_tab` (`Radio`→`GuiTab::Radio`, `LocalMusic`→`GuiTab::LocalLibrary`, `YouTubeMusic`→`GuiTab::Browse`), persist config the same way `system_check.rs` L79-85 does, close modal. Register in `views/mod.rs`; call from `app_frame.rs` next to `system_check::show_modal` (L258). Also a Settings row "App mode" (re-open picker).
4. **No-account state (zero red errors):** find where startup session/library verification runs and where failures reach `StatusBus`/ribbon (`grep -n "Verifying InnerTube\|SessionVerified\|AuthMissing\|ribbon" gui/*.rs`). Required behavior, implement at the *event handler* level:
   - If auth is missing (no `auth.json` / "not authenticated" error kind from `auth_store`), set `app.session = AsyncState::Idle` and `app.library = AsyncState::Idle`, **do not** push a ribbon error, set `app.no_account = true`.
   - `GuiTab::Browse/Search/Inspector/Dedupe/SmartRoute/Sort/SetOps/Health/GenreSplit/Snapshots/Sync` when `no_account`: render a `views/connect_account.rs` empty-state card (title, one sentence, button "Connect account" → `app.active_tab = GuiTab::Auth`, button "Use Radio" → `GuiTab::Radio`). Route this in `tab_router.rs` before dispatching those tabs.
   - When user later imports auth successfully (`WorkerEvent` for auth import success), set `no_account=false` and trigger the existing session/library load.
   - Honor `AppMode`: if `app_mode` is `Radio`/`LocalMusic`, do not fire YT startup commands at all (skip in the init path that sends the first session/library `WorkerCmd`).
5. verify: test (pure): config JSON missing `app_mode` loads as `None`; handler test: auth-missing event leaves `status_bus` with zero errors and `no_account == true`; manual: delete `auth.json` (use a temp `XDG_CONFIG_HOME`/ProjectDirs override or rename the file) → app opens to picker, no red text, no network.

---

### Task 5.5.6 — Grouped, collapsible left rail

Files: `gui/studio_menu.rs` (`show_primary_sidebar_nav`), `gui/tab_bar.rs` (`Workspace`), `gui/sidebar.rs` (**split first**: move the playlist list block into `sidebar_playlists.rs`).

1. `Workspace::label()`: `HomeExplore` → `"YouTube Music"`. Reorder nav items: **Library** group = Radio, Local Files, YouTube Music; **Studio** group = Studio Tools, Safety & History; **System** = Settings. Slots for Watch / Download are added in Phase 5.6 (leave a commented-free placeholder: do nothing now).
2. `show_primary_sidebar_nav`: add param `collapsed: &mut bool`. Group header = `ui.small(tr(lang, Key::NavLibrary))` etc. When `*collapsed`: icons only (`paint_icon` + `allocate_response` click + `on_hover_text(label)`), sidebar width 48 px; a chevron button at top toggles it and persists `gui_config.nav_collapsed` (use the same config-save path as other settings).
3. `sidebar.rs::show`: after the nav, `if !matches!(workspace_of(*active_tab), Workspace::HomeExplore | Workspace::LibraryPlaylist | Workspace::StudioTools | Workspace::SafetyHistory) { return; }` so radio/local pages don't show YT playlists/search/"Index All". Find the sidebar panel width where `show` is called (`app_frame.rs`) and use 48 vs current width from `nav_collapsed`.
4. New keys: `NavLibrary`, `NavStudio`, `NavSystem`, `NavCollapse`, `NavExpand` (TR+EN).
5. verify: manual both languages; keyboard focus on nav items; at 900×600 collapsed rail leaves room; tests: `workspace_of` mapping unchanged (existing tests), `Workspace::ALL` order test updated.

---

### Task 5.5.7 — Release v0.5.5 prep

1. Version bump: `Cargo.toml` `[workspace.package] version = "0.5.5"` (all crates use `version.workspace = true`). Run `cargo check --workspace` so `Cargo.lock` updates.
2. `grep -rn "0\.5\.0" --include=*.md --include=*.toml --include=*.yml --include=*.rs --include=*.desktop . | grep -v "target/\|src/temp"` and update **only** current-version mentions (README download names, ARCHITECTURE/CLAUDE header text if it states the current version, packaging/installer strings, `.github/workflows/release.yml`). Do **not** rewrite history in `CHANGELOG.md`/`PROGRESS.md` entries.
3. `CHANGELOG.md`: new `## [0.5.5]` section listing every item: source isolation (likes never reach YT Music), local favorites + schema v6, live radio bar (no fake duration/flicker), radio next/prev in list, flag-only country selector, two-pane radio/local layouts, first-run mode picker, no-account state, grouped collapsible left rail, ffmpeg now a required dependency. `RELEASE_NOTES.md`: same, user-facing wording, plus checksums line placeholder filled by CI. `PROGRESS.md`: gate outputs + dates (only place for dates).
4. Tick the `TASKS.md` boxes you completed (only after verify passed).
5. Do NOT tag/push/trigger CI. Stop and ask the owner for per-action approval (`CLAUDE.md` §1.8).

---

## PHASE 5.6 — Watch & Download (start only after v0.5.5 is accepted)

Reference code (owner's own project, reuse allowed, **port to Rust, never call Python**): `src/temp/ravn/ravn_app/core/`: `runners/ytdlp.py` (command build, error table), `downloader.py` (formats, archive, flat playlist), `task_manager.py` (queue/state), `download_naming.py` (output template). Do not port: converter, audio_normalizer, mixers, torrent, aria2, plugin_system, subtitle_manager, Python/Vue UI.

### Task 5.6.1 — New crate `crates/ytm-media`

`Cargo.toml` (workspace member + `members` entry in root; deps only: `serde`, `serde_json`, `thiserror`, `tokio`, `tracing` — all already workspace deps; `tempfile` dev):
```
crates/ytm-media/src/{lib.rs,error.rs,probe.rs,args.rs,progress.rs,formats.rs,queue.rs,runner.rs}
```
**error.rs** — structured errors with a `code` (CODE.md §3.3):
```rust
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("yt-dlp not found")] YtDlpMissing,
    #[error("ffmpeg not found")] FfmpegMissing,
    #[error("{code}: {message}")] Extract { code: &'static str, message: String },
    #[error("io: {0}")] Io(#[from] std::io::Error),
    #[error("parse: {0}")] Parse(String),
    #[error("cancelled")] Cancelled,
}
/// Map yt-dlp stderr to (code, user message). Port of Ravn `_parse_error` patterns.
pub fn classify_stderr(stderr: &str) -> (&'static str, String) { /* contains("Video unavailable") => ("unavailable", ..), "Private video" => ("private", ..), "Sign in to confirm your age" => ("age", ..), "Unsupported URL" => ("unsupported_url", ..), "No video formats" => ("no_formats", ..), _ => ("unknown", last non-empty stderr line) */ }
```
**args.rs** — typed builder, no shell string; returns `Vec<String>`:
```rust
pub enum Container { Mp4, Webm, Mkv }
pub enum AudioFormat { Mp3, M4a, Opus }
pub enum Preset { Video { max_height: Option<u32>, container: Container }, Audio(AudioFormat) }
pub struct DownloadSpec { pub url: String, pub out_dir: PathBuf, pub preset: Preset, pub embed_metadata: bool, pub archive: Option<PathBuf>, pub no_playlist: bool }

pub fn build_download_args(spec: &DownloadSpec, ffmpeg: &Path) -> Vec<String> {
    let mut a = vec!["--no-warnings".into(), "--newline".into(),
        "--progress-template".into(), "download:DALGA_PROGRESS %(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),
        "--ffmpeg-location".into(), ffmpeg.display().to_string(),
        "-o".into(), format!("{}/%(title).150B [%(id)s].%(ext)s", spec.out_dir.display())];
    match &spec.preset {
        Preset::Video { max_height, container } => { /* -f "bv*[height<=H]+ba/b[height<=H]"  and  --merge-output-format mp4|webm|mkv */ }
        Preset::Audio(f) => { /* -x --audio-format mp3|m4a|opus  -f bestaudio/best */ }
    }
    if spec.embed_metadata { a.push("--embed-metadata".into()); a.push("--embed-thumbnail".into()); } // mp3/m4a only; skip thumbnail for opus/webm
    if let Some(p) = &spec.archive { a.push("--download-archive".into()); a.push(p.display().to_string()); }
    if spec.no_playlist { a.push("--no-playlist".into()); }
    a.push("--".into()); a.push(spec.url.clone()); // `--` stops URL being parsed as a flag
    a
}
```
Tests: golden `Vec<String>` per preset; URL starting with `-` stays after `--`.
**progress.rs** — pure parser for the template line above:
```rust
pub struct Progress { pub status: String, pub downloaded: u64, pub total: Option<u64>, pub speed_bps: Option<f64>, pub eta_sec: Option<u64> }
pub fn parse_progress_line(line: &str) -> Option<Progress> { /* strip "DALGA_PROGRESS ", split('|'), "NA" => None, total = total_bytes.or(total_bytes_estimate) */ }
pub fn percent(p: &Progress) -> Option<f32>
```
Tests: normal line, `NA` fields, garbage → `None`, `total=0` → `None` percent.
**probe.rs** — `async fn probe(yt_dlp:&Path, url:&str) -> Result<ProbeInfo, MediaError>` running `yt-dlp --dump-single-json --no-warnings --flat-playlist -- <url>`; `ProbeInfo { title, uploader, duration, thumbnail, is_playlist, entries: Vec<Entry{id,title,url,duration}>, heights: Vec<u32> }` parsed with `serde_json::Value` using `.get()` chains (no index chains; fixtures in `crates/ytm-media/tests/fixtures/*.json` — create 3 small hand-written JSONs: single video, playlist, error). Timeout 30 s (`tokio::time::timeout`), `kill_on_drop(true)`.
**formats.rs** — `fn presets_for(info:&ProbeInfo) -> Vec<Preset>` (heights available → [Best, 2160, 1440, 1080, 720, 480, 360] filtered; always add Audio mp3/m4a/opus). Pure + tested.
**runner.rs** — `async fn run_download(yt_dlp, spec, ffmpeg, cancel: CancellationFlag, on_progress: impl FnMut(Progress)) -> Result<PathBuf,MediaError>`: `tokio::process::Command::new(yt_dlp).args(args).stdout(piped).stderr(piped).kill_on_drop(true)`; read stdout lines via `BufReader::lines`, call `parse_progress_line`; collect last stderr lines (cap 50) → `classify_stderr` on non-zero exit; poll `cancel` (AtomicBool in `Arc`) with `tokio::select!` and `child.kill()`. Output path: use `--print after_move:filepath` and read last stdout line.
**queue.rs** — pure state machine, no I/O:
```rust
pub enum JobState { Queued, Running { pct: Option<f32> }, Done { path: PathBuf }, Failed { code: String, message: String }, Cancelled }
pub struct JobQueue { jobs: Vec<Job>, max_concurrent: usize /*2*/, cap: usize /*500*/ }
impl JobQueue { pub fn push(&mut self, spec) -> Result<JobId, QueueFull>; pub fn next_runnable(&mut self) -> Option<(JobId, DownloadSpec)>; pub fn set_progress(..); pub fn finish(..); pub fn cancel(..); pub fn retry(..); }
```
Tests: concurrency limit, cancel queued/running, retry only from Failed/Cancelled, cap enforced.
verify: `cargo test -p ytm-media` offline-only (no network, no real yt-dlp); fake runner script (`#!/bin/sh` echo progress lines) for `run_download` test, gated `#[cfg(unix)]`.

### Task 5.6.2 — Persistence + CLI
- Store schema **v8** (v7 is lyrics, Phase 6; if Phase 6 is not merged yet, keep numbering gap — do not reuse v7): table `download_jobs(id INTEGER PK, url TEXT, spec_json TEXT, state_json TEXT, created_at INTEGER, updated_at INTEGER)`; API in `crates/ytm-store/src/download_jobs.rs`: `save_job`, `load_jobs`, `delete_job`. On startup: Running → Queued.
- CLI `crates/ytm-cli`: `ytm dl <URL> [--format mp4|webm|mkv|mp3|m4a|opus] [--height 1080] [--out DIR] [--playlist] [--execute]`. **Dry-run default**: prints the exact yt-dlp args; `--execute` runs it. Follow `crates/ytm-cli/src/cli.rs` clap style.
- verify: CLI arg-parse tests; store round-trip; restart-resume test.

### Task 5.6.3 — Download tab (GUI)
- `GuiTab::Download` + `Workspace::Download` (rail item "Download", icon `Icon::Download` — add an embedded Lucide SVG in `icons.rs` following the existing pattern). Mode picker card becomes enabled.
- `gui/views/download.rs` (≤400 lines; split into `download_queue.rs` for rows): top: URL field + "Fetch" (`WorkerCmd::MediaProbe{url}`) → `WorkerEvent::MediaProbed(Result<ProbeInfo,String>)`; middle: preset dropdown (from `formats::presets_for`), output dir (Settings default), playlist entry checklist (virtualized, Select all/none); bottom: job list via `ScrollArea::show_rows` — title, `ProgressBar`, speed/ETA, buttons cancel / retry / open folder. Worker lane: add `gui/worker_media_dl.rs` (name must not clash with existing `worker_media.rs`) handling `MediaProbe`, `MediaEnqueue`, `MediaCancel`, `MediaRetry`; max 2 concurrent via `JobQueue`; progress events throttled to ≤4/s per job; repaint only on events.
- Errors → Status Ribbon (U2), never inline red text. Missing yt-dlp/ffmpeg → empty-state card linking the System Check.
- verify: virtualized rows, TR/EN, gates, manual: single video, playlist subset, cancel, retry, restart resume.

### Task 5.6.4 — Watch tab
- `MediaSource::Video { source, is_local }` already exists; add `WorkerCmd::WatchOpen{url}` → resolve title via probe → `PlayableItem` with `Video` source → `start_playing_item`. mpv opens with `--ytdl-format=` from the chosen quality (see `player_process.rs` command builder; add a field in the existing mpv command-builder struct + builder unit test, not a second mpv).
- UI `views/watch.rs`: URL field, quality dropdown (Auto/1080/720/480), "Watch" and "Add to queue". Video window behavior = existing video mode (K3).
- YT Music context menu: add "Download…" (opens Download tab prefilled with `https://music.youtube.com/watch?v=<id>`) and "Watch video".
- verify: single mpv instance; switching quality reloads at same position.

### Task 5.6.5 — Release
README (dependency table: mpv, yt-dlp, ffmpeg all required), CHANGELOG/RELEASE_NOTES complete, version assigned by owner, gates; no tag/push without approval.

---

## Appendix — Common traps

- `ytm-gui` edition 2024: `if let ... && cond` let-chains are used in this codebase; keep that style.
- `PlayerSnapshot` is behind `Arc<Mutex<..>>`; clone the snapshot once per frame (`app.player.snapshot()`), never hold the lock across UI code.
- `Track::from(&PlayableItem)` exists but yields empty `video_id` for non-YouTube items; that is precisely why the guard in 5.5.1-B is mandatory.
- Radio stations in lists are `&[&RadioStation]`; building `Arc<[RadioStation]>` clones — allowed **only** on the click frame.
- Do not touch `crates/ytm-core` InnerTube parsers or sync logic in this phase.
- If a verify step cannot be run (no display, no network), say so explicitly; never mark it done.
