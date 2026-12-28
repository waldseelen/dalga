use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary};

use crate::media_source::PlayableItem;
use ytm_store::ExportFormat;

use crate::i18n::{ResolvedLang, txt};
use crate::state::{GuiTab, WorkerCmd};
use crate::views::tool_frame::current_lang;

/// Explicit keyboard focus owner preventing sidebar vs main-table Arrow/Enter collisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusPane {
    #[default]
    MainTable,
    Sidebar,
    Queue,
    Drawer,
    Modal,
}

/// Fuzzy `Ctrl+K` Command Palette jumping to any workspace, playlist, or core action.
#[allow(clippy::too_many_arguments)]
pub fn show_command_palette(
    ctx: &egui::Context,
    open: &mut bool,
    query: &mut String,
    playlists: &[PlaylistSummary],
    active_tab: &mut GuiTab,
    selected_playlist_id: &mut Option<String>,
    sync_drawer_open: &mut bool,
    loading_playlists: &mut HashSet<String>,
    playlist_cache: &HashMap<String, Playlist>,
    export_fmt: ExportFormat,
    export_dir: &str,
    current_track: Option<(&PlayableItem, u64)>,
    preferred_browser: Option<&str>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    if !*open {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        query.clear();
        return;
    }

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("cmd_palette_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(110));
            if resp.clicked() {
                *open = false;
                query.clear();
            }
        });

    let lang = current_lang(ctx);
    let needle = query.trim().to_lowercase();
    // A command is found by its name in either language or by its extra search words.
    let hit = |tr_s: &str, en_s: &str, words: &str| {
        needle.is_empty()
            || [tr_s, en_s, words]
                .iter()
                .any(|s| s.to_lowercase().contains(&needle))
    };
    let mut close_now = false;

    egui::Window::new(txt(lang, "Komutlar (Ctrl+K)", "Commands (Ctrl+K)"))
        .id(egui::Id::new("cmd_palette_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .fixed_size([460.0, 340.0])
        .anchor(egui::Align2::CENTER_TOP, [0.0, 72.0])
        .show(ctx, |ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(query)
                    .desired_width(f32::INFINITY)
                    .hint_text(txt(
                        lang,
                        "Liste, sayfa veya işlem yazın…",
                        "Type a playlist, page or action…",
                    )),
            );
            edit.request_focus();
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("cmd_palette_scroll")
                .show(ui, |ui| {
                    let pages = [
                        (GuiTab::Browse, "Ana sayfa ve Keşfet", "Home and Explore"),
                        (GuiTab::Search, "Arama", "Search"),
                        (
                            GuiTab::QueueLyrics,
                            "Sıra ve şarkı sözleri",
                            "Queue and lyrics",
                        ),
                        (
                            GuiTab::Inspector,
                            "Kitaplık ve listeler",
                            "Library and playlists",
                        ),
                        (GuiTab::Auth, "Hesap", "Account"),
                        (GuiTab::Settings, "Ayarlar", "Settings"),
                    ];
                    let tools = [
                        GuiTab::Dedupe,
                        GuiTab::SmartRoute,
                        GuiTab::Sort,
                        GuiTab::SetOps,
                        GuiTab::Health,
                        GuiTab::GenreSplit,
                        GuiTab::Snapshots,
                    ]
                    .map(|t| (t, t.label(ResolvedLang::Tr), t.label(ResolvedLang::En)));
                    let commands = pages
                        .iter()
                        .map(|p| (txt(lang, "Sayfa", "Page"), p))
                        .chain(tools.iter().map(|t| ("Studio", t)));
                    for (group, &(tab, tr_s, en_s)) in commands {
                        if hit(tr_s, en_s, group)
                            && ui
                                .selectable_label(
                                    false,
                                    format!("{group}: {}", txt(lang, tr_s, en_s)),
                                )
                                .clicked()
                        {
                            *active_tab = tab;
                            close_now = true;
                        }
                    }

                    if hit(
                        "Değişiklikler panelini aç / kapat (Ctrl+Shift+S)",
                        "Open / close the Changes panel (Ctrl+Shift+S)",
                        "sync drawer review dispatch",
                    ) && ui
                        .selectable_label(
                            false,
                            txt(
                                lang,
                                "Değişiklikler panelini aç / kapat (Ctrl+Shift+S)",
                                "Open / close the Changes panel (Ctrl+Shift+S)",
                            ),
                        )
                        .clicked()
                    {
                        *sync_drawer_open = !*sync_drawer_open;
                        close_now = true;
                    }
                    if hit(
                        "Kitaplığı yenile",
                        "Refresh the library",
                        "refresh library reload",
                    ) && ui
                        .selectable_label(
                            false,
                            txt(lang, "Kitaplığı yenile", "Refresh the library"),
                        )
                        .clicked()
                    {
                        let _ = cmd_tx.send(WorkerCmd::RefreshLibrary);
                        close_now = true;
                    }
                    if hit(
                        "Tüm listeleri yedekle",
                        "Back up all playlists",
                        "backup all export playlists snapshots",
                    ) && ui
                        .selectable_label(
                            false,
                            txt(lang, "Tüm listeleri yedekle", "Back up all playlists"),
                        )
                        .clicked()
                    {
                        let _ = cmd_tx.send(WorkerCmd::BackupPlaylist {
                            target: "all".to_string(),
                            format: export_fmt,
                            out_dir: PathBuf::from(export_dir.trim()),
                        });
                        close_now = true;
                    }
                    if let Some((track, pos_sec)) = current_track {
                        if hit(
                            "YouTube Music'te aç (Ctrl+O)",
                            "Open in YouTube Music (Ctrl+O)",
                            "open youtube music ctrl+o",
                        ) && ui
                            .selectable_label(
                                false,
                                txt(
                                    lang,
                                    "YouTube Music'te aç (Ctrl+O)",
                                    "Open in YouTube Music (Ctrl+O)",
                                ),
                            )
                            .clicked()
                        {
                            let url = crate::youtube_links::ytm_track_url(
                                track.video_id().unwrap_or_default(),
                                None,
                            );
                            let _ =
                                crate::browser_launch::open_url_in_browser(&url, preferred_browser);
                            close_now = true;
                        }
                        if hit(
                            "YouTube Music'te bu saniyeden aç (Ctrl+Shift+O)",
                            "Open in YouTube Music at this second (Ctrl+Shift+O)",
                            "open youtube music current second timestamp ctrl+shift+o",
                        ) && ui
                            .selectable_label(
                                false,
                                txt(
                                    lang,
                                    "YouTube Music'te bu saniyeden aç (Ctrl+Shift+O)",
                                    "Open in YouTube Music at this second (Ctrl+Shift+O)",
                                ),
                            )
                            .clicked()
                        {
                            let url = crate::youtube_links::ytm_track_url(
                                track.video_id().unwrap_or_default(),
                                Some(pos_sec),
                            );
                            let _ =
                                crate::browser_launch::open_url_in_browser(&url, preferred_browser);
                            close_now = true;
                        }
                        if hit(
                            "Çalan parçayı YouTube'da ara",
                            "Search YouTube for the current track",
                            "search on youtube",
                        ) && ui
                            .selectable_label(
                                false,
                                txt(
                                    lang,
                                    "Çalan parçayı YouTube'da ara",
                                    "Search YouTube for the current track",
                                ),
                            )
                            .clicked()
                        {
                            let q = format!(
                                "{} {}",
                                track.primary_artist_name().unwrap_or(""),
                                track.title
                            );
                            let url = crate::youtube_links::youtube_search_url(&q);
                            let _ =
                                crate::browser_launch::open_url_in_browser(&url, preferred_browser);
                            close_now = true;
                        }
                        if hit(
                            "YouTube Music bağlantısını kopyala",
                            "Copy the YouTube Music link",
                            "copy link url",
                        ) && ui
                            .selectable_label(
                                false,
                                txt(
                                    lang,
                                    "YouTube Music bağlantısını kopyala",
                                    "Copy the YouTube Music link",
                                ),
                            )
                            .clicked()
                        {
                            let url = crate::youtube_links::ytm_track_url(
                                track.video_id().unwrap_or_default(),
                                None,
                            );
                            ctx.copy_text(url);
                            close_now = true;
                        }
                    }

                    if !playlists.is_empty() {
                        ui.separator();
                        ui.weak(txt(lang, "Listeler", "Playlists"));
                        for pl in playlists.iter().filter(|p| {
                            needle.is_empty() || p.title.to_lowercase().contains(&needle)
                        }) {
                            if ui
                                .selectable_label(
                                    false,
                                    format!("{}: {}", txt(lang, "Liste", "Playlist"), pl.title),
                                )
                                .clicked()
                            {
                                *selected_playlist_id = Some(pl.id.clone());
                                *active_tab = GuiTab::Inspector;
                                if !playlist_cache.contains_key(&pl.id)
                                    && loading_playlists.insert(pl.id.clone())
                                {
                                    let _ = cmd_tx.send(WorkerCmd::LoadPlaylist(pl.id.clone()));
                                }
                                close_now = true;
                            }
                        }
                    }
                });
        });

    if close_now {
        *open = false;
        query.clear();
    }
}
