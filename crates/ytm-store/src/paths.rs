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
        Ok(())
    }
}

/// Atomically write `bytes` to `path` via a same-directory temp file + rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| StoreError::Io {
        path: parent.display().to_string(),
        source,
    })?;

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));

    {
        let mut f = fs::File::create(&tmp_path).map_err(|source| StoreError::Io {
            path: tmp_path.display().to_string(),
            source,
        })?;
        f.write_all(bytes).map_err(|source| StoreError::Io {
            path: tmp_path.display().to_string(),
            source,
        })?;
        f.sync_all().map_err(|source| StoreError::Io {
            path: tmp_path.display().to_string(),
            source,
        })?;
    }

    fs::rename(&tmp_path, path).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

/// Write sensitive credentials atomically and restrict permissions per OS (`0600` on Unix).
pub fn write_secret_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_atomic(path, bytes)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, perms).map_err(|source| StoreError::Io {
            path: path.display().to_string(),
            source,
        })?;
    }

    #[cfg(windows)]
    {
        tracing::warn!(
            path = %path.display(),
            "credentials saved on Windows; verify user-scoped NTFS ACLs restrict file access"
        );
    }

    Ok(())
}
