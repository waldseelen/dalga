//! Headless frame-budget baseline harness (§2.8 "budgets are tests").
//!
//! Runs a real `egui` frame loop with no backend/display and measures per-frame
//! allocations (via a counting global allocator) and frame time. Establishes the
//! before/after baseline required by `CLAUDE.md` §2.1 before any optimization
//! lands, and doubles as a CI-checkable budget gate.
//!
//! Usage:
//!   cargo run --release --bin frame_budget            # print baseline table
//!   cargo run --release --bin frame_budget -- --check # exit 1 if a budget is blown
//!
//! No new dependencies; no background threads; no network.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use eframe::egui::{self, CentralPanel, RawInput, ScrollArea};
use ytm_core::Track;
use ytm_gui::bench_scenes::{BenchApp, Scene};
use ytm_gui::local_state::AlbumRows;
use ytm_store::LocalTrack;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

/// Counting allocator wrapping the system allocator; bumps the process-wide
/// allocation counters on every live allocation. `unsafe` is confined to the
/// `GlobalAlloc` impl and only forwards to `System`.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(new_size, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Generous CI budgets; tighten only with a measured hotspot (§2.9).
const LIST_FRAME_BUDGET_MS: f64 = 4.0;
/// egui's own per-frame floor for an empty frame; catches gross regressions
/// (e.g. a per-frame `to_vec()` of a large list leaking into the idle path).
const IDLE_FRAME_ALLOC_BUDGET: usize = 64;
const LIST_ROWS: usize = 700;
/// Visible rows a virtualized table materializes per frame.
const VISIBLE_ROWS: usize = 32;
const LIBRARY_TRACKS: usize = 5_000;

const SCENES: [Scene; 12] = [
    Scene::BrowseList(200),
    Scene::SearchResults(100),
    Scene::SearchLocal(LIBRARY_TRACKS),
    Scene::Inspector(2_000),
    Scene::InspectorSorted(2_000),
    Scene::Queue(2_000),
    Scene::LocalSongs(LIBRARY_TRACKS),
    Scene::LocalSongsFiltered(LIBRARY_TRACKS),
    Scene::LocalFavorites(LIBRARY_TRACKS),
    Scene::LocalArtists(LIBRARY_TRACKS),
    Scene::LocalPlaylist(LIBRARY_TRACKS),
    Scene::LyricsWordTimed(300),
];

struct Sample {
    ms_per_frame: f64,
    allocs_per_frame: f64,
    bytes_per_frame: f64,
}

fn measure<F: FnMut()>(iters: usize, mut frame: F) -> Sample {
    for _ in 0..8 {
        frame(); // warm up lazy one-time allocations
    }
    ALLOCS.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iters {
        frame();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / iters as f64;
    let allocs = ALLOCS.load(Ordering::Relaxed) as f64 / iters as f64;
    let bytes = BYTES.load(Ordering::Relaxed) as f64 / iters as f64;
    Sample {
        ms_per_frame: ms,
        allocs_per_frame: allocs,
        bytes_per_frame: bytes,
    }
}

fn list_frame(ctx: &egui::Context, rows: usize) {
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, 26.0, rows, |ui, range| {
                    for i in range {
                        ui.label(format!("Row {i} — Some Artist"));
                    }
                });
        });
    });
}

fn idle_frame(ctx: &egui::Context) {
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            ui.label("idle");
        });
    });
}

fn base_tracks(n: usize) -> Vec<Track> {
    (0..n)
        .map(|i| {
            let s = format!(
                r#"{{"video_id":"v{i}","set_video_id":null,"position":0,"title":"T {i}","artists":[],"album":null,"duration_sec":180,"release_year":null,"music_video_type":"AudioTrack","availability":"Available"}}"#
            );
            serde_json::from_str(&s).expect("valid track json")
        })
        .collect()
}

fn local_tracks(n: usize) -> Arc<[LocalTrack]> {
    (0..n)
        .map(|i| LocalTrack {
            path: format!("/music/{i}.flac"),
            mtime: 1,
            title: format!("Track {i}"),
            artist: format!("Artist {}", i % 200),
            album: format!("Album {}", i % 500),
            duration_sec: Some(200),
            track_number: Some(1),
            cover_path: None,
        })
        .collect::<Vec<_>>()
        .into()
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let ctx = egui::Context::default();

    let list = measure(120, || list_frame(&ctx, LIST_ROWS));
    let idle = measure(120, || idle_frame(&ctx));

    // Per-frame context-menu `queue_list` pattern: before = full `Vec<Track>`
    // clone per visible row; after = one `Arc<[Track]>` per frame + refcount
    // clones per row (§2.4).
    let base = base_tracks(LIST_ROWS);
    let ctx_before = measure(120, || {
        for _ in 0..VISIBLE_ROWS {
            black_box(base.clone());
        }
    });
    let ctx_after = measure(120, || {
        let shared: Arc<[Track]> = Arc::from(base.clone());
        for _ in 0..VISIBLE_ROWS {
            black_box(Arc::clone(&shared));
        }
    });

    let library = local_tracks(LIBRARY_TRACKS);
    // Albums view rows: cold rebuild (runs once per library change) vs the cached frame.
    let rebuild = measure(200, || {
        black_box(AlbumRows::default().rows(&library).len());
    });
    let mut albums = AlbumRows::default();
    let cached = measure(200, || {
        black_box(albums.rows(&library).len());
    });

    let (mut copy, mut to_json) = ytm_gui::bench_scenes::queue_save_steps(2_000);
    let queue_copy = measure(60, &mut copy);
    let queue_json = measure(60, || {
        black_box(to_json());
    });

    println!("frame_budget baseline (headless egui, counting allocator)");
    println!(
        "  track change, 2000-item queue: copy {:.3} ms (UI) | JSON {:.3} ms (worker)",
        queue_copy.ms_per_frame, queue_json.ms_per_frame
    );
    println!(
        "  700-row list : {:>8.3} ms/frame | {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        list.ms_per_frame, list.allocs_per_frame, list.bytes_per_frame
    );
    println!(
        "  idle frame   : {:>8.3} ms/frame | {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        idle.ms_per_frame, idle.allocs_per_frame, idle.bytes_per_frame
    );
    println!(
        "  ctx queue_list (before): {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        ctx_before.allocs_per_frame, ctx_before.bytes_per_frame
    );
    println!(
        "  ctx queue_list (after) : {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        ctx_after.allocs_per_frame, ctx_after.bytes_per_frame
    );

    println!(
        "  albums rows (rebuild): {:>8.3} ms/frame | {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        rebuild.ms_per_frame, rebuild.allocs_per_frame, rebuild.bytes_per_frame
    );
    println!(
        "  albums rows (cached) : {:>8.3} ms/frame | {:>8.1} allocs/frame | {:>10.1} bytes/frame",
        cached.ms_per_frame, cached.allocs_per_frame, cached.bytes_per_frame
    );

    println!("  real views (1280x820 central panel):");
    let mut over_budget = Vec::new();
    for scene in SCENES {
        let mut app = BenchApp::new(scene);
        let s = measure(60, || app.frame());
        println!(
            "    {:<26} {:>9.3} ms/frame | {:>9.0} allocs/frame | {:>12.0} bytes/frame",
            format!("{scene:?}"),
            s.ms_per_frame,
            s.allocs_per_frame,
            s.bytes_per_frame
        );
        if s.ms_per_frame >= LIST_FRAME_BUDGET_MS {
            over_budget.push(format!("{scene:?} {:.3} ms", s.ms_per_frame));
        }
    }

    if check {
        let mut failed = false;
        for scene in &over_budget {
            eprintln!("BUDGET FAIL: {scene} >= {LIST_FRAME_BUDGET_MS} ms");
            failed = true;
        }
        if list.ms_per_frame >= LIST_FRAME_BUDGET_MS {
            eprintln!(
                "BUDGET FAIL: 700-row list {:.3} ms >= {LIST_FRAME_BUDGET_MS} ms",
                list.ms_per_frame
            );
            failed = true;
        }
        if idle.allocs_per_frame as usize > IDLE_FRAME_ALLOC_BUDGET {
            eprintln!(
                "BUDGET FAIL: idle frame {:.1} allocs > {IDLE_FRAME_ALLOC_BUDGET}",
                idle.allocs_per_frame
            );
            failed = true;
        }
        if ctx_after.allocs_per_frame >= ctx_before.allocs_per_frame {
            eprintln!(
                "BUDGET FAIL: ctx queue_list after {:.1} not < before {:.1}",
                ctx_after.allocs_per_frame, ctx_before.allocs_per_frame
            );
            failed = true;
        }
        if cached.allocs_per_frame >= 1.0 {
            eprintln!(
                "BUDGET FAIL: cached albums rows allocate {:.1}/frame",
                cached.allocs_per_frame
            );
            failed = true;
        }
        if failed {
            std::process::exit(1);
        }
        println!("BUDGET OK");
    }
}
