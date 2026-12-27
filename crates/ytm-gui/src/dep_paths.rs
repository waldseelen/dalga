//! Where runtime tools are looked for: the system `PATH` first, then Dalga's own copies.
//!
//! Dalga's own copies are the `bin` folder shipped beside `dalga.exe` and the managed
//! `<data_dir>/bin` that in-app installs and updates write to. The newer file of the two wins, so
//! an in-app `yt-dlp` update replaces the shipped one and a later Dalga release replaces both.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::dep_check::DepKind;

/// A tool found on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FoundTool {
    pub(crate) path: PathBuf,
    pub(crate) from_system: bool,
}

/// Find a tool: system `PATH`, then Dalga's own copies.
pub(crate) fn find_tool(kind: DepKind) -> Option<FoundTool> {
    find_in(kind.binary_name(), system_dirs(), &own_dirs())
}

/// Path of the tool to run, see [`find_tool`].
#[must_use]
pub fn resolve_tool_binary(kind: DepKind) -> Option<String> {
    find_tool(kind).map(|t| t.path.to_string_lossy().to_string())
}

/// Return Dalga's managed tools directory (`%LOCALAPPDATA%\dalga\data\bin` / `~/.local/share/dalga/bin`).
#[must_use]
pub fn managed_bin_dir() -> Option<PathBuf> {
    ytm_store::AppPaths::from_project_dirs()
        .ok()
        .map(|p| p.bin_dir())
}

/// `PATH` for child processes: the current one, then the folders of the helpers `mpv` and
/// `yt-dlp` start themselves, so they use the same copies Dalga does.
pub(crate) fn child_path() -> Option<OsString> {
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&current).collect();
    for kind in [DepKind::YtDlp, DepKind::Deno, DepKind::Ffmpeg] {
        if let Some(dir) = find_tool(kind).and_then(|t| t.path.parent().map(Path::to_path_buf))
            && !dirs.contains(&dir)
        {
            dirs.push(dir);
        }
    }
    std::env::join_paths(dirs).ok()
}

fn find_in(
    bin: &str,
    system: impl IntoIterator<Item = PathBuf>,
    own: &[PathBuf],
) -> Option<FoundTool> {
    // A folder of ours that is also on `PATH` still counts as ours.
    if let Some(path) = system
        .into_iter()
        .filter(|dir| !own.contains(dir))
        .find_map(|dir| probe_dir(&dir, bin))
    {
        return Some(FoundTool {
            path,
            from_system: true,
        });
    }
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for path in own.iter().filter_map(|dir| probe_dir(dir, bin)) {
        let modified = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if newest.as_ref().is_none_or(|(best, _)| modified > *best) {
            newest = Some((modified, path));
        }
    }
    newest.map(|(_, path)| FoundTool {
        path,
        from_system: false,
    })
}

/// Dalga's own tool folders; the first one wins between files of the same age.
fn own_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = managed_bin_dir().into_iter().collect();
    if let Some(legacy) = directories::ProjectDirs::from("io", "dalga", "dalga") {
        dirs.push(legacy.data_local_dir().join("bin"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        dirs.push(dir.join("bin"));
        dirs.push(dir.to_path_buf());
    }
    dirs
}

/// The process `PATH`, then the folders a tool installed after Dalga started would be in.
fn system_dirs() -> impl Iterator<Item = PathBuf> {
    let current = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&current)
        .filter(|dir| dir.is_absolute())
        .collect::<Vec<_>>()
        .into_iter()
        .chain(std::iter::once_with(live_windows_dirs).flatten())
}

fn probe_dir(dir: &Path, bin: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let exe = dir.join(format!("{bin}.exe"));
        if exe.is_file() {
            return Some(exe);
        }
    }
    let candidate = dir.join(bin);
    if candidate.is_file() {
        return Some(candidate);
    }
    None
}

/// Live Registry `Path` (`HKCU` + `HKLM`), WinGet links and Scoop shims.
#[cfg(windows)]
fn live_windows_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for reg_val in [read_reg_path(true), read_reg_path(false)]
        .into_iter()
        .flatten()
    {
        dirs.extend(std::env::split_paths(&expand_win_env(&reg_val)).filter(|d| d.is_absolute()));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft/WinGet/Links"));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(profile).join("scoop/shims"));
    }
    dirs
}

#[cfg(not(windows))]
const fn live_windows_dirs() -> Vec<PathBuf> {
    Vec::new()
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
    use std::time::Duration;

    fn put(dir: &Path, age_days: u64) -> PathBuf {
        std::fs::create_dir_all(dir).expect("dir");
        let path = dir.join(if cfg!(windows) { "tool.exe" } else { "tool" });
        let file = std::fs::File::create(&path).expect("file");
        let when = SystemTime::now() - Duration::from_secs(age_days * 86_400);
        file.set_modified(when).expect("mtime");
        path
    }

    #[test]
    fn system_path_wins_then_the_newest_own_copy() {
        let tmp = tempfile::tempdir().expect("tmp");
        let [system, managed, shipped] =
            ["system", "managed", "shipped"].map(|d| tmp.path().join(d));
        let own = [managed.clone(), shipped.clone()];
        let find = |dirs: &[PathBuf]| find_in("tool", dirs.to_vec(), &own);
        assert_eq!(find(std::slice::from_ref(&system)), None);

        let shipped_tool = put(&shipped, 5);
        assert_eq!(find(&[]).expect("shipped").path, shipped_tool);
        let updated = put(&managed, 1);
        assert_eq!(find(&[]).expect("in-app update").path, updated);
        put(&shipped, 0);
        assert_eq!(find(&[]).expect("newer release").path, shipped_tool);

        let on_path = find(std::slice::from_ref(&shipped)).expect("own dir on PATH");
        assert!(!on_path.from_system);
        let system_tool = put(&system, 90);
        let hit = find(&[system]).expect("system");
        assert_eq!((hit.path, hit.from_system), (system_tool, true));
    }
}
