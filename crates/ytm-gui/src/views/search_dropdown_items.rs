//! Entry builder, action dispatch, and YouTube status footer for the V2 search dropdown.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, RadioStation, SearchFilter, Track};
use ytm_store::LocalTrack;

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::search_controller::SearchController;
use crate::state::{GuiTab, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::search::format_search_error;
use crate::views::search::matches::{DROPDOWN_CAPS, MatchInputs, cached_matches};
use crate::views::search_dropdown::SearchDropdownCtx;

#[derive(Clone)]
pub(super) enum DropdownItem {
    Query(String),
    LibraryPlaylist(String),
    LibraryTrack { playlist_id: String, track: Track },
    LocalTrack(LocalTrack),
    RadioStation(RadioStation),
    Track(Track),
    Browse(String),
    ConnectAccount,
}

pub(super) struct DropdownRow {
    pub section: &'static str,
    pub label: String,
    pub sub: String,
    pub item: DropdownItem,
}

pub(super) fn build_entries(
    ctx: &egui::Context,
    dd: &SearchDropdownCtx<'_>,
    trimmed: &str,
) -> Vec<DropdownRow> {
    let mut entries = Vec::new();
    if trimmed.is_empty() {
        let sec = tr(dd.lang, Key::SearchRecent);
        for q in dd.ctrl.recent_queries.iter().take(6) {
            entries.push(DropdownRow {
                section: sec,
                label: q.clone(),
                sub: String::new(),
                item: DropdownItem::Query(q.clone()),
            });
        }
        return entries;
    }

    let local = cached_matches(
        ctx,
        "dalga_search_dd_matches",
        MatchInputs {
            query: trimmed,
            playlists: dd.playlists,
            playlist_cache: dd.playlist_cache,
            sync_queue: dd.sync_queue,
            local_tracks: dd.local_tracks,
            radio: dd.radio,
            caps: DROPDOWN_CAPS,
        },
    );

    if dd.uses_youtube {
        let sec = txt(dd.lang, "Kitaplığın", "Your library");
        for pl in &local.library_playlists {
            let sub = pl.track_count.map_or_else(
                || txt(dd.lang, "Liste", "Playlist").to_string(),
                |n| format!("{n} {}", txt(dd.lang, "şarkı", "tracks")),
            );
            entries.push(DropdownRow {
                section: sec,
                label: pl.title.clone(),
                sub,
                item: DropdownItem::LibraryPlaylist(pl.id.clone()),
            });
        }
        for (pid, track) in &local.library_tracks {
            entries.push(DropdownRow {
                section: sec,
                label: track.title.clone(),
                sub: track.primary_artist_name().unwrap_or("").to_string(),
                item: DropdownItem::LibraryTrack {
                    playlist_id: pid.clone(),
                    track: track.clone(),
                },
            });
        }
    }

    let local_sec = txt(dd.lang, "Yerel dosyalar", "Local files");
    for lt in &local.local_tracks {
        entries.push(DropdownRow {
            section: local_sec,
            label: lt.title.clone(),
            sub: lt.artist.clone(),
            item: DropdownItem::LocalTrack(lt.clone()),
        });
    }

    let radio_sec = txt(dd.lang, "Radyo", "Radio");
    for st in &local.radio_stations {
        entries.push(DropdownRow {
            section: radio_sec,
            label: st.name.clone(),
            sub: st.country.clone(),
            item: DropdownItem::RadioStation(st.clone()),
        });
    }

    if dd.uses_youtube && !dd.no_account {
        append_youtube_entries(&mut entries, dd);
    }
    entries
}

fn append_youtube_entries(entries: &mut Vec<DropdownRow>, dd: &SearchDropdownCtx<'_>) {
    let yt_sec = txt(dd.lang, "YouTube Music", "YouTube Music");
    let preview = dd.ctrl.grouped_preview();
    if let Some(card) = preview.top_card
        && let Some(bid) = &card.browse_id
    {
        entries.push(DropdownRow {
            section: yt_sec,
            label: card.title.clone(),
            sub: card.subtitle.clone(),
            item: DropdownItem::Browse(bid.clone()),
        });
    }
    for track in preview.songs {
        entries.push(DropdownRow {
            section: yt_sec,
            label: track.title.clone(),
            sub: track.primary_artist_name().unwrap_or("").to_string(),
            item: DropdownItem::Track(track.clone()),
        });
    }
    if let Some(artist) = preview.artist
        && let Some(bid) = &artist.browse_id
    {
        entries.push(DropdownRow {
            section: yt_sec,
            label: artist.title.clone(),
            sub: tr(dd.lang, Key::SearchArtist).to_string(),
            item: DropdownItem::Browse(bid.clone()),
        });
    }
    if let Some(album) = preview.album
        && let Some(bid) = &album.browse_id
    {
        entries.push(DropdownRow {
            section: yt_sec,
            label: album.title.clone(),
            sub: album.subtitle.clone(),
            item: DropdownItem::Browse(bid.clone()),
        });
    }
    if entries.iter().all(|e| e.section != yt_sec) {
        for s in dd.ctrl.suggestions.iter().take(3) {
            entries.push(DropdownRow {
                section: yt_sec,
                label: s.clone(),
                sub: String::new(),
                item: DropdownItem::Query(s.clone()),
            });
        }
    }
}

pub(super) struct DispatchArgs<'a> {
    pub ctrl: &'a mut SearchController,
    pub catalog_query: &'a mut String,
    pub catalog_filter: SearchFilter,
    pub active_tab: &'a mut GuiTab,
    pub recent_persisted: &'a mut Vec<String>,
    pub selected_playlist_id: &'a mut Option<String>,
    pub loading_playlists: &'a mut HashSet<String>,
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub uses_youtube: bool,
    pub cmd_tx: &'a Sender<WorkerCmd>,
    pub actions: &'a mut Vec<PlayAction>,
}

pub(super) fn dispatch_item(ctx: &egui::Context, item: DropdownItem, d: &mut DispatchArgs<'_>) {
    match item {
        DropdownItem::Query(q) => {
            d.ctrl.query = q.clone();
            *d.recent_persisted = d.ctrl.record_recent(&q);
            *d.catalog_query = q.clone();
            *d.active_tab = GuiTab::Search;
            if d.uses_youtube {
                d.ctrl.start_catalog(&q, d.catalog_filter);
            }
        }
        DropdownItem::LibraryPlaylist(pid) => {
            crate::views::repertoire_tree::close(ctx);
            *d.recent_persisted = d.ctrl.record_recent(&d.ctrl.query.clone());
            *d.selected_playlist_id = Some(pid.clone());
            *d.active_tab = GuiTab::Inspector;
            if !d.playlist_cache.contains_key(&pid) && d.loading_playlists.insert(pid.clone()) {
                let _ = d.cmd_tx.send(WorkerCmd::LoadPlaylist(pid));
            }
        }
        DropdownItem::LibraryTrack { playlist_id, track } => {
            *d.recent_persisted = d.ctrl.record_recent(&d.ctrl.query.clone());
            d.actions.push(PlayAction::PlayFromOrigin {
                tracks: vec![track],
                origin: ListOrigin::YouTubePlaylist { playlist_id },
                start_idx: 0,
            });
        }
        DropdownItem::LocalTrack(lt) => {
            *d.recent_persisted = d.ctrl.record_recent(&d.ctrl.query.clone());
            d.actions.push(PlayAction::PlayLocalTrack(lt));
        }
        DropdownItem::RadioStation(st) => {
            *d.recent_persisted = d.ctrl.record_recent(&d.ctrl.query.clone());
            d.actions.push(PlayAction::PlayRadioStation(st));
        }
        DropdownItem::Track(t) => {
            let q = d.ctrl.query.trim().to_string();
            *d.recent_persisted = d.ctrl.record_recent(&q);
            d.actions.push(PlayAction::PlayFromOrigin {
                tracks: vec![t],
                origin: ListOrigin::Search { query: q },
                start_idx: 0,
            });
        }
        DropdownItem::Browse(bid) => {
            *d.recent_persisted = d.ctrl.record_recent(&d.ctrl.query.clone());
            d.actions.push(PlayAction::OpenBrowse(bid));
        }
        DropdownItem::ConnectAccount => *d.active_tab = GuiTab::Auth,
    }
}

pub(super) fn render_section_label(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(tokens::FONT_CAPTION)
            .color(pal.text_subtle),
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_yt_status_footer(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    ctrl: &SearchController,
    no_account: bool,
    offline_mode: bool,
    header_shown: bool,
    has_prev: bool,
    chosen: &mut Option<DropdownItem>,
    retry_live: &mut bool,
) {
    let empty_ready = ctrl
        .live_page
        .as_ref()
        .is_some_and(|p| p.tracks.is_empty() && p.cards.is_empty());
    let show_msg = no_account
        || (offline_mode && ctrl.live_page.is_none())
        || ctrl.live_error.is_some()
        || ctrl.live_loading
        || empty_ready;
    if !show_msg {
        return;
    }
    if !header_shown {
        if has_prev {
            ui.add_space(tokens::SPACE_XS);
        }
        render_section_label(ui, pal, txt(lang, "YouTube Music", "YouTube Music"));
    }
    if no_account {
        let resp = ui.add(
            egui::Label::new(
                egui::RichText::new(txt(
                    lang,
                    "YouTube Music'te aramak için hesabını bağla.",
                    "Connect your account to search YouTube Music.",
                ))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
            )
            .sense(egui::Sense::click()),
        );
        if resp.clicked() {
            *chosen = Some(DropdownItem::ConnectAccount);
        }
    } else if offline_mode && ctrl.live_page.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(txt(
                    lang,
                    "Çevrimdışı — YouTube Music'e ulaşılamıyor.",
                    "Offline — can't reach YouTube Music.",
                ))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
            );
            if buttons::quiet(
                ui,
                pal,
                Some(Icon::Refresh),
                txt(lang, "Tekrar Dene", "Retry"),
                true,
            )
            .clicked()
            {
                *retry_live = true;
            }
        });
    } else if let Some(err) = &ctrl.live_error {
        let msg = format_search_error(lang, err);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(msg)
                    .size(tokens::FONT_SMALL)
                    .color(pal.text_muted),
            );
            if buttons::quiet(
                ui,
                pal,
                Some(Icon::Refresh),
                txt(lang, "Tekrar Dene", "Retry"),
                true,
            )
            .clicked()
            {
                *retry_live = true;
            }
        });
    } else if ctrl.live_loading {
        ui.label(
            egui::RichText::new(txt(
                lang,
                "YouTube Music'te aranıyor…",
                "Searching YouTube Music…",
            ))
            .size(tokens::FONT_SMALL)
            .color(pal.text_muted),
        );
    } else {
        ui.label(
            egui::RichText::new(txt(
                lang,
                "YouTube Music'te sonuç bulunamadı.",
                "No results on YouTube Music.",
            ))
            .size(tokens::FONT_SMALL)
            .color(pal.text_muted),
        );
    }
}
