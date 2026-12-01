use std::process::Command;

/// External runtime dependency checked by Dalga's System Check screen (K6, Task 30.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepKind {
    Mpv,
    YtDlp,
    Ffmpeg,
}

impl DepKind {
    pub const ALL: [Self; 3] = [Self::Mpv, Self::YtDlp, Self::Ffmpeg];

    #[must_use]
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv",
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv (Audio & Video Engine)",
            Self::YtDlp => "yt-dlp (YouTube Stream Resolver)",
            Self::Ffmpeg => "ffmpeg (Media & Codec Tools)",
        }
    }

    #[must_use]
    pub const fn required(self) -> bool {
        matches!(self, Self::Mpv | Self::YtDlp | Self::Ffmpeg)
    }
}

/// Detection outcome for a single external dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepStatus {
    pub kind: DepKind,
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub install_cmd: &'static str,
}

/// Platform-appropriate install command shown on the System Check screen.
#[must_use]
pub const fn install_command_for(kind: DepKind, is_windows: bool) -> &'static str {
    if is_windows {
        match kind {
            DepKind::Mpv => "winget install mpv.net",
            DepKind::YtDlp => "winget install yt-dlp.yt-dlp",
            DepKind::Ffmpeg => "winget install Gyan.FFmpeg",
        }
    } else {
        match kind {
            DepKind::Mpv => "sudo pacman -S mpv   # or: sudo apt install mpv",
            DepKind::YtDlp => "sudo pacman -S yt-dlp   # or: sudo apt install yt-dlp",
            DepKind::Ffmpeg => "sudo pacman -S ffmpeg   # or: sudo apt install ffmpeg",
        }
    }
}

/// Pure version parser for `mpv --version`, `yt-dlp --version`, and `ffmpeg -version` outputs.
#[must_use]
pub fn parse_dep_version(kind: DepKind, stdout: &str) -> Option<String> {
    let first = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    match kind {
        DepKind::Mpv => {
            // Example: "mpv v0.39.0 Copyright © 2000-2024 mpv/MPlayer/mplayer2 projects"
            first
                .split_whitespace()
                .nth(1)
                .map(|s| s.trim_start_matches('v').to_string())
                .filter(|s| !s.is_empty())
        }
        DepKind::YtDlp => {
            // Example: "2025.02.19"
            first
                .split_whitespace()
                .next()
                .map(str::to_string)
                .filter(|s| !s.is_empty())
        }
        DepKind::Ffmpeg => {
            // Example: "ffmpeg version 7.1 Copyright (c) 2000-2024 the FFmpeg developers"
            let parts: Vec<&str> = first.split_whitespace().collect();
            if parts.len() >= 3 && parts[1].eq_ignore_ascii_case("version") {
                Some(parts[2].to_string())
            } else {
                parts.get(1).map(|s| (*s).to_string())
            }
        }
    }
}

/// Detect `mpv`, `yt-dlp`, and `ffmpeg` on `PATH` and extract their versions (Task 30.1).
#[must_use]
pub fn detect_all_dependencies() -> Vec<DepStatus> {
    DepKind::ALL.into_iter().map(detect_dependency).collect()
}

/// Detect a single dependency by probing `PATH` first, then Dalga's managed `<data_dir>/bin/` (Task 30.1).
#[must_use]
pub fn detect_dependency(kind: DepKind) -> DepStatus {
    let is_windows = cfg!(windows);
    let path = resolve_tool_binary(kind);
    let flag = match kind {
        DepKind::Ffmpeg => "-version",
        DepKind::Mpv | DepKind::YtDlp => "--version",
    };
    let version = path.as_deref().and_then(|p| {
        let out = Command::new(p).arg(flag).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        parse_dep_version(kind, &text)
    });
    DepStatus {
        kind,
        found: path.is_some(),
        path,
        version,
        install_cmd: install_command_for(kind, is_windows),
    }
}

/// Resolve a runtime tool binary from `PATH` first, falling back to Dalga's managed `<data_dir>/bin/`.
#[must_use]
pub fn resolve_tool_binary(kind: DepKind) -> Option<String> {
    let bin = kind.binary_name();
    find_on_path(bin).or_else(|| find_in_managed_bin(bin))
}

/// Return Dalga's managed tools directory (`%LOCALAPPDATA%\dalga\dalga\bin` / `~/.local/share/dalga/bin`).
#[must_use]
pub fn managed_bin_dir() -> Option<std::path::PathBuf> {
    ytm_store::AppPaths::from_project_dirs()
        .ok()
        .map(|p| p.bin_dir())
}

fn find_in_managed_bin(bin: &str) -> Option<String> {
    let dir = managed_bin_dir()?;
    #[cfg(windows)]
    {
        let exe = dir.join(format!("{bin}.exe"));
        if exe.is_file() {
            return Some(exe.to_string_lossy().to_string());
        }
    }
    let candidate = dir.join(bin);
    if candidate.is_file() {
        return Some(candidate.to_string_lossy().to_string());
    }
    None
}

fn find_on_path(bin: &str) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{bin}.exe"));
            if exe.is_file() {
                return Some(exe.to_string_lossy().to_string());
            }
        }
    }
    None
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
    fn all_dependencies_are_required() {
        assert!(DepKind::ALL.iter().all(|k| k.required()));
    }

    #[test]
    fn install_commands_exist_for_linux_and_windows() {
        for kind in DepKind::ALL {
            assert!(!install_command_for(kind, false).is_empty());
            assert!(!install_command_for(kind, true).is_empty());
        }
    }
}
