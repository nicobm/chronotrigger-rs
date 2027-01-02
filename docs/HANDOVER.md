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
- Local `game.dat` (`/tmp/opencode/ct-data/game.dat`, 527 sections, 25.9 MB)
  was the oracle generated with the upstream converter using USA data for both
  language slots. The in-Rust converter (`src/convert/`) produces a
  byte-identical file with:
  `cargo run --release --bin chronotrigger-rs -- install --usa "/home/vm/Descargas/Chrono Trigger (USA).sfc" --out /tmp/opencode/ct-data/game-rust.dat`.
  The `.sfc` stays in `~/Descargas/Chrono Trigger (USA).sfc` and is ignored by
  `.gitignore` (`*.sfc`, `*.smc`, `*.fig`, `/game.dat`); never copy it into the
  repo. Validate with
  `cargo run --example check_data -- /tmp/opencode/ct-data/game.dat` or run
  `chronotrigger-rs --assets /tmp/opencode/ct-data`.
- The ROM->`game.dat` converter is pure safe Rust inside the game crate
  (`src/convert/`), not Python/shell and not `tools/`: it reads the player's
  USA/Japan cartridges, validates SHA-1, builds every part in `parts.h` order
  and writes the `CTDATA` container. `chronotrigger-rs install <usa.sfc>
  [--jp <jp.sfc>] [--out <game.dat>]` runs it and installs to
  `${XDG_DATA_HOME:-$HOME/.local/share}/chrono-trigger/game.dat` by default;
  a default install also copies the binary to `~/.local/bin/chronotrigger-rs`
  and writes the desktop entry and clock icon under `~/.local/share`. With
  `--jp`, `--ds` and `--localization <DIR>` it also builds the DS Restored
  script into `game.dat`.
  Optional PlayStation movie extraction is ported in `src/convert/movies.rs`.
  The optional DS "Restored" third-language script generator is ported in
  `src/convert/restored/` with synthetic unit tests; its decision text files
  and DS cartridge are supplied by the player and are not committed.

## Current state (main branch)

- **911 library tests** pass in the single Wayland software build (including 4
  live-asset runtime tests that run when the player's own `game.dat` is
  present through `CT_ASSETS_DIR` and skip otherwise), plus 2 repo guard
  tests; `cargo clippy --all-targets -- -D warnings` passes; `cargo build
  --release` is the only supported build. OpenGL/EGL support was removed.
- **Scope separation**: gameplay target is SNES-original (`src/ct`/`asm/ct`);
  enhanced native extras are grouped in `src/enhanced.rs` and ledger status
  `enhanced`, kept but outside the SNES core. Touch support is compiled into
  the single binary: enhanced mode enables Wayland touch input
  (`Input.touches`), while `--original` disables touch at runtime and stays
  keyboard/gamepad only.
- Translation ledger: **SNES-original core 100.00% translated and verified**
  (2,443,846 / 2,443,846 bytes, 72,996 / 72,996 lines). **Enhanced extras kept
  separate**: 289,189 bytes (10.22%). **Excluded touch overlay modules**:
  95,593 bytes (3.38%). Raw reference total rows 2,828,628 bytes;
  `port-ledger --check` reports all three categories. The ledger measures translated
  source, not runtime/playability parity. The `ORIGINAL_BUGS.md` audit against
  `src/ct` is recorded in `docs/ORIGINAL_BUGS_AUDIT.md`: deterministic original
  behaviour and bugs were restored, and the remaining memory/UB exceptions are
  listed there; `cargo run --bin verify-ledger -- --check` stays green. The live
  new-game test now also checks that the world intro renders a non-black
  framebuffer after name entry and the fade-in.
- Build command: `cargo build --release` (Wayland software framebuffer, touch
  support compiled in; `--original` disables touch at runtime). Default keyboard controls are
  arrows/WASD for movement, J/K/L/I and Z/X/C/V for the face buttons, Enter for
  Start, Shift for Select and Q/E for L/R; `--original` keeps 4:3 with black
  side bars in fullscreen widescreen windows, uses a 1024x768 4:3 windowed
  fallback and disables direct keyboard text typing in name entry; the
  default enhanced launch uses a 1366x768 widescreen windowed fallback and
  accepts direct keyboard typing in name entry.
- Terminal launch with `chronotrigger-rs` (also `chrono-trigger`) runs a
  seven-line startup subsystem report (version, video adapter/backend, audio
  backend, input, assets, config, completion); any `[FAIL]` writes one 8 KiB
  capped `startup-failure.log` and prints its path. `CT_AUDIO_DEBUG=1` logs
  `[audio]` diagnostics to stderr and keeps a bounded recent history for the
  failure report. `--assets <DIR>` and `CT_ASSETS_DIR` select `game.dat`.
  `chronotrigger-rs` (no flag) and `chronotrigger-rs --original` both load
  `OriginalApp` after the report and launch through
  `platform::window::run_with_config`; both start fullscreen. The default
  enhanced widescreen presentation uses `WindowConfig::default()` (touch
  enabled). `--original` uses `ORIGINAL_WINDOW` (4:3 SNES-original scope,
  touch input disabled); toggling fullscreen off with F11/Alt+Enter restores a
  1024x768 window via xdg-toplevel size constraints and framebuffer resize. A
  saved windowed preference does not make startup open windowed.
- **Original runtime wiring in progress**: `src/runtime/app.rs`
  (`OriginalApp`) initializes data/settings/language/sound/picture and drives
  the field main flow plus frame work for Field/Menu/Scene/Tunnel/World;
  `src/runtime/field_loop.rs` implements the field main-loop, menu-trip,
  place-request, battle-return, scene-leave, tunnel and world-menu hosts over
  real owned state (`Game`, `BattleRequest`, `FieldMap`, `SceneResult` and
  language are threaded explicitly; no snapshot clones). Headless runs with
  the local `game.dat` play the title scene, enter the opening field place,
  complete the naming/mode-choice menus, render the 4:3 framebuffer, run the
  opening world map and reach the dialogue cutscene fields. Typing/name and
  mode hosts are wired with pad-state synchronization.
  `src/runtime/menu.rs` and `src/runtime/scene.rs` implement the menu-open/task
  and scene host boundaries; `src/runtime/field_place.rs` implements place
  loading/showing. Battle handover, rules and btlgfx display composition are
  wired (a scripted battle can be won or lost and returns to the field).
  Enhanced pause/quick-save/movie hosts are intentionally not wired into the
  SNES-original runtime.
- Ported and merged into `main`:
  - system: types, game structs/helpers, playing clock, flow with cloneable
    safe records, settings.sav record, language selection/names, window
    shapes/wipe/RNG, byte and ELF executable-segment print FNV-1a, all
    game.c globals owned by `GameState`, frame ownership state, and the full
    init/restart/frame/update/run-ahead/draw/mix loop order with a
    `SystemMainHost` boundary
  - input: controls, bindings, pads, menu pad layout/reading, typing, and the
    enhanced touch state/artwork/drawing ports (`touch.rs`, `touch_asked.rs`,
    `touch_signs.rs`, `touch_art.rs`, `touch_draw.rs`). The
    keyboard is always active; a gamepad contributes only while connected
    (`ControllerInput.on`, ignored while disconnected, connection holds await
    release). `platform/gamepad.rs` discovers Linux evdev devices
    (`/dev/input/event*` with sysfs capability flags) and falls back to joydev
    (`/dev/input/js*`), decoding events on pure-Rust threads with hotplug
    scanning, button/stick/hat mapping and disconnect handling. No touch
    controls are used on the desktop target
  - data: CTDATA container reader/writer, sound tables, all typed non-sound
    game tables (`src/data/tables/*`) with `GameTables` + `AppState::tables`;
    `touch_texts.rs` rewrites dialogue/menu notices with the touch-control
    words for English, Japanese and Restored texts and is built during
    `GameTables` binding (`tables.touch_texts`)
  - video: picture/view model with `VideoResources` arena IDs, line tables,
    window edges/rows, ground edges, figures, scenery composition, plus the
    logical-resolution CPU picture renderer (`src/video/draw.rs`). Turned
    ground/figures use the shader's bilinear coverage/area sampling, and window
    shapes/light/cuts are rasterized on the logical framebuffer that the
    platform scales.
  - sound: complete safe-Rust sound stack (`src/sound`): message bus/outlook,
    requests, driver, synth, sample curves, and full typed quick-save sound
    snapshots (outlook + driver + synth codec with pause hold/take-up
    handshake); `SoundDriver` implements `platform::audio::AudioSource`
  - world: complete world-map engine under `src/world` — map load/draw/keep,
    scripts/routines, objects/sprites, frame work, walker/follower/leader travel and
    boarding, craft/Dactyl flight, Epoch dial/era map/tilted ground, lines
    and shapes, text program, music and place-name banner. `GameState` now
    owns `world: WorldState` and `text: TextState` for snapshots. The full
    `WorldRun` enter/leave/menu/era-map/dial flow, quick-save note and frame
    work are ported with a `WorldRunHost` menu boundary; remaining world work
    is app-loop wiring. World/field/scene touch layouts are ported as enhanced
  modules; only the menu/battle/art overlay leftovers remain excluded.
  - platform: pure-Rust Wayland client (`wayland-client` + `smithay-client-toolkit`
    on `wayland-backend`'s `rs` backend, `calloop` event loop), `wayland-keyboard`
    pure-Rust XKB keymap handling, `wl_shm` framebuffer presentation, headless
    loop, PPM framebuffer dump, saves folder, oxisound-pulse audio thread; startup video check reports the Wayland `wl_shm` software framebuffer
  - pause: complete pause screen under `src/pause/` — `mod.rs` state machine
    (open/close, repeat, quick-save/title/quit flows, key capture, sound hold),
    `art.rs` 256x224 screen/windows/letters/faces, `panel.rs` offers/layout/
    navigation/pointer hit test/scaled overlay image and `saved.rs` quick-save
    page, backed by a typed `PauseHost` boundary and `PauseData` views over
    `GameTables`. Not yet wired into the app loop or platform overlay.
  - movie: decoder core and data path under `src/movie/` — `frame.rs`
    block/Huffman unpack to 320x240 texels, `smooth.rs` wave cleanup and
    brightness/colour join, `motion.rs` three-level cell search/refinement/
    overlay and `grain.rs` deterministic film grain; `sound.rs` 37800 Hz
    group unpack/2-pole predictor/ring mix/fades; `stream.rs` forward 2352-byte
    sector reader, 16 kept packed frames and look-ahead; plus
    `Movie`/frame-count/MovieShown/MovieParts and `MovieQuality` state types;
    `play.rs` MoviePlay flow (language ending choice, title-scene gating,
    darken/show/fade-out/lighten, caller frame-work handoff, sound pause and
    stop-all hooks, MovieTouchGame) with a typed `MovieHost` boundary and
    `input/touch_game.rs` layout/spot/deed types; `quality.rs` cinematic tier
    selection/timing/preference, `net.rs` the CPU small net with its MIT
    weight tables and asynchronous two-band jobs, `wide.rs` the CT_MOVIE_GPU
    temporal window/motion/carry/settle/band orchestration behind a
    `MovieWideHost` boundary (external GPU model runner/weights not embedded),
    and `draw.rs` frame pacing, shader-matched sheet EASU enlargement, edge
    look, bilinear film grain, destination pixel centres and software
    presentation. Remaining movie work is app-loop/audio integration.

  - convert: complete pure-Rust ROM->`game.dat` converter under `src/convert/`
    (all 36 `parts.h` parts, cartridge SHA-1/version handling, pack/records/
    pictures/scene helpers, deterministic CPython-compatible RNG helpers,
    optional PlayStation movies) exposed as `chronotrigger-rs install`; output
    matches the local reference `game.dat` byte for byte.
  - scene: shared scene foundation under `src/scene/` — `mod.rs` scene state
    (objects, own title/whirl/craft/flight states, tasks, sprites, colour
    fades), `numbers.rs`, `tasks.rs`, `script.rs`, `own.rs`, `colours.rs`,
    `fades.rs`, `sprites.rs`, `ground.rs` (fine sine/cosine and turned/depth
    ground edges), `stars.rs`, `flight_names.rs`, `video.rs` (scene tile
    sets/maps over `VideoResources` and field-layer copying), `touch.rs`,
    `future.rs` (lost-future set-up, lights, colours, text and restart),
    `staff_pages.rs` (five-page short staff list), `turning.rs` (turning
    picture and its stars/edge) and `title.rs` (title set-up, pendulum, arc
    emblem, letters, waves, colour runs and leave flow), `race_load.rs`
    (race land/horizon/art, watched wipe and wide resources),
    `race_sprites.rs` (markers, signs, numbers and boost gauge),
    `race_view.rs` (turned view, depth ground, horizon lines, city/bikes) and
    `race_course.rs` (riding, boosts, bumps, points, win/loss) and
    `staff_roll.rs` (roll begin/upload/step/wait, last words, slow/fast starts
    and star drift), `flight_lamps.rs` (lamp discovery and projection) and
    `flight_view.rs` (flight views, horizon lines, ground/sky, colours and
    glitter), `flight_flyer.rs` (flyer, ready pictures, fireworks, stars),
    `flight_start.rs`, `flight_parts.rs`, `flight_light.rs` and
    `craft_flight.rs` (cabin/tunnel/outside craft views, shaking, flicker,
    wall, round window, parts and colour fades), `warp.rs` (bent layer,
    sheets/strips, wave, colours and short wipe), `whirl_scene.rs` and
    `whirl_figures.rs` ported with tests and a typed `SceneHost` boundary.
    `scene_main.rs` and `routines.rs` port the scene clear/setup/frame-work/
    music/pad flow and full routine bindings; remaining scene work is the
    app-loop context wiring and recursive script-run dispatch through the host
    boundary. `GameTables` now groups the scene tables into nested
    `scene_core`, `scene_title`, `scene_turning`, `scene_future`,
    `scene_race`, `scene_flight`, `scene_craft`, `scene_staff` and
    `scene_whirl` values; `SceneHost::run_routine` passes the scene state.
  - menu: foundation under `src/menu/` — pages and tile blocks, window
    command runs and frames, page/line/mix/shading transfers, menu page
    patterns and exchange background, sliding lists, pad cursor/hand and
    long-list edges, second hands and scroll-bar arrows, sound effects,
    menu text codes and number/time/item/technique writers, tile/colour
    loading, picture fading, bag and worn-item ability/value calculation,
    memory setup/new-game state, field party/healing/save jobs, healing and
    jumping numbers, technique known/needs lists, technique list/cost/row
    helpers, technique member/target panels, figures and target flows, help
    text writing/settings tasks, technique step flows, item bag list movement
    and drawing, item screen steps/sorting/use, shop opening/lists/members/
    equipment and buy/sell/count steps plus sums/count window, menu figure
    slots/animation/drawing, settings choices/screen/button-setting flows,
    party order drawing/moves/screens and member exchange song/step flows,
    main menu choices/background/panels, menu task slots/pause/main task,
    name entry, menu open/leave/first-game setup and party update, equipment
    screen steps/drawing/opening/choice, saved-game file storage/slots/save
    screen/choose_file flows, new-game battle mode choice, and menu
    task/fade/scroll-bar hooks, ported with tests. Every non-touch menu file
    is ported; remaining menu work is app-loop/task wiring and the desktop
    touch overlay (touch overlay stays excluded by design).
  - field: colour layer, screen effects, tile animation, map scrolling/limits/block copy, walk pad, object movement/heading/ahead/rows/poses and event waits/sound/branches/switches/dialogue/facing/placement/animation/player-control/party-formation/party/variables/functions/conditions/map-change/belongings/values/layers/characters/palettes/start/screen-colour/object-jump/object-walk commands, party pictures, map layer setup/load/tile changes, walk ground/walls/scroll frame, party trail following, talk/chest search, event memory mapping, command tables, script runner, map tile/side/room drawing, field view/video, tile graphics loading, dialogue window maps/pointer/flow, credits lines, screen lines, object showing and sprite lists, special scene effects, frame interrupts, tunnel picture/scene, screen shapes, battle handover/return, place requests, menu trip, shared FieldState and field music/sound routing under `src/field/`, ported with tests (phone touch overlay excluded for the desktop target). Place setup, menu trip, place requests, the main field loop and the concrete event-command dispatcher (`src/field/event_dispatch.rs`) over an explicit `FieldCommandContext` are ported too; every non-touch field module is verified, with host traits ready for app-loop wiring. Remaining field work: wire those host traits to the real app loop/assets.
  - battle: typed rules baseline (`src/battle/state.rs`, shared FightersState from btlgfx), item/money services, item battle lists/won items, deterministic draws, clocks/waits, state clearing/giving, near-death/state marks, hit rolls, target lists/choices/areas, all script conditions, member menus/gauges/shared-tech partners, items-and-records write-back, attack strength/effects and item theft, healing, damage/result lists, attack step kinds/steps, equipment effects/figures, script stat changes, state timers and action target selection ported with tests; enemy records/actions/scripts, battle setup/turns/main, member turns, unasked attacks, tech lists, level gain, party records and technique learning are now ported too; all non-touch battle modules are verified. Scene main/routines, movie draw/net/quality/wide, and quick-save are ported and verified. Phone touch menu/battle/input artwork and controls are marked excluded for the desktop target; `system/state.c` uses owned cloneable `AppState` snapshots through host boundaries.
  - btlgfx: foundation under `src/btlgfx/` — ways/mover state,
    battle numbers/angles, effect sine and point turning, way measures,
    proximity and curved homing, battle window rows, shapes, triangles,
    slanting line, frame copies, window effects, living-background waves,
    effect/sprite tile loading, straight/leap path lines, circle/walk/orbit/
    shake paths, per-frame path stepping, battle palette changes/holds,
    figure pose picture building, action script/show/look/colour state,
    script variable commands, action colour loops/effect frame stepping,
    script mark/order commands, fighter box/obstacle checks, script point/
    facing lookup, script heading/number/place/straight/curve/circle/arc/
    walk/leap/animation/palette commands, figure-look effects, action clear/
    actor-setup and number tile digits with expanded figure/effect play/trail/
    priority state, script sounds, screen shake/flash orders, screen-script
    jump/loop/call opcodes, fighter place/distance/way questions and screen
    line waves/window bending/layer jitter/sway and layer/colour/mixing/
    window-use script opcodes with BattleLook helpers, plus beam/cone/turning-
    line script opcodes, circle/oval/square opcodes, screen service/scroll/
    wave/shake/specials/triangle opcodes, effect colour loading, battle menu
    state, target shape/group searches, walk-round paths, command windows,
    party panel, technique/item lists, menu drawing, menu hands, fighter
    states/animation, enemy wandering, battle menu turns/input, message band
    effect wait flows, battle start VRAM/sprites/records, window map
    transfers, scroll tables, sprite list, battle open/close, frame services,
    action start/show flows, party poses, enemy dissolve, battle screen end,
    the last battle scene, full screen/figure/effect-map state, screen script
    and effect-start flows, battle frame work, script parts and screen frame
    (all verified).
  - runtime: `src/runtime/mod.rs` owns the subsystem composition state
    (`RuntimeTables` with typed field/map/menu/scene views, `GameRuntime` with
    field/menu/scene/battle/pause/movie/quick-save states and video resources)
    and implements the movie `MovieHost`/`MovieQualityHost` boundaries;
    `src/runtime/field_host.rs` implements the real field callbacks (jobs,
    characters, dialogue, functions, layer/map drawing, sound, party,
    formation, player control, save mark) over shared runtime state, and
    `src/runtime/field_run.rs` runs field place/object scripts through the
    command dispatcher (`FieldEventRunner`, `FieldStartHost`,
    `FieldEventRunHost`). Map callbacks now explicitly carry the `FieldMap`
    and screen palette instead of relying on globals; palette/walk-step
    arguments are passed through callbacks to keep runtime borrows disjoint.
    `FieldJobsHost` and `MenuOpenHost` pass mutable `Game` where the reference
    updates party equipment/accessories. `src/runtime/field_place.rs` now
    implements `FieldPlaceSetupHost` and `MapHost` for loading and showing a
    place (`load_field_place`, `show_field_place`, `show_field_again`), with
    the fade/object path split into `field_run_objects_after_events` so the
    event runner borrows stay disjoint. `FieldInterruptsHost` is wired as
    well (`field_frame_work`, `field_language_changed`), with pad reading,
    moving tiles, choice hand, picture start/show and language reload.
    `RuntimeAudio` (`src/runtime/audio.rs`) now owns the shared
    `SoundDriver`, audio-thread startup, silent tick/mix and `SoundStateHost`
    snapshots; runtime methods read controls/typing/touch, update settings,
    pads and view, and install sound tables. Next: requests/main-loop and
    leave-scene/scene hosts, then menus.
  - tools: Rust `port-ledger`, `verify-ledger`, `check_data`, `repo_guard`,
    `rust/RULES.md` (rust-anything port rules)

## Completed subagent branches

`renderer-port`, `world-port`, `sound-port`, `tables-port` and `scenery-port`
have been merged into `main`; their old worktrees can be pruned.

## Next steps

1. Verify a full live-data battle route and longer save/menu/world routes
   through the local `game.dat`; the battle handover, rules and btlgfx display
   host composition, all menu screens, scene flows and world menu host are
   wired.
2. Continue the real app loop (`system/main.c` equivalent): enhanced
   pause/quick-save and movie hooks stay separate, audio thread/mixer hooks,
   renderer presentation checks, input/run-ahead snapshots (`AppState`
   clone) and fullscreen/CRT filter polish.
3. Complete quick-save serialization for game state + sound state, and
   native-compatible save slots (`game1..3.sav`, common.sav) as enhanced
   extras. The DS "Restored" third-language script generator is ported and
   wired to optional install paths (`--jp`, `--ds`, `--localization`).
4. Keep `tools/repo_guard.rs`, `port-ledger --check` and `verify-ledger
   --check` green (golden/headless/live scenario evidence is complete).

## Commands

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
cargo run --release --bin port-ledger -- --check
cargo run --release --bin verify-ledger -- --check
```

## Non-negotiable rules

- Pure safe Rust 2024, no C/C++ code or C libraries in the repo, no C bridge,
  no `unsafe`, no `unwrap`/`panic!`/stubs in runtime code.
- Linux only, Wayland only, software framebuffer (no Vulkan/OpenGL/EGL backend), one
  `cargo build --release`, oxisound-pulse audio, Rust-only tools/tests/converter.
- Behaviour exact against the pinned reference native C game, including
  fixed-point details and intentional sound/timing quirks.
- Never commit copyrighted Chrono Trigger ROM/data/text/art/audio; tests use
  synthetic fixtures.
