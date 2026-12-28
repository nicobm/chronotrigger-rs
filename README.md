# chronotrigger-rs _(chrono-trigger)_

Pure safe Rust translation of the Chrono Trigger native decompilation,
cross-checked against [jeff-strutb/chronotrigger](https://github.com/jeff-strutb/chronotrigger)
(commit `367d40a22a172fa630348397a44741df9675ad70`). Linux only, Wayland only,
Vulkan only by default with a pure OpenGL/EGL fallback, pure-Rust audio via
`oxisound-pulse`, and no C/C++ game code or build dependencies. No game data is
included: supply your own `game.dat`.

## Build

```bash
# Pure Vulkan (default):
cargo build --release
# Pure OpenGL/EGL without Vulkan:
cargo build --release --no-default-features --features gl
```

`build.rs` checks for a Vulkan loader and ICD JSON on the host and warns with
the pure-GL command when the default Vulkan-only build is requested on a
machine without Vulkan.

## Reference and scope

The port targets `native/ct`, the typed native game written from the certified
behaviour-exact and byte-exact decompilations. The console hardware is not
emulated; the game's rules, data formats, sound program, fixed-point
arithmetic and original quirks are translated 1:1 into safe Rust.

- Rust 2024, `#![forbid(unsafe_code)]`, no `unwrap`/`panic` lint violations.
- `winit` Wayland-only, `wgpu` Vulkan (or GL/EGL), `ab_glyph`, `png`,
  `flate2` pure-Rust backend.
- `oxisound` + `oxisound-pulse` audio over PulseAudio/PipeWire sockets.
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
| Rust implementation present (verified + ported + partial) | 71439 / 2828628 | 2356 / 83606 | 2.53% |
| Rust verified by module tests | 43795 / 2828628 | 1407 / 83606 | 1.55% |

| Area | Reference bytes | Verified Rust bytes |
| :--- | ---: | ---: |
| data | 7120 | 1123 |
| input | 57949 | 3863 |
| system | 26141 | 20169 |
| video | 18640 | 18640 |
<!-- PORT-LEDGER:END -->

## Verification Ledger

The generated verification ledger is in
[docs/VERIFICATION_LEDGER.md](docs/VERIFICATION_LEDGER.md), computed by
`cargo run --release --bin verify-ledger`.

<!-- VERIFY-LEDGER:START -->
| Metric | Covered | Required | Coverage |
| :--- | ---: | ---: | ---: |
| Golden format / pipeline checks | 13 | 13 | 100.00% |
| Headless scenarios | 2 | 3 | 66.67% |
| Live-asset scenarios | 0 | 2 | 0.00% |
| All required scenarios | 2 | 5 | 40.00% |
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
