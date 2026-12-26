use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{PlaylistSummary, SearchFilter, SearchPage};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::search_controller::SearchController;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::views::async_banner;
use crate::views::browse_rows::render_track_row;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::home_cards::ShelfUiEnv;

const ALL_FILTERS: [(SearchFilter, &str, &str); 6] = [
    (SearchFilter::Top, "En İyiler", "Top"),
    (SearchFilter::Songs, "Şarkılar", "Songs"),
    (SearchFilter::Videos, "Videolar", "Videos"),
    (SearchFilter::Albums, "Albümler", "Albums"),
    (SearchFilter::Artists, "Sanatçılar", "Artists"),
    (SearchFilter::CommunityPlaylists, "Listeler", "Playlists"),
];

/// Format catalog search failures clearly for listeners without losing diagnostic detail.
#[must_use]
pub(crate) fn format_search_error(lang: ResolvedLang, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("deadline") {
        txt(
            lang,
            "YouTube Music yanıt vermedi. Bağlantını kontrol edip tekrar dene.",
            "YouTube Music didn't respond in time. Check your connection and try again.",
        )
        .to_string()
    } else if lower.contains("connection failed") || lower.contains("connect") {
        txt(
            lang,
            "YouTube Music'e bağlanılamadı. Ağ bağlantını kontrol edip tekrar dene.",
            "Couldn't reach YouTube Music. Check your network and try again.",
        )
        .to_string()
    } else {
        raw.to_string()
    }
}

/// Full catalog search view with 6 YouTube Music filter tabs, continuation, and `+ Stage Add`.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    query: &mut String,
    filter: &mut SearchFilter,
    results: &mut AsyncState<SearchPage>,
    search: &mut SearchController,
    playlists: &[PlaylistSummary],
    sync_queue: &mut SyncQueue,
    artwork: &mut ArtworkCache,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let mut run_search = false;

    ui.horizontal_wrapped(|ui| {
        ui.heading(txt(lang, "YouTube Music'te Ara", "Search YouTube Music"));
        let resp = ui.add(
            egui::TextEdit::singleline(query)
                .desired_width(260.0)
                .hint_text(tr(lang, Key::SearchPlaceholder)),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button(txt(lang, "Ara", "Search")).clicked() || enter) && !query.trim().is_empty() {
            run_search = true;
        }
        if !query.trim().is_empty()
            && ui
                .button(txt(lang, "Kitaplığımda Ara", "Search My Library"))
                .on_hover_text(txt(
                    lang,
                    "Kendi listelerinde ve kayıtlı albümlerinde ara",
                    "Search across your personal playlists and saved albums",
                ))
                .clicked()
        {
            actions.push(PlayAction::SearchMyLibrary(query.trim().to_string()));
        }
    });

    ui.horizontal_wrapped(|ui| {
        for (f, tr_label, en_label) in ALL_FILTERS {
            let label = txt(lang, tr_label, en_label);
            if ui.selectable_value(filter, f, label).clicked() && !query.trim().is_empty() {
                run_search = true;
            }
        }
    });

    if run_search {
        search.start_catalog(query, *filter);
    }
    if std::mem::take(&mut search.catalog_started) {
        *results = AsyncState::Loading(format!(
            "{} '{}'...",
            txt(lang, "Aranıyor", "Searching"),
            query.trim()
        ));
    }
    ui.separator();

    match results {
        AsyncState::Idle => {
            ui.label(txt(
                lang,
                "Bir şey yazıp Enter'a bas; sonuçları türe göre süzebilirsin.",
                "Type something and press Enter; filter the results by kind.",
            ));
            return actions;
        }
        AsyncState::Loading(msg) => {
            async_banner(ui, Some(msg.as_str()), None);
            return actions;
        }
        AsyncState::Failed(err) => {
            let message = format_search_error(lang, err);
            let mut retry_clicked = false;
            ui.horizontal_wrapped(|ui| {
                async_banner(ui, None, Some(message.as_str()));
                if ui.button(txt(lang, "Tekrar Dene", "Retry")).clicked() {
                    retry_clicked = true;
                }
            });
            if retry_clicked {
                let target = if !query.trim().is_empty() {
                    Some((query.trim().to_string(), *filter))
                } else {
                    search.catalog_request.clone()
                };
                if let Some((retry_query, retry_filter)) = target {
                    *query = retry_query.clone();
                    *filter = retry_filter;
                    search.start_catalog(&retry_query, retry_filter);
                    search.catalog_started = false;
                    *results = AsyncState::Loading(format!(
                        "{} '{retry_query}'...",
                        txt(lang, "Aranıyor", "Searching")
                    ));
                }
            }
            return actions;
        }
        AsyncState::Ready(_) => {}
    }

    let Some(page) = results.data() else {
        return actions;
    };

    egui::ScrollArea::vertical()
        .id_salt("catalog_search_scroll")
        .show(ui, |ui| {
            if !page.tracks.is_empty() {
                ui.strong(format!(
                    "{} ({})",
                    txt(lang, "Şarkılar", "Tracks"),
                    page.tracks.len()
                ));
                ui.add_space(4.0);
                let mut env = ShelfUiEnv {
                    lang,
                    playlists,
                    sync_queue,
                    artwork,
                    toast,
                    actions: &mut actions,
                };
                for (idx, t) in page.tracks.iter().enumerate() {
                    render_track_row(ui, t, &page.tracks, idx, &mut env);
                }
            }

            if !page.cards.is_empty() {
                ui.add_space(6.0);
                ui.strong(format!(
                    "{} ({})",
                    txt(
                        lang,
                        "Albümler / Sanatçılar / Listeler",
                        "Albums / Artists / Playlists"
                    ),
                    page.cards.len()
                ));
                for card in &page.cards {
                    ui.horizontal(|ui| {
                        if let Some(url) = &card.thumbnail_url
                            && let Some(tex) = artwork.texture_for(ui.ctx(), url)
                        {
                            ui.add(
                                egui::Image::new((tex.id(), egui::vec2(26.0, 26.0)))
                                    .corner_radius(3.0),
                            );
                        }
                        let card_resp = ui.add(
                            egui::Label::new(egui::RichText::new(&card.title).strong())
                                .sense(egui::Sense::click()),
                        );
                        if let Some(target) = ContextTarget::from_browse_card(card) {
                            attach_context_menu(
                                &card_resp,
                                || target,
                                ContextMenuEnv {
                                    lang,
                                    playlists,
                                    sync_queue,
                                    toast,
                                    actions: &mut actions,
                                },
                                None,
                            );
                        }
                        if !card.subtitle.is_empty() {
                            ui.weak(&card.subtitle);
                        }
                        if let Some(bid) = &card.browse_id
                            && ui.small_button(txt(lang, "Aç", "Open")).clicked()
                        {
                            actions.push(PlayAction::OpenBrowse(bid.clone()));
                        }
                    });
                }
            }

            if let Some(token) = &page.continuation {
                ui.add_space(8.0);
                let label = if search.catalog_more {
                    tr(lang, Key::BrowseLoading)
                } else {
                    txt(lang, "Daha Fazla Sonuç", "Load More Results")
                };
                if ui
                    .add_enabled(!search.catalog_more, egui::Button::new(label))
                    .clicked()
                {
                    search.load_more_catalog(token, cmd_tx);
                }
            }
        });

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_search_error_maps_timeouts_and_connect_errors_to_clear_copy() {
        let timeout = format_search_error(
            ResolvedLang::En,
            "request timed out on search: operation timed out",
        );
        assert!(timeout.contains("didn't respond in time"));
        assert!(!timeout.contains("search:"));

        let conn = format_search_error(ResolvedLang::Tr, "connection failed on search: refused");
        assert!(conn.contains("bağlanılamadı"));

        let other = format_search_error(ResolvedLang::En, "HTTP 500 on search");
        assert_eq!(other, "HTTP 500 on search");
    }
}
