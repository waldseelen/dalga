<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/dalga-wordmark-dark.svg" width="420">
    <source media="(prefers-color-scheme: light)" srcset="assets/brand/dalga-wordmark-light.svg" width="420">
    <img alt="Dalga" src="assets/brand/dalga-wordmark-dark.svg" width="420">
  </picture>
</p>

<p align="center">
  <strong>Dalga</strong> — Local-first, pure-Rust YouTube Music desktop player &amp; playlist studio (<code>dalga</code> + <code>dalga-cli</code>) for Linux &amp; Windows.
</p>

<p align="center">
  <a href="https://github.com/waldseelen/dalga/releases"><img alt="Version 0.12.0" src="https://img.shields.io/badge/version-0.12.0-4CAF80?style=flat-square"></a>
  <a href="LICENSE-MIT"><img alt="License MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square"></a>
  <img alt="Platforms Linux & Windows" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-222834?style=flat-square">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-orange?style=flat-square">
</p>

Instead of wrapping YouTube Music in Electron or a heavy browser process, **Dalga** speaks YouTube Music's own **InnerTube HTTP API** directly using your local browser session (`SAPISIDHASH` + `Cookie`), streams audio through a lightweight **headless `mpv` IPC backend**, and locks every remote edit behind a strict **`Configure -> Preview -> Verified POST`** pipeline with automatic SQLite snapshots.

---

<p align="center">
  <img src="assets/screenshots/home.png" alt="Dalga Home View in Ultra-Dark Mode" width="100%">
</p>

---

## Why Dalga?

- **Zero Electron / WebView Overhead:** Native `eframe`/`egui` desktop studio (`dalga`), terminal dashboard (`dalga-cli tui`), and scriptable CLI (`dalga-cli`).
- **Offline-First Resilience:** SQLite-backed library, playlists, Home shelves, and lyrics cache (`schema v4`) hydrate instantly on launch and remain browsable even when your network or session goes offline.
- **No Unattended Background Scraping:** Uses your existing YouTube Music browser sign-in explicitly on demand, with one **Connect / Reconnect** button that hands the session over through the Dalga browser extension.
- **Safety-Locked Playlist Engineering:** `FetchManifest` completeness checks, `PlanFingerprint` staleness guards, chunked verified writes, SQLite pre-mutation snapshots with restore diffs, and `StrictLock` / `QuickLike` controls.

---

## What's Inside Dalga (`v0.6.0`)

| Area | Highlights |
| :--- | :--- |
| **Direct Genre Split & Enrich** | Non-blocking cancellable MusicBrainz / Deezer / ListenBrainz enrichment with expanded taxonomy (`cyberpunk`, `darksynth`, `R&B`, `Soundtrack`, `Folk`), expandable track/tag bucket inspector, Copy vs. Split/Move mode, and one-click snapshot-safe direct execution. |
| **Library Search & New Playlists** | Search across all cached playlists, Liked Songs, and **Saved Albums** (`FEmusic_liked_albums`) by song/artist/album with album grouping, bulk selection, top-bar dropdown shortcut, and inline **`Create & Add Track(s) Now...`** playlist creation. |
| **All of Artist & Discovery** | Recursive artist discography harvester (albums, singles, appears-on + continuations) with ATV-over-UGC dedupe and snapshot-guarded playlist apply, plus **Similar Songs** / Radio from any target and opt-in **Last.fm** scrobbling. |
| **Audio FX & Quick-Add** | mpv `af=equalizer` chains (**Flat**, **Bass Boost**, **Vocal**, Custom 5/10-band), pitch-corrected **0.75x–1.5x** playback speed, injected-clock **Sleep Timer** with fade-out, and one-click player-bar **Quick-Add** to a favourite playlist. |
| **History, Notifications & A11y** | SQLite **Recently Played** history (capped at 500 entries), opt-in desktop notifications (`notify-send` on Linux, off by default), **Font Scale** (`0.8x–2.0x`), **High-Contrast** WCAG-AA palette, visible focus rings, and AccessKit-ready `Icon` tooltips. |
| **System Tray & Close-to-Tray** | Theme-aware system tray (`ksni` StatusNotifierItem on Linux, Win32 `tray-icon` on Windows) with Show/Hide, Play/Pause, Next, Previous, Mini Player, and Quit; closing the main window minimizes to tray while playback continues. |
| **Borderless Mini Player** | Always-on-top secondary viewport (`Ctrl+M`) with Compact & Expanded live search modes, Spotify-style edge snapping, per-monitor layout persistence, corner resize handle, and optional idle opacity dimming. |
| **Home Shelves & Continue Card** | Personalized Home shelves (`Listen Again`, `Mixed for you`, `New releases`, `Quick picks`) with horizontal shelf scroll, skeleton loading, a **Continue Listening** card from your saved playback session, and SQLite `browse_cache` offline hydration. |
| **Unified Context Menu & Shortcuts** | Consistent right-click `ContextTarget` menu across Home, Browse, Search, Queue, and Inspector, paired with a central `SHORTCUTS` registry (`/`, `Ctrl+M`, `Ctrl+K`, media keys) rendered live in Settings. |
| **Brand & Vector Iconography** | 53 crisp monochrome Lucide SVG icons rendered cleanly on all HiDPI scales; zero emoji/glyph drift across buttons and drawers. |
| **Adaptive Theme Engine** | **Ultra-Dark** and **Apple-style Light** themes following OS preference (`System` / `Dark` / `Light`), paired with **Emerald**, **Gold**, and **YTM Pink** accents plus optional off-thread **Dynamic Album Art Accent** (`WCAG AA >= 4.5:1` verified). |
| **Bilingual UI (EN & TR)** | Instant Turkish/English interface (`System` locale detection or explicit `EN`/`TR` switcher) across bars, drawers, playback, and settings. |
| **Calm Shell** | One left sidebar (a drawer in narrow windows), a top bar with Back/Forward, one search field, pending changes, status with its history, account and Settings, and a floating player. Maintenance tools live in a separate **Studio**. |
| **One Search** | Instant matches from your library, local files and radio, with YouTube Music below them; full keyboard navigation (`Up`/`Down`/`Enter`/`Esc`) and 12-item recent history. |
| **Playback, Drawers & Lightbox** | Headless `mpv` IPC with 15s prefetch, MPRIS2/SMTC OS media controls, independent right-hand **Queue** & **Lyrics** drawers, and click-to-zoom **Album Artwork Lightbox**. |
| **Playlist Studio (`dalga-cli` + GUI)** | Exact/fuzzy **Dedupe**, `O(N log N)` LIS minimal-move **Sort**, **Set Algebra** (`diff`, `intersect`, `merge`), **Health** (`UGC -> Official ATV` upgrade), **Genre Split**, and **Snapshots**. |

### Mini Player (Compact & Expanded Search)

<p align="center">
  <img src="assets/screenshots/mini-player.png" alt="Dalga Borderless Mini Player with Expanded Search" width="100%">
</p>

### One Search & Playlist Page

| Search Across All Sources | Playlist Page |
| :---: | :---: |
| <img src="assets/screenshots/search.png" alt="Instant Search Dropdown" width="100%"> | <img src="assets/screenshots/playlist.png" alt="Playlist Page" width="100%"> |

### Ultra-Dark vs. Light Theme

| Ultra-Dark (`ThemeMode::Dark`) | Light (`ThemeMode::Light`) |
| :---: | :---: |
| <img src="assets/screenshots/theme-dark.png" alt="Ultra-Dark Theme" width="100%"> | <img src="assets/screenshots/theme-light.png" alt="Light Theme" width="100%"> |

---

## Download Pre-Built Releases (Linux & Windows)

Pre-built archives and checksums are published on [**GitHub Releases**](https://github.com/waldseelen/YTMUSICFY/releases).  
*(Archives ship `dalga` / `dalga.exe` (desktop) and `dalga-cli` / `dalga-cli.exe` (CLI/TUI).)*

| Platform | Target | Archive | Binaries Included |
| :--- | :--- | :--- | :--- |
| **Linux (x86_64)** | `x86_64-unknown-linux-gnu` | `dalga-v0.12.0-linux-x86_64.tar.gz` | `dalga`, `dalga-cli` |
| **Windows (x86_64)** | `x86_64-pc-windows-msvc` | `dalga-v0.12.0-windows-x86_64.zip` | `dalga.exe`, `dalga-cli.exe`, `bin/` (runtime tools), `extension/` |

### Verify Checksums (`SHA256SUMS.txt`)

Download `SHA256SUMS.txt` alongside the archive from the [**GitHub Release**](https://github.com/waldseelen/YTMUSICFY/releases) page to verify archive and binary hashes before running.

#### Linux
```bash
tar -xzf dalga-v0.12.0-linux-x86_64.tar.gz
sha256sum -c SHA256SUMS.txt --ignore-missing
./dalga-v0.12.0-linux-x86_64/dalga
```

#### Windows (PowerShell)
```powershell
Expand-Archive .\dalga-v0.12.0-windows-x86_64.zip -DestinationPath .\dalga
Get-FileHash .\dalga\dalga.exe -Algorithm SHA256
.\dalga\dalga.exe
```

### Runtime Tools

**Windows:** the archive contains everything: `mpv`, `yt-dlp`, `ffmpeg`, `deno` and `aria2c` in `bin/`, and the browser extension in `extension/`. Unzip it and start `dalga.exe`. The `-lite` archive leaves the tools out.

Dalga uses a tool from your system `PATH` first. If there is none, it uses its own copy: the one in `bin/`, or a newer one installed from **Settings -> System Check** into `%LOCALAPPDATA%\dalga\data\bin\`. YouTube changes often; when songs stop playing, press **Update** beside `yt-dlp` there. Versions and checksums are pinned in [`packaging/windows-tools.json`](packaging/windows-tools.json), licences are in `THIRD-PARTY.txt` and `licenses/`, and the source code of the GPL tools is attached to each release.

**Linux** and the `-lite` archive need these tools:

| Tool | Role | Official Download / Install |
| :--- | :--- | :--- |
| **`mpv`** *(required for playback)* | Headless audio engine & borderless video window (YouTube Music, Radio, Local Audio/Video) | Linux: `sudo pacman -S mpv` / `sudo apt install mpv` · Windows: `scoop install mpv` or the official [`mpv` installation guide](https://mpv.io/installation/) (standalone CLI `mpv.exe`, **not** `mpv.net`) |
| **`yt-dlp`** *(required for YouTube)* | YouTube Music stream resolution & browser cookie import | Linux: `sudo pacman -S yt-dlp` · Windows: [`yt-dlp` releases](https://github.com/yt-dlp/yt-dlp/releases) or `winget install yt-dlp.yt-dlp` |
| **`ffmpeg`** *(required for media & downloads)* | Extended media container & codec support | Linux: `sudo pacman -S ffmpeg` · Windows: [`ffmpeg` downloads](https://ffmpeg.org/download.html) or `winget install Gyan.FFmpeg` |
| **`aria2c`** *(optional, torrents only)* | Downloads magnet links and `.torrent` files pasted into the Download view (no seeding; included in the Windows archive, never downloaded by Dalga) | Linux: `sudo pacman -S aria2` · Windows: `winget install aria2.aria2` or `scoop install aria2` |

> **Windows SHA-256 Verification Note:** Auto Install verifies each downloaded archive/binary before placing it in `data\bin`. When downloading manually, verify the published SHA-256 via PowerShell (`Get-FileHash <archive> -Algorithm SHA256`). Library inspection, offline browsing, local search, dedupe, sorting, set algebra, exports, and verified sync work standalone without external binaries.

---

## Build From Source

Requires **Rust 1.85+** (Edition 2024).

### Linux
```bash
# Arch / Omarchy / Debian / Ubuntu build deps: dbus, xkbcommon, gtk3, openssl, sqlite
cargo build --release --locked --bin dalga --bin dalga-cli
./target/release/dalga
```

### Windows (PowerShell)
```powershell
cargo build --release --locked --bin dalga --bin dalga-cli
.\target\release\dalga.exe
```

### Linux (Hyprland Floating Rule for Mini Player)
Add a floating rule to your Hyprland config so `Dalga Mini` opens as a compact floating overlay rather than tiling:
```ini
windowrulev2 = float, title:^(Dalga Mini)$
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+1` .. `Ctrl+5` | Switch primary workspaces (`Home`, `Library`, `Studio`, `Safety`, `Settings`) |
| `/` or `Ctrl+F` | Focus top-bar instant search (`/` active when not typing) |
| `Ctrl+M` | Toggle always-on-top Mini Player |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+Shift+S` | Toggle Sync Staging Drawer |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo staged playlist mutation |
| `Ctrl+Enter` | Open the review of staged changes; pressed again there, open the confirmation |
| `Ctrl+,` | Open Settings |
| `Ctrl+O` / `Ctrl+Shift+O` | Open current track on YouTube Music (at start / current second) |
| `Space` / `M` | Play/Pause / Mute |
| `Alt+Left` / `Alt+Right` | Navigate Back / Forward history |

---

## Signing In

1. Sign in to `https://music.youtube.com` in Chrome, Brave, Edge, or Firefox.
2. Press **Connect** (or **Reconnect** when the sign-in ended) in the top bar. It uses the browser extension below. Other ways to sign in are on the **Settings → Account** page, or use the CLI:

```bash
# Linux
dalga-cli auth import --file headers.txt
dalga-cli auth status
```

```powershell
# Windows (PowerShell)
Get-Content headers.txt -Raw | .\dalga-cli.exe auth import
.\dalga-cli.exe auth status
```

> **Cookie import notes:** browser import runs `yt-dlp --cookies-from-browser`. Recent Chromium builds (Chrome, Edge, Brave) use app-bound cookie encryption that yt-dlp cannot read, and a running browser can lock its cookie database. When that happens Dalga says so and points you to the supported paths: sign in with Firefox, or export a `cookies.txt` and use **Import from File**. Credentials are stored with owner-only permissions (`0600` on Linux, a protected owner+SYSTEM ACL on Windows) and cookie values are redacted from logs and diagnostic bundles.

---

### Connect with the browser extension (Chrome, Edge, Brave)

Load the `extension/` folder (it is in every release archive) once as an unpacked extension in your browser (the preferred external browser from Settings, otherwise the system default; steps in
[`extension/README.md`](extension/README.md)). After that, **Connect**
opens YouTube Music, the extension asks for confirmation and hands the session to Dalga over
`127.0.0.1`. The local port is open only while Dalga waits and accepts one answer.

## Configuration & Storage Paths

Standard OS paths are anchored at the single-level application directory `dalga` (a legacy `ytm.sqlite` / `ytm-architect` database is migrated automatically on first launch):

- **Linux:**
  - Config: `~/.config/dalga/{auth.json, config.toml, genres.toml}`
  - Data / Cache / Snapshots: `~/.local/share/dalga/{dalga.sqlite, snapshots/}`
  - Runtime cookies (`0700`/`0600` tmpfs): `$XDG_RUNTIME_DIR/dalga/`
- **Windows:**
  - Config: `%APPDATA%\dalga\config\`
  - Data / Cache / Snapshots: `%LOCALAPPDATA%\dalga\data\`
  - Managed tools (`Auto Install`): `%LOCALAPPDATA%\dalga\data\bin\`

Starter templates live in [`config/config.example.toml`](config/config.example.toml) and [`config/genres.example.toml`](config/genres.example.toml). Optionally set `DALGA_LASTFM_API_KEY` for Last.fm genre tags.

---

## CLI Command Reference (`dalga-cli`)

Mutating CLI commands run in **dry-run preview** mode unless `--execute` is passed, and automatically save a SQLite pre-mutation snapshot before touching remote playlists.

```bash
dalga-cli list
dalga-cli inspect LM
dalga-cli backup all --format csv --out ./backups
dalga-cli snapshots list
dalga-cli snapshots show <SNAPSHOT_ID>
dalga-cli snapshots restore <SNAPSHOT_ID> --execute

dalga-cli dedupe <PLAYLIST_ID> --threshold 0.90 --duration-tol 15 --keep quality --execute
dalga-cli sort <PLAYLIST_ID> --by artist:asc,year:asc,title:asc --execute
dalga-cli set diff LM <PLAYLIST_ID> --fuzzy --into <TARGET_ID> --execute
dalga-cli health <PLAYLIST_ID> --find-official --prune-unavailable --upgrade --execute
dalga-cli split-genre <PLAYLIST_ID> --min-tracks 5 --execute
dalga-cli tui
```

---

## Workspace Architecture (6 Crates)

```
crates/
├── ytm-core    # InnerTube HTTP client, SAPISIDHASH signing, FetchManifest, Search/Suggestions/Browse/Lyrics
├── ytm-store   # SQLite offline cache (v4: library_cache, lyrics_cache, browse_cache, staged_ops, snapshots), exports
├── ytm-ops     # Pure playlist engines: Dedupe, O(N log N) LIS Sort, Set Algebra, Health, Restore Diff
├── ytm-enrich  # Normalized SQLite enrichment cache + MusicBrainz / Deezer / Last.fm / ListenBrainz genre pipeline
├── ytm-cli     # `dalga-cli` CLI binary + 5-tab Ratatui TUI
└── ytm-gui     # `dalga` Dalga desktop studio: tray, Mini Player, themes, Lucide SVGs, EN/TR i18n, mpv IPC player
```

For architectural contracts and domain terms, see [`ARCHITECTURE.md`](ARCHITECTURE.md), [`SPEC.md`](SPEC.md), and [`GLOSSARY.md`](GLOSSARY.md).

---

## License

Dual-licensed under `MIT OR Apache-2.0`. See [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).

**Bundled font:** the UI typeface is [Inter](https://github.com/rsms/inter) (Regular and SemiBold, v4.1), embedded in the binary and licensed under the SIL Open Font License 1.1. The licence text ships next to the font files at [`assets/fonts/Inter-LICENSE.txt`](assets/fonts/Inter-LICENSE.txt).
