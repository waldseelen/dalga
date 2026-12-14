//! Stage a private copy of a browser's cookie database before `yt-dlp` reads it.
//!
//! Chromium keeps its `Cookies` DB locked while running and Firefox keeps recent cookies in a `-wal`
//! file that a plain copy of `cookies.sqlite` misses. Staging copies the DB (+ `-wal` / `-journal`)
//! into a temp dir inside the private runtime dir (removed on drop, on every path), merges the WAL, and classifies the
//! encryption of the YouTube auth cookies so unreadable (app-bound `v20`) profiles are reported up
//! front instead of failing deep inside `yt-dlp`. The live browser files are only ever read.

use std::path::{Path, PathBuf};

use crate::cookie_stage::{
    ChromiumAuthEncryption, checkpoint_staged_copy, chromium_auth_encryption,
};

/// Browsers the stager understands (the GUI maps its own `StageTarget` onto this).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageTarget {
    Brave,
    Chrome,
    Edge,
    Chromium,
    Firefox,
}

/// Private staging directory, removed (best effort) when dropped, on every path.
#[derive(Debug)]
pub struct StageDir(PathBuf);

impl StageDir {
    fn create_in(workspace: &Path) -> std::io::Result<Self> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = workspace.join(format!(
            "dalga-browser-stage-{}-{nanos}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for StageDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Roots the browser data dirs hang off; injectable so tests never touch real profiles.
#[derive(Debug, Clone, Default)]
pub struct StageRoots {
    pub local_app_data: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub home: Option<PathBuf>,
}

impl StageRoots {
    pub fn from_env() -> Self {
        Self {
            local_app_data: cfg!(windows)
                .then(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
                .flatten(),
            app_data: cfg!(windows)
                .then(|| std::env::var_os("APPDATA").map(PathBuf::from))
                .flatten(),
            home: (!cfg!(windows))
                .then(|| std::env::var_os("HOME").map(PathBuf::from))
                .flatten(),
        }
    }
}

/// Why a browser profile could not be staged. Carries no cookie data, only paths and I/O kinds.
#[derive(Debug)]
pub enum StageError {
    /// Staging is not needed or not supported for this browser/platform.
    Unsupported,
    /// No profile with a cookie database was found in the default location.
    NoProfile { searched: PathBuf },
    /// Every cookie database copy failed (typically a hard lock).
    CopyFailed {
        profile: String,
        kind: std::io::ErrorKind,
    },
    /// The private staging directory could not be created.
    Workspace(std::io::Error),
}

/// A staged, private copy of one browser profile. Dropping it deletes the copy.
pub struct StagedBrowser {
    _dir: StageDir,
    /// Value for `yt-dlp --cookies-from-browser <browser>:<profile_path>`.
    pub profile_path: PathBuf,
    pub profile_name: String,
    /// `Some` for Chromium profiles whose DB could be classified.
    pub encryption: Option<ChromiumAuthEncryption>,
}

fn chromium_rel(browser: StageTarget) -> Option<&'static str> {
    match browser {
        StageTarget::Brave => Some(r"BraveSoftware\Brave-Browser\User Data"),
        StageTarget::Chrome => Some(r"Google\Chrome\User Data"),
        StageTarget::Edge => Some(r"Microsoft\Edge\User Data"),
        StageTarget::Chromium => Some(r"Chromium\User Data"),
        StageTarget::Firefox => None,
    }
}

/// Copy `src` to `dst`; on Windows open with full share mode so a running browser's lock is no obstacle.
fn copy_shared(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(windows)]
    let mut input = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001 | 0x0000_0002 | 0x0000_0004)
            .open(src)?
    };
    #[cfg(not(windows))]
    let mut input = std::fs::File::open(src)?;
    let mut output = std::fs::File::create(dst)?;
    std::io::copy(&mut input, &mut output)?;
    Ok(())
}

/// Copy `<db>` plus its `-wal` / `-journal` siblings when present. Only the main file is mandatory.
fn copy_db_with_sidecars(src: &Path, dst: &Path) -> std::io::Result<()> {
    copy_shared(src, dst)?;
    for suffix in ["-wal", "-journal"] {
        let (mut s, mut d) = (src.as_os_str().to_owned(), dst.as_os_str().to_owned());
        s.push(suffix);
        d.push(suffix);
        let (s, d) = (PathBuf::from(s), PathBuf::from(d));
        if s.is_file() {
            // A sidecar that vanished between check and copy is not an error: the DB is consistent without it.
            let _ = copy_shared(&s, &d);
        }
    }
    Ok(())
}

fn chromium_cookie_file(profile_dir: &Path) -> Option<PathBuf> {
    [
        profile_dir.join("Network").join("Cookies"),
        profile_dir.join("Cookies"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

fn modified(p: &Path) -> std::time::SystemTime {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .unwrap_or(std::time::UNIX_EPOCH)
}

/// Profile directory names holding a cookie DB, most likely first: `profile.last_used` from
/// `Local State`, then `Default`, then the rest by most recently written cookie DB.
fn chromium_profiles(user_data: &Path) -> Vec<String> {
    let mut found: Vec<(String, std::time::SystemTime)> = std::fs::read_dir(user_data)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_profile = name == "Default" || name.starts_with("Profile ");
            let cookies = chromium_cookie_file(&e.path())?;
            (is_profile && e.path().is_dir()).then(|| (name, modified(&cookies)))
        })
        .collect();
    found.sort_by_key(|a| std::cmp::Reverse(a.1));
    let last_used = std::fs::read_to_string(user_data.join("Local State"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["profile"]["last_used"].as_str().map(str::to_string));
    let rank = |name: &str| {
        if last_used.as_deref() == Some(name) {
            0
        } else if name == "Default" {
            1
        } else {
            2
        }
    };
    found.sort_by_key(|(n, _)| rank(n));
    found.into_iter().map(|(n, _)| n).collect()
}

fn stage_chromium(
    browser: StageTarget,
    roots: &StageRoots,
    workspace: &Path,
) -> Result<StagedBrowser, StageError> {
    let rel = chromium_rel(browser).ok_or(StageError::Unsupported)?;
    let base = roots
        .local_app_data
        .as_ref()
        .ok_or(StageError::Unsupported)?;
    let user_data: PathBuf = rel.split('\\').fold(base.clone(), |p, s| p.join(s));
    let profiles = chromium_profiles(&user_data);
    if profiles.is_empty() {
        return Err(StageError::NoProfile {
            searched: user_data,
        });
    }
    let dir = StageDir::create_in(workspace).map_err(StageError::Workspace)?;
    let staged_root = dir.path().join("User Data");
    let local_state = user_data.join("Local State");
    if local_state.is_file() {
        // Needed by yt-dlp to decrypt `v10` values; a failed copy surfaces later as a decrypt error.
        let _ = copy_shared(&local_state, &staged_root.join("Local State"));
    }
    let mut first: Option<(String, Option<ChromiumAuthEncryption>)> = None;
    let mut first_err: Option<(String, std::io::ErrorKind)> = None;
    for name in profiles {
        let profile_dir = user_data.join(&name);
        let Some(cookies) = chromium_cookie_file(&profile_dir) else {
            continue;
        };
        let rel_cookie = cookies.strip_prefix(&profile_dir).unwrap_or(&cookies);
        let staged_cookie = staged_root.join(&name).join(rel_cookie);
        if let Err(e) = copy_db_with_sidecars(&cookies, &staged_cookie) {
            first_err.get_or_insert((name, e.kind()));
            continue;
        }
        let _ = checkpoint_staged_copy(&staged_cookie);
        let enc = chromium_auth_encryption(&staged_cookie).ok();
        if enc.is_some_and(|e| e.total() > 0) {
            return Ok(StagedBrowser {
                profile_path: staged_root.join(&name),
                profile_name: name,
                encryption: enc,
                _dir: dir,
            });
        }
        first.get_or_insert((name, enc));
    }
    match (first, first_err) {
        (Some((name, enc)), _) => Ok(StagedBrowser {
            profile_path: staged_root.join(&name),
            profile_name: name,
            encryption: enc,
            _dir: dir,
        }),
        (None, Some((profile, kind))) => Err(StageError::CopyFailed { profile, kind }),
        (None, None) => Err(StageError::NoProfile {
            searched: user_data,
        }),
    }
}

fn firefox_profiles_dir(roots: &StageRoots) -> Option<PathBuf> {
    if let Some(app) = &roots.app_data {
        return Some(app.join("Mozilla").join("Firefox").join("Profiles"));
    }
    roots
        .home
        .as_ref()
        .map(|h| h.join(".mozilla").join("firefox"))
}

fn stage_firefox(roots: &StageRoots, workspace: &Path) -> Result<StagedBrowser, StageError> {
    let profiles_dir = firefox_profiles_dir(roots).ok_or(StageError::Unsupported)?;
    let mut candidates: Vec<(PathBuf, std::time::SystemTime)> = std::fs::read_dir(&profiles_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("cookies.sqlite"))
        .filter(|p| p.is_file())
        .map(|p| {
            // The `-wal` is where recent logins live; rank by whichever file was written last.
            let wal = PathBuf::from(format!("{}-wal", p.display()));
            let t = modified(&p).max(modified(&wal));
            (p, t)
        })
        .collect();
    candidates.sort_by_key(|a| std::cmp::Reverse(a.1));
    let Some((db, _)) = candidates.into_iter().next() else {
        return Err(StageError::NoProfile {
            searched: profiles_dir,
        });
    };
    let name = db
        .parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let dir = StageDir::create_in(workspace).map_err(StageError::Workspace)?;
    let staged_profile = dir.path().join(&name);
    let staged_db = staged_profile.join("cookies.sqlite");
    copy_db_with_sidecars(&db, &staged_db).map_err(|e| StageError::CopyFailed {
        profile: name.clone(),
        kind: e.kind(),
    })?;
    // yt-dlp copies only the main file, so fold the WAL into it first.
    let _ = checkpoint_staged_copy(&staged_db);
    Ok(StagedBrowser {
        profile_path: staged_profile,
        profile_name: name,
        encryption: None,
        _dir: dir,
    })
}

/// Stage the best profile of `browser` into a private dir under `workspace`.
pub fn stage_browser(
    browser: StageTarget,
    roots: &StageRoots,
    workspace: &Path,
) -> Result<StagedBrowser, StageError> {
    match browser {
        StageTarget::Firefox => stage_firefox(roots, workspace),
        other => stage_chromium(other, roots, workspace),
    }
}

#[cfg(test)]
#[path = "browser_stage_tests.rs"]
mod tests;
