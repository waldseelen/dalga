//! Headless egui tests for the V2 instant search dropdown (V8).

use std::collections::HashSet;
use std::sync::mpsc;

use eframe::egui;
use ytm_core::{SearchFilter, SearchPage};

use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::playback_ops::PlayAction;
use crate::search_controller::SearchController;
use crate::state::GuiTab;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::search_dropdown::{SearchDropdownCtx, show_search_dropdown};

use super::{a11y_nodes, key_evt, mk_track, raw, sample_data, setup_ctx};

#[test]
fn dropdown_local_rows_do_not_move_when_youtube_arrives() {
    let ctx = setup_ctx(1.0);
    ctx.enable_accesskit();
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (playlists, cache, locals, radio) = sample_data();
    let (tx, _rx) = mpsc::channel();
    let sync = SyncQueue::default();
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("night", 10);
    let due = ctrl.poll_due(300);
    let (live_id, _) = due.fetch_live.expect("live due");

    let run_dd = |ctrl: &mut SearchController| {
        let mut cat_q = String::new();
        let mut tab = GuiTab::Browse;
        let mut rec = Vec::new();
        let mut sel_pl = None;
        let mut loading = HashSet::new();
        let anchor = egui::Rect::from_min_size(egui::pos2(240.0, 8.0), egui::vec2(340.0, 32.0));
        ctx.run(raw(1280.0, 820.0, Vec::new()), |ctx| {
            let _ = show_search_dropdown(
                ctx,
                SearchDropdownCtx {
                    anchor_rect: anchor,
                    ctrl,
                    palette: &pal,
                    lang: ResolvedLang::En,
                    catalog_query: &mut cat_q,
                    catalog_filter: SearchFilter::Top,
                    active_tab: &mut tab,
                    recent_persisted: &mut rec,
                    local_tracks: &locals,
                    playlists: &playlists,
                    playlist_cache: &cache,
                    sync_queue: &sync,
                    radio: &radio,
                    uses_youtube: true,
                    no_account: false,
                    offline_mode: false,
                    selected_playlist_id: &mut sel_pl,
                    loading_playlists: &mut loading,
                    now_ms: 300,
                    cmd_tx: &tx,
                },
            );
        })
    };

    let before = a11y_nodes(&run_dd(&mut ctrl));
    assert!(ctrl.apply_live_results(
        live_id,
        SearchPage {
            tracks: vec![mk_track("yt1", "Night YouTube Song", "Remote Artist")],
            cards: Vec::new(),
            continuation: None,
        },
    ));
    let after = a11y_nodes(&run_dd(&mut ctrl));

    for label in [
        "Night Synth",
        "Night Library Track",
        "Night Local",
        "Night FM",
    ] {
        let y_before = before
            .iter()
            .find(|(l, _)| l == label)
            .and_then(|(_, y)| *y)
            .expect("local row before");
        let y_after = after
            .iter()
            .find(|(l, _)| l == label)
            .and_then(|(_, y)| *y)
            .expect("local row after");
        assert!(
            (y_before - y_after).abs() < 0.1,
            "row {label:?} moved from {y_before} to {y_after}"
        );
    }
    let yt_y = after
        .iter()
        .find(|(l, _)| l == "Night YouTube Song")
        .and_then(|(_, y)| *y)
        .expect("yt row");
    let radio_y = after
        .iter()
        .find(|(l, _)| l == "Night FM")
        .and_then(|(_, y)| *y)
        .expect("radio row");
    assert!(yt_y > radio_y, "YouTube row must sit below local sections");
}

#[test]
fn dropdown_handles_arrows_enter_and_escape() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (playlists, cache, locals, radio) = sample_data();
    let (tx, _rx) = mpsc::channel();
    let sync = SyncQueue::default();
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("night", 10);
    let anchor = egui::Rect::from_min_size(egui::pos2(240.0, 8.0), egui::vec2(340.0, 32.0));

    let step = |ctrl: &mut SearchController, events: Vec<egui::Event>| -> Vec<PlayAction> {
        let mut cat_q = String::new();
        let mut tab = GuiTab::Browse;
        let mut rec = Vec::new();
        let mut sel_pl = None;
        let mut loading = HashSet::new();
        let mut acts = Vec::new();
        let _ = ctx.run(raw(1280.0, 820.0, events), |ctx| {
            acts = show_search_dropdown(
                ctx,
                SearchDropdownCtx {
                    anchor_rect: anchor,
                    ctrl,
                    palette: &pal,
                    lang: ResolvedLang::En,
                    catalog_query: &mut cat_q,
                    catalog_filter: SearchFilter::Top,
                    active_tab: &mut tab,
                    recent_persisted: &mut rec,
                    local_tracks: &locals,
                    playlists: &playlists,
                    playlist_cache: &cache,
                    sync_queue: &sync,
                    radio: &radio,
                    uses_youtube: true,
                    no_account: false,
                    offline_mode: false,
                    selected_playlist_id: &mut sel_pl,
                    loading_playlists: &mut loading,
                    now_ms: 20,
                    cmd_tx: &tx,
                },
            );
        });
        acts
    };

    step(&mut ctrl, vec![key_evt(egui::Key::ArrowDown)]);
    assert_eq!(ctrl.highlighted_idx, Some(0));
    step(&mut ctrl, vec![key_evt(egui::Key::ArrowDown)]);
    assert_eq!(ctrl.highlighted_idx, Some(1));
    step(&mut ctrl, vec![key_evt(egui::Key::ArrowUp)]);
    assert_eq!(ctrl.highlighted_idx, Some(0));

    // Move to Night Library Track (index 1) and press Enter -> emits PlayFromOrigin.
    step(&mut ctrl, vec![key_evt(egui::Key::ArrowDown)]);
    let acts = step(&mut ctrl, vec![key_evt(egui::Key::Enter)]);
    assert!(matches!(
        acts.first(),
        Some(PlayAction::PlayFromOrigin { .. })
    ));
    assert!(!ctrl.dropdown_open);

    // Reopen and press Escape -> closes cleanly.
    ctrl.dropdown_open = true;
    step(&mut ctrl, vec![key_evt(egui::Key::Escape)]);
    assert!(!ctrl.dropdown_open);
    assert_eq!(ctrl.highlighted_idx, None);
}

#[test]
fn turkish_dropdown_at_125_in_560x480_stays_inside_window() {
    let scale = 1.25_f32;
    let lw = 560.0 / scale;
    let lh = 480.0 / scale;
    let ctx = setup_ctx(scale);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let (playlists, cache, locals, radio) = sample_data();
    let (tx, _rx) = mpsc::channel();
    let sync = SyncQueue::default();
    let mut ctrl = SearchController::default();
    ctrl.on_query_change("night", 10);
    ctrl.live_loading = true;
    let mut cat_q = String::new();
    let mut tab = GuiTab::Browse;
    let mut rec = Vec::new();
    let mut sel_pl = None;
    let mut loading = HashSet::new();
    let anchor = egui::Rect::from_min_size(egui::pos2(120.0, 8.0), egui::vec2(260.0, 32.0));

    let out = ctx.run(raw(lw, lh, Vec::new()), |ctx| {
        let _ = show_search_dropdown(
            ctx,
            SearchDropdownCtx {
                anchor_rect: anchor,
                ctrl: &mut ctrl,
                palette: &pal,
                lang: ResolvedLang::Tr,
                catalog_query: &mut cat_q,
                catalog_filter: SearchFilter::Top,
                active_tab: &mut tab,
                recent_persisted: &mut rec,
                local_tracks: &locals,
                playlists: &playlists,
                playlist_cache: &cache,
                sync_queue: &sync,
                radio: &radio,
                uses_youtube: true,
                no_account: false,
                offline_mode: false,
                selected_playlist_id: &mut sel_pl,
                loading_playlists: &mut loading,
                now_ms: 20,
                cmd_tx: &tx,
            },
        );
    });

    let rect = out.shapes.iter().fold(egui::Rect::NOTHING, |a, s| {
        a.union(s.shape.visual_bounding_rect())
    });
    assert!(
        rect.left() >= -1.0 && rect.right() <= lw + 1.0 && rect.bottom() <= lh + 1.0,
        "Turkish 125% dropdown {rect:?} overflowed logical viewport {lw}x{lh}"
    );
}
