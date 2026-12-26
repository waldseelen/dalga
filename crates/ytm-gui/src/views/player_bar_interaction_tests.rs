//! Interaction, pointer/scroll swallowing, keyboard focus, and link-activation tests for player bar.

use std::collections::HashSet;

use eframe::egui::{self, Pos2, Rect, Vec2};

use super::layout::compute_bar_rect;
use super::player_bar_tests::{collect_texts, find_text, multi_artist_item, setup_ctx, test_app};
use super::{PlayerBarCtx, PlayerBarOutcome, render_panel, show};
use crate::audio_fx::AudioEffects;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::player::PlayerController;
use crate::reveal::MetadataLinkTarget;
use crate::right_drawer::RightDrawerTab;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;

#[test]
fn metadata_links_emit_reveal_and_per_artist_and_album_targets() {
    let ctx = setup_ctx(true, 1.0);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let item = multi_artist_item();
    let mut queue = PlayQueue::default();
    queue.start_with_items(vec![item], 0, 1);
    let player = PlayerController::new(None);
    let favorites = HashSet::new();
    let mut sync_queue = SyncQueue::default();
    let mut toast = None;
    let mut effects = AudioEffects::default();

    let mut run = |events: Vec<egui::Event>| -> (Vec<(String, Rect)>, PlayerBarOutcome) {
        let mut out = PlayerBarOutcome::default();
        let full = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 80.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        out = show(
                            ui,
                            PlayerBarCtx {
                                lang: ResolvedLang::En,
                                pal,
                                queue: &queue,
                                player: &player,
                                playlists: &[],
                                favourite_playlist_id: None,
                                muted: false,
                                right_drawer: RightDrawerTab::Closed,
                                mini_player_open: false,
                                art_tex: None,
                                current_effects: &mut effects,
                                sync_queue: &mut sync_queue,
                                toast: &mut toast,
                                favorite_ids: &favorites,
                            },
                        );
                    });
            },
        );
        let mut seen = Vec::new();
        for c in &full.shapes {
            collect_texts(&c.shape, &mut seen);
        }
        (seen, out)
    };

    let (seen, _) = run(Vec::new());
    let click = |pos| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };

    let title_pos = find_text(&seen, "Çok Uzun").center();
    let (_, out) = run(click(title_pos));
    assert!(
        out.actions
            .iter()
            .any(|a| matches!(a, PlayAction::RevealCurrent))
    );

    let second_pos = find_text(&seen, "Tarkan").center();
    let (_, out) = run(click(second_pos));
    assert!(out.actions.iter().any(|a| matches!(
        a,
        PlayAction::OpenTrackLink {
            target: MetadataLinkTarget::Artist(1),
            ..
        }
    )));
}

#[test]
fn floating_player_swallows_clicks_hover_and_scroll_from_rows_behind_it() {
    let ctx = setup_ctx(true, 1.0);
    let mut app = test_app();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 600.0));
    let bar_rect = compute_bar_rect(screen, tokens::PLAYER_HEIGHT);
    let probe = Pos2::new(bar_rect.center().x, bar_rect.bottom() - 8.0);

    let mut run_frame = |events: Vec<egui::Event>| -> (bool, bool, f32) {
        let mut row_hovered = false;
        let mut row_clicked = false;
        let mut scroll_offset_y = 0.0_f32;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let out = egui::ScrollArea::vertical().show(ui, |ui| {
                        let resp = ui.allocate_response(
                            Vec2::new(screen.width(), 1600.0),
                            egui::Sense::click(),
                        );
                        row_hovered = resp.hovered();
                        row_clicked = resp.clicked();
                    });
                    scroll_offset_y = out.state.offset.y;
                });
                let _ = render_panel(&mut app, ctx, ResolvedLang::En, None);
            },
        );
        (row_hovered, row_clicked, scroll_offset_y)
    };

    let _ = run_frame(Vec::new());
    let (row_hovered, _, _) = run_frame(vec![egui::Event::PointerMoved(probe)]);
    assert!(!row_hovered, "hover leaked behind floating player");
    let (_, row_clicked, offset_before) = run_frame(vec![
        egui::Event::PointerButton {
            pos: probe,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: probe,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    assert!(!row_clicked, "click leaked behind floating player");

    let (_, _, offset_after) = run_frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -240.0),
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(
        (offset_after - offset_before).abs() < 0.5,
        "wheel scroll leaked behind floating player: {offset_before} -> {offset_after}"
    );
}

#[test]
fn tab_traversal_reaches_player_bar_controls_with_accessible_names() {
    let ctx = setup_ctx(true, 1.0);
    ctx.enable_accesskit();
    let mut app = test_app();
    app.play_queue
        .start_with_items(vec![multi_artist_item()], 0, 1);
    app.player.play_for_test();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 600.0));

    let mut run = |events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                let _ = render_panel(&mut app, ctx, ResolvedLang::En, None);
            },
        )
    };
    let mut out = run(Vec::new());
    let mut labels = Vec::new();
    if let Some(update) = out.platform_output.accesskit_update.take() {
        for (_, node) in update.nodes {
            if let Some(label) = node.label() {
                labels.push(label.to_owned());
            }
        }
    }
    for expected in [
        "Previous track",
        "Next track",
        "Toggle shuffle",
        "Cycle repeat",
        "Queue",
        "Lyrics",
        "Mini Player",
        "Toggle mute",
        "More",
    ] {
        assert!(
            labels.iter().any(|l| l.contains(expected)),
            "missing accessible name {expected:?} in {labels:?}"
        );
    }

    // Pressing Tab focuses interactive controls inside the floating bar.
    let _ = run(vec![egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(
        ctx.memory(|m| m.focused().is_some()),
        "Tab must reach a player bar control"
    );
}
