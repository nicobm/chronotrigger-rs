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
- Local `game.dat` when present is generated outside the repo from the USA ROM
  (with the temporary upstream converter copy using USA data for both language
  slots); in the latest session it was absent from `/tmp/opencode/ct-data`, so
  live-asset checks still need it regenerated outside the repo. Validate with:
  `cargo run --example check_data -- /path/to/game.dat`.
- A Rust ROM->`game.dat` converter still has to be written under `tools/`; the
  repo policy forbids Python/shell converters.

## Current state (main branch)

- 182 library tests + 2 repo guard tests pass; `cargo clippy --all-targets --
  -D warnings` passes; Vulkan default and pure-GL feature checks build.
- Translation ledger: about 20.86% reference C bytes present, 17.86% verified
  (`cargo run --bin port-ledger -- --check` and
  `cargo run --bin verify-ledger -- --check`).
- Terminal launch with `chronotrigger-rs` (also `chrono-trigger`) runs a
  seven-line startup subsystem report (version, video adapter/backend, audio
  backend, input, assets, config, completion); any `[FAIL]` writes one 8 KiB
  capped `startup-failure.log` and prints its path. `CT_AUDIO_DEBUG=1` logs
  `[audio]` diagnostics to stderr and keeps a bounded recent history for the
  failure report. `--assets <DIR>` and `CT_ASSETS_DIR` select `game.dat`.
- Ported and merged into `main`:
  - system: types, game structs/helpers, playing clock, flow with cloneable
    safe records, settings.sav record, language selection/names, window
    shapes/wipe/RNG, print FNV-1a, frame ownership state
  - input: controls, bindings, pads, menu pad layout/reading, typing; phone
    touch overlay excluded for Linux desktop
  - data: CTDATA container reader/writer, sound tables, all typed non-sound
    game tables (`src/data/tables/*`) with `GameTables` + `AppState::tables`
  - video: picture/view model with `VideoResources` arena IDs, line tables,
    window edges/rows, ground edges, figures, scenery composition, plus the
    logical-resolution CPU picture renderer (`src/video/draw.rs`). Turned
    ground/figures and window shapes are sampled at logical resolution
    (documented partial phase/render-resolution gap vs the reference GPU path).
  - sound: complete safe-Rust sound stack (`src/sound`): message bus/outlook,
    requests, driver, synth, sample curves; `SoundDriver` implements
    `platform::audio::AudioSource`
  - world: complete world-map engine under `src/world` — map load/draw/keep,
    scripts/routines, objects/sprites, walker/follower/leader travel and
    boarding, craft/Dactyl flight, Epoch dial/era map/tilted ground, lines
    and shapes, text program, music and place-name banner. `GameState` now
    owns `world: WorldState` and `text: TextState` for snapshots. Remaining
    gaps: `frame_interrupt.c` (`WorldFrameWork` pad wiring), menu/era-map/dial
    flow in `main_loop.c` wait for the app loop/menu; `world_touch.c` excluded
    for the desktop target.
  - platform: Wayland-only winit + wgpu presenter (Vulkan or pure GL), headless
    loop, PPM framebuffer dump, saves folder, oxisound-pulse audio thread
  - tools: Rust `port-ledger`, `verify-ledger`, `check_data`, `repo_guard`,
    `rust/RULES.md` (rust-anything port rules)

## Completed subagent branches

`renderer-port`, `world-port`, `sound-port`, `tables-port` and `scenery-port`
have been merged into `main`; their old worktrees can be pruned.

## Next steps

1. Port remaining areas in order/dependency waves: menu and `frame_interrupt.c`
   / app loop wiring, field (video/map/objects/events/dialogue), battle,
   btlgfx, scene, pause, movie (optional PlayStation videos; phone touch code
   can remain excluded for desktop).
2. Wire the real app loop (`system/main.c` equivalent): data load, settings,
   tables, sound start + audio thread, GameMain/flow, renderer draw, language
   reload, quick save snapshots, input/run-ahead snapshots (`AppState` clone),
   fullscreen/CRT filter, plus the world `WorldRun` menu/era-map/dial flow.
3. Implement Rust ROM->`game.dat` converter (USA + Japan cartridges, optional
   DS restored script / movies) under `tools/`.
4. Complete quick-save serialization for game state + sound state, and
   native-compatible save slots (`game1..3.sav`, common.sav).
5. Reach 100% ledger with tests; run live verification with the user's local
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
