use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use serde_json::{Value, json};

use crate::auth_store::AudioQuality;
use crate::player::{PlaybackErrorKind, PlayerSnapshot};
use crate::player_ipc::{
    classify_mpv_log_error, cleanup_ipc_endpoint, default_ipc_endpoint, read_mpv_log_tail,
    resolve_mpv_binary, spawn_ipc_reader, write_json_line,
};
use crate::player_ipc_channel::{CommandPipe, connect_mpv_ipc};
use crate::player_preload::{ANON_AUDIO_CLIENTS, SIGNED_IN_CLIENTS};
use crate::process_util::silent_std_command;

use super::{MpvRuntime, set_spawn_error};

struct MpvProcess {
    child: Child,
    commands: CommandPipe,
    ipc_endpoint: String,
    #[cfg(windows)]
    _job: Option<crate::process_util::WinJobObject>,
}

impl MpvProcess {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn shutdown(&mut self) {
        self.commands.quit();
        let _ = self.child.kill();
        let _ = self.child.wait();
        cleanup_ipc_endpoint(&self.ipc_endpoint);
    }
}

pub(super) struct RealMpvRuntime {
    ipc_endpoint: String,
    log_path: PathBuf,
    proc: Option<MpvProcess>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    ctx: Option<egui::Context>,
}

impl RealMpvRuntime {
    pub(super) fn new(snapshot: Arc<Mutex<PlayerSnapshot>>, ctx: Option<egui::Context>) -> Self {
        Self {
            ipc_endpoint: default_ipc_endpoint(std::process::id()),
            log_path: std::env::temp_dir().join("dalga-mpv.log"),
            proc: None,
            snapshot,
            ctx,
        }
    }
}

impl MpvRuntime for RealMpvRuntime {
    fn is_alive(&mut self) -> bool {
        self.proc.as_mut().is_some_and(MpvProcess::is_alive)
    }

    fn spawn(
        &mut self,
        vol: f64,
        cookie_jar: Option<&Path>,
        quality: AudioQuality,
        video_mode: bool,
    ) -> Result<(), PlaybackErrorKind> {
        let cfg = MpvSpawnConfig {
            ipc_endpoint: &self.ipc_endpoint,
            log_path: &self.log_path,
            initial_vol: vol,
            cookie_jar,
            quality,
            video_mode,
        };
        match spawn_mpv(&cfg, &self.snapshot, &self.ctx) {
            Ok(p) => {
                self.proc = Some(p);
                Ok(())
            }
            Err(err) => Err(classify_mpv_log_error(
                &read_mpv_log_tail(&self.log_path),
                &err,
            )),
        }
    }

    fn send(&mut self, value: &Value) -> bool {
        let Some(proc) = self.proc.as_mut() else {
            return false;
        };
        match proc.commands.send(value) {
            Ok(()) => true,
            Err(err) => {
                // Raised here because most callers ignore a failed send. The next play finds no
                // process and starts a new one.
                if err.kind() == std::io::ErrorKind::TimedOut {
                    tracing::warn!("mpv stopped answering; killing it");
                    self.shutdown();
                    let message = "mpv stopped responding — press play to restart it".into();
                    set_spawn_error(
                        &self.snapshot,
                        self.ctx.as_ref(),
                        PlaybackErrorKind::Other(message),
                    );
                }
                false
            }
        }
    }

    fn shutdown(&mut self) {
        if let Some(mut old) = self.proc.take() {
            old.shutdown();
        }
    }
}

/// Pure mpv CLI argument builder per playback mode (audio-only vs borderless video window, Task 29.1).
pub(crate) fn build_mpv_args(
    ipc_endpoint: &str,
    log_path: &Path,
    initial_vol: f64,
    cookie_jar: Option<&Path>,
    quality: AudioQuality,
    video_mode: bool,
) -> Vec<String> {
    let mut args = if video_mode {
        vec![
            "--no-border".into(),
            "--force-window=yes".into(),
            "--vid=auto".into(),
            "--title=Dalga Video".into(),
            "--ytdl-format=bestvideo+bestaudio/best".into(),
        ]
    } else {
        vec![
            "--no-video".into(),
            "--force-window=no".into(),
            "--no-terminal".into(),
            "--audio-display=no".into(),
            "--keep-open=no".into(),
            "--title=Dalga".into(),
            format!("--ytdl-format={}", quality.ytdl_format()),
        ]
    };
    args.extend([
        "--audio-client-name=Dalga".into(),
        "--idle=yes".into(),
        "--really-quiet".into(),
        "--ytdl=yes".into(),
        "--cache=yes".into(),
        "--demuxer-max-bytes=32MiB".into(),
        "--demuxer-readahead-secs=20".into(),
        "--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_delay_max=5".into(),
        format!("--volume={initial_vol:.0}"),
        format!("--log-file={}", log_path.display()),
        format!("--input-ipc-server={ipc_endpoint}"),
    ]);
    if let Some(ytdlp) = crate::dep_check::resolve_tool_binary(crate::dep_check::DepKind::YtDlp) {
        args.push(format!("--script-opts=ytdl_hook-ytdl_path={ytdlp}"));
    }
    // Anonymous playback must keep yt-dlp's default clients: forcing `player_client=android`
    // returns "No video formats found" (measured, see PROGRESS). Audio only reorders them.
    if cookie_jar.is_none() && !video_mode {
        args.push(format!(
            "--ytdl-raw-options-append=extractor-args={ANON_AUDIO_CLIENTS}"
        ));
    }
    if let Some(jar) = cookie_jar {
        args.push(format!(
            "--ytdl-raw-options-append=extractor-args={SIGNED_IN_CLIENTS}"
        ));
        args.push(format!(
            "--ytdl-raw-options-append=cookies={}",
            jar.display()
        ));
    }
    args
}

struct MpvSpawnConfig<'a> {
    ipc_endpoint: &'a str,
    log_path: &'a Path,
    initial_vol: f64,
    cookie_jar: Option<&'a Path>,
    quality: AudioQuality,
    video_mode: bool,
}

fn spawn_mpv(
    cfg: &MpvSpawnConfig<'_>,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    ctx: &Option<egui::Context>,
) -> Result<MpvProcess, String> {
    cleanup_ipc_endpoint(cfg.ipc_endpoint);
    let mpv_bin = resolve_mpv_binary();
    let args = build_mpv_args(
        cfg.ipc_endpoint,
        cfg.log_path,
        cfg.initial_vol,
        cfg.cookie_jar,
        cfg.quality,
        cfg.video_mode,
    );
    let mut cmd = silent_std_command(&mpv_bin);
    cmd.args(&args).stdout(Stdio::null()).stderr(Stdio::null());
    // Prepend Dalga's managed `<data_dir>/bin` to child PATH so mpv discovers managed yt-dlp/ffmpeg.
    if let Some(bin_dir) = crate::dep_check::managed_bin_dir()
        && bin_dir.is_dir()
    {
        let mut paths = vec![bin_dir];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch mpv ({mpv_bin}): {e}"))?;
    tracing::info!(
        bin = %mpv_bin,
        pid = child.id(),
        ipc = %cfg.ipc_endpoint,
        video_mode = cfg.video_mode,
        "Spawned mpv process"
    );
    #[cfg(windows)]
    let job = crate::process_util::WinJobObject::attach_child(&child);

    let (mut events, commands) = connect_mpv_ipc(cfg.ipc_endpoint, Duration::from_secs(4))
        .map_err(|err| {
            let _ = child.kill();
            let _ = child.wait();
            format!("mpv IPC connect failed: {err}")
        })?;
    // On Windows mpv opens a media session of its own that hides Dalga's (raw stream name, no
    // next/previous). Sent as a command: an mpv too old to know the option would refuse to start.
    if cfg!(windows) {
        let _ = write_json_line(
            &mut events,
            &json!({ "command": ["set_property", "media-controls", false] }),
        );
    }
    let props = [
        "time-pos",
        "duration",
        "pause",
        "core-idle",
        "audio-codec-name",
        "audio-bitrate",
        "media-title",
        "audio-out-params",
    ];
    for (idx, prop) in props.iter().enumerate() {
        let _ = write_json_line(
            &mut events,
            &json!({ "command": ["observe_property", idx + 1, prop] }),
        );
    }
    let _ = write_json_line(
        &mut events,
        &json!({ "command": ["request_log_messages", "warn"] }),
    );
    // Nothing writes to `events` from here on.
    spawn_ipc_reader(
        events,
        Arc::clone(snapshot),
        ctx.clone(),
        cfg.log_path.to_path_buf(),
        child.id(),
    );
    Ok(MpvProcess {
        child,
        commands,
        ipc_endpoint: cfg.ipc_endpoint.to_string(),
        #[cfg(windows)]
        _job: job,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::player::PlayerState;

    #[test]
    fn anonymous_playback_keeps_the_default_player_clients() {
        let log = PathBuf::from("/tmp/mpv.log");
        let anon = build_mpv_args(
            "/tmp/mpv.sock",
            &log,
            80.0,
            None,
            AudioQuality::AutoPremium,
            false,
        );
        assert!(
            anon.iter()
                .filter(|a| a.contains("player_client"))
                .all(|a| a.ends_with("=visionos,default"))
        );
        let jar = PathBuf::from("/tmp/cookies.txt");
        let signed_in = build_mpv_args(
            "/tmp/mpv.sock",
            &log,
            80.0,
            Some(&jar),
            AudioQuality::AutoPremium,
            false,
        );
        assert!(signed_in.iter().any(|a| a.contains("player_client")));
        assert!(signed_in.iter().any(|a| a.contains("cookies=")));
    }

    #[test]
    fn build_mpv_args_switches_flags_per_audio_and_video_mode() {
        let log = PathBuf::from("/tmp/mpv.log");
        let audio = build_mpv_args(
            "/tmp/mpv.sock",
            &log,
            80.0,
            None,
            AudioQuality::AutoPremium,
            false,
        );
        assert!(audio.iter().any(|a| a == "--no-video"));
        assert!(audio.iter().any(|a| a == "--audio-client-name=Dalga"));
        assert!(audio.iter().any(|a| a == "--title=Dalga"));
        assert!(!audio.iter().any(|a| a == "--no-border"));

        let video = build_mpv_args(
            "/tmp/mpv.sock",
            &log,
            80.0,
            None,
            AudioQuality::AutoPremium,
            true,
        );
        assert!(video.iter().any(|a| a == "--no-border"));
        assert!(video.iter().any(|a| a == "--force-window=yes"));
        assert!(video.iter().any(|a| a == "--vid=auto"));
        assert!(video.iter().any(|a| a == "--audio-client-name=Dalga"));
        assert!(video.iter().any(|a| a == "--title=Dalga Video"));
        assert!(!video.iter().any(|a| a == "--no-video"));
    }

    #[cfg(windows)]
    #[test]
    fn a_hung_mpv_is_killed_and_shown_as_a_playback_error() {
        let (_server, stream) = crate::player_ipc_channel::tests::hung_mpv("runtime");
        let snapshot = Arc::new(Mutex::new(PlayerSnapshot::default()));
        let mut runtime = RealMpvRuntime::new(Arc::clone(&snapshot), None);
        // Any process that stays up stands in for mpv.
        let child = silent_std_command("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("ping");
        runtime.proc = Some(MpvProcess {
            child,
            commands: CommandPipe::new(stream, Duration::from_millis(200)).expect("pipe"),
            ipc_endpoint: String::new(),
            _job: None,
        });
        assert!(runtime.is_alive());
        assert!(!runtime.send(&json!({ "command": ["stop"] })));
        assert!(!runtime.is_alive(), "the next play must start a new mpv");
        let state = snapshot.lock().expect("lock").state.clone();
        assert!(
            matches!(&state, PlayerState::Error(m) if m.contains("stopped responding")),
            "{state:?}"
        );
    }
}
