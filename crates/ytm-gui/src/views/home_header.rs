//! Short V2 headers for Home/Explore/History, plain browse pages, and Artist/Album/Playlist pages.

use eframe::egui::{self, FontId, Vec2};
use ytm_core::{BrowsePage, BrowsePageKind, PlaylistAccess};

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::sync_queue::StagedOp;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::home_cards::{ShelfUiEnv, paint_art_rect, render_collapsible_subtitle};
use crate::views::home_explore_nav::{HOME_TABS, page_title};
use crate::views::inspect_helpers::format_duration;
use crate::views::menu_layout;
use crate::views::metadata_links::{LinkStyle, artist_links};

const COVER_SIZE: f32 = 88.0;

pub(super) fn is_home_tab(browse_id: &str) -> bool {
    HOME_TABS.iter().any(|(id, _)| *id == browse_id)
}

pub(super) fn render_plain_header(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    title: &str,
    cache_note: Option<&str>,
) -> bool {
    let mut refresh = false;
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );
        if let Some(note) = cache_note {
            ui.label(
                egui::RichText::new(note)
                    .font(FontId::proportional(tokens::FONT_CAPTION))
                    .color(pal.text_subtle),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            refresh = buttons::icon_button(
                ui,
                pal,
                Icon::Refresh,
                tr(lang, Key::BrowseRefresh),
                false,
                true,
            )
            .clicked();
        });
    });
    ui.add_space(tokens::SPACE_SM);
    refresh
}

pub(super) fn render_header(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    page: &BrowsePage,
    browse_from_cache: bool,
    env: &mut ShelfUiEnv<'_>,
) {
    let cache_note = browse_from_cache.then(|| tr(lang, Key::HomeCachedNotice));
    let plain = page.thumbnail_url.is_none() && page.artists.is_empty();
    if plain {
        if is_home_tab(&page.browse_id) {
            // Home / Explore / History tabs above already name the page; avoid duplicating it.
            let mut refresh = false;
            ui.horizontal(|ui| {
                if let Some(note) = cache_note {
                    ui.label(
                        egui::RichText::new(note)
                            .font(FontId::proportional(tokens::FONT_CAPTION))
                            .color(pal.text_subtle),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    refresh = buttons::icon_button(
                        ui,
                        pal,
                        Icon::Refresh,
                        tr(lang, Key::BrowseRefresh),
                        false,
                        true,
                    )
                    .clicked();
                });
            });
            if refresh {
                env.actions
                    .push(PlayAction::OpenBrowse(page.browse_id.clone()));
            }
        } else {
            let title = page_title(lang, &page.browse_id, &page.title);
            if render_plain_header(ui, lang, pal, title, cache_note) {
                env.actions
                    .push(PlayAction::OpenBrowse(page.browse_id.clone()));
            }
        }
        return;
    }

    // Artist / Album / Playlist short header matching inspect_header.rs.
    let radius = match page.kind {
        BrowsePageKind::Artist => COVER_SIZE * 0.5,
        _ => tokens::RADIUS_ART as f32,
    };
    let avail_w = ui.available_width();
    let info_w = (avail_w - COVER_SIZE - tokens::SPACE_XL).max(120.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XL;
        let (cover_rect, _) = ui.allocate_exact_size(Vec2::splat(COVER_SIZE), egui::Sense::hover());
        paint_art_rect(
            ui,
            pal,
            cover_rect,
            page.thumbnail_url.as_deref(),
            radius,
            env.artwork,
        );

        ui.allocate_ui_with_layout(
            Vec2::new(info_w, COVER_SIZE),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
                let row = Vec2::new(ui.available_width(), tokens::PRIMARY_BTN_H);
                ui.allocate_ui_with_layout(
                    row,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                        let has_tracks = !page.tracks.is_empty();
                        if has_tracks {
                            if buttons::primary(
                                ui,
                                pal,
                                Some(Icon::Play),
                                txt(lang, "Çal", "Play"),
                                true,
                            )
                            .clicked()
                            {
                                env.actions.push(PlayAction::PlayFromOrigin {
                                    tracks: page.tracks.clone(),
                                    origin: ListOrigin::Browse {
                                        browse_id: page.browse_id.clone(),
                                        params: None,
                                    },
                                    start_idx: 0,
                                });
                            }
                            if buttons::secondary(
                                ui,
                                pal,
                                Some(Icon::Shuffle),
                                txt(lang, "Karıştır", "Shuffle"),
                                true,
                            )
                            .clicked()
                            {
                                env.actions.push(PlayAction::PlayPlaylistShuffledFrom {
                                    tracks: page.tracks.clone(),
                                    origin: ListOrigin::Browse {
                                        browse_id: page.browse_id.clone(),
                                        params: None,
                                    },
                                });
                            }
                        }
                        if buttons::icon_button(
                            ui,
                            pal,
                            Icon::Refresh,
                            tr(lang, Key::BrowseRefresh),
                            false,
                            true,
                        )
                        .clicked()
                        {
                            env.actions
                                .push(PlayAction::OpenBrowse(page.browse_id.clone()));
                        }
                        if has_tracks {
                            show_browse_more_menu(ui, lang, pal, page, env);
                        }
                    },
                );

                render_meta_line(ui, lang, pal, page, cache_note, env);

                let title_font =
                    FontId::new(tokens::FONT_PAGE_TITLE, crate::fonts::semibold_family());
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&page.title)
                            .font(title_font)
                            .color(pal.text_primary),
                    )
                    .truncate(),
                )
                .on_hover_text(format!("ID: {}", page.browse_id));
            },
        );
    });

    if let Some(sub) = &page.subtitle
        && !sub.trim().is_empty()
    {
        ui.add_space(tokens::SPACE_MD);
        render_collapsible_subtitle(ui, lang, pal, &page.browse_id, sub);
    }
}

fn render_meta_line(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    page: &BrowsePage,
    cache_note: Option<&str>,
    env: &mut ShelfUiEnv<'_>,
) {
    let mut parts: Vec<String> = Vec::new();
    let kind_str = match page.kind {
        BrowsePageKind::Home => tr(lang, Key::BrowseKindHome),
        BrowsePageKind::Artist => tr(lang, Key::BrowseKindArtist),
        BrowsePageKind::Album => tr(lang, Key::BrowseKindAlbum),
        BrowsePageKind::Playlist => tr(lang, Key::BrowseKindPlaylist),
        BrowsePageKind::Unknown => tr(lang, Key::BrowseKindOther),
    };
    if !kind_str.eq_ignore_ascii_case(&page.title) {
        parts.push(kind_str.to_string());
    }
    if !page.tracks.is_empty() {
        let total_secs: u64 = page
            .tracks
            .iter()
            .filter_map(|t| t.duration_sec.map(u64::from))
            .sum();
        parts.push(format!(
            "{} {} · {}",
            page.tracks.len(),
            txt(lang, "şarkı", "tracks"),
            format_duration(total_secs)
        ));
    }
    if let Some(note) = cache_note {
        parts.push(note.to_string());
    }
    let meta = parts.join(" · ");
    let mut clicked_artist = None;
    ui.horizontal(|ui| {
        if !page.artists.is_empty() {
            let names: Vec<&str> = page.artists.iter().map(|a| a.name.as_str()).collect();
            let style = LinkStyle::secondary(ui, pal);
            let max_w = (ui.available_width() * 0.55).max(80.0);
            clicked_artist = artist_links(
                ui,
                ui.make_persistent_id(("browse_hdr_artists", &page.browse_id)),
                &names,
                max_w,
                &style,
            );
            if !meta.is_empty() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("· {meta}"))
                            .font(FontId::proportional(tokens::FONT_SMALL))
                            .color(pal.text_muted),
                    )
                    .truncate(),
                );
            }
        } else if !meta.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(meta)
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                )
                .truncate(),
            );
        }
    });
    if let Some(idx) = clicked_artist
        && let Some(artist) = page.artists.get(idx)
    {
        if let Some(bid) = artist.browse_id.as_deref().filter(|s| !s.is_empty()) {
            env.actions.push(PlayAction::OpenBrowse(bid.to_string()));
        } else if !artist.name.trim().is_empty() {
            let mut item = crate::media_source::PlayableItem::from(&ytm_core::Track {
                video_id: String::new(),
                set_video_id: None,
                position: 0,
                title: artist.name.clone(),
                artists: vec![artist.clone()],
                album: None,
                duration_sec: None,
                release_year: None,
                music_video_type: ytm_core::MusicVideoType::Unknown,
                availability: ytm_core::TrackAvailability::Available,
                thumbnail_url: None,
            });
            item.source = crate::media_source::MediaSource::YouTube {
                video_id: String::new(),
            };
            env.actions.push(PlayAction::OpenTrackLink {
                item,
                target: crate::reveal::MetadataLinkTarget::Artist(0),
            });
        }
    }
}

fn show_browse_more_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    page: &BrowsePage,
    env: &mut ShelfUiEnv<'_>,
) {
    let resp = buttons::icon_button(ui, pal, Icon::More, txt(lang, "Diğer", "More"), false, true);
    let popup_id = ui.make_persistent_id(("browse_more_menu", &page.browse_id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(200.0);
            menu_layout::scroll(ui, |ui| {
                if ui.button(tr(lang, Key::BrowseQueueAll)).clicked() {
                    for t in &page.tracks {
                        env.actions.push(PlayAction::AppendQueue(t.clone()));
                    }
                    ui.memory_mut(|m| m.close_popup());
                }
                let has_editable = env
                    .playlists
                    .iter()
                    .any(|p| p.access() == PlaylistAccess::EditableOwned);
                if has_editable {
                    ui.separator();
                    menu_layout::section(ui, tr(lang, Key::BrowseStageAll), |ui| {
                        for dest in env
                            .playlists
                            .iter()
                            .filter(|p| p.access() == PlaylistAccess::EditableOwned)
                        {
                            if ui.button(&dest.title).clicked() {
                                let count = page.tracks.len();
                                let eid = env.sync_queue.push(StagedOp::AddTracks {
                                    playlist_id: dest.id.clone(),
                                    playlist_title: dest.title.clone(),
                                    tracks: page.tracks.clone(),
                                    allow_duplicates: false,
                                });
                                *env.toast = Some(ToastState::staged(
                                    tr(lang, Key::BrowseStagedFmt)
                                        .replacen("{}", &count.to_string(), 1)
                                        .replacen("{}", &dest.title, 1),
                                    Some(eid),
                                ));
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                    });
                }
            });
        },
    );
}
