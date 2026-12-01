# Dalga v0.6.0 Release Notes

**Release Date:** 2026-11-29
**Version:** 0.6.0
**Codename:** "First Light"

---

## Highlights

This release is a **Windows 11 production stabilization** and a **full rebrand** from the old `ytm` / `ytm-architect` names to **Dalga** (`dalga` desktop, `dalga-cli` command line). The desktop window now appears reliably on first launch, child processes no longer flash console windows or steal focus, all diagnostics are written to a log file next to `dalga.exe`, and the missing `mpv` / `yt-dlp` / `ffmpeg` tools can be installed with one click.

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