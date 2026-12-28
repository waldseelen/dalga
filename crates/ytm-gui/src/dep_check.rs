//! External runtime dependency detection (`mpv`, `yt-dlp`, `ffmpeg`, `deno`,
//! `aria2c`). Where a tool is looked for: `dep_paths.rs`.

use crate::dep_paths::find_tool;
use crate::i18n::{ResolvedLang, txt};
use crate::process_util::silent_std_command;

/// External runtime dependency checked by Dalga's System Check screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepKind {
    Mpv,
    YtDlp,
    Ffmpeg,
    Deno,
    /// Optional: only needed for magnet links and `.torrent` files in the Download view.
    Aria2c,
}

impl DepKind {
    pub const ALL: [Self; 5] = [
        Self::Mpv,
        Self::YtDlp,
        Self::Ffmpeg,
        Self::Deno,
        Self::Aria2c,
    ];

    #[must_use]
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv",
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Deno => "deno",
            Self::Aria2c => "aria2c",
        }
    }

    #[must_use]
    pub const fn display_name(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Mpv => txt(lang, "mpv (ses ve video)", "mpv (Audio & Video Engine)"),
            Self::YtDlp => txt(
                lang,
                "yt-dlp (YouTube akışları)",
                "yt-dlp (YouTube Stream Resolver)",
            ),
            Self::Ffmpeg => txt(
                lang,
                "ffmpeg (medya araçları)",
                "ffmpeg (Media & Codec Tools)",
            ),
            Self::Deno => txt(
                lang,
                "deno (YouTube için JavaScript)",
                "deno (YouTube EJS JS Runtime)",
            ),
            Self::Aria2c => txt(
                lang,
                "aria2c (torrent indirmeleri, isteğe bağlı)",
                "aria2c (Torrent & Magnet Downloads, optional)",
            ),
        }
    }

    #[must_use]
    pub const fn required(self) -> bool {
        !matches!(self, Self::Aria2c)
    }
}

/// Detection outcome for a single external dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepStatus {
    pub kind: DepKind,
    pub found: bool,
    pub path: Option<String>,
    /// Found on the system `PATH`: its own package manager updates it, not Dalga.
    pub from_system: bool,
    pub version: Option<String>,
    pub update: DepUpdate,
    pub install_cmd: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepUpdate {
    Checking,
    Unavailable,
    Current,
    Available(String),
}

/// Platform-appropriate manual install command shown on the System Check screen.
#[must_use]
pub const fn install_command_for(kind: DepKind, is_windows: bool) -> &'static str {
    if is_windows {
        match kind {
            DepKind::Mpv => "scoop install mpv",
            DepKind::YtDlp => "winget install yt-dlp.yt-dlp",
            DepKind::Ffmpeg => "winget install Gyan.FFmpeg",
            DepKind::Deno => "winget install DenoLand.Deno",
            DepKind::Aria2c => "winget install aria2.aria2   # or: scoop install aria2",
        }
    } else {
        match kind {
            DepKind::Mpv => "sudo pacman -S mpv   # or: sudo apt install mpv",
            DepKind::YtDlp => "sudo pacman -S yt-dlp   # or: sudo apt install yt-dlp",
            DepKind::Ffmpeg => "sudo pacman -S ffmpeg   # or: sudo apt install ffmpeg",
            DepKind::Deno => {
                "sudo pacman -S deno   # or: curl -fsSL https://deno.land/install.sh | sh"
            }
            DepKind::Aria2c => "sudo pacman -S aria2   # or: sudo apt install aria2",
        }
    }
}

/// Pure version parser for `mpv --version`, `yt-dlp --version`, `ffmpeg -version`, and `deno --version`.
#[must_use]
pub fn parse_dep_version(kind: DepKind, stdout: &str) -> Option<String> {
    let first = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    match kind {
        DepKind::Aria2c => first
            .split_whitespace()
            .nth(2)
            .map(str::to_string)
            .filter(|s| !s.is_empty()),
        DepKind::Mpv | DepKind::Deno => first
            .split_whitespace()
            .nth(1)
            .map(|s| s.trim_start_matches('v').to_string())
            .filter(|s| !s.is_empty()),
        DepKind::YtDlp => first
            .split_whitespace()
            .next()
            .map(str::to_string)
            .filter(|s| !s.is_empty()),
        DepKind::Ffmpeg => {
            let parts: Vec<&str> = first.split_whitespace().collect();
            if parts.len() >= 3 && parts[1].eq_ignore_ascii_case("version") {
                Some(parts[2].to_string())
            } else {
                parts.get(1).map(|s| (*s).to_string())
            }
        }
    }
}

/// Detect `mpv`, `yt-dlp`, `ffmpeg`, and `deno` in parallel.
#[must_use]
pub fn detect_all_dependencies() -> Vec<DepStatus> {
    std::thread::scope(|s| {
        let handles: Vec<_> = DepKind::ALL
            .into_iter()
            .map(|kind| s.spawn(move || detect_dependency(kind)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("dep probe thread"))
            .collect()
    })
}

/// Detect a single dependency and probe its version without flashing a console window.
#[must_use]
pub fn detect_dependency(kind: DepKind) -> DepStatus {
    let is_windows = cfg!(windows);
    let tool = find_tool(kind);
    let from_system = tool.as_ref().is_some_and(|t| t.from_system);
    let path = tool.map(|t| t.path.to_string_lossy().to_string());
    let flag = match kind {
        DepKind::Ffmpeg => "-version",
        DepKind::Mpv | DepKind::YtDlp | DepKind::Deno | DepKind::Aria2c => "--version",
    };
    let version = path.as_deref().and_then(|p| {
        let out = silent_std_command(p).arg(flag).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        parse_dep_version(kind, &text)
    });
    tracing::info!(
        tool = kind.binary_name(),
        found = path.is_some(),
        path = ?path,
        version = ?version,
        "Dependency check"
    );
    DepStatus {
        kind,
        found: path.is_some(),
        path,
        from_system,
        version,
        update: DepUpdate::Checking,
        install_cmd: install_command_for(kind, is_windows),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fake_version_outputs_for_mpv_ytdlp_and_ffmpeg() {
        assert_eq!(
            parse_dep_version(
                DepKind::Mpv,
                "mpv v0.39.0 Copyright (C) 2000-2024 mpv/MPlayer projects\n built on Linux"
            )
            .as_deref(),
            Some("0.39.0")
        );
        assert_eq!(
            parse_dep_version(DepKind::YtDlp, "2025.03.21\n").as_deref(),
            Some("2025.03.21")
        );
        assert_eq!(
            parse_dep_version(
                DepKind::Ffmpeg,
                "ffmpeg version n7.1.1 Copyright (c) 2000-2024 the FFmpeg developers"
            )
            .as_deref(),
            Some("n7.1.1")
        );
        assert_eq!(parse_dep_version(DepKind::Mpv, "   \n"), None);
    }

    #[test]
    fn only_aria2c_is_optional_and_no_install_hint_suggests_mpv_net() {
        // Deliberate spec change: aria2c (torrent downloads) is the one optional dependency.
        assert!(
            DepKind::ALL
                .iter()
                .all(|k| k.required() == (*k != DepKind::Aria2c))
        );
        assert_eq!(
            parse_dep_version(DepKind::Aria2c, "aria2 version 1.37.0\nCopyright (C) 2006"),
            Some("1.37.0".to_string())
        );
        for kind in DepKind::ALL {
            let win = install_command_for(kind, true);
            assert!(!win.is_empty());
            assert!(!win.to_ascii_lowercase().contains("mpv.net"));
            assert!(!install_command_for(kind, false).is_empty());
        }
    }
}
