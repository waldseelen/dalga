//! Collapsible filter & create controls for the sidebar Playlists section.

use eframe::egui;

use ytm_core::PlaylistSummary;

use crate::i18n::{Key, tr, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::sidebar::SidebarCtx;
use crate::state::{AsyncState, GuiTab, SidebarSearchMode, WorkerCmd};
use crate::views::buttons;

pub(crate) fn render_filter_controls(ui: &mut egui::Ui, ctx: &mut SidebarCtx<'_>) {
    let lang = ctx.lang;
    let hint = match *ctx.search_mode {
        SidebarSearchMode::Playlists => tr(lang, Key::SidebarFilterHint),
        SidebarSearchMode::AllTracks => tr(lang, Key::SidebarTrackFilterHint),
    };
    let box_w = (ui.available_width() - 32.0).clamp(80.0, 220.0);
    search_box_with_clear(
        ui,
        "sidebar_filter_box",
        ctx.sidebar_filter,
        hint,
        box_w,
        ctx.focus_filter,
    );
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(
            ctx.search_mode,
            SidebarSearchMode::Playlists,
            tr(lang, Key::SidebarLists),
        );
        ui.selectable_value(
            ctx.search_mode,
            SidebarSearchMode::AllTracks,
            tr(lang, Key::SidebarAllTracks),
        );
    });
    if buttons::quiet(
        ui,
        ctx.palette,
        Some(Icon::ListMusic),
        txt(lang, "Düzenleyici", "Organizer"),
        true,
    )
    .on_hover_text(txt(
        lang,
        "İki panelli liste düzenleyiciyi aç",
        "Open the two-pane playlist Organizer",
    ))
    .clicked()
    {
        crate::views::repertoire_tree::request_open(ui.ctx());
        *ctx.search_mode = SidebarSearchMode::AllTracks;
        *ctx.active_tab = GuiTab::Inspector;
    }
    if *ctx.search_mode == SidebarSearchMode::AllTracks {
        let total_pl = ctx.library.data().map_or(0, Vec::len);
        let cached_pl = ctx.library.data().map_or(0, |list| {
            list.iter()
                .filter(|p| ctx.playlist_cache.contains_key(&p.id))
                .count()
        });
        ui.horizontal(|ui| {
            ui.small(format!(
                "{}: {cached_pl}/{total_pl}",
                txt(lang, "Taranan", "Indexed")
            ));
            if ui
                .small_button(txt(lang, "Hepsini Tara", "Index All"))
                .clicked()
            {
                let _ = ctx
                    .cmd_tx
                    .send(WorkerCmd::IndexAllPlaylists { missing_only: true });
            }
        });
    }
}

pub(crate) fn render_create_control(ui: &mut egui::Ui, ctx: &mut SidebarCtx<'_>) {
    let lang = ctx.lang;
    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 40.0).clamp(72.0, 200.0);
        let resp = ui.add(
            egui::TextEdit::singleline(ctx.new_playlist_title)
                .hint_text(tr(lang, Key::SidebarNewPlaylistHint))
                .desired_width(input_w),
        );
        let enter_create = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let btn_clicked = buttons::icon_button(
            ui,
            ctx.palette,
            Icon::Check,
            tr(lang, Key::SidebarStageCreate),
            false,
            true,
        )
        .clicked();
        let title = ctx.new_playlist_title.trim().to_string();
        if !title.is_empty() && (enter_create || btn_clicked) {
            let eid = ctx
                .sync_queue
                .push(crate::sync_queue::StagedOp::CreatePlaylist {
                    title: title.clone(),
                    description: crate::notices::localize(
                        lang,
                        &format!("Created by {}", crate::brand::APP_NAME),
                    )
                    .into_owned(),
                    privacy: ytm_core::PlaylistPrivacy::Private,
                    tracks: Vec::new(),
                });
            *ctx.toast = Some(ToastState::staged(
                format!("Added new playlist '{title}' to Changes."),
                Some(eid),
            ));
            *ctx.sync_drawer_open = true;
            ctx.new_playlist_title.clear();
            ctx.ui_state.create_open = false;
        } else if btn_clicked && title.is_empty() {
            resp.request_focus();
        }
    });
}

/// Why there are no rows. `Loading` and `Failed` say so themselves.
pub(crate) fn empty_note(
    library: &AsyncState<Vec<PlaylistSummary>>,
    no_account: bool,
) -> Option<Key> {
    match library {
        AsyncState::Idle if no_account => Some(Key::AccountNotConnected),
        AsyncState::Idle => Some(Key::StatusUnchecked),
        AsyncState::Ready(list) if list.is_empty() => Some(Key::SidebarNoLists),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_sidebar_always_has_a_reason() {
        let note = |library| empty_note(&library, false);
        assert_eq!(note(AsyncState::Idle), Some(Key::StatusUnchecked));
        assert_eq!(
            empty_note(&AsyncState::Idle, true),
            Some(Key::AccountNotConnected)
        );
        assert_eq!(
            note(AsyncState::Ready(Vec::new())),
            Some(Key::SidebarNoLists)
        );
        assert_eq!(note(AsyncState::Loading("...".into())), None);
        assert_eq!(note(AsyncState::Failed("x".into())), None);
    }
}
