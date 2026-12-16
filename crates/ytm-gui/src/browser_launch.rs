use crate::process_util::silent_std_command;

/// Construct `(program, args)` to open `url` cross-platform without spawning a process.
#[must_use]
pub fn build_open_url_command(url: &str, preferred_browser: Option<&str>) -> (String, Vec<String>) {
    if let Some(browser) = preferred_browser.map(str::trim).filter(|s| !s.is_empty()) {
        return (browser.to_string(), vec![url.to_string()]);
    }
    #[cfg(target_os = "windows")]
    {
        (
            "cmd".to_string(),
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                url.to_string(),
            ],
        )
    }
    #[cfg(target_os = "macos")]
    {
        ("open".to_string(), vec![url.to_string()])
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        ("xdg-open".to_string(), vec![url.to_string()])
    }
}

/// Launch `url` in the system default or configured browser without blocking.
pub fn open_url_in_browser(url: &str, preferred_browser: Option<&str>) -> std::io::Result<()> {
    #[cfg(windows)]
    if preferred_browser.map(str::trim).is_none_or(str::is_empty) {
        return crate::process_util::open_url_shell(url);
    }
    let (prog, args) = build_open_url_command(url, preferred_browser);
    silent_std_command(prog).args(args).spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_open_url_command_uses_override_or_os_launcher() {
        let (prog, args) = build_open_url_command("https://music.youtube.com/", Some("brave"));
        assert_eq!(prog, "brave");
        assert_eq!(args, vec!["https://music.youtube.com/"]);

        let (def_prog, def_args) = build_open_url_command("https://music.youtube.com/", None);
        if cfg!(target_os = "windows") {
            assert_eq!(def_prog, "cmd");
            assert!(def_args.contains(&"start".to_string()));
        } else if cfg!(target_os = "macos") {
            assert_eq!(def_prog, "open");
        } else {
            assert_eq!(def_prog, "xdg-open");
            assert_eq!(def_args, vec!["https://music.youtube.com/"]);
        }
    }
}
