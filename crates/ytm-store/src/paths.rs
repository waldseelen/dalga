use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use directories::ProjectDirs;

use crate::error::StoreError;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Cross-platform config, database, and snapshot directory layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    config_dir: PathBuf,
    data_dir: PathBuf,
}

impl AppPaths {
    /// Resolve OS-standard directories via `ProjectDirs`.
    ///
    /// Uses an empty qualifier/organization with application `dalga` so Windows resolves to
    /// single-level `%APPDATA%\dalga\config` and `%LOCALAPPDATA%\dalga\data` (no doubled
    /// `dalga\dalga` segment), while Linux stays `~/.config/dalga` and `~/.local/share/dalga`.
    pub fn from_project_dirs() -> Result<Self, StoreError> {
        // Explicit throwaway/portable root (used to run the real binary against a scratch profile
        // in tests and diagnostics without touching the user's data).
        if let Some(root) = std::env::var_os("DALGA_DATA_ROOT").filter(|v| !v.is_empty()) {
            return Ok(Self::from_root(root));
        }
        let dirs = ProjectDirs::from("", "", "dalga").ok_or(StoreError::ProjectDirUnavailable)?;
        Ok(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_local_dir().to_path_buf(),
        })
    }

    /// Construct isolated paths rooted under `root` (for tests and portable runs).
    #[must_use]
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
        }
    }

    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    #[must_use]
    pub fn auth_file(&self) -> PathBuf {
        self.config_dir.join("auth.json")
    }

    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    #[must_use]
    pub fn genres_file(&self) -> PathBuf {
        self.config_dir.join("genres.toml")
    }

    #[must_use]
    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("dalga.sqlite")
    }

    #[must_use]
    pub fn snapshots_dir(&self) -> PathBuf {
        self.data_dir.join("snapshots")
    }

    /// Managed runtime tools directory (`<data_dir>/bin`) for in-app downloaded `mpv`/`yt-dlp`/`ffmpeg`.
    #[must_use]
    pub fn bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    /// One-time migration of a legacy database into the new `dalga.sqlite` location.
    ///
    /// If `dalga.sqlite` does not yet exist but a legacy database does (the old doubled
    /// `dalga\dalga` path or the historical `ytm-architect` path), copy it once and return
    /// the source path so the caller can log the migration. Returns `None` when nothing moved.
    pub fn migrate_legacy_db(&self) -> Option<PathBuf> {
        let new = self.db_file();
        if new.exists() {
            return None;
        }
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(d) = ProjectDirs::from("io", "dalga", "dalga") {
            let base = d.data_local_dir();
            candidates.push(base.join("ytm.sqlite"));
            candidates.push(base.join("dalga.sqlite"));
        }
        if let Some(d) = ProjectDirs::from("io", "ytm-architect", "ytm-architect") {
            candidates.push(d.data_local_dir().join("ytm.sqlite"));
        }
        for cand in candidates {
            if cand.is_file()
                && cand != new
                && let Some(parent) = new.parent()
                && fs::create_dir_all(parent).is_ok()
                && fs::copy(&cand, &new).is_ok()
            {
                return Some(cand);
            }
        }
        None
    }

    /// Create `config_dir`, `data_dir`, and `snapshots_dir` if absent.
    pub fn ensure_dirs(&self) -> Result<(), StoreError> {
        for dir in [&self.config_dir, &self.data_dir, &self.snapshots_dir()] {
            fs::create_dir_all(dir).map_err(|source| StoreError::Io {
                path: dir.display().to_string(),
                source,
            })?;
        }
        static SWEPT: std::sync::Once = std::sync::Once::new();
        SWEPT.call_once(|| {
            sweep_stale_secret_temps(&self.config_dir);
        });
        Ok(())
    }
}

/// Removes the temp file unless the write was committed (covers every early-return error path).
struct TempGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn io_err(path: &Path, source: std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.display().to_string(),
        source,
    }
}

static PROTECTION_WARNING: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Last "could not protect credentials file" message, if any (cleared on read) so the worker can
/// show it in the Status Ribbon instead of it only reaching the log.
pub fn take_secret_protection_warning() -> Option<String> {
    PROTECTION_WARNING.lock().ok().and_then(|mut w| w.take())
}

/// Create the temp file; for secrets it is private from its very first byte.
fn create_temp(tmp_path: &Path, secret: bool) -> Result<fs::File, StoreError> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if secret {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(tmp_path).map_err(|e| io_err(tmp_path, e))?;
    #[cfg(windows)]
    if secret && let Err(err) = crate::win_acl::restrict_to_owner(tmp_path) {
        // Volumes without ACL support (FAT/exFAT, some shares) cannot honour a DACL: keep the
        // login working but tell the user through the Status Ribbon channel.
        tracing::warn!(path = %tmp_path.display(), error = %err, "could not apply owner-only ACL");
        if let Ok(mut w) = PROTECTION_WARNING.lock() {
            *w = Some(format!(
                "Credentials were saved but could not be restricted to your user account ({err}). \
                 Check the permissions of {}.",
                tmp_path.parent().unwrap_or(tmp_path).display()
            ));
        }
    }
    #[cfg(not(any(unix, windows)))]
    let _ = secret;
    Ok(file)
}

fn write_atomic_with(path: &Path, bytes: &[u8], secret: bool) -> Result<(), StoreError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));
    let mut guard = TempGuard {
        path: tmp_path.clone(),
        armed: true,
    };

    let mut f = create_temp(&tmp_path, secret)?;
    f.write_all(bytes).map_err(|e| io_err(&tmp_path, e))?;
    f.sync_all().map_err(|e| io_err(&tmp_path, e))?;
    drop(f);
    // The temp keeps its (private) security descriptor across the rename.
    fs::rename(&tmp_path, path).map_err(|e| io_err(path, e))?;
    guard.armed = false;
    Ok(())
}

/// Atomically write `bytes` to `path` via a same-directory temp file + rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_atomic_with(path, bytes, false)
}

/// Write credentials atomically. The temp file is created `0600` on Unix / with a protected
/// owner-only DACL on Windows *before* any secret byte is written, and is removed on failure.
pub fn write_secret_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_atomic_with(path, bytes, true)
}

/// Remove leftover `.<name>.tmp.<pid>.<seq>` files from crashed writes (older than a minute and
/// not owned by this process). Credential temps hold plaintext cookies, so they must not linger.
pub fn sweep_stale_secret_temps(dir: &Path) -> usize {
    let me = std::process::id().to_string();
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((_, tail)) = name.strip_prefix('.').and_then(|n| n.split_once(".tmp.")) else {
            continue;
        };
        let mut parts = tail.split('.');
        let (pid, seq) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let numeric = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        if !numeric(pid) || !numeric(seq) || parts.next().is_some() || pid == me {
            continue;
        }
        let old_enough = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age >= std::time::Duration::from_secs(60));
        if old_enough && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod secret_tests {
    use super::*;

    fn leftover_temps(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .expect("read_dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp."))
            .collect()
    }

    #[test]
    fn failed_secret_write_removes_the_plaintext_temp_file() {
        let dir = tempfile::tempdir().expect("tmp");
        // A directory at the destination makes the final rename fail after the temp is written.
        let dest = dir.path().join("auth.json");
        fs::create_dir(&dest).expect("mkdir");
        let err = write_secret_file(&dest, b"{\"cookie\":\"SAPISID=secret\"}");
        assert!(err.is_err(), "rename onto a directory must fail");
        assert_eq!(leftover_temps(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn sweep_removes_only_old_foreign_temp_files() {
        let dir = tempfile::tempdir().expect("tmp");
        let old = dir.path().join(".auth.json.tmp.99999.1");
        let fresh = dir.path().join(".auth.json.tmp.99999.2");
        let mine = dir
            .path()
            .join(format!(".auth.json.tmp.{}.3", std::process::id()));
        let unrelated = dir.path().join(".gitignore.tmp.notes");
        let real = dir.path().join("auth.json");
        for f in [&old, &fresh, &mine, &unrelated, &real] {
            fs::write(f, b"x").expect("write");
        }
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        fs::File::options()
            .write(true)
            .open(&old)
            .and_then(|f| f.set_modified(long_ago))
            .expect("age the stale temp");
        assert_eq!(sweep_stale_secret_temps(dir.path()), 1);
        assert!(!old.exists());
        for kept in [&fresh, &mine, &unrelated, &real] {
            assert!(kept.exists(), "{} must survive", kept.display());
        }
    }

    #[cfg(unix)]
    #[test]
    fn secret_temp_is_created_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let tmp = dir.path().join(".t");
        create_temp(&tmp, true).expect("create");
        let mode = fs::metadata(&tmp).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[cfg(all(test, windows))]
mod acl_tests {
    use super::*;
    use crate::win_acl::{current_user_sid_string, dacl_sddl};

    fn assert_private(sddl: &str) {
        assert!(sddl.starts_with("D:P"), "DACL must be protected: {sddl}");
        // Windows abbreviates the built-in Administrator account (RID 500) to `LA`.
        let sid = current_user_sid_string().expect("own sid");
        let user = if sid.ends_with("-500") { "LA" } else { &sid };
        assert!(
            sddl.contains(&format!("(A;;FA;;;{user})")),
            "current user ACE: {sddl}"
        );
        assert!(sddl.contains(";;;SY)"), "SYSTEM ACE: {sddl}");
        for broad in [";;;OW)", ";;;BU)", ";;;AU)", ";;;WD)", ";;;IU)", ";;;BA)"] {
            assert!(!sddl.contains(broad), "unexpected ACE {broad}: {sddl}");
        }
    }

    #[test]
    fn secret_file_gets_protected_current_user_dacl_and_rewrites_keep_it() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("auth.json");
        write_secret_file(&path, b"{}").expect("write");
        assert_private(&dacl_sddl(&path).expect("read dacl"));
        write_secret_file(&path, b"{\"a\":1}").expect("rewrite");
        assert_private(&dacl_sddl(&path).expect("read dacl"));
        assert_eq!(fs::read(&path).expect("read"), b"{\"a\":1}");
        assert_eq!(take_secret_protection_warning(), None);
    }

    #[test]
    fn temp_file_is_private_before_any_secret_byte_is_written() {
        let dir = tempfile::tempdir().expect("tmp");
        let tmp = dir.path().join(".auth.json.tmp.1.1");
        let f = create_temp(&tmp, true).expect("create");
        assert_eq!(fs::metadata(&tmp).expect("meta").len(), 0, "still empty");
        assert_private(&dacl_sddl(&tmp).expect("read dacl"));
        drop(f);
    }

    #[test]
    fn verbatim_paths_are_accepted() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("cookies.txt");
        write_secret_file(&path, b"x").expect("write");
        let verbatim = format!(r"\\?\{}", path.display());
        crate::win_acl::restrict_to_owner(Path::new(&verbatim)).expect("verbatim path");
        assert_private(&dacl_sddl(Path::new(&verbatim)).expect("read via verbatim"));
    }
}
