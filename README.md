# chronotrigger-rs _(chrono-trigger)_

Pure safe Rust translation of the Chrono Trigger native decompilation,
cross-checked against [jeff-strutb/chronotrigger](https://github.com/jeff-strutb/chronotrigger)
(commit `367d40a22a172fa630348397a44741df9675ad70`). Linux only, Wayland only,
Vulkan only, pure-Rust audio via `oxisound-pulse`, and no C/C++ game code or
build dependencies. No game data is included: build `game.dat` from your own
cartridge with the built-in converter: `chronotrigger-rs install <rom.sfc>`.

## Build

There is one supported build: **Vulkan on Wayland**, with touch support
compiled in for enhanced mode. `--original` uses the same binary but disables
touch input at runtime.

```bash
cargo build --release
```

Both launch modes start fullscreen.

```bash
# Enhanced widescreen mode: fullscreen presentation using the display's
# widescreen aspect (wide-view scenery/world margins where supported),
# with touch input enabled.
./target/release/chronotrigger-rs

# SNES-original mode: 4:3 fullscreen, keyboard/gamepad only (touch ignored).
./target/release/chronotrigger-rs --original
```

Press `F11` or `Alt+Enter` in either mode to toggle fullscreen. In the default
enhanced mode, leaving fullscreen restores a 1366x768 widescreen window. In
`--original`, leaving fullscreen restores a 1024x768 4:3 window, and fullscreen
keeps the 4:3 aspect ratio with black bars at the sides on widescreen displays.
Keyboard and gamepad remain active. Use `--assets <DIR>` or `CT_ASSETS_DIR` if
`game.dat` is not in the default location.

## Controls

- Move: arrow keys or `W` `A` `S` `D`
- Face buttons: `J` `K` `L` `I` or `Z` `X` `C` `V`
  (`J`/`Z` confirm/east, `K`/`X` cancel/south, `L`/`C` exchange/west,
  `I`/`V` menu/top)
- `Enter`: Start; `Shift`: Select
- `Q`/`E`: shoulder buttons L/R
- `F11` or `Alt+Enter`: toggle fullscreen

In `--original` the keyboard acts exactly like the SNES pad, including in
name entry: `WASD`/arrows move the letter cursor, `J`/`Z` confirms, and `Enter`
finishes the name. The default enhanced launch also accepts direct keyboard
letter typing in name entry.

## Install the game data

The ROM-to-`game.dat` converter is written in Rust inside the game binary and
runs once when you install your own cartridge:

```bash
cargo build --release
cargo run --release -- install "/path/to/Chrono Trigger (USA).sfc"
chronotrigger-rs --original
```

You can also call the built binary directly:

```bash
chronotrigger-rs install "/path/to/Chrono Trigger (USA).sfc"
# with both cartridges (USA + Japan) for both language slots:
chronotrigger-rs install --usa "/path/to/usa.sfc" --jp "/path/to/jp.sfc"
```

Without `--out`, `game.dat` is installed to
`${XDG_DATA_HOME:-$HOME/.local/share}/chrono-trigger/game.dat`, the binary is
installed to `~/.local/bin/chronotrigger-rs`, and a desktop entry and clock icon
are written to `~/.local/share/applications/chronotrigger-rs.desktop` and
`~/.local/share/icons/hicolor/scalable/apps/chronotrigger-rs.svg`. Without
`--jp` the USA cartridge is used for both language slots. If `~/.local/bin` is not in your
`PATH`, the installer prints a note; run `~/.local/bin/chronotrigger-rs` or add
that directory to `PATH`. No ROM or game data is stored in the repository.

Run `chronotrigger-rs [--assets <DIR>]` from a terminal: it prints a seven-line
startup subsystem report (video, audio, input, assets, config). If any check
reports `[FAIL]`, it writes one 8 KiB-capped `startup-failure.log` in the
current directory and prints its path. `CT_ASSETS_DIR` selects the directory
containing `game.dat`; `CT_AUDIO_DEBUG=1` logs audio diagnostics to stderr.

`chronotrigger-rs` starts the enhanced fullscreen widescreen runtime after the
startup checks pass. `chronotrigger-rs --original` launches the SNES-original
runtime in 4:3 fullscreen; toggling fullscreen off with `F11` or `Alt+Enter`
puts it in a 1024x768 window. The original runtime loads data, settings,
language, sound and the 256x224 picture, runs the title scenes, field
places/scripts, menu screens, scene flows, world flow and battle handover
through rules and btlgfx display composition, and presents through the Wayland
`wl_shm` window. A scripted battle can be won or lost and returns to the field
through the battle-return flow. Enhanced pause/quick-save and movie overlays
remain separate extras.

`build.rs` checks for a Vulkan loader and ICD JSON on the host and warns when
Vulkan is not detected on the build machine.

## Reference and scope

The **default target is the original SNES game**: the certified behaviour
record is `src/ct` and the byte-exact assembly record is `asm/ct` in
`jeff-strutb/chronotrigger`. The console hardware is not emulated; the SNES
game's rules, data formats, sound program, fixed-point arithmetic and original
behaviour are translated into safe Rust with a native Linux/Wayland backend.

`native/ct` is used as the typed native-engine architecture reference and for
**separate optional enhanced extras** that were not in the 1995 SNES release:
wide-window scenery, pause screen/quick save, PlayStation movies and neural
movie enhancement, restored third language, touch metadata/controls, keyboard
typing and mid-play language switching. Those live behind `src/enhanced.rs`
and the `enhanced` ledger status; they are retained for later use but are not
part of the SNES core target. Touch support is compiled into the single Vulkan
build and driven by Wayland touch events in enhanced mode; `--original`
disables touch input entirely so only keyboard/gamepad drive the original
game.

- Rust 2024, `#![forbid(unsafe_code)]`, no `unwrap`/`panic` lint violations.
- Pure-Rust Wayland client (`wayland-client` + `smithay-client-toolkit` on
  `wayland-backend`'s `rs` backend, `calloop` event loop, `wl_shm` framebuffer
  presentation) and pure-Rust XKB keymap handling (`wayland-keyboard`).
- Vulkan loader and ICD probe, `oxisound` + `oxisound-pulse` audio over
  PulseAudio/PipeWire sockets.
- Every repository tool is written in Rust.

## Translation Ledger

The generated coverage ledger is in
[docs/TRANSLATION_LEDGER.md](docs/TRANSLATION_LEDGER.md). Percentages are
computed by `cargo run --release --bin port-ledger` from the pinned reference
snapshot and the Rust module ledger.

<!-- PORT-LEDGER:START -->
| Measure | Reference C bytes | Reference C lines | Coverage |
| :--- | ---: | ---: | ---: |
| Reference runtime C files (`native/ct/src/**/*.c`) | 2828628 | 83606 | 100.00% |
| Rust implementation present (SNES core, verified + ported + partial) | 2443846 / 2443846 | 72996 / 72996 | 100.00% |
| SNES-original core: Rust verified by tests | 2443846 / 2443846 | 72996 / 72996 | 100.00% |
| Enhanced native extras (kept separate, not part of the SNES target) | 198236 / 2828628 | 5387 / 83606 | 7.01% |
| Excluded phone/tablet touch modules (not ported) | 186546 / 2828628 | 5223 / 83606 | 6.59% |

> Scope: the SNES-original target is the certified SNES behaviour record; it is 100.00% translated and verified (2443846 / 2443846 bytes). The 198236 bytes of enhanced native extras (wide view scenery, pause/quick-save, PlayStation movies and movie enhancement, keyboard typing, native language switch, touch layout metadata) are kept as separate optional modules and are not part of the SNES target. 186546 bytes of phone/tablet touch overlay modules are not ported. The raw reference total is 2828628 bytes. The ledger measures translated reference source, not runtime/playability parity.

| Area | Reference bytes | SNES core verified | Enhanced extras | Excluded touch |
| :--- | ---: | ---: | ---: | ---: |
| battle | 239847 | 239847 | 0 | 0 |
| btlgfx | 608129 | 574417 | 1358 | 32354 |
| data | 66490 | 56154 | 10336 | 0 |
| field | 445237 | 419536 | 21048 | 4653 |
| input | 102250 | 15675 | 4966 | 81609 |
| menu | 470556 | 407317 | 0 | 63239 |
| movie | 94803 | 0 | 94803 | 0 |
| pause | 47507 | 0 | 47507 | 0 |
| scene | 228725 | 227275 | 1450 | 0 |
| sound | 102990 | 102990 | 0 | 0 |
| system | 48225 | 41261 | 6964 | 0 |
| video | 81816 | 72012 | 9804 | 0 |
| world | 292053 | 287362 | 0 | 4691 |
<!-- PORT-LEDGER:END -->

## Verification Ledger

The generated verification ledger is in
[docs/VERIFICATION_LEDGER.md](docs/VERIFICATION_LEDGER.md), computed by
`cargo run --release --bin verify-ledger`.

<!-- VERIFY-LEDGER:START -->
| Metric | Covered | Required | Coverage |
| :--- | ---: | ---: | ---: |
| Golden format / pipeline checks | 37 | 37 | 100.00% |
| Headless scenarios | 3 | 3 | 100.00% |
| Live-asset scenarios | 2 | 2 | 100.00% |
| All required scenarios | 5 | 5 | 100.00% |
<!-- VERIFY-LEDGER:END -->
## Thanks

- [jeff-strutb/chronotrigger](https://github.com/jeff-strutb/chronotrigger) for
  the Chrono Trigger decompilation and native game.
- [jeff-strutb/nativeshvc](https://github.com/jeff-strutb/nativeshvc) as the
  behavioural reference for the native engine API (not linked or bundled).
- Square Enix and the Chrono Trigger team for the original game.

## License

MIT for this port's own code; upstream attribution and no claim to the game in
[NOTICE](NOTICE).
