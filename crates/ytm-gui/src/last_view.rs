//! Reopen where the person left off: the tab, its sub-view and the open playlist, kept as one
//! string in `config.toml` ("radio:favorites", "inspector:PL…"). A value this build does not
//! know is ignored.

use std::time::{Duration, Instant};

use eframe::egui;
use ytm_core::{BROWSE_EXPLORE, BROWSE_HISTORY, BROWSE_HOME, BROWSE_LIKED_ALBUMS};

use crate::app::YtmGuiApp;
use crate::local_state::LocalSubView;
use crate::radio_state::RadioSubView;
use crate::state::{AppMode, GuiTab, WorkerCmd};

/// A burst of clicks is written once, this long after the last one.
const SETTLE: Duration = Duration::from_secs(1);

const TABS: [(GuiTab, &str); 18] = [
    (GuiTab::Browse, "browse"),
    (GuiTab::Radio, "radio"),
    (GuiTab::LocalLibrary, "local"),
    (GuiTab::Watch, "watch"),
    (GuiTab::Download, "download"),
    (GuiTab::Search, "search"),
    (GuiTab::QueueLyrics, "queue"),
    (GuiTab::Inspector, "inspector"),
    (GuiTab::Dedupe, "dedupe"),
    (GuiTab::SmartRoute, "smart-route"),
    (GuiTab::Sort, "sort"),
    (GuiTab::SetOps, "set-ops"),
    (GuiTab::Health, "health"),
    (GuiTab::GenreSplit, "genre-split"),
    (GuiTab::Snapshots, "snapshots"),
    (GuiTab::Sync, "sync"),
    (GuiTab::Auth, "auth"),
    (GuiTab::Settings, "settings"),
];
/// Sub-views other than the one a tab opens with.
const BROWSE: [(&str, &str); 3] = [
    (BROWSE_EXPLORE, "explore"),
    (BROWSE_HISTORY, "history"),
    (BROWSE_LIKED_ALBUMS, "albums"),
];
const RADIO: [(RadioSubView, &str); 4] = [
    (RadioSubView::Explore, "explore"),
    (RadioSubView::Favorites, "favorites"),
    (RadioSubView::Recent, "recent"),
    (RadioSubView::Search, "search"),
];
const LOCAL: [(LocalSubView, &str); 4] = [
    (LocalSubView::Albums, "albums"),
    (LocalSubView::Artists, "artists"),
    (LocalSubView::Playlists, "playlists"),
    (LocalSubView::Favorites, "favorites"),
];

/// Tabs that work on the playlist picked in the sidebar.
fn keeps_playlist(tab: GuiTab) -> bool {
    crate::studio_menu::workspace_uses_playlist_sidebar(tab)
        && !matches!(tab, GuiTab::Browse | GuiTab::Search | GuiTab::QueueLyrics)
}

struct View {
    tab: GuiTab,
    radio: RadioSubView,
    local: LocalSubView,
    browse: String,
    playlist: Option<String>,
}

impl View {
    fn of(app: &YtmGuiApp) -> Self {
        Self {
            tab: app.active_tab,
            radio: app.radio.sub_view,
            local: app.local_lib.sub_view,
            browse: app.browse_target.clone(),
            playlist: app.selected_playlist_id.clone(),
        }
    }

    /// Compared every frame, so without copying anything.
    fn is(&self, app: &YtmGuiApp) -> bool {
        self.tab == app.active_tab
            && self.radio == app.radio.sub_view
            && self.local == app.local_lib.sub_view
            && self.browse == app.browse_target
            && self.playlist == app.selected_playlist_id
    }

    fn encode(&self) -> String {
        let name = TABS
            .iter()
            .find(|(tab, _)| *tab == self.tab)
            .map_or("browse", |(_, name)| name);
        let sub = match self.tab {
            GuiTab::Browse => BROWSE
                .iter()
                .find(|(id, _)| *id == self.browse)
                .map(|(_, sub)| *sub),
            GuiTab::Radio => RADIO
                .iter()
                .find(|(view, _)| *view == self.radio)
                .map(|(_, sub)| *sub),
            GuiTab::LocalLibrary => LOCAL
                .iter()
                .find(|(view, _)| *view == self.local)
                .map(|(_, sub)| *sub),
            tab if keeps_playlist(tab) => self.playlist.as_deref(),
            _ => None,
        };
        sub.map_or_else(|| name.to_string(), |sub| format!("{name}:{sub}"))
    }
}

/// What the app keeps between frames to reopen and to resolve ahead.
#[derive(Default)]
pub(crate) struct Recall {
    view: ViewMemory,
    pub(crate) ahead: crate::play_ahead::Ahead,
}

#[derive(Default)]
struct ViewMemory {
    /// `None` until the config is loaded: nothing may be written before that.
    seen: Option<View>,
    write_at: Option<Instant>,
    /// Restored playlist, to be loaded once the library is there.
    reopen: Option<String>,
}

/// Pick the first tab: the saved view, else the saved mode's own.
pub(crate) fn open(app: &mut YtmGuiApp, mode: AppMode, saved: Option<&str>) {
    app.active_tab = mode.tab();
    if let Some(saved) = saved {
        apply(app, saved);
    }
    app.nav_history =
        crate::navigation::NavHistory::new(app.active_tab, app.selected_playlist_id.clone());
}

fn apply(app: &mut YtmGuiApp, saved: &str) {
    let (name, sub) = saved
        .split_once(':')
        .map_or((saved, None), |(name, sub)| (name, Some(sub)));
    let Some(&(tab, _)) = TABS.iter().find(|(_, known)| *known == name) else {
        return;
    };
    app.active_tab = tab;
    let Some(sub) = sub.filter(|sub| !sub.is_empty()) else {
        return;
    };
    match tab {
        GuiTab::Browse => {
            if let Some((id, _)) = BROWSE.iter().find(|(_, known)| *known == sub) {
                app.browse_target = (*id).to_string();
            } else {
                app.browse_target = BROWSE_HOME.to_string();
            }
        }
        GuiTab::Radio => {
            if let Some((view, _)) = RADIO.iter().find(|(_, known)| *known == sub) {
                app.radio.sub_view = *view;
            }
        }
        GuiTab::LocalLibrary => {
            if let Some((view, _)) = LOCAL.iter().find(|(_, known)| *known == sub) {
                app.local_lib.sub_view = *view;
            }
        }
        tab if keeps_playlist(tab) => {
            app.selected_playlist_id = Some(sub.to_string());
            app.recall.view.reopen = Some(sub.to_string());
        }
        _ => {}
    }
}

/// Start following the view, once the config has arrived.
pub(crate) fn watch(app: &mut YtmGuiApp) {
    if app.recall.view.seen.is_none() {
        app.recall.view.seen = Some(View::of(app));
    }
}

/// The library arrived: load the restored playlist if no cached copy is shown.
pub(crate) fn library_loaded(app: &mut YtmGuiApp) {
    let Some(id) = app.recall.view.reopen.take() else {
        return;
    };
    if app.selected_playlist_id.as_ref() == Some(&id)
        && !app.playlist_cache.contains_key(&id)
        && app.loading_playlists.insert(id.clone())
    {
        let _ = app.cmd_tx.send(WorkerCmd::LoadPlaylist(id));
    }
}

/// Once a frame: write a changed view after it has settled, or at once when the app closes.
pub(crate) fn remember(app: &mut YtmGuiApp, ctx: &egui::Context) {
    let closing = app.explicit_quit || ctx.input(|i| i.viewport().close_requested());
    if let Some(after) = tick(app, Instant::now(), closing) {
        crate::win_hidden_pump::repaint_after(ctx, after);
    }
}

/// Returns how long until a pending write is due.
fn tick(app: &mut YtmGuiApp, now: Instant, closing: bool) -> Option<Duration> {
    if !app.recall.view.seen.as_ref()?.is(app) {
        app.recall.view.seen = Some(View::of(app));
        app.recall.view.write_at = Some(now + SETTLE);
    }
    let due = app.recall.view.write_at?;
    if now < due && !closing {
        return Some(due - now);
    }
    app.recall.view.write_at = None;
    let view = app.recall.view.seen.as_ref()?.encode();
    if app.gui_config.last_view.as_ref() != Some(&view) {
        app.gui_config.last_view = Some(view.clone());
        let _ = app.cmd_tx.send(WorkerCmd::SaveLastView(view));
    }
    None
}

#[cfg(test)]
#[path = "last_view_tests.rs"]
mod tests;
