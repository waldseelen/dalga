//! SQLite helpers for staged copies of browser cookie databases (never the live, locked file).
//!
//! Both helpers open only the *copy* a caller staged in a private temp dir.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::error::StoreError;

/// How the YouTube auth cookies (`SAPISID`, `__Secure-3PAPISID`) of a Chromium cookie DB are stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChromiumAuthEncryption {
    /// App-bound encryption (`v20`): only the browser's elevation service can decrypt these.
    pub app_bound: usize,
    /// DPAPI + AES-GCM (`v10`): readable by `yt-dlp` as the same Windows user.
    pub legacy: usize,
    /// Stored in the clear (no `encrypted_value`).
    pub plain: usize,
}

impl ChromiumAuthEncryption {
    /// `true` when auth cookies exist and *none* can be decrypted outside the browser.
    #[must_use]
    pub fn only_app_bound(&self) -> bool {
        self.app_bound > 0 && self.legacy == 0 && self.plain == 0
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.app_bound + self.legacy + self.plain
    }
}

/// Merge a staged `-wal` into its main database file so tools that copy only the main file
/// (like `yt-dlp` for Firefox `cookies.sqlite`) still see the newest cookies.
pub fn checkpoint_staged_copy(db_copy: &Path) -> Result<(), StoreError> {
    let conn = Connection::open_with_flags(
        db_copy,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(())
}

/// Classify the stored encryption scheme of the Google/YouTube auth cookies in a Chromium DB copy.
pub fn chromium_auth_encryption(db_copy: &Path) -> Result<ChromiumAuthEncryption, StoreError> {
    let conn = Connection::open_with_flags(
        db_copy,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut stmt = conn.prepare(
        "SELECT hex(substr(encrypted_value, 1, 3)), count(*) FROM cookies \
         WHERE name IN ('SAPISID', '__Secure-3PAPISID') \
           AND (host_key LIKE '%youtube.com' OR host_key LIKE '%google.com') \
         GROUP BY 1",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    let mut out = ChromiumAuthEncryption::default();
    for row in rows {
        let (prefix, n) = row?;
        let n = usize::try_from(n).unwrap_or(0);
        match prefix.as_str() {
            "763230" => out.app_bound += n,
            "763130" | "763131" => out.legacy += n,
            "" => out.plain += n,
            _ => out.legacy += n,
        }
    }
    Ok(out)
}
