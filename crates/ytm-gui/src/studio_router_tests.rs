use std::sync::mpsc;

use eframe::egui::{Pos2, Rect, Vec2};
use ytm_ops::{DedupeConfig, plan_dedupe};

use super::*;
use crate::contracts::{AccentPalette, UiLang};
use crate::i18n::ResolvedLang;
use crate::state::AsyncState;
use crate::theme::Palette;
use crate::worker_msgs::{WorkerCmd, WorkerEvent};

const TOOLS: [GuiTab; 6] = [
    GuiTab::Dedupe,
    GuiTab::SmartRoute,
    GuiTab::Sort,
    GuiTab::SetOps,
    GuiTab::Health,
    GuiTab::GenreSplit,
];

type Channels = (mpsc::Receiver<WorkerCmd>, mpsc::Sender<WorkerEvent>);

fn demo_app() -> (YtmGuiApp, Channels) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (evt_tx, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    app.gui_config.ui_lang = UiLang::Tr;
    crate::studio_demo::fill(&mut app);
    (app, (cmd_rx, evt_tx))
}

fn collect(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

/// Every text the active tool paints, with its place on the page.
fn texts(app: &mut YtmGuiApp, size: Vec2) -> Vec<(String, Rect)> {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, 1.25);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    crate::views::tool_frame::stash_context(&ctx, ResolvedLang::Tr, &pal);
    let mut out = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let frame = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let active = app
                    .selected_playlist_id
                    .as_ref()
                    .and_then(|id| app.playlist_cache.get(id))
                    .cloned();
                show(ui, app, active.as_ref());
            });
        });
        out.clear();
        for s in &frame.shapes {
            collect(&s.shape, &mut out);
        }
    }
    out
}

#[test]
fn turkish_results_use_plain_words_and_fit_a_narrow_window() {
    let (mut app, _channels) = demo_app();
    for tab in TOOLS {
        app.active_tab = tab;
        let texts = texts(&mut app, Vec2::new(560.0, 1600.0));
        assert!(
            texts.iter().any(|(t, _)| t.contains("Midnight Harbor")
                || t.contains("Kayıp")
                || t.contains("Electronic")),
            "{tab:?} shows no results: {texts:?}"
        );
        for (text, rect) in &texts {
            assert!(rect.left() < 562.0, "{tab:?}: '{text}' starts off screen");
            let jargon = [
                "ATV",
                "LIS",
                "POST",
                "SQLite",
                "sim ",
                "->",
                "Asc",
                "Desc",
                "Artist",
                "Threshold",
            ];
            for word in jargon {
                assert!(
                    !text.contains(word),
                    "{tab:?} still says {word:?}: '{text}'"
                );
            }
        }
    }
}

#[test]
fn a_tool_without_a_playlist_says_why_it_cannot_start() {
    let (mut app, _channels) = demo_app();
    app.selected_playlist_id = None;
    for tab in TOOLS.into_iter().filter(|t| *t != GuiTab::SetOps) {
        app.active_tab = tab;
        let texts = texts(&mut app, Vec2::new(900.0, 900.0));
        assert!(
            texts.iter().any(|(t, _)| t == "Önce bir liste seçin."),
            "{tab:?} gives no reason: {texts:?}"
        );
    }
    app.active_tab = GuiTab::SetOps;
    app.set_form.playlist_b = app.set_form.playlist_a.clone();
    let texts = texts(&mut app, Vec2::new(900.0, 900.0));
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.starts_with("A ve B aynı liste"))
    );
}

#[test]
fn a_result_for_another_playlist_is_dropped() {
    let (mut app, (_cmd_rx, evt_tx)) = demo_app();
    let plan = plan_dedupe(
        &app.playlist_cache[crate::studio_demo::SOURCE_ID],
        &DedupeConfig::default(),
    )
    .expect("plan");
    app.dedupe_plan = AsyncState::Idle;
    app.selected_playlist_id = Some("PL_CALM".to_string());
    let id = crate::studio_demo::SOURCE_ID.to_string();
    evt_tx
        .send(WorkerEvent::DedupePlanned(id.clone(), Ok(plan.clone())))
        .expect("send");
    app.drain_events();
    assert!(matches!(app.dedupe_plan, AsyncState::Idle));

    app.selected_playlist_id = Some(id.clone());
    evt_tx
        .send(WorkerEvent::DedupePlanned(id, Ok(plan)))
        .expect("send");
    app.drain_events();
    assert!(app.dedupe_plan.data().is_some());
}

#[test]
fn smart_route_never_suggests_a_playlist_the_user_cannot_edit() {
    let (app, _channels) = demo_app();
    let plan = app.smart_route_state.plan_state.data().expect("plan");
    let targets: Vec<&str> = plan
        .tracks
        .iter()
        .flat_map(|t| &t.candidates)
        .map(|c| c.target_playlist_id.as_str())
        .collect();
    assert!(targets.contains(&"PL_DRIVE"), "{targets:?}");
    assert!(!targets.contains(&"PL_FOREIGN"), "{targets:?}");
}

#[test]
fn a_scan_left_behind_by_any_playlist_change_does_not_stay_loading() {
    let (mut app, (_cmd_rx, evt_tx)) = demo_app();
    app.health_report = AsyncState::Loading("…".to_string());
    // Back/Forward, the command palette and links write the selection directly.
    app.selected_playlist_id = Some("PL_CALM".to_string());
    let late = WorkerEvent::HealthScanned(
        crate::studio_demo::SOURCE_ID.to_string(),
        Err("late".to_string()),
    );
    evt_tx.send(late).expect("send");
    app.drain_events();
    crate::app_frame::sync_studio_playlist(&mut app);
    assert!(matches!(app.health_report, AsyncState::Idle));
}
