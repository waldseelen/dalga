//! Clicks the menus open at the smallest window: no entry may be covered or cut off.

use std::sync::Arc;

use eframe::egui;
use ytm_core::Track;

use super::PlayerBarOutcome;
use super::left::{LeftTrackCtx, render_left_track_info};
use super::right::{RightControlsCtx, render_right_controls};
use crate::audio_fx::AudioEffects;
use crate::i18n::ResolvedLang;
use crate::media_source::PlayableItem;
use crate::play_queue::PlayQueue;
use crate::player::PlayerSnapshot;
use crate::right_drawer::RightDrawerTab;
use crate::sync_queue::SyncQueue;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};

const SCREEN: egui::Vec2 = egui::vec2(560.0, 480.0);

type Texts = Vec<(String, egui::Rect)>;

struct Screen<F: FnMut(&egui::Context)> {
    ctx: egui::Context,
    draw: F,
    time: f64,
}

impl<F: FnMut(&egui::Context)> Screen<F> {
    fn new(draw: F) -> Self {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        crate::fonts::install(&ctx);
        crate::theme::apply_theme(&ctx, true, 1.25);
        Self {
            ctx,
            draw,
            time: 0.0,
        }
    }

    /// One frame, returning the texts that can be seen (those scrolled out of view are not).
    fn frame(&mut self, events: Vec<egui::Event>) -> Texts {
        self.time += 0.5;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(input, |ctx| (self.draw)(ctx));
        let mut seen = Vec::new();
        for clipped in &out.shapes {
            texts(&clipped.shape, clipped.clip_rect, &mut seen);
        }
        seen
    }

    fn settle(&mut self) -> Texts {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
        self.frame(Vec::new())
    }

    fn click(&mut self, at: egui::Pos2, button: egui::PointerButton) -> Texts {
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
        self.settle()
    }

    fn click_text(&mut self, seen: &Texts, label: &str) -> Texts {
        let at = find(seen, label).center();
        self.click(at, egui::PointerButton::Primary)
    }
}

fn texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Texts) {
    match shape {
        egui::Shape::Text(t) => {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            if clip.expand(0.5).contains(rect.center()) {
                // What the scroll area shows of it.
                out.push((t.galley.text().to_string(), rect.intersect(clip)));
            }
        }
        egui::Shape::Vec(all) => all.iter().for_each(|s| texts(s, clip, out)),
        _ => {}
    }
}

fn find(seen: &Texts, label: &str) -> egui::Rect {
    seen.iter()
        .find(|(t, _)| t == label)
        .unwrap_or_else(|| panic!("no {label:?} in {seen:?}"))
        .1
}

/// Every text is on screen and no menu entry lies under another one.
fn assert_readable(seen: &Texts, entries: &[&str]) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN);
    for (text, rect) in seen {
        assert!(screen.expand(0.5).contains_rect(*rect), "{text:?} {rect:?}");
    }
    for entry in entries {
        let rect = find(seen, entry).shrink(1.0);
        let under: Vec<_> = seen
            .iter()
            .filter(|(t, other)| t != entry && other.shrink(1.0).intersects(rect))
            .collect();
        assert!(under.is_empty(), "{entry:?} is covered by {under:?}");
    }
}

fn track() -> Track {
    Track {
        video_id: "vid".into(),
        title: "Song".into(),
        ..Track::from(&PlayableItem::from_local_path(std::path::Path::new(
            "a.mp3",
        )))
    }
}

fn thirty_playlists() -> Vec<ytm_core::PlaylistSummary> {
    (0..30)
        .map(|n| ytm_core::PlaylistSummary {
            id: format!("PL{n}"),
            title: format!("Playlist number {n}"),
            owned: true,
            track_count: None,
            is_liked_music: false,
        })
        .collect()
}

/// The right end of the player bar, holding the "•••" menu.
fn player_menu(
    ctx: &egui::Context,
    item: &PlayableItem,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    effects: &mut AudioEffects,
) {
    egui::TopBottomPanel::bottom("bar").show(ctx, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            render_right_controls(
                ui,
                RightControlsCtx {
                    lang: ResolvedLang::En,
                    current: Some(item),
                    queue,
                    snap,
                    muted: false,
                    right_drawer: RightDrawerTab::default(),
                    favourite_playlist_id: None,
                    playlists: &[],
                    current_effects: effects,
                    show_secondary_inline: false,
                    show_codec_badge: false,
                    volume_width: 0.0,
                },
                &mut PlayerBarOutcome::default(),
            );
        });
    });
}

#[test]
fn the_player_menu_never_covers_its_own_entries() {
    let item = PlayableItem::from(&track());
    assert!(item.source.is_remote_account());
    let queue = PlayQueue::default();
    let snap = PlayerSnapshot::default();
    let mut effects = AudioEffects::default();
    let mut screen = Screen::new(|ctx| {
        player_menu(ctx, &item, &queue, &snap, &mut effects);
    });
    let closed = screen.settle();
    let open = screen.click_text(&closed, "•••");
    let entries = ["Radio", "YouTube Links", "Audio FX / EQ / Timer"];
    assert_readable(&open, &entries);

    let links = screen.click_text(&open, "YouTube Links");
    assert_readable(&links, &entries);
    find(&links, "Copy link");

    let fx = screen.click_text(&links, "Audio FX / EQ / Timer");
    assert_readable(&fx, &[]);
    // Taller than the window now: the last timer is reached by scrolling.
    let over_menu = find(&fx, "Flat").center();
    screen.frame(vec![egui::Event::PointerMoved(over_menu)]);
    screen.frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        modifiers: egui::Modifiers::NONE,
    }]);
    let scrolled = screen.settle();
    assert_readable(&scrolled, &[]);
    find(&scrolled, "120 min");
}

#[test]
fn a_context_menu_at_the_right_edge_never_covers_its_own_entries() {
    let playlists = thirty_playlists();
    let mut queue = SyncQueue::default();
    let mut toast = None;
    let mut actions = Vec::new();
    let mut screen = Screen::new(|ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let row = ui.button("row");
                attach_context_menu(
                    &row,
                    || {
                        let track = track();
                        ContextTarget::Track {
                            queue_list: Arc::from([track.clone()]),
                            track,
                            row_idx: 0,
                        }
                    },
                    ContextMenuEnv {
                        lang: ResolvedLang::En,
                        playlists: &playlists,
                        sync_queue: &mut queue,
                        toast: &mut toast,
                        actions: &mut actions,
                    },
                    None,
                );
            });
        });
    });
    let closed = screen.settle();
    let open = screen.click(
        find(&closed, "row").center(),
        egui::PointerButton::Secondary,
    );
    let add = "Add to Playlist";
    let expanded = screen.click_text(&open, add);
    assert_readable(&expanded, &[add, "Play Now"]);
    find(&expanded, "Playlist number 0");
}

#[test]
fn a_reopened_menu_starts_at_its_first_entry() {
    let item = PlayableItem::from(&track());
    let queue = PlayQueue::default();
    let snap = PlayerSnapshot::default();
    let mut effects = AudioEffects::default();
    let mut screen = Screen::new(|ctx| {
        player_menu(ctx, &item, &queue, &snap, &mut effects);
    });
    let closed = screen.settle();
    let open = screen.click_text(&closed, "•••");
    let fx = screen.click_text(&open, "Audio FX / EQ / Timer");
    screen.frame(vec![egui::Event::PointerMoved(find(&fx, "Flat").center())]);
    screen.frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        modifiers: egui::Modifiers::NONE,
    }]);
    let scrolled = screen.settle();
    // Close with the button that opened it, then open it again.
    let shut = screen.click_text(&scrolled, "•••");
    assert!(shut.iter().all(|(t, _)| t != "Radio"), "{shut:?}");
    let again = screen.click_text(&shut, "•••");
    find(&again, "Radio");
}

#[test]
fn a_long_playlist_list_scrolls_inside_the_window() {
    let playlists = thirty_playlists();
    let item = PlayableItem::from(&track());
    let queue = PlayQueue::default();
    let favorites = std::collections::HashSet::new();
    let mut staged = SyncQueue::default();
    let mut toast = None;
    let mut screen = Screen::new(|ctx| {
        egui::TopBottomPanel::bottom("bar").show(ctx, |ui| {
            render_left_track_info(
                ui,
                LeftTrackCtx {
                    lang: ResolvedLang::En,
                    current: Some(&item),
                    queue: &queue,
                    playlists: &playlists,
                    art_tex: None,
                    sync_queue: &mut staged,
                    toast: &mut toast,
                    favorite_ids: &favorites,
                },
                &mut PlayerBarOutcome::default(),
            );
        });
    });
    let closed = screen.settle();
    let open = screen.click_text(&closed, "+");
    screen.frame(vec![egui::Event::PointerMoved(
        find(&open, "Playlist number 1").center(),
    )]);
    screen.frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -3000.0),
        modifiers: egui::Modifiers::NONE,
    }]);
    let scrolled = screen.settle();
    find(&scrolled, "Playlist number 29");
    assert_readable(&scrolled, &[]);
}
