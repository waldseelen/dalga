//! Clicks the menus open at the smallest window: no entry may be covered or cut off.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui;
use ytm_core::Track;

use super::PlayerBarOutcome;
use super::right::{RightControlsCtx, render_right_controls};
use crate::audio_fx::AudioEffects;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::media_source::PlayableItem;
use crate::play_queue::PlayQueue;
use crate::player::PlayerSnapshot;
use crate::right_drawer::RightDrawerTab;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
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
            let _ = self.frame(Vec::new());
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
        let _ = self.frame(vec![egui::Event::PointerMoved(at)]);
        let _ = self.frame(vec![press(true)]);
        let _ = self.frame(vec![press(false)]);
        self.settle()
    }

    fn click_text(&mut self, seen: &Texts, label: &str) -> Texts {
        let at = find(seen, label).center();
        self.click(at, egui::PointerButton::Primary)
    }

    fn wheel_at(&mut self, at: egui::Pos2, dy: f32) -> Texts {
        let _ = self.frame(vec![egui::Event::PointerMoved(at)]);
        let _ = self.frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            modifiers: egui::Modifiers::NONE,
        }]);
        self.settle()
    }
}

fn texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Texts) {
    match shape {
        egui::Shape::Text(t) => {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            if clip.expand(0.5).contains(rect.center()) {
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

/// The right end of the player bar, holding the `…` SVG menu button at the far right.
fn player_menu(
    ctx: &egui::Context,
    item: &PlayableItem,
    queue: &PlayQueue,
    snap: &PlayerSnapshot,
    playlists: &[ytm_core::PlaylistSummary],
    effects: &mut AudioEffects,
    more_btn_pos: &Cell<egui::Pos2>,
) {
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    egui::TopBottomPanel::bottom("bar").show(ctx, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let right_edge = ui.max_rect().right();
            let center_y = ui.max_rect().center().y;
            more_btn_pos.set(egui::pos2(right_edge - 16.0, center_y));
            render_right_controls(
                ui,
                RightControlsCtx {
                    lang: ResolvedLang::En,
                    pal: &pal,
                    current: Some(item),
                    liked: false,
                    queue,
                    snap,
                    muted: false,
                    right_drawer: RightDrawerTab::default(),
                    mini_player_open: false,
                    favourite_playlist_id: None,
                    playlists,
                    current_effects: effects,
                    show_volume_rail: false,
                    volume_width: 0.0,
                    show_right_extras_inline: false,
                    shuffle_repeat_in_menu: true,
                    like_in_menu: true,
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
    let more_at = Rc::new(Cell::new(egui::Pos2::ZERO));
    let more_ref = Rc::clone(&more_at);
    let mut screen = Screen::new(|ctx| {
        player_menu(ctx, &item, &queue, &snap, &[], &mut effects, &more_ref);
    });
    let _closed = screen.settle();
    let open = screen.click(more_at.get(), egui::PointerButton::Primary);
    let entries = ["Radio", "Add to playlist", "YouTube Links"];
    assert_readable(&open, &entries);

    let links = screen.click_text(&open, "YouTube Links");
    assert_readable(&links, &entries);
    let links = screen.wheel_at(find(&links, "YouTube Links").center(), -600.0);
    find(&links, "Copy link");

    let fx = screen.click_text(&links, "Audio FX / EQ / Timer");
    assert_readable(&fx, &[]);
    let scrolled = screen.wheel_at(find(&fx, "Audio FX / EQ / Timer").center(), -2000.0);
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
    let more_at = Rc::new(Cell::new(egui::Pos2::ZERO));
    let more_ref = Rc::clone(&more_at);
    let mut screen = Screen::new(|ctx| {
        player_menu(ctx, &item, &queue, &snap, &[], &mut effects, &more_ref);
    });
    let _closed = screen.settle();
    let open = screen.click(more_at.get(), egui::PointerButton::Primary);
    let fx = screen.click_text(&open, "Audio FX / EQ / Timer");
    let _scrolled = screen.wheel_at(find(&fx, "Audio FX / EQ / Timer").center(), -2000.0);
    let shut = screen.click(more_at.get(), egui::PointerButton::Primary);
    assert!(shut.iter().all(|(t, _)| t != "Radio"), "{shut:?}");
    let again = screen.click(more_at.get(), egui::PointerButton::Primary);
    find(&again, "Radio");
}

#[test]
fn a_long_playlist_list_in_more_menu_scrolls_inside_the_window() {
    let playlists = thirty_playlists();
    let item = PlayableItem::from(&track());
    let queue = PlayQueue::default();
    let snap = PlayerSnapshot::default();
    let mut effects = AudioEffects::default();
    let more_at = Rc::new(Cell::new(egui::Pos2::ZERO));
    let more_ref = Rc::clone(&more_at);
    let mut screen = Screen::new(|ctx| {
        player_menu(
            ctx,
            &item,
            &queue,
            &snap,
            &playlists,
            &mut effects,
            &more_ref,
        );
    });
    let _closed = screen.settle();
    let open = screen.click(more_at.get(), egui::PointerButton::Primary);
    let expanded = screen.click_text(&open, "Add to playlist");
    let scrolled = screen.wheel_at(find(&expanded, "Playlist number 1").center(), -3000.0);
    find(&scrolled, "Playlist number 29");
    assert_readable(&scrolled, &[]);
}
