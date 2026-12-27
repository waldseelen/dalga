//! Shows Dalga's icon, not mpv's, in the Windows volume mixer.
//!
//! mpv names its own executable as the icon of the audio session it opens, and has no option to
//! change that. Windows lets any process of the same user set the icon of a session, so Dalga sets
//! it each time mpv opens an audio output (which starts from mpv's icon again).

/// Give the audio sessions of process `pid` Dalga's icon. Returns at once; best effort.
#[cfg(not(windows))]
pub(crate) fn brand_player(_pid: u32) {}

/// Give the audio sessions of process `pid` Dalga's icon. Returns at once; best effort.
#[cfg(windows)]
pub(crate) fn brand_player(pid: u32) {
    let spawned = std::thread::Builder::new()
        .name("dalga-audio-icon".into())
        .spawn(move || match imp::set_icon(pid) {
            Ok(0) => tracing::debug!(pid, "No audio session of mpv to give an icon"),
            Ok(_) => {}
            Err(err) => tracing::debug!(%err, "Volume mixer icon was not set"),
        });
    if let Err(err) = spawned {
        tracing::debug!(%err, "Volume mixer icon thread did not start");
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        MMDeviceEnumerator, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::core::{HSTRING, Interface, Result};

    /// Leaves COM on this thread when dropped, after every interface taken from it.
    struct Com;

    impl Com {
        fn enter() -> Result<Self> {
            // SAFETY: called once on a thread of our own and paired with the drop below.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
            Ok(Self)
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: only constructed after a successful `CoInitializeEx` on this thread.
            unsafe { CoUninitialize() };
        }
    }

    /// Number of sessions that got the icon. Every output is searched: mpv may use any of them.
    pub(super) fn set_icon(pid: u32) -> Result<usize> {
        let Ok(exe) = std::env::current_exe() else {
            return Ok(0);
        };
        // The first icon of `dalga.exe`, in the form Windows expects.
        let icon = HSTRING::from(format!("{},0", exe.display()));
        let _com = Com::enter()?;
        let mut done = 0;
        // SAFETY: plain COM calls on interfaces owned by this scope; `icon` outlives them.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for d in 0..outputs.GetCount()? {
                let manager: IAudioSessionManager2 = outputs.Item(d)?.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                for s in 0..sessions.GetCount()? {
                    let session: IAudioSessionControl2 = sessions.GetSession(s)?.cast()?;
                    if session.GetProcessId().is_ok_and(|p| p == pid) {
                        session.SetIconPath(&icon, std::ptr::null())?;
                        done += 1;
                    }
                }
            }
        }
        Ok(done)
    }
}
