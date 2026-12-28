//! V2 playlist header: 88×88 cache-only mosaic cover, 24 pt semibold title, count & length,
//! primary Play, secondary Shuffle, `…` menu (all secondary/maintenance actions, Delete last with
//! confirmation), wrapped right-aligned filter box, and incomplete/failed fetch notices only.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui::{self, FontId, Vec2};
use ytm_core::{FetchCompleteness, FetchManifest, Playlist};

#[path = "inspect_cover.rs"]
mod cover;
use cover::{COVER_SIZE, paint_mosaic_cover};

use crate::artwork::ArtworkCache;
use crate::draft_cache::DraftCache;
use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::playlist_meta_modal::PlaylistMetaModal;
use crate::state::{GuiTab, SplitPaneState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_columns::{ColumnPreferences, render_columns_menu_items};
use crate::views::inspect_helpers::format_duration;
use crate::views::inspect_panels::{InspectPanels, show_delete_confirm_modal};
use crate::views::menu_layout;
use crate::views::tool_frame::current_lang;

pub(crate) struct InspectHeaderEnv<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub pl: &'a Playlist,
    pub manifest: Option<&'a FetchManifest>,
    pub editable: bool,
    pub loading_playlists: &'a mut HashSet<String>,
    pub playlist_cache: &'a mut HashMap<String, Playlist>,
    pub draft_cache: &'a mut DraftCache,
    pub split: &'a mut SplitPaneState,
    pub meta_modal: &'a mut Option<PlaylistMetaModal>,
    pub search: &'a mut String,
    pub focus_search: bool,
    pub artwork: &'a ArtworkCache,
    pub columns: &'a mut ColumnPreferences,
    pub panels: &'a mut InspectPanels,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub(crate) struct HeaderOutput {
    pub actions: Vec<PlayAction>,
    pub cols_changed: bool,
}

pub(crate) fn show_playlist_header(
    ui: &mut egui::Ui,
    env: &mut InspectHeaderEnv<'_>,
) -> HeaderOutput {
    let mut actions = Vec::new();
    let mut cols_changed = false;
    let total_secs: u64 = env
        .pl
        .tracks
        .iter()
        .filter_map(|t| t.duration_sec.map(u64::from))
        .sum();
    let avail_w = ui.available_width();
    let narrow = avail_w < 480.0;
    let compact_header = avail_w < 680.0;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XL;
        paint_mosaic_cover(ui, env.pl, env.artwork, env.pal);

        let filter_w = if narrow {
            0.0
        } else if compact_header {
            148.0
        } else {
            180.0
        };
        let info_w = if narrow {
            (avail_w - COVER_SIZE - tokens::SPACE_XL).max(120.0)
        } else {
            (avail_w - COVER_SIZE - tokens::SPACE_XL - filter_w - 36.0).max(180.0)
        };
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, COVER_SIZE),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
                // The row must know its height, or the buttons hang below the cover.
                let row = Vec2::new(ui.available_width(), tokens::PRIMARY_BTN_H);
                let row_layout = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(row, row_layout, |ui| {
                    ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                    let has_tracks = !env.pl.tracks.is_empty();
                    if buttons::primary(
                        ui,
                        env.pal,
                        Some(Icon::Play),
                        txt(env.lang, "Çal", "Play"),
                        has_tracks,
                    )
                    .clicked()
                    {
                        actions.push(PlayAction::PlayFromOrigin {
                            tracks: env.pl.tracks.clone(),
                            origin: ListOrigin::YouTubePlaylist {
                                playlist_id: env.pl.id.clone(),
                            },
                            start_idx: 0,
                        });
                    }
                    if buttons::secondary(
                        ui,
                        env.pal,
                        Some(Icon::Shuffle),
                        txt(env.lang, "Karıştır", "Shuffle"),
                        has_tracks,
                    )
                    .clicked()
                    {
                        actions.push(PlayAction::PlayPlaylistShuffledFrom {
                            tracks: env.pl.tracks.clone(),
                            origin: ListOrigin::YouTubePlaylist {
                                playlist_id: env.pl.id.clone(),
                            },
                        });
                    }
                    let more_out = show_more_menu(ui, env, &mut actions);
                    cols_changed |= more_out;
                });

                let count = env.pl.tracks.len();
                let unit = txt(env.lang, "şarkı", "tracks");
                let dur = format_duration(total_secs);
                let ro = if env.editable {
                    ""
                } else {
                    txt(env.lang, " · salt okunur", " · read-only")
                };
                ui.label(
                    egui::RichText::new(format!("{count} {unit} · {dur}{ro}"))
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(env.pal.text_muted),
                );

                let title_font =
                    FontId::new(tokens::FONT_PAGE_TITLE, crate::fonts::semibold_family());
                let title = ui.add(
                    egui::Label::new(
                        egui::RichText::new(&env.pl.title)
                            .font(title_font)
                            .color(env.pal.text_primary),
                    )
                    .truncate(),
                );
                title.on_hover_text(format!("ID: {}", env.pl.id));
            },
        );

        if !narrow {
            ui.allocate_ui_with_layout(
                Vec2::new((ui.available_width()).max(110.0), COVER_SIZE),
                egui::Layout::bottom_up(egui::Align::Max),
                |ui| {
                    let row = Vec2::new(ui.available_width(), tokens::PRIMARY_BTN_H);
                    let row_layout = egui::Layout::right_to_left(egui::Align::Center);
                    ui.allocate_ui_with_layout(row, row_layout, |ui| {
                        show_filter_box(
                            ui,
                            env.lang,
                            env.search,
                            env.focus_search,
                            (filter_w - 28.0).max(96.0),
                        );
                    });
                },
            );
        }
    });

    if narrow {
        ui.add_space(tokens::SPACE_MD);
        show_filter_box(
            ui,
            env.lang,
            env.search,
            env.focus_search,
            (ui.available_width() - 36.0).max(120.0),
        );
    }

    show_incomplete_notice(ui, env.manifest, env.pal);
    show_delete_confirm_modal(
        ui,
        env.lang,
        env.pal,
        env.pl,
        env.panels,
        env.sync_queue,
        env.toast,
    );

    HeaderOutput {
        actions,
        cols_changed,
    }
}

fn show_filter_box(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    search: &mut String,
    focus_search: bool,
    width: f32,
) {
    search_box_with_clear(
        ui,
        "inspect_filter_box",
        search,
        txt(lang, "Filtrele...", "Filter..."),
        width,
        focus_search,
    );
}

fn show_more_menu(
    ui: &mut egui::Ui,
    env: &mut InspectHeaderEnv<'_>,
    actions: &mut Vec<PlayAction>,
) -> bool {
    let mut cols_changed = false;
    let resp = buttons::icon_button(
        ui,
        env.pal,
        Icon::More,
        txt(env.lang, "Diğer", "More"),
        false,
        true,
    );
    let popup_id = ui.make_persistent_id(("inspect_more_menu", &env.pl.id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(210.0);
            menu_layout::scroll(ui, |ui| {
                let lang = env.lang;
                if ui.button(txt(lang, "Yenile", "Refresh")).clicked() {
                    env.playlist_cache.remove(&env.pl.id);
                    env.draft_cache.invalidate_playlist(&env.pl.id);
                    if env.loading_playlists.insert(env.pl.id.clone()) {
                        let _ = env.cmd_tx.send(WorkerCmd::LoadPlaylist(env.pl.id.clone()));
                    }
                    ui.memory_mut(|m| m.close_popup());
                }
                let compare_label = if env.split.enabled {
                    txt(lang, "Karşılaştırmayı Kapat", "Close Compare")
                } else {
                    txt(lang, "Karşılaştır", "Compare")
                };
                if ui.button(compare_label).clicked() {
                    env.split.enabled = !env.split.enabled;
                    ui.memory_mut(|m| m.close_popup());
                }
                if env.editable
                    && ui
                        .button(txt(lang, "Bilgileri Düzenle", "Edit Details"))
                        .clicked()
                {
                    *env.meta_modal = Some(PlaylistMetaModal::new(
                        env.pl.id.clone(),
                        env.pl.title.clone(),
                        env.pl.description.clone().unwrap_or_default(),
                        env.pl.privacy,
                    ));
                    ui.memory_mut(|m| m.close_popup());
                }
                ui.separator();
                if ui.button(txt(lang, "Hızlı ekle", "Quick Add")).clicked() {
                    env.panels.quick_add = !env.panels.quick_add;
                    ui.memory_mut(|m| m.close_popup());
                }
                if ui
                    .button(txt(lang, "Sıraya git", "Go to position"))
                    .clicked()
                {
                    env.panels.jump = !env.panels.jump;
                    ui.memory_mut(|m| m.close_popup());
                }
                if ui
                    .button(txt(lang, "Yedekle ve dışa aktar", "Backup & Export"))
                    .clicked()
                {
                    env.panels.export = !env.panels.export;
                    ui.memory_mut(|m| m.close_popup());
                }
                ui.separator();
                menu_layout::section(ui, txt(lang, "Sütunlar", "Columns"), |ui| {
                    cols_changed |= render_columns_menu_items(ui, lang, env.columns);
                });
                menu_layout::section(ui, txt(lang, "Liste araçları", "Playlist tools"), |ui| {
                    for tab in [
                        GuiTab::Dedupe,
                        GuiTab::Sort,
                        GuiTab::Health,
                        GuiTab::SmartRoute,
                        GuiTab::GenreSplit,
                    ] {
                        if ui.button(tab.label(lang)).clicked() {
                            actions.push(PlayAction::OpenTab(tab));
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                });
                if env.editable {
                    ui.separator();
                    let del_text = egui::RichText::new(txt(lang, "Listeyi Sil", "Delete Playlist"))
                        .color(env.pal.status_err);
                    if ui.button(del_text).clicked() {
                        env.panels.confirm_delete = true;
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            });
        },
    );
    cols_changed
}

fn show_incomplete_notice(ui: &mut egui::Ui, manifest: Option<&FetchManifest>, pal: &Palette) {
    let tr = current_lang(ui.ctx()) == ResolvedLang::Tr;
    let Some(m) = manifest else {
        return;
    };
    let (color, msg) = match &m.completeness {
        FetchCompleteness::Complete => return,
        FetchCompleteness::Truncated {
            pages_fetched,
            max_pages,
        } => (
            pal.status_err,
            if tr {
                format!(
                    "Listenin yalnız {pages_fetched}/{max_pages} sayfası okundu. Yenilenene kadar değiştirilemez."
                )
            } else {
                format!(
                    "Only {pages_fetched}/{max_pages} pages were read. The playlist is locked until it is refreshed."
                )
            },
        ),
        FetchCompleteness::Degraded { dropped_renderers } => (pal.status_err, {
            let count = dropped_renderers.len();
            if tr {
                format!("{count} öğe okunamadı. Liste yenilenene kadar değiştirilemez.")
            } else {
                format!(
                    "{count} item(s) could not be read. The playlist is locked until it is refreshed."
                )
            }
        }),
        FetchCompleteness::PartialHidden {
            declared,
            fetched,
            hidden_estimate,
        } => (
            pal.status_warn,
            if tr {
                format!(
                    "{declared} şarkıdan {fetched} tanesi okundu (yaklaşık {hidden_estimate} şarkı YouTube'da gizli veya kaldırılmış)."
                )
            } else {
                format!(
                    "{fetched} of {declared} songs were read (about {hidden_estimate} are hidden or unavailable on YouTube)."
                )
            },
        ),
    };
    ui.add_space(tokens::SPACE_SM);
    ui.horizontal(|ui| {
        paint_icon(ui, Icon::Warn, tokens::ICON_SM, color);
        ui.colored_label(color, msg);
    });
}
