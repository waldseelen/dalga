# HANDOFF — session of 2026-12-16 → next session

Temporary handoff note (untracked; delete once the next session has read it).
Dates, gate outputs and per-slice before/after numbers live in `PROGRESS.md`; the roadmap lives in `TASKS.md`. This file only says where things stand and what to do next.

## Start here

1. Read `CLAUDE.md` in full, then `PROGRESS.md` (newest 2026-12-16 entries) and `TASKS.md`.
2. `git status` should be clean on `master`. 12 local commits are **unpushed** (list below). Never push without the owner's explicit per-action approval.
3. `target/` is 7.6 GB (cap 10 GB).

## State

Last full gate run (fmt, check, clippy `-D warnings`, test): 529 passed, on `d693ab2`. `8a534e6` is docs-only.
Extension node harness (`scripts/extension_flow_*.js`): 16 passed / 0 failed at `3f7e010`.

Unpushed commits, oldest first:

| Commit | What |
| --- | --- |
| `5753da4` | extension waits for the YTM session; reports cancel/timeout |
| `19c3ff5` | yt-dlp cookie extraction bounded at 90 s, process tree killed (Job Object) |
| `dfcc15d` | playlist cache read once at startup |
| `29f4710` | single-click play, honest connecting state, `click to audio` latency log |
| `a590039` | typography: 14 px body, Inter for clocks with fixed-width digits, theme style applied to the target theme |
| `6392c5d` | Turkish diacritics restored in UI text |
| `f6ef6af` | typed session errors (Expired / Unreachable / Other), `RecheckSession`, connect progress events |
| `835e55c` | single account surface (`account_strip`), app-side connect cancel, non-sticky connect errors |
| `3f7e010` | extension 0.3.0: `/hello/<key>` progress route, no-answer state, taskbar attention |
| `bfd4297` | bundled Inter SemiBold for headings |
| `d693ab2` | dropped folders walked on the worker; Albums view rows cached |
| `8a534e6` | PROGRESS correction about the stopped speedup run |

## Not verified by anyone yet (owner must do these)

- Reload extension 0.3.0 and run 4 scenarios: Connect while signed in; Connect while signed out, then sign in; Cancel; extension disabled (8 s "no answer" warning must appear).
- Visual check at 900×600 and 1280×720 (no horizontal overflow, font rendering). Owner may send a screenshot of the worst font spot.
- Taskbar attention on Windows 11.
- Reproduce the reported 1–2 s delay on local tracks (owner to show which action).
- Linux build not compiled this session.
- Windows 11 host matrix in `TASKS.md` (v0.6.0 / v0.7.0 verification items).

## Open work, suggested order

1. Act on whatever the owner's manual checks above turn up.
2. Push the 12 commits, only after explicit approval.
3. mpv audio↔video switch without respawn. A stopped subagent measured p50 200→125 ms, p99 461→255 ms in a bench harness; that has not been re-measured and is not wired into the actor. Re-measure yourself, and run benches with hidden mpv windows (the last run kept popping mpv windows on the owner's screen).
4. Radio `demuxer-lavf-analyzeduration=0.1`: 672→512 ms only for servers that send no initial burst, no gain otherwise. Low priority; the patch was reverted.
5. About 120 hardcoded UI strings outside i18n; "Studio" → "Stüdyo".
6. Known limits to consider: the ribbon is hidden below 820 px; `brave` / `msedge` may not be on PATH; HTTP status is parsed from the "HTTP <code> on" text.
7. Roadmap: `TASKS.md` hardening follow-ups, then Lyrics v2 (Tasks 32–35), then perf Tasks 36–38.

## Working agreements from the owner

- Investigate, reproduce and plan first. Source and config edits need explicit approval ("başla" / "onaylıyorum"). Dependencies, the auth contract, remote mutations, commit/push and releases each need their own approval.
- Implementation split: a Sonnet 5.5 medium worker implements; Opus reviews and runs the gates. Subagents are read-only unless they are the approved worker. Owner explicitly asked for Haiku on research once; otherwise do not use Haiku.
- Keep the bridge's security properties: one-time key, `127.0.0.1` only, user consent, timeouts, secret redaction.
- Never report a test as passing unless it was run. Performance changes need before/after numbers in `PROGRESS.md`.
- Owner writes casual Turkish; reply in Turkish. Project `.md` files stay in English.
