# Handover / session state

Snapshot for resuming work on `chronotrigger-rs`. The repository code and
tooling are 100% Rust (enforced by `tools/repo_guard.rs`); no ROM or game data
is committed.

## Reference and local test data (outside the repo)

- Upstream reference checkout: `/tmp/opencode/chronotrigger` pinned at
  `367d40a22a172fa630348397a44741df9675ad70`.
- Engine API reference: `/tmp/opencode/nativeshvc`.
- User ROM for local testing only: `/home/vm/Descargas/Chrono Trigger (USA).sfc`
  (SHA-1 `de5822f4f2f7a55acb8926d4c0eaa63d5d989312`). Never copy it into the
  repo.
- Local `game.dat` generated outside the repo from the USA ROM (with the
  temporary upstream Python converter copy using USA data for both language
  slots): `/tmp/opencode/ct-data/game.dat` (25 MB). It loads all English tables
  and sound tables; Japanese-only pause/restored sections are absent from this
  local single-cartridge fixture. Validate with:
  `cargo run --example check_data -- /tmp/opencode/ct-data/game.dat`.
- A Rust ROM->`game.dat` converter still has to be written under `tools/`; the
  repo policy forbids Python/shell converters.

## Current state (main branch)

- 125 library tests + 2 repo guard tests pass; `cargo clippy --all-targets --
  -D warnings` passes; Vulkan default and pure-GL feature checks build.
- Translation ledger: about 8.74% reference C bytes present, 7.22% verified
  (`cargo run --bin port-ledger -- --check` and
  `cargo run --bin verify-ledger -- --check`).
- Ported and merged into `main`:
  - system: types, game structs/helpers, playing clock, flow with cloneable
    safe records, settings.sav record, language selection/names, window
    shapes/wipe/RNG, print FNV-1a, frame ownership state
  - input: controls, bindings, pads, menu pad layout/reading, typing; phone
    touch overlay excluded for Linux desktop
  - data: CTDATA container reader/writer, sound tables, all typed non-sound
    game tables (`src/data/tables/*`) with `GameTables` + `AppState::tables`
  - video: picture/view model with `VideoResources` arena IDs, line tables,
    window edges/rows, ground edges, figures, scenery composition
  - sound: complete safe-Rust sound stack (`src/sound`): message bus/outlook,
    requests, driver, synth, sample curves; `SoundDriver` implements
    `platform::audio::AudioSource`
  - platform: Wayland-only winit + wgpu presenter (Vulkan or pure GL), headless
    loop, PPM framebuffer dump, saves folder, oxisound-pulse audio thread
  - tools: Rust `port-ledger`, `verify-ledger`, `check_data`, `repo_guard`,
    `rust/RULES.md` (rust-anything port rules)

## Paused subagent worktrees (WIP committed)

Both background subagents were interrupted for the end of the session and
their work-in-progress was committed on their branches (not yet reviewed,
compiled or merged; may be incomplete):

- `renderer-port` at `/tmp/opencode/ct-renderer`, WIP commit `2cb35a0`:
  video renderer `src/video/draw.rs` + `src/video/mod.rs` on top of the video
  model.
- `world-port` at `/tmp/opencode/ct-world`, WIP commit `34708c0`: world map
  area + shared text engine under `src/world/`.

Resume by inspecting compiling/testing those branches, finishing them, then
merging into `main` and updating ledger rows.

Merged worktrees/branches still present: `sound-port`, `tables-port`,
`scenery-port`.

## Next steps

1. Merge/integrate renderer and world branches; update ledgers and tests.
2. Port remaining areas in order/dependency waves: field (video/map/objects/
   events/dialogue), menu, battle, btlgfx, scene, pause, movie (optional
   PlayStation videos; phone touch code can remain excluded for desktop).
3. Wire the real app loop (`system/main.c` equivalent): data load, settings,
   tables, sound start + audio thread, GameMain/flow, renderer draw, language
   reload, quick save snapshots, input/run-ahead snapshots (`AppState` clone),
   fullscreen/CRT filter.
4. Implement Rust ROM->`game.dat` converter (USA + Japan cartridges, optional
   DS restored script / movies) under `tools/`.
5. Complete quick-save serialization for game state + sound state, and
   native-compatible save slots (`game1..3.sav`, common.sav).
6. Reach 100% ledger with tests; run live verification with the user's local
   data; keep `tools/repo_guard.rs` green.

## Commands

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo build --release --no-default-features --features gl
cargo run --release --bin port-ledger -- --check
cargo run --release --bin verify-ledger -- --check
```

## Non-negotiable rules

- Pure safe Rust 2024, no C/C++ code or C libraries in the repo, no C bridge,
  no `unsafe`, no `unwrap`/`panic!`/stubs in runtime code.
- Linux only, Wayland only, Vulkan default with optional pure GL/EGL,
  oxisound-pulse audio, Rust-only tools/tests/converter.
- Behaviour exact against the pinned reference native C game, including
  fixed-point details and intentional sound/timing quirks.
- Never commit copyrighted Chrono Trigger ROM/data/text/art/audio; tests use
  synthetic fixtures.
