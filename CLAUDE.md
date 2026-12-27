# CLAUDE.md

Binding engineering rules and operational invariants for **Dalga** (workspace `dalga`), a local-first cross-platform (Windows & Linux) native music & media desktop player and library engineering suite in pure Rust.

Design preset: `flat-dense` (`BRAIN/brain/design/presets/flat-dense.md`), with Dalga's dynamic album-art / radio accent override applied strictly to live/active state signals (never static headings or decoration).

---

## 0. Required Read Order

1. `CLAUDE.md` — binding rules and verification gates
2. `ARCHITECTURE.md` — 6-crate workspace topology, file locator, and data flow
3. `SPEC.md` — domain schemas, algorithms, and CLI contracts
4. `MEMORY.md` — durable InnerTube and Rust traps
5. `PROGRESS.md` — sole owner of dates, release status, and gate verification outputs
6. `README.md` — user setup, releases, and CLI quickstart
7. `TASKS.md` — active product roadmap (`v0.5.0` → `v0.6.0`), locked product decisions, non-goals, and verification gates per task

---

## 1. Non-Negotiable Engineering Rules

1. **Contract-First, Wave-Based Execution:**
   - Do not write crate implementations until Wave 0A reference audit (`.refs/RESEARCH_NOTES.md`, `tests/fixtures/`) and Wave 0B contract lock (`crates/*/src/{models,traits,error}.rs`) compile cleanly.
   - Maintain strict non-overlapping file ownership across crate boundaries.
2. **Mandatory Verification Gates:**
   - Every wave must pass:
     - `cargo fmt --all -- --check`
     - `cargo check --workspace --all-targets`
     - `cargo clippy --workspace --all-targets -- -D warnings`
     - `cargo test --workspace`
3. **Zero-Placeholder Policy:**
   - Never commit `todo!()`, `unimplemented!()`, or silent stubs in production paths.
   - No source file may exceed 400 lines; split modules when approaching this limit.
   - Never suppress lints (`#[allow(warnings)]`, `#[allow(clippy::all)]`).
4. **Safety-First Remote Mutations (`--dry-run` + Pre-Flight Snapshots):**
   - Mutating commands (`dedupe`, `sort`, `split-genre`, `set --into`, `health --prune-unavailable/--upgrade`, `snapshots restore`) MUST default to dry-run preview unless `--execute` is passed explicitly.
   - Before any mutating HTTP POST (`browse/edit_playlist`, `playlist/create`, `playlist/delete`), persist an atomic pre-mutation snapshot (`ytm-store`) first.
5. **Anti-Fragile InnerTube JSON Parsing:**
   - Never rely on brittle hardcoded array index chains (`json["contents"][0]...`) for `youtubei/v1` payloads.
   - Use recursive JSON tree-search helpers (`find_all_by_key`, `find_first_by_key`, `extract_runs_text`) verified against sanitized JSON fixtures in `tests/fixtures/`.
6. **Cross-Platform First-Class Support (Windows & Linux):**
   - Resolve all config, cache, and snapshot paths via `directories::ProjectDirs::from("", "", "dalga")` (single-level `%APPDATA%\dalga` / `%LOCALAPPDATA%\dalga` on Windows, `~/.config/dalga` / `~/.local/share/dalga` on Linux). Never hardcode `~/.config`, `~/.local/share`, or platform-specific separators.
   - Configure `reqwest` with `default-features = false` and `rustls-tls` (zero system OpenSSL dependency).
   - Set `0600` permissions on `auth.json` on Unix (`#[cfg(unix)]`); emit user-scoped ACL notice on Windows (`#[cfg(windows)]`).
7. **Hygiene & Licensing:**
   - Write original Rust code under `MIT OR Apache-2.0`. Study `.refs/` for protocol shapes and edge cases only; never copy third-party code verbatim.
   - Keep `.refs/`, `*.sqlite*`, `auth.json`, `browser.json`, and `headers_auth.json` gitignored.
8. **No Unapproved Remote CI / Git Push Triggers:**
   - Never run `git push`, tag pushes, or remote GitHub Actions workflows (`gh workflow run` or pushing tags/branches that trigger CI) without the user's explicit per-action approval immediately beforehand; remote CI runners consume repository quota.
9. **Complete Release Notes on Phase Closure:**
   - Whenever a phase or release closes, document every added feature, user-facing change, and bug fix inside the release notes (GitHub Release body / `.github/workflows/release.yml` changelog section) alongside checksums — never ship a generic boilerplate-only release description.
   - Before every release, move the pins in `packaging/windows-tools.json` (version, date, URL, SHA-256, licence and source URLs) to the current stable upstream releases, run `scripts/package-windows.ps1` locally, and play a YouTube track with the packaged tools only.
10. **Cargo `target/` Hygiene:**
   - Prevent `target/debug` from accumulating multi-gigabyte incremental/build artifacts. If `target/` exceeds 10 GB or after cross-target/major wave builds, run `cargo clean` (or prune `target/debug/build` and `target/debug/incremental`).

---

## 2. Performance & Sustainability Invariants

1. **Measure before optimizing.** No performance change lands without a before/after number in `PROGRESS.md`. Baseline set: frame time p50/p99, allocations per frame, idle CPU/RSS, startup-to-first-paint, DB query p50/p99, thread count.
2. **Remove work before making work faster.** Attack order: eliminate per-frame work → virtualize → cache → parallelize → micro-optimize.
3. **Idle means zero work.** Never call `ctx.request_repaint()` unless something visible changed. `request_repaint_after` is only for active animation, ticker, timed lyrics, or playback progress; hidden/minimized windows throttle to `>= 1500 ms`.
4. **The frame loop is allocation-bounded.** No `.to_vec()` or collection `clone()` in `update()` hot paths; borrow or share `Arc<[T]>` and defer payload clones to click/action frames. Long lists must use `ScrollArea::show_rows`.
5. **Nothing blocking on the UI thread.** Image decode (`image::load_from_memory`, Lanczos resize), SQLite, filesystem, and network run on the worker or `spawn_blocking`. Views read state and emit `WorkerCmd`; they never perform I/O.
6. **Bound everything.** Every queue, cache, channel, pool, and buffer has an explicit item and byte cap. Bounded Tokio runtime (`worker_threads`, `max_blocking_threads`); no thread-per-task, no unbounded `std::sync::mpsc`.
7. **Single bridge, single client.** UI ↔ backend only through `WorkerCmd` / `WorkerEvent`. One `reqwest::Client` per service, one mpv instance, one SQLite connection policy. No ad-hoc runtimes or duplicate HTTP stacks.
8. **Budgets are tests.** Performance budgets (700-row list `< 4 ms`/frame, idle `< 5` repaints/min, startup `< 300 ms`) live as generous CI checks or a `bench` binary so regressions fail loudly.
9. **No speculative optimization.** No `unsafe`, SIMD, custom allocators, or new abstraction layers without a measured hotspot. Every new dependency needs a stated reason, license, and build-cost check.
10. **Cache with TTL, fail loud.** Persisted caches carry a TTL and stale-while-revalidate; corrupt state surfaces through the Status Ribbon and is never silently reset.

---

## 3. Document Hierarchy (One Fact, One Home)

| Document | Sole Ownership | Forbidden Content |
| :--- | :--- | :--- |
| `AGENT.md` | Pointer to `CLAUDE.md` and read order | Rules, dates, checkboxes |
| `CLAUDE.md` | Binding rules, safety invariants, verification gates | Dates, checkboxes, session logs |
| `ARCHITECTURE.md` | Workspace crate tree, data flow, external services | Dates, checkboxes, roadmaps |
| `SPEC.md` | Schemas, algorithms, CLI & InnerTube contracts | Dates, checkboxes, speculative roadmaps |
| `MEMORY.md` | Durable InnerTube & system traps | Dates, checkboxes, version pins |
| `PROGRESS.md` | Sole owner of dates, releases, and gate outputs | Static rules or specs |
| `README.md` | Setup, credential import, releases, CLI usage | Agent rules, gate logs |
| `TASKS.md` | Active `v0.5.0–v0.6.0` roadmap, product decisions, non-goals, task checklists | Gate logs, implementation prose |
