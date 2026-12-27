//! Layout and interaction tests for the V2 playlist page, selection, sorting, drag start,
//! metadata links, Turkish at 125 %, and the 900×600 @ 125 % >= 4 full rows requirement.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::Track;

use crate::i18n::ResolvedLang;
use crate::play_origin::{EntryKey, ListOrigin, PlayOrigin};
use crate::playback_ops::PlayAction;
use crate::reveal::{REVEAL_HIGHLIGHT_DURATION, RevealState, RevealTarget};
use crate::state::{DragTrackPayload, InspectColumn, InspectSortState};
use crate::tokens;

#[path = "inspect_layout_harness.rs"]
mod harness;
use harness::{Harness, click_at, collect_texts, mk_playlist, row_id, setup_ctx};

#[test]
fn selection_click_ctrl_shift_and_reserved_action_line_do_not_jump() {
    let ctx = setup_ctx(1.0);
    let mut h = Harness::new(mk_playlist(10, "Mix", false), ResolvedLang::En);
    let size = Vec2::new(960.0, 640.0);
    let _ = h.frame(&ctx, size, egui::RawInput::default());
    let row0_before = ctx.read_response(row_id(&h.pl, 0)).expect("row 0").rect;
    let pl = Arc::clone(&h.pl);
    let click_spot = |i: usize| {
        let r = ctx.read_response(row_id(&pl, i)).expect("row").rect;
        Pos2::new(r.right() - 100.0, r.top() + 8.0)
    };

    // Single click selects row 0.
    let _ = h.frame(&ctx, size, click_at(click_spot(0), egui::Modifiers::NONE));
    assert_eq!(h.selected, HashSet::from([0]));

    // Ctrl+click toggles row 2 on; action line appears without shifting row 0.
    let p2 = click_spot(2);
    let _ = h.frame(
        &ctx,
        size,
        egui::RawInput {
            time: Some(1.0),
            events: vec![egui::Event::PointerMoved(p2)],
            ..Default::default()
        },
    );
    let mut ctrl_click = click_at(p2, egui::Modifiers::CTRL);
    ctrl_click.time = Some(1.1);
    let _ = h.frame(&ctx, size, ctrl_click);
    assert_eq!(h.selected, HashSet::from([0, 2]));
    let row0_after = ctx.read_response(row_id(&h.pl, 0)).expect("row 0").rect;
    assert!(
        (row0_before.top() - row0_after.top()).abs() < 0.5,
        "list jumped from {} to {}",
        row0_before.top(),
        row0_after.top()
    );

    // Shift+click ranges from anchor (2) to row 4.
    let mut shift_click = click_at(click_spot(4), egui::Modifiers::SHIFT);
    shift_click.time = Some(2.0);
    let _ = h.frame(&ctx, size, shift_click);
    assert_eq!(h.selected, HashSet::from([0, 2, 3, 4]));
}

#[test]
fn links_emit_open_track_link_without_altering_selection() {
    let ctx = setup_ctx(1.0);
    let mut h = Harness::new(mk_playlist(5, "Mix", false), ResolvedLang::En);
    let size = Vec2::new(960.0, 640.0);
    h.selected.insert(4);
    let _ = h.frame(&ctx, size, egui::RawInput::default());

    let r0 = row_id(&h.pl, 0);
    let artist_pos = ctx
        .read_response(r0.with(("artist", 0)))
        .expect("artist")
        .rect
        .center();
    let (acts, _) = h.frame(&ctx, size, click_at(artist_pos, egui::Modifiers::NONE));
    assert!(
        acts.iter()
            .any(|a| matches!(a, PlayAction::OpenTrackLink { .. }))
    );
    assert_eq!(
        h.selected,
        HashSet::from([4]),
        "artist link stole selection"
    );

    let album_pos = ctx
        .read_response(r0.with("album"))
        .expect("album")
        .rect
        .center();
    let (acts, _) = h.frame(&ctx, size, click_at(album_pos, egui::Modifiers::NONE));
    assert!(
        acts.iter()
            .any(|a| matches!(a, PlayAction::OpenTrackLink { .. }))
    );
    assert_eq!(h.selected, HashSet::from([4]), "album link stole selection");
}

#[test]
fn play_slot_toggles_pause_on_playing_row_and_starts_other_rows() {
    let ctx = setup_ctx(1.0);
    let mut h = Harness::new(mk_playlist(5, "Mix", false), ResolvedLang::En);
    h.playing_vid = Some("vid000".to_string());
    h.is_playing = true;
    let size = Vec2::new(960.0, 640.0);
    let _ = h.frame(&ctx, size, egui::RawInput::default());

    let r0 = row_id(&h.pl, 0);
    let r0_rect = ctx.read_response(r0).expect("row 0").rect;
    let _ = h.frame(
        &ctx,
        size,
        egui::RawInput {
            events: vec![egui::Event::PointerMoved(r0_rect.center())],
            ..Default::default()
        },
    );
    let play0 = ctx
        .read_response(r0.with("play"))
        .expect("play0")
        .rect
        .center();
    let (acts, _) = h.frame(&ctx, size, click_at(play0, egui::Modifiers::NONE));
    assert!(acts.iter().any(|a| matches!(a, PlayAction::TogglePause)));
    assert!(
        !acts
            .iter()
            .any(|a| matches!(a, PlayAction::PlayFromOrigin { .. }))
    );

    let r1 = row_id(&h.pl, 1);
    let r1_rect = ctx.read_response(r1).expect("row 1").rect;
    let _ = h.frame(
        &ctx,
        size,
        egui::RawInput {
            events: vec![egui::Event::PointerMoved(r1_rect.center())],
            ..Default::default()
        },
    );
    let play1 = ctx
        .read_response(r1.with("play"))
        .expect("play1")
        .rect
        .center();
    let (acts, _) = h.frame(&ctx, size, click_at(play1, egui::Modifiers::NONE));
    assert!(
        acts.iter()
            .any(|a| matches!(a, PlayAction::PlayFromOrigin { start_idx: 1, .. }))
    );
}

#[test]
fn dragging_a_selected_row_populates_drag_track_payload() {
    let ctx = setup_ctx(1.0);
    let mut h = Harness::new(mk_playlist(6, "Mix", false), ResolvedLang::En);
    h.selected = HashSet::from([0, 1]);
    let size = Vec2::new(960.0, 640.0);
    let _ = h.frame(&ctx, size, egui::RawInput::default());
    let pl = Arc::clone(&h.pl);
    let r0 = ctx.read_response(row_id(&pl, 0)).expect("row 0").rect;
    let start = Pos2::new(r0.right() - 100.0, r0.top() + 8.0);
    let _ = h.frame(
        &ctx,
        size,
        egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
    );
    let _ = h.frame(
        &ctx,
        size,
        egui::RawInput {
            events: vec![egui::Event::PointerMoved(start + Vec2::new(0.0, 40.0))],
            ..Default::default()
        },
    );
    let payload = egui::DragAndDrop::payload::<DragTrackPayload>(&ctx).expect("drag payload");
    assert_eq!(payload.source_playlist_id, "PL_TEST");
    assert_eq!(payload.tracks.len(), 2);
}

#[test]
fn at_least_four_full_rows_visible_at_900x600_with_125_percent_scale() {
    // 900x600 physical px at 125% = 720x480 logical pt; minus 48 pt top bar = 432 pt central panel.
    let ctx = setup_ctx(1.25);
    let mut h = Harness::new(mk_playlist(12, "benimdür", true), ResolvedLang::Tr);
    let panel_size = Vec2::new(720.0, 480.0 - tokens::TOP_BAR_HEIGHT);
    let player_cover_h = tokens::PLAYER_HEIGHT_NARROW + tokens::PLAYER_BOTTOM_OFFSET;
    let visible_bottom = panel_size.y - player_cover_h;

    let _ = h.frame(&ctx, panel_size, egui::RawInput::default());
    let mut full_rows = 0usize;
    for i in 0..12 {
        if let Some(resp) = ctx.read_response(row_id(&h.pl, i))
            && resp.rect.bottom() <= visible_bottom + 0.5
        {
            full_rows += 1;
        }
    }
    assert!(
        full_rows >= 4,
        "expected >= 4 full rows above floating player at 900x600 @ 125% (bottom <= {visible_bottom}), got {full_rows}"
    );
}

#[test]
fn reveal_consumes_once_highlights_neutrally_and_stops_repaint_after_expiry() {
    let pl = mk_playlist(30, "Mix", false);
    let refs: Vec<&Track> = pl.tracks.iter().collect();
    let mut state = RevealState::default();
    let t0 = Instant::now();
    state.target = Some(RevealTarget {
        list: ListOrigin::YouTubePlaylist {
            playlist_id: pl.id.clone(),
        },
        entry: EntryKey::from_track(&pl.tracks[20], 20),
        requested_at: t0,
        awaiting_load: false,
        fallback_artist: None,
        fallback_title: String::new(),
    });
    let eff1 = state.consume_for_playlist(&pl.id, &refs, t0);
    assert_eq!(eff1.scroll_to, Some(20));
    assert_eq!(eff1.highlight_row, Some(20));
    assert!(eff1.repaint_after.is_some());

    let eff2 =
        state.consume_for_playlist(&pl.id, &refs, t0 + std::time::Duration::from_millis(200));
    assert_eq!(eff2.scroll_to, None);
    assert_eq!(eff2.highlight_row, Some(20));

    let eff3 = state.consume_for_playlist(&pl.id, &refs, t0 + REVEAL_HIGHLIGHT_DURATION);
    assert_eq!(eff3.highlight_row, None);
    assert_eq!(eff3.repaint_after, None);
}

#[test]
fn header_sort_toggle_and_all_columns_reachable() {
    let mut sort = InspectSortState::default();
    crate::views::inspect_sort::toggle_sort(&mut sort, InspectColumn::Title);
    assert_eq!((sort.column, sort.asc), (InspectColumn::Title, true));
    crate::views::inspect_sort::toggle_sort(&mut sort, InspectColumn::Title);
    assert_eq!((sort.column, sort.asc), (InspectColumn::Title, false));
    for col in [
        InspectColumn::Position,
        InspectColumn::Title,
        InspectColumn::Artist,
        InspectColumn::Album,
        InspectColumn::Duration,
        InspectColumn::Type,
        InspectColumn::Status,
    ] {
        crate::views::inspect_sort::toggle_sort(&mut sort, col);
        assert_eq!(sort.column, col);
    }
    let _ = PlayOrigin::default();
}

#[test]
fn turkish_playlist_page_at_125_percent_stays_inside_viewport() {
    let ctx = setup_ctx(1.25);
    let mut h = Harness::new(
        mk_playlist(8, "Çok Uzun Türkçe Liste Adı ğüşiöç", true),
        ResolvedLang::Tr,
    );
    for size in [Vec2::new(720.0, 480.0), Vec2::new(1024.0, 576.0)] {
        let (_, shapes) = h.frame(&ctx, size, egui::RawInput::default());
        let mut texts = Vec::new();
        for s in &shapes {
            collect_texts(&s.shape, &mut texts);
        }
        let bounds = Rect::from_min_size(Pos2::ZERO, size).expand(2.0);
        for (text, rect) in texts {
            assert!(
                rect.right() <= bounds.right() && rect.left() >= bounds.left(),
                "TR @ 125% size={size:?}: {text:?} at {rect:?} overflowed horizontally beyond {bounds:?}"
            );
        }
    }
}

#[test]
fn space_in_inspector_with_focused_row_toggles_selection_not_playback() {
    use std::sync::mpsc;

    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    let pl = mk_playlist(5, "Mix", false);
    let item = crate::media_source::PlayableItem::from(&pl.tracks[0]);
    app.play_queue.start_with_items(vec![item], 0, 1);
    assert!(matches!(
        app.player.snapshot().state,
        crate::player::PlayerState::Stopped
    ));

    app.active_tab = crate::state::GuiTab::Inspector;
    app.selected_playlist_id = Some(pl.id.clone());
    app.playlist_cache.insert(pl.id.clone(), (*pl).clone());
    app.inspect_focused_row = Some(1);
    app.first_frame_logged = true;

    let ctx = setup_ctx(1.0);
    let space = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0))),
        events: vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut space_remaining = false;
    let _ = ctx.run(space.clone(), |ctx| {
        crate::app_shell::update(&mut app, ctx);
        space_remaining = ctx.input(|i| i.key_pressed(egui::Key::Space));
    });
    assert!(
        matches!(
            app.player.snapshot().state,
            crate::player::PlayerState::Stopped
        ),
        "playback must not start when Space selects a focused Inspector row"
    );
    assert!(
        app.inspect_selected.contains(&1),
        "Space must toggle selection of focused Inspector row"
    );
    assert!(
        !space_remaining,
        "Space must be consumed once by the focused Inspector row"
    );

    // Without a focused row, global Space is claimed and consumed for playback toggle.
    app.inspect_focused_row = None;
    let mut claimed_without_focus = true;
    let _ = ctx.run(space, |ctx| {
        claimed_without_focus = crate::views::inspect_actions::space_claims_inspect_row(ctx, &app);
    });
    assert!(!claimed_without_focus);
}

#[test]
fn indexed_reveal_matches_duplicate_set_video_id_and_expires_cleanly() {
    let pl = mk_playlist(10, "DupMix", false);
    let rows: Vec<usize> = (0..pl.tracks.len()).rev().collect(); // reversed view order
    let t0 = Instant::now();
    let target_track = &pl.tracks[3]; // sits at index 6 in reversed `rows`
    let mut state = RevealState {
        target: Some(RevealTarget {
            list: ListOrigin::YouTubePlaylist {
                playlist_id: pl.id.clone(),
            },
            entry: EntryKey::from_track(target_track, 3),
            requested_at: t0,
            awaiting_load: false,
            fallback_artist: None,
            fallback_title: String::new(),
        }),
        ..Default::default()
    };
    let eff1 =
        crate::views::inspect_actions::consume_reveal_for_playlist(&mut state, &pl, &rows, t0);
    assert_eq!(eff1.scroll_to, Some(6));
    assert_eq!(eff1.highlight_row, Some(6));
    assert!(eff1.repaint_after.is_some());

    let eff2 = crate::views::inspect_actions::consume_reveal_for_playlist(
        &mut state,
        &pl,
        &rows,
        t0 + REVEAL_HIGHLIGHT_DURATION,
    );
    assert_eq!(eff2.highlight_row, None);
    assert_eq!(eff2.repaint_after, None);
}
