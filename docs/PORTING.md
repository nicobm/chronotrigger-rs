# Porting conventions

The source of truth is the pinned `jeff-strutb/chronotrigger` native game
(`native/ct`, commit `367d40a22a172fa630348397a44741df9675ad70`). Files under
`src/<area>` mirror `native/ct/src/<area>`, and routine names stay close to
the C names while keeping Rust naming conventions.

## State: owned, cloneable, safe

The C native game lays every translation unit's globals together so the engine
can snapshot and quick-save raw memory, using linker sections and `STATE_LINK`
pointers. The Rust port has no raw memory snapshots:

- All game-thread mutable state lives in `AppState` (`src/state.rs`), split
  into `GameState` (played game, snapshotted for run-ahead and quick saves)
  and `RunState` (settings, input devices, window view).
- State is plain owned Rust data and derives `Clone`/`Debug`. A run-ahead
  snapshot is `let snapshot = app.snapshot();` and restoring is
  `app.restore(snapshot);`.
- Tile sets and maps are arena-allocated in `VideoResources` and referenced by
  `TileSetId` / `TileMapId`. No `Rc<RefCell<_>>` cycles or raw pointers are
  needed; the whole resource arena clones with the state.
- Shared data tables live behind `OnceLock<Data>` (and sound tables behind a
  `OnceLock<SoundTables>` once the sound module is wired). They are immutable
  after load; language selection is stored atomically in `Data` and updated by
  `data_language`.
- The sound program's mutable state belongs to the audio thread; the game
  thread talks to it through the message queue and atomic answer mirroring
  `sound/message.h`.

## Waits without coroutines

C `flow.c` stores per-call keep records in raw bytes and casts a pointer to the
routine's local struct through `FLOW_ENTER(k)`. Safe Rust cannot reinterpret
untyped storage, so `FlowChain` stores cloneable type-erased records instead:

```rust
#[derive(Default, Clone)]
struct MyKeep { left: u16 }

fn my_routine(flow: &mut FlowChain) -> Flow {
    let (mut at, mut k) = flow.enter::<MyKeep>();
    let outcome = loop {
        match at {
            0 => { k.left = 30; at = 1; }
            1 => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break Flow::Waits;
                }
                at = 2;
            }
            _ => break Flow::Done,
        }
    };
    flow.leave(at, k, outcome)
}
```

Rules from `flow.h` still hold: everything that survives a wait lives in the
record, the record has no pointers, and nested waiting calls are returned all
the way up as `Flow::Waits`. `FlowChain` is cloneable, so snapshots deep-copy
active records.

## Platform

`src/platform` replaces nativeshvc:

- `window.rs`: winit Wayland-only event loop and `wgpu` presenter with pure
  Vulkan (default feature) or pure OpenGL/EGL (`--no-default-features
  --features gl`). The game renders into a `Framebuffer` (RGBA8); the window
  presents it preserving the aspect ratio.
- `audio.rs`: pure-Rust `oxisound-pulse` output at 96,120 Hz (3 fine frames per
  native 32,040 Hz frame), mirroring `mix_fine` and the 190.5 Hz music tick.
- `saves.rs`: `save/` beside the executable (or `CT_SAVE_DIR`), replacing
  `nshvc_save_read/_write/_delete`.
- `input.rs`: Windows virtual-key numbers, controller snapshot, raw touches,
  typed-text queue and pointer state, filled by the Wayland backend.

## Picture model

`src/video/picture.rs` keeps the reference's tile/map/line/window/ground/figure
model with safe types:

- `Tile` is `[[u8; 8]; 8]`, `Cell` has named fields, `Sprite`/`Figure`/`Ground`
  are structs with named fields.
- Per-line values use `LineValues`, indexed by C line numbers (screen rows
  0..223 and tall rows `LINES_FIRST..=LINES_LAST`).
- `Picture::lines`, `lines_tall`, `lines_beside`, `window_edges`,
  `window_rows`, `ground` mirror the C accessors; window edges/rows keep the
  same line numbering as the reference.

## Ledger workflow

Every new or changed reference file gets a row in
`tools/port-ledger/ledger.tsv`. Statuses are conservative:

- `verified` requires a mapped Rust target containing tests (`#[test]` or
  `#[cfg(test)]`).
- `ported` means implementation exists and is wired but lacks a module test.
- `partial` requires notes describing the approximation or pending part.
- `excluded` must use `-` as target and give a reason (e.g. phone-only touch
  overlay on the Linux desktop target).

Run:

```bash
cargo run --release --bin port-ledger -- --write
cargo run --release --bin verify-ledger -- --write
cargo run --release --bin port-ledger -- --check
cargo run --release --bin verify-ledger -- --check
```

The real `game.dat` used during local testing is made from the user's own
cartridge and is never committed. `cargo run --example check_data --
/path/to/game.dat` validates the container and sound tables.
