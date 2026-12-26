//! Test harness and fixture helpers shared by `inspect_layout_tests.rs`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{
    AlbumRef, ArtistRef, MusicVideoType, Playlist, PlaylistPrivacy, Track, TrackAvailability,
};
use ytm_store::ExportFormat;

use crate::artwork::ArtworkCache;
use crate::contracts::{AccentPalette, ThemeMode};
use crate::draft_cache::DraftCache;
use crate::gui_config::GuiAppConfig;
use crate::i18n::ResolvedLang;
use crate::playback_ops::PlayAction;
use crate::reveal::RevealState;
use crate::state::{AsyncState, InspectSortState, SplitPaneState};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::inspect;
use crate::views::inspect_rows::PlayingRowCtx;

pub(super) const LONG_TR: &str = "Çok Uzun Bir Şarkı Adı — ğĞüÜşŞıİöÖçÇ";

pub(super) fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    ctx
}

pub(super) fn mk_playlist(n: usize, title: &str, tr_names: bool) -> Arc<Playlist> {
    let tracks = (0..n)
        .map(|i| Track {
            video_id: format!("vid{i:03}"),
            set_video_id: Some(format!("sid{i:03}")),
            position: i,
            title: if tr_names {
                format!("{LONG_TR} {i}")
            } else {
                format!("Track {i:02}")
            },
            artists: vec![ArtistRef {
                name: if tr_names {
                    format!("Sanatçı ğüşiöç {i}")
                } else {
                    format!("Artist {}", (n - i))
                },
                browse_id: Some(format!("UC{i}")),
            }],
            album: Some(AlbumRef {
                name: if tr_names {
                    format!("Albüm İÖÜŞĞÇ {i}")
                } else {
                    format!("Album {i:02}")
                },
                browse_id: Some(format!("MPREb{i}")),
            }),
            duration_sec: Some(210),
            release_year: None,
            music_video_type: MusicVideoType::AudioTrack,
            availability: if i == 2 {
                TrackAvailability::Private
            } else {
                TrackAvailability::Available
            },
            thumbnail_url: None,
        })
        .collect();
    Arc::new(Playlist {
        id: "PL_TEST".to_string(),
        title: title.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: n,
        tracks,
    })
}

pub(super) struct Harness {
    pub pl: Arc<Playlist>,
    selected_id: Option<String>,
    loading: HashSet<String>,
    cache: HashMap<String, Playlist>,
    draft: DraftCache,
    sync: SyncQueue,
    sort: InspectSortState,
    pub selected: HashSet<usize>,
    last_clicked: Option<usize>,
    focused: Option<usize>,
    jump: String,
    search: String,
    ytm_query: String,
    export_dir: String,
    export_fmt: ExportFormat,
    split: SplitPaneState,
    artwork: ArtworkCache,
    toast: Option<crate::navigation::ToastState>,
    reveal: RevealState,
    cfg: GuiAppConfig,
    lang: ResolvedLang,
    pub playing_vid: Option<String>,
    pub is_playing: bool,
}

impl Harness {
    pub(super) fn new(pl: Arc<Playlist>, lang: ResolvedLang) -> Self {
        Self {
            selected_id: Some(pl.id.clone()),
            pl,
            loading: HashSet::new(),
            cache: HashMap::new(),
            draft: DraftCache::default(),
            sync: SyncQueue::default(),
            sort: InspectSortState::default(),
            selected: HashSet::new(),
            last_clicked: None,
            focused: None,
            jump: String::new(),
            search: String::new(),
            ytm_query: String::new(),
            export_dir: String::new(),
            export_fmt: ExportFormat::Json,
            split: SplitPaneState::default(),
            artwork: ArtworkCache::offline(),
            toast: None,
            reveal: RevealState::default(),
            cfg: GuiAppConfig::default(),
            lang,
            playing_vid: None,
            is_playing: false,
        }
    }

    pub(super) fn frame(
        &mut self,
        ctx: &egui::Context,
        size: Vec2,
        mut input: egui::RawInput,
    ) -> (Vec<PlayAction>, Vec<egui::epaint::ClippedShape>) {
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, size));
        let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
        let (tx, _rx) = mpsc::channel();
        let mut actions = Vec::new();
        let mut drop_prompt = None;
        let mut meta_modal = None;
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(pal.bg_canvas))
                .show(ctx, |ui| {
                    let playing = PlayingRowCtx {
                        origin: None,
                        video_id: self.playing_vid.as_deref(),
                        is_playing: self.is_playing,
                    };
                    actions = inspect::show(
                        ui,
                        self.lang,
                        &pal,
                        playing,
                        Some(&self.pl),
                        None,
                        &mut self.selected_id,
                        false,
                        None,
                        &[],
                        &AsyncState::Idle,
                        &mut self.loading,
                        &mut self.cache,
                        &mut self.draft,
                        &mut self.sync,
                        &mut self.sort,
                        &mut self.selected,
                        &mut self.last_clicked,
                        &mut self.focused,
                        &mut self.jump,
                        &mut self.search,
                        &mut self.ytm_query,
                        &AsyncState::Idle,
                        &mut self.export_dir,
                        &mut self.export_fmt,
                        &mut self.split,
                        &mut drop_prompt,
                        &mut meta_modal,
                        &mut self.artwork,
                        &mut self.toast,
                        false,
                        &mut self.reveal,
                        &mut self.cfg,
                        &tx,
                    );
                });
        });
        (actions, out.shapes)
    }
}

pub(super) fn click_at(pos: Pos2, modifiers: egui::Modifiers) -> egui::RawInput {
    egui::RawInput {
        modifiers,
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            },
        ],
        ..Default::default()
    }
}

pub(super) fn row_id(pl: &Playlist, idx: usize) -> egui::Id {
    let t = &pl.tracks[idx];
    egui::Id::new((
        "insp_v4",
        &pl.id,
        t.set_video_id.as_deref().unwrap_or(&t.video_id),
        t.position,
    ))
}

pub(super) fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect_texts(s, out)),
        _ => {}
    }
}
