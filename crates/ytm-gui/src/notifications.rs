#[cfg(target_os = "linux")]
use std::process::Stdio;

use crate::brand::APP_NAME;
use crate::i18n::{ResolvedLang, resolve_lang, txt};
#[cfg(target_os = "linux")]
use crate::process_util::silent_std_command;
use crate::state::GuiAppConfig;

#[must_use]
fn build_notify_args<'a>(lang: ResolvedLang, title: &'a str, artist: &'a str) -> (&'a str, String) {
    let body = if artist.trim().is_empty() {
        txt(lang, "Şimdi çalıyor", "Now playing").to_string()
    } else {
        artist.trim().to_string()
    };
    (title.trim(), body)
}

/// Send a non-blocking OS notification on track change when explicitly enabled.
/// Performs zero OS/process calls when `config.notifications_enabled` is `false`.
pub fn notify_track_change(config: &GuiAppConfig, title: &str, artist: &str) {
    if !config.notifications_enabled || title.trim().is_empty() {
        return;
    }
    let (summary, body) = build_notify_args(resolve_lang(config.ui_lang), title, artist);
    #[cfg(target_os = "linux")]
    {
        let _ = silent_std_command("notify-send")
            .args(["-a", APP_NAME, "--", summary, &body])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (APP_NAME, summary, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_track_change_disabled_does_nothing() {
        let config = GuiAppConfig {
            notifications_enabled: false,
            ..Default::default()
        };
        notify_track_change(&config, "Test Track", "Test Artist");
    }

    #[test]
    fn build_notify_args_handles_blank_artist() {
        assert_eq!(
            build_notify_args(ResolvedLang::En, "  Song  ", "  Artist  "),
            ("Song", "Artist".to_string())
        );
        assert_eq!(
            build_notify_args(ResolvedLang::En, "Song", "   "),
            ("Song", "Now playing".to_string())
        );
    }
}
