# Agent instructions

## Source of truth

- Primary reference repository: [jeff-strutb/chronotrigger](https://github.com/jeff-strutb/chronotrigger)
  pinned at `367d40a22a172fa630348397a44741df9675ad70`.
- **Gameplay target: SNES-original, bit/behaviour-exact core.** The certified
  SNES record is `src/ct` and the byte-exact assembly record is `asm/ct`; they
  are authoritative for original behaviour, bugs and naming. `native/ct` is
  the typed native-engine implementation reference, not a license to keep its
  enhancements in the core target.
- **Enhanced native extras are separate and kept, never deleted.** Wide-view
  scenery/rooms/sides, pause screen, quick save, PlayStation movies and movie
  enhancement, restored third language, touch metadata/controls, keyboard
  typing and mid-play language switching live behind the `enhanced` scope and
  ledger status `enhanced`. They may be useful later but are not part of the
  SNES core target or the default runtime.
- The target platform is Linux desktop: Wayland with a software framebuffer
  presented through `wl_shm` (no Vulkan, OpenGL or EGL backend),
  PulseAudio/PipeWire through `oxisound`, keyboard always active, gamepad only
  while connected. There is a single build command, `cargo build --release`,
  producing one binary with touch support compiled in: enhanced mode enables
  touch input, while `--original` disables touch at runtime and runs
  keyboard/gamepad only.
- `native/ct` also documents intentional fixes to original SNES bugs
  (`docs/ct/native/ORIGINAL_BUGS.md`). Those fixes are **not** automatically
  part of the SNES-original target: core behaviour must be audited against
  `src/ct`/`asm/ct` and restored to original behaviour where it differs, while
  keeping the fix as a documented optional enhancement if useful.
- This repository (`chronotrigger-rs`) is a pure-Rust port. Keep it safe Rust:
  `#![forbid(unsafe_code)]` in every crate/binary and the crate's
  `unwrap`/`panic` clippy denies must stay satisfied.
- All code, tools, generators, tests, scripts and automation in this
  repository must always be written in Rust, the only programming language
  used here. Do not add Python, shell, JavaScript, Perl or any other language
  scripts; add a Cargo binary/example/test under `tools/` or `src/` instead.
  The repository itself must remain 100% Rust source/tools: `tools/repo_guard.rs`
  enforces this together with no C/Python/shell/JS files, no C build crates in
  `Cargo.toml`, no `extern "C"`/`#[link]` in our Rust code, and no committed game
  data or ROMs. The upstream Python converter is reference-only outside this
  repo; any converter shipped here must be Rust.
- No C/C++ build dependencies and no C/C++ game code. Platform choices mirror
  `th06-rs`: Linux only, Wayland only, software framebuffer (no Vulkan,
  OpenGL or EGL backend), pure-Rust audio through `oxisound`/`oxisound-pulse`,
  pure-Rust image/font crates.
- Compare functions, data layouts, state fields and mechanics directly against
  the SNES record (`src/ct`/`asm/ct`) for the core and against `native/ct` only
  for the separate enhanced extras. Do not invent rules or "improve" original
  behaviour. No game data or ROM-derived bytes are committed.

## Translation rules

- Edition 2024, safe Rust, idiomatic module layout mirroring `native/ct/src`:
  `system`, `input`, `video`, `data`, `sound`, `field`, `world`, `battle`,
  `btlgfx`, `menu`, `scene`, `pause`, `movie`, plus `platform`.
- Keep C routine names as Rust function/method names where possible, or a
  direct snake_case translation; keep `@routine`/`WHAT IT DOES` headers in doc
  comments and translate comments that explain non-obvious behaviour.
- Use explicit typed Rust structs/enums; never emulate memory with byte arrays.
  Use indices/handles or owned values rather than raw pointers. `State` is
  plain owned data so run-ahead snapshots and future quick saves can clone or
  serialize it safely.
- Prefer `Option`/`Result` internally over abort/exit; startup/data errors may
  be returned to `main` and reported cleanly.
- No `unsafe`, no `unwrap`/`expect`/`panic!`, no `todo!`/`unimplemented!`, no
  stubs or silent defaults in runtime code.

## Workflow

- Read this file and neighbouring code before editing.
- Check that the crate remains Linux/Wayland-only with one supported
  build (`cargo build --release`).
- Verify before committing:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo run --release --bin port-ledger -- --check
cargo run --release --bin verify-ledger -- --check
```

- Update the translation ledger row(s) whenever a module is added or changes
  status, then regenerate docs with `port-ledger --write` and
  `verify-ledger --write`. Never hand-edit generated marker blocks.
- Do not inflate statuses: coverage percentage is translated reference source,
  not proof of full semantic/behavioural correctness.

## Translation ledger

- `tools/port-ledger/ledger.tsv`: reference C file -> Rust target(s), status and notes.
- `tools/port-ledger/reference.csv`: snapshot of the pinned reference's C files (bytes, lines).
- `tools/bin/port-ledger.rs`: Rust generator/validator (`--write`, `--check`,
  `--reference <dir>`, `--snapshot-reference <dir>`).
- `docs/TRANSLATION_LEDGER.md` and `README.md` marker blocks are generated.

Allowed statuses:

- `verified`: Rust implementation exists and at least one mapped target has
  tests (`#[test]` or `#[cfg(test)]`).
- `ported`: Rust implementation exists and is wired, without a test rule hit.
- `partial`: exists with a documented approximation/difference (explain in notes).
- `excluded`: debug/non-runtime/console-only reference file intentionally not
  ported; use `-` as target and explain in notes.
- Files absent from `ledger.tsv` are unported.

## Verification ledger

- `tools/verify-ledger/formats.tsv`: required format/pipeline checks mapped to
  real Rust tests.
- `tools/verify-ledger/scenarios.tsv`: required headless/live-asset scenarios
  mapped to tests or tooling (`-` marks honest gaps).
- `tools/bin/verify-ledger.rs`: generator/validator (`--write`, `--check`).

Run tests with real data only when the player's own `game.dat` is present; no
game data is committed.
