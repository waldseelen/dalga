pub(crate) mod account_strip;
pub mod artist_harvest;
pub mod auth;
pub mod auth_import;
pub mod browse;
pub mod browse_rows;
pub mod buttons;
pub(crate) mod clock_label;
pub mod components;
pub mod connect_account;
pub mod context_menu;
pub mod context_menu_model;
pub mod dedupe;
pub mod dedupe_controls;
pub mod dedupe_state;
pub mod download;
pub mod download_queue;
pub mod genre_split;
pub mod genres_snapshots;
pub mod health;
pub mod home_cards;
pub mod home_explore_nav;
pub mod inspect;
pub mod inspect_actions;
pub mod inspect_columns;
pub mod inspect_header;
pub mod inspect_helpers;
pub mod inspect_panels;
pub mod inspect_rows;
pub mod inspect_sort;
pub mod inspect_toolbar;
pub mod layout_helpers;
pub mod local_library;
pub(crate) mod local_library_detail;
pub mod local_library_tables;
mod lyrics_feed;
pub mod lyrics_panel;
mod lyrics_panel_model;
pub(crate) mod lyrics_strip;
pub(crate) mod menu_layout;
pub mod metadata_links;
pub mod mini_player_search;
pub mod mini_player_view;
pub mod mode_picker;
pub mod player_bar;
pub(crate) mod playlist_picker;
pub(crate) mod playlist_preview;
pub mod queue_lyrics;
pub mod radio;
pub mod radio_explore;
pub mod radio_list;
pub mod repertoire_batch;
pub mod repertoire_target;
pub mod repertoire_tree;
pub mod search;
pub mod search_dropdown;
pub mod set_ops;
pub mod settings;
pub mod settings_diagnostics;
pub mod smart_route;
pub mod smart_route_bulk;
pub mod smart_route_drawer;
pub mod smart_route_stage;
pub mod smart_route_state;
pub mod smart_route_table;
pub mod sort;
pub mod splash;
pub mod split_diff;
pub mod split_pane;
pub mod staged_bar;
pub mod sync;
pub mod system_check;
pub(crate) mod tool_frame;
pub(crate) mod tool_labels;
pub mod track_row;
pub mod track_row_scroll;
pub mod watch;

use eframe::egui;

use crate::i18n::txt;
use crate::notices::localize;

#[cfg(test)]
mod inspect_move_tests;

pub fn async_banner(ui: &mut egui::Ui, loading: Option<&str>, error: Option<&str>) {
    let lang = tool_frame::current_lang(ui.ctx());
    if let Some(msg) = loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(localize(lang, msg));
        });
    }
    if let Some(err) = error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("{}: {}", txt(lang, "Hata", "Error"), localize(lang, err)),
        );
    }
}
