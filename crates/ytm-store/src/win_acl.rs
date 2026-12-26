//! Windows owner-only DACL for credential files (`auth.json`, `cookies.txt`).
//!
//! The DACL is *protected* (no inherited ACEs) and grants full control only to the *current user's
//! SID* and `SYSTEM`. The SID is named explicitly instead of using Owner Rights (`OW`): when the
//! process is elevated, files are owned by `BUILTIN\Administrators`, and an `OW`-only ACE would lock
//! the same user out of their own `auth.json` in a later unelevated run. This is the Windows
//! analogue of Unix `0600`.
//!
//! `unsafe` FFI here is a deliberate, security-justified deviation from the "no `unsafe`" guideline
//! (`CLAUDE.md` section 2.9): there is no safe std API for NTFS ACLs and no new crate is allowed.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetTokenInformation,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// `\\?\C:\x` -> `C:\x`, `\\?\UNC\srv\share\x` -> `\\srv\share\x`; the security APIs reject the
/// verbatim prefix with `ERROR_PATH_NOT_FOUND`.
fn strip_verbatim(path: &Path) -> std::path::PathBuf {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        return std::path::PathBuf::from(format!(r"\\{unc}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => std::path::PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// SID string (`S-1-5-21-...`) of the user this process runs as, elevated or not.
pub(crate) fn current_user_sid_string() -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: `token` receives a process-token handle that is closed below on every path.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        let mut needed = 0u32;
        // SAFETY: size probe call; a null buffer with length 0 is the documented way to ask.
        unsafe { GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut needed) };
        if needed == 0 {
            return Err(io::Error::last_os_error());
        }
        // 8-byte aligned buffer: TOKEN_USER contains pointers.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: `buf` is at least `needed` bytes and suitably aligned for TOKEN_USER.
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                buf.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: GetTokenInformation(TokenUser) filled `buf` with a TOKEN_USER.
        let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        let mut wide_sid: *mut u16 = ptr::null_mut();
        // SAFETY: `sid` points into `buf`, still alive; `wide_sid` is LocalAlloc'd on success.
        if unsafe { ConvertSidToStringSidW(sid, &mut wide_sid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: NUL-terminated UTF-16 string returned by the call above.
        let len = (0..)
            .take_while(|&i| unsafe { *wide_sid.add(i) } != 0)
            .count();
        let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(wide_sid, len) });
        unsafe { LocalFree(wide_sid.cast()) };
        Ok(text)
    })();
    // SAFETY: `token` was opened above.
    unsafe { CloseHandle(token) };
    result
}

/// Replace the file's DACL with a protected DACL for the current user SID and `SYSTEM` only.
pub(crate) fn restrict_to_owner(path: &Path) -> io::Result<()> {
    let sddl = wide(std::ffi::OsStr::new(&format!(
        "D:P(A;;FA;;;{})(A;;FA;;;SY)",
        current_user_sid_string()?
    )));
    let wpath = wide(strip_verbatim(path).as_os_str());
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `sddl` is NUL-terminated UTF-16; `sd` receives a LocalAlloc'd descriptor that is
    // freed with LocalFree below on every path after a successful conversion.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut present = 0;
    let mut defaulted = 0;
    let mut dacl: *mut ACL = ptr::null_mut();
    // SAFETY: `sd` is a valid descriptor produced above; out-pointers are valid locals.
    let got = unsafe { GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted) };
    let result = if got == 0 || present == 0 || dacl.is_null() {
        Err(io::Error::other("owner-only DACL missing from descriptor"))
    } else {
        // SAFETY: `wpath` is NUL-terminated; `dacl` points into `sd`, which is still alive.
        let rc = unsafe {
            SetNamedSecurityInfoW(
                wpath.as_ptr().cast_mut(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                dacl,
                ptr::null_mut(),
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(rc as i32))
        }
    };
    // SAFETY: `sd` was allocated by the conversion call with LocalAlloc.
    unsafe { LocalFree(sd) };
    result
}

/// Read back the file's DACL as an SDDL string (test verification only).
#[cfg(test)]
pub(crate) fn dacl_sddl(path: &Path) -> io::Result<String> {
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW,
    };
    let wpath = wide(strip_verbatim(path).as_os_str());
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `wpath` is NUL-terminated; `sd` receives a LocalAlloc'd descriptor freed below.
    let rc = unsafe {
        GetNamedSecurityInfoW(
            wpath.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut sd,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    let mut out: *mut u16 = ptr::null_mut();
    // SAFETY: `sd` is valid; `out` receives a LocalAlloc'd NUL-terminated UTF-16 string.
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut out,
            ptr::null_mut(),
        )
    };
    let result = if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: `out` is NUL-terminated; we only read up to the terminator.
        let len = (0..).take_while(|&i| unsafe { *out.add(i) } != 0).count();
        let slice = unsafe { std::slice::from_raw_parts(out, len) };
        let s = String::from_utf16_lossy(slice);
        unsafe { LocalFree(out.cast()) };
        Ok(s)
    };
    unsafe { LocalFree(sd) };
    result
}
