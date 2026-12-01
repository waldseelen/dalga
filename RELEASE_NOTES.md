# Dalga v0.6.0 Release Notes

**Release Date:** 2026-12-01
**Version:** 0.6.0
**Codename:** "First Light"

---

## Highlights

This release consolidates **Windows 11 production stabilization**, the **full Dalga rebrand** (`dalga` desktop, `dalga-cli` command line), **Phase 5.5 multi-source quality hardening**, and **Phase 5.6 Watch & Download** (`ytm-media`, `schema v7`, `dalga-cli dl`). The desktop window now reveals reliably on Windows 11, child processes spawn with `CREATE_NO_WINDOW` (zero `reg.exe` / `conhost.exe` flashes), diagnostics flush in real time to `dalga.log` beside `dalga.exe`, missing `mpv`/`yt-dlp`/`ffmpeg` tools install in-process with one click, and Watch & Download workspaces stream or download media natively in pure Rust.

---

## New

### Full rebrand (`ytm` → `dalga`)
- Windows archive is now `dalga-v0.6.0-windows-x86_64.zip` with a flat root containing `dalga.exe` (desktop) and `dalga-cli.exe` (CLI/TUI) — no more `ytm*` binaries.
- `dalga.exe` carries the Dalga icon and PE version metadata (Explorer, Task Manager, Volume Mixer).
- Named pipes are `\\.\pipe\dalga-mpv-*`; runtime paths are single-level `%APPDATA%\dalga` / `%LOCALAPPDATA%\dalga` (no doubled `dalga\dalga`); the database is `dalga.sqlite`.
- A legacy `ytm.sqlite` / `ytm-architect` database is migrated automatically on first launch.
- Environment variables are `DALGA_*` (legacy `YTM_*` accepted silently).

### Reliable window visibility (Windows 11)
- The main window is forced visible from the native Win32 `HWND` inside the `eframe` creation context, fixing the `WS_VISIBLE = 0` stall where the window never appeared without an external `ShowWindow` workaround.

### Portable logging & crash dialog
- `dalga.log` is created next to `dalga.exe` on launch (falls back to `%LOCALAPPDATA%\dalga\logs` if read-only), with real-time flushed entries for paths, single-instance, HWND visibility, OpenGL, first frame, and dependency resolution.
- Fatal errors and panics are written to `dalga-crash.log` and shown in a native Windows message box.

### Single instance
- Launching `dalga.exe` twice restores and focuses the existing window instead of opening a duplicate contending for the database.

### Zero console flashes
- All subprocesses (`mpv`, `yt-dlp`, `ffmpeg`, `reg`, `where`, `winget`, browser launch) spawn with `CREATE_NO_WINDOW`; the 2-second `reg.exe` theme-poll loop is gone (theme is read in-process via `RegGetValueW`).

### Self-contained dependency provisioning
- **Settings → System Check → Auto Install** downloads official standalone `mpv.exe` (real CLI, never `mpv.net`), `yt-dlp.exe`, and `ffmpeg.exe`/`ffprobe.exe` into `%LOCALAPPDATA%\dalga\data\bin\` with live progress and zero console flashes.
- **Recheck** performs a live Registry `PATH` refresh, so manually installed tools are detected without restarting Dalga.

### Watch & Download (pure Rust `ytm-media` + `schema v7`)
- New **Watch** and **Download** workspaces in the top navigation bar (Mode Picker card enabled).
- Stream up to **8K (4320p) / 4K (2160p) / 2K (1440p)** or **Audio Only** in Watch (`mpv` live `ytdl-format`), and download Video (**MP4 / MKV / WEBM / MOV**, Best–240p) or Audio (**FLAC / WAV / MP3 / M4A / OPUS / AAC / Vorbis**) with native folder Browse (`rfd`), playlist batch selection, and SQLite `download_jobs` persistence (`schema v7`).
- New CLI command `dalga-cli dl <url>` (dry-run preview by default; pass `--execute` to download).

### `flat-dense` UI/UX Overhaul, Startup Splash & Diagnostics
- **Branded Startup Splash:** clean single-window launch splash with Dalga logo, version, and smooth fade-in on Windows and Linux.
- **Top Workspace Navigation + Contextual Sidebar:** primary tabs live in a centered top bar; the left playlist rail hides automatically on Radio, Local Files, Watch, Download, and Settings for full-viewport symmetry.
- **1-Click Staged Action Bar & Symmetric Player Bar:** sticky bar above the Player Bar lets you apply staged Sync changes in one click (`Ctrl+Shift+Enter`) without opening the drawer first; Player Bar transport controls and Heart button are centered and aligned.
- **Settings Diagnostics:** built-in `Changelog & Version` and live `Runtime Logs` tabs with configurable maintenance log folder and bundle export.

### Also in this release (from v0.5.5)
- First-run mode picker (Radio / Local / YouTube Music / Watch & Download).
- Radio and local modes work with no account and zero startup network calls.
- Grouped, collapsible sidebar; live radio bar (no fake duration); local favorites.

---

## Improved

### Dependencies
- `mpv`, `yt-dlp`, and `ffmpeg` are detected and can be auto-installed; the wrong `winget install mpv.net` command has been removed.

### Player
- `mpv` is launched headless (`--no-video --force-window=no --idle=yes --really-quiet --no-terminal --audio-display=no`) via the resolved absolute path and is terminated with Dalga via a Windows Job Object (no orphan audio).

---

## Install

```bash
git clone https://github.com/waldseelen/YTMUSICFY
cd YTMUSICFY
git checkout v0.6.0
cargo build --release --locked --bin dalga --bin dalga-cli
```

Windows (portable): download `dalga-v0.6.0-windows-x86_64.zip`, extract, and double-click `dalga.exe`.

---

## Configuration
Config options in `config.toml`:
```toml
app_mode = "radio"          # radio | local_music | youtube_music | watch_download (omit = ask on first run)
nav_collapsed = false       # collapsed 48 px icon rail
```

---

## Checksums
Filled in by CI (`SHA256SUMS.txt` on the GitHub Release):
```
dalga-v0.6.0-linux-x86_64.tar.gz    <sha256>
dalga-v0.6.0-windows-x86_64.zip     <sha256>
```

---

## Credits
Built with ❤️ using Rust, egui, mpv, and the YouTube Music InnerTube API.

**Repository:** https://github.com/waldseelen/YTMUSICFY
**Issues:** https://github.com/waldseelen/YTMUSICFY/issues