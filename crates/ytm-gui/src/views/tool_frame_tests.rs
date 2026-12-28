use std::collections::{HashMap, HashSet};
use std::sync::mpsc;

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{
    MusicVideoType, Playlist, PlaylistPrivacy, PlaylistSummary, Track, TrackAvailability,
};

use super::*;
use crate::account_view::AccountView;
use crate::auth_store::AudioQuality;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::state::{
    AsyncState, BrowserKind, DedupeForm, GenreSplitForm, GuiTab, HealthForm, SetOpsForm, SortForm,
    SplitPaneState,
};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::views::dedupe_state::DedupeViewState;
use crate::views::smart_route_state::SmartRouteViewState;
use crate::views::{
    auth, connect_account, dedupe, genre_split, genres_snapshots, health, set_ops, smart_route,
    sort, split_diff, sync,
};

fn setup_ctx(font_scale: f32, lang: ResolvedLang, pal: &Palette) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    stash_context(&ctx, lang, pal);
    ctx
}

fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect_texts(s, out)),
        _ => {}
    }
}

fn count_filled_primaries(shapes: &[egui::epaint::ClippedShape], pal: &Palette) -> usize {
    fn walk(shape: &egui::Shape, pal: &Palette, count: &mut usize) {
        match shape {
            egui::Shape::Rect(r) => {
                if r.fill == pal.primary_btn_bg
                    && (r.rect.height() - tokens::PRIMARY_BTN_H).abs() < 1.5
                {
                    *count += 1;
                }
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, pal, count)),
            _ => {}
        }
    }
    let mut count = 0;
    for s in shapes {
        walk(&s.shape, pal, &mut count);
    }
    count
}

fn sample_playlist() -> Playlist {
    Playlist {
        id: "PL_SAMPLE".to_string(),
        title: "Örnek Liste".to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 1,
        tracks: vec![Track {
            video_id: "vid1".to_string(),
            set_video_id: Some("set1".to_string()),
            position: 0,
            title: "Test Track".to_string(),
            artists: Vec::new(),
            album: None,
            duration_sec: Some(180),
            release_year: None,
            music_video_type: MusicVideoType::AudioTrack,
            availability: TrackAvailability::Available,
            thumbnail_url: None,
        }],
    }
}

fn sample_summary() -> PlaylistSummary {
    PlaylistSummary {
        id: "PL_SAMPLE".to_string(),
        title: "Örnek Liste".to_string(),
        track_count: Some(1),
        owned: true,
        is_liked_music: false,
    }
}

#[test]
fn all_studio_tools_show_exactly_one_primary_and_fit_tr_125_at_560x480() {
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let size = Vec2::new(560.0, 480.0);
    let pl = sample_playlist();
    let summaries = vec![sample_summary()];
    let (tx, _rx) = mpsc::channel();
    let ctx = setup_ctx(1.25, ResolvedLang::Tr, &pal);
    let cache = HashMap::new();
    let manifests = HashMap::new();
    let mut sq = SyncQueue::default();
    let mut toast = None;
    let mut sel = Some(pl.id.clone());
    let mut modal = None;

    let assert_page = |name: &str, out: &egui::FullOutput, expect_one: bool| {
        if expect_one {
            let n = count_filled_primaries(&out.shapes, &pal);
            assert_eq!(n, 1, "{name} expected 1 primary button, got {n}");
        }
        let mut texts = Vec::new();
        for s in &out.shapes {
            collect_texts(&s.shape, &mut texts);
        }
        for (text, rect) in texts {
            assert!(
                rect.right() <= size.x + 2.0,
                "{name} TR 125% overflowed: '{text}' right={} > {}",
                rect.right(),
                size.x
            );
        }
    };
    let raw = || egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };

    let (mut df, mut dp, mut du) = (
        DedupeForm::default(),
        AsyncState::Idle,
        DedupeViewState::default(),
    );
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            dedupe::show(
                ui,
                dedupe::DedupeViewCtx {
                    playlists: &summaries,
                    lang: ResolvedLang::Tr,
                    active_playlist: Some(&pl),
                    manifest: None,
                    selected_playlist_id: Some(&pl.id),
                    form: &mut df,
                    plan_state: &mut dp,
                    ui_state: &mut du,
                    sync_queue: &mut sq,
                    toast: &mut toast,
                    cmd_tx: &tx,
                },
            );
        });
    });
    assert_page("Dedupe", &out, true);

    let (mut sf, mut sp) = (SortForm::default(), AsyncState::Idle);
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            sort::show(
                ui,
                &summaries,
                Some(&pl),
                None,
                Some(&pl.id),
                &mut sf,
                &mut sp,
                &cache,
                &mut sq,
                &mut toast,
                &tx,
            );
        });
    });
    assert_page("Sort", &out, true);

    let mut set_f = SetOpsForm {
        playlist_a: pl.id.clone(),
        playlist_b: "PL_OTHER".to_string(),
        ..SetOpsForm::default()
    };
    let mut set_p = AsyncState::Idle;
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            set_ops::show(
                ui, &summaries, &manifests, &mut set_f, &mut set_p, &mut sq, &mut toast, &tx,
            );
        });
    });
    assert_page("SetOps", &out, true);

    let (mut hf, mut hp) = (HealthForm::default(), AsyncState::Idle);
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            health::show(
                ui,
                &summaries,
                Some(&pl),
                None,
                Some(&pl.id),
                &mut hf,
                &mut hp,
                &mut sq,
                &mut toast,
                &tx,
            );
        });
    });
    assert_page("Health", &out, true);

    let (mut gf, mut gp) = (GenreSplitForm::default(), AsyncState::Idle);
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            genre_split::show_genre_split(
                ui,
                genre_split::GenreSplitViewCtx {
                    playlists: &summaries,
                    selected_playlist_id: Some(&pl.id),
                    form: &mut gf,
                    plan_state: &mut gp,
                    batch_progress: None,
                    sync_queue: &mut sq,
                    pending_modal: &mut modal,
                    toast: &mut toast,
                    cmd_tx: &tx,
                },
            );
        });
    });
    assert_page("GenreSplit", &out, true);

    let mut sr = SmartRouteViewState::default();
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            smart_route::show(
                ui,
                smart_route::SmartRouteViewCtx {
                    lang: ResolvedLang::Tr,
                    active_playlist: Some(&pl),
                    manifest: None,
                    playlists: &summaries,
                    selected_playlist_id: Some(&pl.id),
                    playlist_cache: &cache,
                    state: &mut sr,
                    sync_queue: &mut sq,
                    toast: &mut toast,
                    cmd_tx: &tx,
                },
            );
        });
    });
    assert_page("SmartRoute", &out, true);

    sq.push(StagedOp::AddTracks {
        playlist_id: pl.id.clone(),
        playlist_title: pl.title.clone(),
        tracks: pl.tracks.clone(),
        allow_duplicates: false,
    });
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            sync::show(ui, ResolvedLang::Tr, &mut sq, &mut modal, &mut toast);
        });
    });
    assert_page("Sync", &out, true);

    let mut snap_d = AsyncState::Idle;
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            genres_snapshots::show_snapshots(
                ui,
                &AsyncState::Ready(Vec::new()),
                &mut snap_d,
                &cache,
                &mut sq,
                &mut toast,
                &tx,
            );
        });
    });
    assert_page("Snapshots", &out, false);

    let (mut raw_in, mut browser, mut imp_err, mut quality) = (
        String::new(),
        BrowserKind::Firefox,
        None,
        AudioQuality::default(),
    );
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            auth::show(
                ui,
                ResolvedLang::Tr,
                (&AsyncState::Idle, AccountView::Unknown),
                auth::ImportFields {
                    raw_input: &mut raw_in,
                    browser: &mut browser,
                    import_error: &mut imp_err,
                },
                auth::AuthAudioConfig {
                    quality: &mut quality,
                    cookie_bridge_active: false,
                    pending_quality: None,
                    pal,
                },
                &tx,
            );
        });
    });
    assert_page("Auth", &out, true);

    let mut tab = GuiTab::Browse;
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            connect_account::show(ui, ResolvedLang::Tr, AccountView::Unknown, &mut tab);
        });
    });
    assert_page("ConnectAccount", &out, false);

    let (mut loading, mut split, mut drop_prompt) =
        (HashSet::new(), SplitPaneState::default(), None);
    let out = ctx.run(raw(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            split_diff::show(
                ui,
                Some(&pl),
                &mut sel,
                &summaries,
                &AsyncState::Ready(summaries.clone()),
                &mut loading,
                &cache,
                &mut split,
                &mut sq,
                &mut drop_prompt,
                &mut toast,
                false,
                &tx,
            );
        });
    });
    assert_page("SplitDiff", &out, false);
}
