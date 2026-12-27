//! `config.toml` load/save policy: a damaged file is preserved, never silently replaced, and save
//! failures reach the Status Ribbon instead of being dropped.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use ytm_store::AppPaths;

use crate::state::{GuiAppConfig, WorkerEvent};

/// Config files that must not be overwritten this session (unreadable or un-quarantinable).
static SAVE_BLOCKED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

fn block_saves(path: &Path) {
    if let Ok(mut set) = SAVE_BLOCKED.lock() {
        set.get_or_insert_with(HashSet::new)
            .insert(path.to_path_buf());
    }
}

/// True while saving `path` would destroy a config the user may still want to recover.
#[must_use]
pub(crate) fn save_blocked(path: &Path) -> bool {
    SAVE_BLOCKED
        .lock()
        .ok()
        .is_some_and(|set| set.as_ref().is_some_and(|s| s.contains(path)))
}

/// Outcome of reading `config.toml`.
pub(crate) struct ConfigLoad {
    pub(crate) config: GuiAppConfig,
    /// User-visible explanation when the file was damaged, moved aside, or left untouched.
    pub(crate) notice: Option<String>,
}

pub(crate) fn load_config_checked(paths: &AppPaths) -> ConfigLoad {
    let path = paths.config_file();
    let mut notice = None;
    let mut cfg = match fs::read_to_string(&path) {
        Ok(text) => match toml::from_str::<GuiAppConfig>(&text) {
            Ok(cfg) => cfg,
            Err(parse) => {
                notice = Some(quarantine_with(&path, &parse.to_string(), |from, to| {
                    fs::rename(from, to)
                }));
                GuiAppConfig::default()
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => GuiAppConfig::default(),
        Err(e) => {
            // Possibly transient (AV lock, share hiccup): not proof of corruption, so keep the
            // file and refuse to overwrite it this session.
            tracing::error!(error = %e, "config.toml could not be read");
            block_saves(&path);
            notice = Some(format!(
                "config.toml could not be read ({e}); defaults are active and your settings will not be saved this session so the file is kept."
            ));
            GuiAppConfig::default()
        }
    };
    if cfg.enrichment.lastfm_api_key.is_none()
        && let Ok(val) =
            std::env::var("DALGA_LASTFM_API_KEY").or_else(|_| std::env::var("YTM_LASTFM_API_KEY"))
        && !val.trim().is_empty()
    {
        cfg.enrichment.lastfm_api_key = Some(val.trim().to_string());
    }
    ConfigLoad {
        config: cfg,
        notice,
    }
}

/// Load `config.toml`, reporting any problem through the Status Ribbon.
pub(crate) fn load_config_notify(paths: &AppPaths, evt_tx: &Sender<WorkerEvent>) -> GuiAppConfig {
    let loaded = load_config_checked(paths);
    if let Some(message) = loaded.notice {
        let _ = evt_tx.send(WorkerEvent::StatusToast { ok: false, message });
    }
    loaded.config
}

/// Save `config.toml`; a refused or failed save is reported instead of discarded (`false`).
pub(crate) fn save_config(
    paths: &AppPaths,
    cfg: &GuiAppConfig,
    evt_tx: &Sender<WorkerEvent>,
) -> bool {
    if let Err(e) = crate::auth_store::save_gui_config(paths, cfg) {
        tracing::error!(error = %e, "saving config.toml failed");
        let _ = evt_tx.send(WorkerEvent::StatusToast {
            ok: false,
            message: format!("Settings could not be saved: {e}"),
        });
        return false;
    }
    true
}

/// The settings a person changes on purpose, for comparison: everything except the values in
/// [`background_values_changed`].
fn deliberate_settings(cfg: &GuiAppConfig) -> Option<String> {
    let defaults = GuiAppConfig::default();
    toml::to_string(&GuiAppConfig {
        ui_scale: defaults.ui_scale,
        recent_searches: defaults.recent_searches,
        mini_player_layouts: defaults.mini_player_layouts,
        nav_collapsed: defaults.nav_collapsed,
        inspect_columns: Box::new(crate::views::inspect_columns::ColumnPreferences {
            order: Vec::new(),
            visible: Default::default(),
            widths: Default::default(),
            cover: true,
            compact: false,
            track_id: false,
            v2_schema: true,
        }),
        system_check_done: defaults.system_check_done,
        app_mode: defaults.app_mode,
        last_view: defaults.last_view,
        theme_mode: defaults.theme_mode,
        ..cfg.clone()
    })
    .ok()
}

/// Values the UI writes while it is used (zoom, layout, recent searches); saved without a message.
fn background_values_changed(old: &GuiAppConfig, new: &GuiAppConfig) -> bool {
    old.ui_scale != new.ui_scale
        || old.recent_searches != new.recent_searches
        || old.mini_player_layouts != new.mini_player_layouts
        || old.nav_collapsed != new.nav_collapsed
        || old.inspect_columns != new.inspect_columns
        || old.system_check_done != new.system_check_done
        || old.app_mode != new.app_mode
        || old.last_view != new.last_view
        || old.theme_mode != new.theme_mode
}

/// Keep the open view. It is written often, so it says nothing, not even on failure.
pub(crate) fn save_last_view(state: &mut crate::worker::BackendState, view: String) {
    if state.config.last_view.as_ref() == Some(&view) {
        return;
    }
    state.config.last_view = Some(view);
    if let Err(e) = crate::auth_store::save_gui_config(&state.paths, &state.config) {
        tracing::warn!(error = %e, "the open view could not be saved");
    }
}

/// Apply and save the UI's settings. The UI already shows them, so only what it cannot know is
/// answered; the whole config is never echoed back (it would undo edits made in the meantime).
pub(crate) fn apply_update(
    state: &mut crate::worker::BackendState,
    cfg: GuiAppConfig,
    tx: &Sender<WorkerEvent>,
) {
    let old = std::mem::replace(&mut state.config, cfg);
    let new = &state.config;
    let background_only = deliberate_settings(&old) == deliberate_settings(new)
        && background_values_changed(&old, new);
    let folders_changed = old.watched_folders != new.watched_folders;
    // Radio/Local starts never read credentials; the first switch to a YouTube mode does.
    if state.client.is_none()
        && !crate::worker_exec::youtube_enabled(&old)
        && crate::worker_exec::youtube_enabled(new)
    {
        state.client = crate::worker_exec::load_saved_client(&state.paths, new)
            .ok()
            .map(std::sync::Arc::new);
    }
    let saved = save_config(&state.paths, &state.config, tx);
    crate::worker::emit_audio_config(state, tx);
    let _ = tx.send(WorkerEvent::MutationPolicyLoaded(
        state.config.mutation_policy,
    ));
    let _ = tx.send(WorkerEvent::GuiConfigSaved { folders_changed });
    if saved && !background_only {
        let _ = tx.send(WorkerEvent::StatusToast {
            ok: true,
            message: "Settings saved to config.toml.".to_string(),
        });
    }
}

/// Forward a "credentials could not be restricted to your user" warning to the Status Ribbon.
pub(crate) fn flush_protection_warning(evt_tx: &Sender<WorkerEvent>) {
    if let Some(message) = ytm_store::take_secret_protection_warning() {
        let _ = evt_tx.send(WorkerEvent::StatusToast { ok: false, message });
    }
}

/// First unused `config.toml.bad[.N]` name; existing backups are never overwritten.
fn free_backup_name(path: &Path) -> Option<PathBuf> {
    (0..1000u32)
        .map(|n| {
            if n == 0 {
                path.with_extension("toml.bad")
            } else {
                path.with_extension(format!("toml.bad.{n}"))
            }
        })
        .find(|candidate| !candidate.exists())
}

/// Move an unparsable `config.toml` aside. If that fails the file is left in place and saving is
/// blocked, so the next settings change cannot overwrite it.
pub(crate) fn quarantine_with(
    path: &Path,
    reason: &str,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> String {
    tracing::error!(%reason, "config.toml is invalid; using defaults");
    let outcome = match free_backup_name(path) {
        Some(target) => rename(path, &target)
            .map(|()| target)
            .map_err(|e| e.to_string()),
        None => Err("too many config.toml.bad backups already exist".to_string()),
    };
    match outcome {
        Ok(target) => format!(
            "config.toml could not be read ({reason}); defaults are active and the old file was kept as {}",
            target.display()
        ),
        Err(why) => {
            block_saves(path);
            format!(
                "config.toml could not be read ({reason}) and could not be backed up ({why}); defaults are active and settings will not be saved this session so the file is kept."
            )
        }
    }
}

#[cfg(test)]
#[path = "worker_config_tests.rs"]
mod tests;
