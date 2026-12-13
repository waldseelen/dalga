//! External runtime dependency detection (`mpv`, `yt-dlp`, `ffmpeg`) with managed-bin priority
//! and live Windows Registry `PATH` refresh (K6, Task 30.1, Spec Phase 6).

use std::path::{Path, PathBuf};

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
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Mpv => "mpv (Audio & Video Engine)",
            Self::YtDlp => "yt-dlp (YouTube Stream Resolver)",
            Self::Ffmpeg => "ffmpeg (Media & Codec Tools)",
            Self::Deno => "deno (YouTube EJS JS Runtime)",
            Self::Aria2c => "aria2c (Torrent & Magnet Downloads, optional)",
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
    pub version: Option<String>,
    pub install_cmd: &'static str,
}

/// Platform-appropriate manual install command shown on the System Check screen.
#[must_use]
pub const fn install_command_for(kind: DepKind, is_windows: bool) -> &'static str {
    if is_windows {
        match kind {
            DepKind::Mpv => "scoop install mpv   # or click Auto Install for portable mpv.exe",
            DepKind::YtDlp => "winget install yt-dlp.yt-dlp",
            DepKind::Ffmpeg => "winget install Gyan.FFmpeg",
            DepKind::Deno => "winget install DenoLand.Deno   # or click Auto Install for deno.exe",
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

/// Detect `mpv`, `yt-dlp`, `ffmpeg`, and `deno` in parallel across managed bin, exe dir, `PATH`, and Registry.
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
    let path = resolve_tool_binary(kind);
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
        version,
        install_cmd: install_command_for(kind, is_windows),
    }
}

/// Resolve a runtime tool binary in strict priority order:
/// 1. Dalga managed bin (`%LOCALAPPDATA%\dalga\data\bin` + legacy `dalga\dalga\data\bin`)
/// 2. Portable beside `dalga.exe` (`<exe_dir>\bin` and `<exe_dir>`)
/// 3. Current process `PATH`
/// 4. Live Windows Registry `Path` (`HKCU` + `HKLM`) + WinGet Links + Scoop shims
#[must_use]
pub fn resolve_tool_binary(kind: DepKind) -> Option<String> {
    let bin = kind.binary_name();
    find_in_managed_bin(bin)
        .or_else(|| find_beside_exe(bin))
        .or_else(|| find_on_path(bin))
        .or_else(|| find_in_live_windows_path(bin))
}

/// Return Dalga's managed tools directory (`%LOCALAPPDATA%\dalga\data\bin` / `~/.local/share/dalga/bin`).
#[must_use]
pub fn managed_bin_dir() -> Option<PathBuf> {
    ytm_store::AppPaths::from_project_dirs()
        .ok()
        .map(|p| p.bin_dir())
}

fn probe_dir(dir: &Path, bin: &str) -> Option<String> {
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

fn find_in_managed_bin(bin: &str) -> Option<String> {
    if let Some(dir) = managed_bin_dir()
        && let Some(hit) = probe_dir(&dir, bin)
    {
        return Some(hit);
    }
    if let Some(legacy) = directories::ProjectDirs::from("io", "dalga", "dalga")
        && let Some(hit) = probe_dir(&legacy.data_local_dir().join("bin"), bin)
    {
        return Some(hit);
    }
    None
}

fn find_beside_exe(bin: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    probe_dir(&dir.join("bin"), bin).or_else(|| probe_dir(dir, bin))
}

fn find_on_path(bin: &str) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if let Some(hit) = probe_dir(&dir, bin) {
            return Some(hit);
        }
    }
    None
}

#[cfg(windows)]
fn find_in_live_windows_path(bin: &str) -> Option<String> {
    let mut dirs = Vec::new();
    for reg_val in [read_reg_path(true), read_reg_path(false)]
        .into_iter()
        .flatten()
    {
        let expanded = expand_win_env(&reg_val);
        dirs.extend(std::env::split_paths(&expanded));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("WinGet")
                .join("Links"),
        );
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(profile).join("scoop").join("shims"));
    }
    for dir in dirs {
        if let Some(hit) = probe_dir(&dir, bin) {
            return Some(hit);
        }
    }
    None
}

#[cfg(not(windows))]
fn find_in_live_windows_path(_bin: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn read_reg_path(current_user: bool) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW,
    };

    let (root, subkey_str) = if current_user {
        (HKEY_CURRENT_USER, "Environment")
    } else {
        (
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        )
    };
    let subkey = crate::process_util::to_wide_null(subkey_str);
    let value = crate::process_util::to_wide_null("Path");
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    let mut byte_len: u32 = 0;
    let rc = unsafe {
        RegGetValueW(
            root,
            subkey.as_ptr(),
            value.as_ptr(),
            flags,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut byte_len,
        )
    };
    if rc != 0 || byte_len < 2 {
        return None;
    }
    let mut buf: Vec<u16> = vec![0; (byte_len as usize / 2) + 1];
    let rc2 = unsafe {
        RegGetValueW(
            root,
            subkey.as_ptr(),
            value.as_ptr(),
            flags,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &raw mut byte_len,
        )
    };
    if rc2 != 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

#[cfg(windows)]
fn expand_win_env(raw: &str) -> String {
    use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;

    let src = crate::process_util::to_wide_null(raw);
    let needed = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), std::ptr::null_mut(), 0) };
    if needed == 0 {
        return raw.to_string();
    }
    let mut dst: Vec<u16> = vec![0; needed as usize];
    let written = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), dst.as_mut_ptr(), needed) };
    if written == 0 {
        return raw.to_string();
    }
    let end = dst.iter().position(|&c| c == 0).unwrap_or(dst.len());
    String::from_utf16_lossy(&dst[..end])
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
