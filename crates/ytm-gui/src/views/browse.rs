//! Home, Explore, History, Artist, Album, and Browse views styled to V2 (calm, borderless,
//! centred `CONTENT_MAX_PAGE`, shared V4 track rows, monochrome primary + quiet controls).

use std::sync::mpsc::Sender;

use eframe::egui::{self, FontId};
use ytm_core::{BROWSE_HOME, BrowsePage, BrowsePageKind, PlaylistSummary};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::browse_rows::render_track_row;
use crate::views::buttons;
use crate::views::home_cards::{
    ShelfUiEnv, render_continue_card, render_shelf_card, render_skeleton_shelves, shelf_card_width,
};
use crate::views::home_explore_nav::page_title;
use crate::views::layout_helpers::centered_container;

#[path = "home_header.rs"]
mod header;
use header::{is_home_tab, render_header, render_plain_header};

pub struct BrowseCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: Palette,
    pub browse_target: &'a mut String,
    pub browse_state: &'a AsyncState<BrowsePage>,
    pub browse_from_cache: bool,
    pub play_queue: &'a PlayQueue,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Render Home (`FEmusic_home`), Explore, History, Artist, Album, or Browse shelf view.
pub fn show(ui: &mut egui::Ui, ctx: BrowseCtx<'_>) -> Vec<PlayAction> {
    let BrowseCtx {
        lang,
        pal,
        browse_target,
        browse_state,
        browse_from_cache,
        play_queue,
        playlists,
        sync_queue,
        artwork,
        toast,
        cmd_tx,
    } = ctx;
    let mut actions = Vec::new();
    let mut env = ShelfUiEnv {
        lang,
        playlists,
        sync_queue,
        artwork,
        toast,
        actions: &mut actions,
    };

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        match browse_state {
            AsyncState::Idle => {
                render_idle(ui, lang, &pal, browse_target, play_queue, &mut env);
                return;
            }
            AsyncState::Loading(msg) => {
                if is_home_tab(browse_target) {
                    render_continue_card(ui, &pal, play_queue, &mut env);
                } else {
                    render_plain_header(
                        ui,
                        lang,
                        &pal,
                        page_title(lang, browse_target, browse_target),
                        None,
                    );
                }
                render_skeleton_shelves(ui, &pal, msg);
                return;
            }
            AsyncState::Failed(err) => {
                render_failed(ui, lang, &pal, browse_target, err, &mut env);
                return;
            }
            AsyncState::Ready(_) => {}
        }

        let Some(page) = browse_state.data() else {
            return;
        };

        egui::ScrollArea::vertical()
            .id_salt(("browse_page_scroll", &page.browse_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if page.kind == BrowsePageKind::Home {
                    render_continue_card(ui, &pal, play_queue, &mut env);
                }
                render_header(ui, lang, &pal, page, browse_from_cache, &mut env);
                ui.add_space(tokens::SPACE_XL);

                if !page.tracks.is_empty() {
                    render_track_slice(ui, &page.tracks, &mut env);
                    if !page.sections.is_empty() {
                        ui.add_space(tokens::SPACE_2XL);
                    }
                }

                let card_w = shelf_card_width(ui.available_width());
                for (s_idx, section) in page.sections.iter().enumerate() {
                    render_section(ui, &pal, &page.browse_id, s_idx, section, card_w, &mut env);
                    ui.add_space(tokens::SPACE_2XL);
                }

                if page.tracks.is_empty() && page.sections.is_empty() {
                    render_empty_ready(ui, lang, &pal, page, &mut env);
                }

                if let Some(token) = &page.continuation {
                    if buttons::secondary(ui, &pal, None, tr(lang, Key::BrowseLoadMore), true)
                        .clicked()
                    {
                        let _ = cmd_tx.send(WorkerCmd::LoadBrowseContinuation {
                            browse_id: page.browse_id.clone(),
                            token: token.clone(),
                        });
                    }
                    ui.add_space(tokens::SPACE_MD);
                }
                ui.add_space(tokens::PLAYER_CLEARANCE);
            });
    });

    actions
}

fn render_idle(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    browse_target: &str,
    play_queue: &PlayQueue,
    env: &mut ShelfUiEnv<'_>,
) {
    if is_home_tab(browse_target) {
        render_continue_card(ui, pal, play_queue, env);
    } else {
        render_plain_header(
            ui,
            lang,
            pal,
            page_title(lang, browse_target, browse_target),
            None,
        );
    }
    ui.add_space(tokens::SPACE_2XL);
    ui.label(
        egui::RichText::new(txt(
            lang,
            "Önerilerinizi görmek için yükleyin.",
            "Load to see your recommendations.",
        ))
        .font(FontId::proportional(tokens::FONT_BODY))
        .color(pal.text_muted),
    );
    ui.add_space(tokens::SPACE_MD);
    if buttons::primary(ui, pal, None, tr(lang, Key::BrowseLoadHome), true).clicked() {
        env.actions
            .push(PlayAction::OpenBrowse(BROWSE_HOME.to_string()));
    }
}

fn render_failed(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    browse_target: &str,
    err: &str,
    env: &mut ShelfUiEnv<'_>,
) {
    ui.add_space(tokens::SPACE_2XL);
    ui.horizontal(|ui| {
        paint_icon(ui, Icon::Warn, tokens::ICON_MD, pal.status_err);
        ui.label(
            egui::RichText::new(crate::notices::localize(lang, err))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.status_err),
        );
    });
    ui.add_space(tokens::SPACE_MD);
    let can_retry = !browse_target.trim().is_empty();
    if buttons::primary(
        ui,
        pal,
        Some(Icon::Refresh),
        tr(lang, Key::BrowseRetry),
        can_retry,
    )
    .clicked()
    {
        env.actions
            .push(PlayAction::OpenBrowse(browse_target.trim().to_string()));
    }
}

fn render_empty_ready(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    page: &BrowsePage,
    env: &mut ShelfUiEnv<'_>,
) {
    ui.add_space(tokens::SPACE_XL);
    ui.label(
        egui::RichText::new(txt(
            lang,
            "Burada henüz gösterilecek bir şey yok.",
            "Nothing to show here yet.",
        ))
        .font(FontId::proportional(tokens::FONT_BODY))
        .color(pal.text_muted),
    );
    ui.add_space(tokens::SPACE_MD);
    if buttons::secondary(
        ui,
        pal,
        Some(Icon::Refresh),
        tr(lang, Key::BrowseRefresh),
        true,
    )
    .clicked()
    {
        env.actions
            .push(PlayAction::OpenBrowse(page.browse_id.clone()));
    }
}

fn render_section(
    ui: &mut egui::Ui,
    pal: &Palette,
    browse_id: &str,
    s_idx: usize,
    section: &ytm_core::BrowseSection,
    card_w: f32,
    env: &mut ShelfUiEnv<'_>,
) {
    let lang = env.lang;
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(&section.title)
                    .font(FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );
        if let Some(bid) = &section.browse_id {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if buttons::quiet(ui, pal, None, tr(lang, Key::BrowseSeeAll), true).clicked() {
                    env.actions.push(PlayAction::OpenBrowseWithParams {
                        browse_id: bid.clone(),
                        params: section.browse_params.clone(),
                    });
                }
            });
        }
    });
    ui.add_space(tokens::SPACE_LG);
    if !section.cards.is_empty() {
        egui::ScrollArea::horizontal()
            .id_salt(("browse_shelf_h", browse_id, s_idx))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_LG;
                    for (c_idx, card) in section.cards.iter().enumerate() {
                        let id_salt =
                            ui.make_persistent_id(("browse_card", browse_id, s_idx, c_idx));
                        render_shelf_card(ui, pal, card, id_salt, card_w, env);
                    }
                });
            });
        if !section.tracks.is_empty() {
            ui.add_space(tokens::SPACE_LG);
        }
    }
    if !section.tracks.is_empty() {
        render_track_slice(ui, &section.tracks, env);
    }
}

/// Skip artwork lookup and row widget work for Browse rows outside the visible clip rect.
fn render_track_slice(ui: &mut egui::Ui, tracks: &[ytm_core::Track], env: &mut ShelfUiEnv<'_>) {
    let row_h = crate::views::browse_rows::RowListContext::current_row_height(ui.ctx());
    let clip = ui.clip_rect();
    ui.spacing_mut().item_spacing.y = 0.0;
    for (tidx, track) in tracks.iter().enumerate() {
        let top = ui.cursor().top();
        if top > clip.bottom() + row_h || top + row_h < clip.top() - row_h {
            ui.allocate_exact_size(
                egui::vec2(ui.available_width(), row_h),
                egui::Sense::hover(),
            );
            continue;
        }
        render_track_row(ui, track, tracks, tidx, env);
    }
}

#[cfg(test)]
#[path = "home_lane3b_tests.rs"]
mod lane3b_tests;
