# chronotrigger-rs _(chrono-trigger)_

Pure safe Rust translation of the Chrono Trigger native decompilation,
cross-checked against [jeff-strutb/chronotrigger](https://github.com/jeff-strutb/chronotrigger)
(commit `367d40a22a172fa630348397a44741df9675ad70`). Linux only, Wayland only,
Vulkan only by default with a pure OpenGL/EGL fallback, pure-Rust audio via
`oxisound-pulse`, and no C/C++ game code or build dependencies. No game data is
included: build `game.dat` from your own cartridge with the built-in converter:
`chronotrigger-rs install <rom.sfc>`.

## Build

```bash
# Pure Vulkan (default):
cargo build --release
# Pure OpenGL/EGL without Vulkan:
cargo build --release --no-default-features --features gl
```

## Install the game data

The ROM-to-`game.dat` converter is written in Rust inside the game binary and
runs once when you install your own cartridge:

```bash
chronotrigger-rs install "/path/to/Chrono Trigger (USA).sfc"
# with both cartridges (USA + Japan) for both language slots:
chronotrigger-rs install --usa "/path/to/usa.sfc" --jp "/path/to/jp.sfc"
```

Without `--out`, `game.dat` is installed to
`${XDG_DATA_HOME:-$HOME/.local/share}/chrono-trigger/game.dat`. Without `--jp`
the USA cartridge is used for both language slots. No ROM or game data is
stored in the repository.

Run `chronotrigger-rs [--assets <DIR>]` from a terminal: it prints a seven-line
startup subsystem report (video, audio, input, assets, config). If any check
reports `[FAIL]`, it writes one 8 KiB-capped `startup-failure.log` in the
current directory and prints its path. `CT_ASSETS_DIR` selects the directory
containing `game.dat`; `CT_AUDIO_DEBUG=1` logs audio diagnostics to stderr.

`build.rs` checks for a Vulkan loader and ICD JSON on the host and warns with
the pure-GL command when the default Vulkan-only build is requested on a
machine without Vulkan.

## Reference and scope

The port targets `native/ct`, the typed native game written from the certified
behaviour-exact and byte-exact decompilations. The console hardware is not
emulated; the game's rules, data formats, sound program, fixed-point
arithmetic and original quirks are translated 1:1 into safe Rust.

- Rust 2024, `#![forbid(unsafe_code)]`, no `unwrap`/`panic` lint violations.
- Pure-Rust Wayland client (`wayland-client` + `smithay-client-toolkit` on
  `wayland-backend`'s `rs` backend, `calloop` event loop, `wl_shm` framebuffer
  presentation) and pure-Rust XKB keymap handling (`wayland-keyboard`).
- `wgpu` Vulkan (or GL/EGL) backend probe, `oxisound` + `oxisound-pulse`
  audio over PulseAudio/PipeWire sockets.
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
| Rust implementation present (verified + ported + partial) | 2640979 / 2828628 | 78352 / 83606 | 93.37% |
| Rust verified by module tests (raw reference total, including excluded touch modules) | 2640979 / 2828628 | 78352 / 83606 | 93.37% |
| Excluded phone/tablet touch modules (Linux desktop target has no touch overlay) | 187649 / 2828628 | 5254 / 83606 | 6.63% |
| Rust verified, desktop scope (all non-excluded reference C) | 2640979 / 2640979 | 78352 / 78352 | 100.00% |

> Scope: 187649 bytes (5254 lines) are deliberately excluded phone/tablet touch modules. Excluding them, Rust verified coverage is 100.00% (2640979/2640979 bytes); the 93.37% raw total includes those excluded bytes. The ledger measures translated reference source, not full runtime/playability parity.

| Area | Reference bytes | Verified Rust bytes |
| :--- | ---: | ---: |
| battle | 239847 | 239847 |
| btlgfx | 608129 | 575775 |
| data | 66490 | 66490 |
| field | 445237 | 440584 |
| input | 102250 | 19538 |
| menu | 470556 | 407317 |
| movie | 94803 | 94803 |
| pause | 47507 | 47507 |
| scene | 228725 | 228725 |
| sound | 102990 | 102990 |
| system | 48225 | 48225 |
| video | 81816 | 81816 |
| world | 292053 | 287362 |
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
| Live-asset scenarios | 0 | 2 | 0.00% |
| All required scenarios | 3 | 5 | 60.00% |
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
