# SNES-original bug audit

This document records the audit of the intentional fixes listed in the pinned
upstream `native/ct` reference at `docs/ct/native/ORIGINAL_BUGS.md` against the
SNES-original behaviour record (`src/ct` and `asm/ct`). The Rust port started
from the typed `native/ct` engine, so deterministic behavioural differences
were restored to the original SNES behaviour and covered with focused tests.
Original bugs that depended on out-of-bounds memory, stale work RAM, bank
errors or emulator/MMIO side effects are not emulated with unsafe memory; the
safe typed Rust behaviour remains and each such exception is listed below.

Verification: `cargo test` (911 library tests plus repo/tool tests),
`cargo clippy --all-targets -- -D warnings`, and the live-asset runtime tests
with the player's own `game.dat`.

## Restored to SNES-original behaviour

### Menu

- `second_hand`: all-hands wide placement word/carry and lower-arrow carry,
  including no arrows when the end is zero.
- `save_files`: New Game+ story-item scan limited to the original 242 places.
- `bag_items`: count-zero search reload/same-item scan, 242-place equipment
  list and strength-zero sort stop.
- `equip_choice`: open-list help reads the entry 37 places further on.
- `equip_screen`: weapon-changed member uses the cursor row; preview refresh
  keys on the place + member-row sum.
- `shop_steps`: two-byte cursor sound state; `shop_lists`: owned-count search
  and byte-wise price rounding wrap; `shop_sums`: below-zero purse and
  persistent sell-quotient quirks.
- `choose_file`: New Game+ availability without a game and same-frame confirm
  behaviour.
- `tech_members`: empty-panel count; `tech_target`: target low-HP pose limit
  uses the party row.
- `item_screen`/`item_list`: 242-place list cap.
- `name_entry`: Japanese page-scroll skips confirm/cancel, English cancel
  blank/taken-away rules, old name emptied before the refused-name test, and
  Start+Cancel per-frame delete quirk.
- `pictures_made`: exchange background scroll wraps at the 32-row map height.

### Battle

- `battle_setup`: member attack reads record-place loot bytes and wraps to
  8 bits.
- `battle_random`: low-byte end handling; width-255 raw byte without counter
  advance.
- `battle_turns`: unable-member menus are not all closed on the first/second
  member turns.
- `battle_spoils`: 16-bit experience/money wrap.
- `enemy_conditions_target`: byte conditions do not mark candidates.
- `enemy_script_run`: picked-target condition followed by a non-picking one
  leaves the action unready.
- `enemy_script_steps`: fallen target still asks for an answer; party-gone
  turn keeps ready action/numbers.
- `script_stat_changes`: own-figure subtract clamps high-bit results; action
  `0x15` keeps corrected stat change.
- `enemy_records`: bring-back stand-in index; `enemy_action_checks`: no-target
  walk starts at place 255.
- `level_gain`: reserve members gain one level per share; byte-by-byte
  9,999,999 limit; `technique_learning`/`item_and_money_services` same limit.
- `item_and_money_services`: full bag overwrites place 0.
- `items_and_records_back`: full bag stops at first new item.
- `fighters_down`: self-reviving member not standing until next update;
  fallen scan only first 8 struck places.
- `unasked_attacks`: berserk/confused redraw over empty places (with a safe
  nontermination guard).
- `action_targets`: all-11-filled failure, original drop-fallen gap loss,
  kept-back check place, duplicate chosen area target.
- `attack_steps`: exact-MP technique skips locked-state check.
- `attack_kinds`: heal-for-life cost shown over last healed target.
- `states_given`: original ailment/haste interactions.
- `damage_lists`: enemy-only add-up, wrapped gains clamp 9999, common fall
  mark cleared by one missed enemy.
- `attack_strength`/`damage_lists`: round multiples of 65536 divide as zero.
- Kept balance quirks were verified and covered by tests: `target_lists`,
  `target_choice_search`, `enemy_conditions_target`, `enemy_conditions_battle`,
  `member_gauges`, `attack_steps`, `attack_effects`, `attack_kinds`,
  `state_timers`.

### Field

- `colour_parts`: lightening green+blue loses red; red+green loses blue.
- `colour_fades`: strength-0 wave darkens to black; level `0x80` wraps the
  multiplier to zero.
- `object_rows`, `object_ahead`, `object_heading`: original borrow/carry
  arithmetic, wrapped direction and tail-write behaviour.
- `walk_walls`, `walk_ground`, `talk_and_chests`: side/object-step/talk reach
  carries and bare-object candidate handling.
- `map_scroll_frame`, `map_scroll_pixels`: shake moves layer sums and stays
  shifted; half-speed parity steps reproduce drift.
- `object_shown`, `object_poses`/`object_poses_run`: original party-forward
  skip and 12-sprite still-pose queue block.
- `event_run`/`event_start`: linked script queue, leader duplicate/cycle and
  queue reset.
- `event_object_place`: swapped upper/lower ground priorities.
- `event_object_jumps`: `EventJumpBySpeed` writes low step bytes only.
- `event_party`: original leave-party palette/number/empty-slot quirks.
- `event_player_control`: push rejects only upper/left map edges.
- `screen_lines`: waving layer 2 uses layer 3 scroll; carry leak between wave
  lines.
- `tile_animation`: empty moving-tile slot shifts later blocks.
- `tunnel_scene`: step-31 window radius is zero.
- `screen_shapes`: effect 12 masks/window layers as original.
- `place_requests`/`map_tile_changes`: reopened narrow doors write the
  original foot/upper tiles.
- `menu_trip`: exchange menu flags, stale party places, four follower words on
  script reload.
- `sprite_list`: per-size line wrap/hide and Move vs ShowPose8 upper-half rule.

### World, Scene and System

- `system/circle_window`: original carry-propagating line-table algorithm,
  lower-half mirroring and flat squash (the native vector extension remains for
  `Long`).
- `system/window_wipe`: original clipping-carry speed hold on return.
- `world/object_slots` and `world/sprites`: capacity fixes stay safe typed
  state; restored fixed 15-dot large-sprite culling, raw object-y ordering
  across the edge, and insertion order allowing normal figures behind
  unsorted shadows.
- `world/map_keep`/`map_load`: local event-flag copy/write-back and
  `WorldLoadAgain` colour/tile reload on bring-back.
- `world/follower_path`/`follower_walk`: raw non-wrapping planning, 8-bit
  tile differences, non-wrapping near box and long-way edge direction (the
  original zero-speed infinite loop is not emulated).
- `world/dactyl_followers`: 1024-dot hold-speed wrap, swapped-divider target
  speed for long/cross-edge distances and raw pixel distance.
- `world/geometry`: non-wrapping 16-bit touch test.
- `world/music`: single waiting sound-order slot, rank handling, fade states
  and end-of-frame handover.
- `world/epoch_dial`: needle input while fading and held refusal sound each
  frame.
- `world/era_map`: original single name-step length.
- `world/native_lines`: layer-1 heave half-circle `-256` shift and persistent
  ground-light list with old light left behind.
- `world/screen_fade`: lingering fade flag after immediate fade-out.
- `scene/race_bumps`: 16-bit high-word-only lengthways bump.
- `scene/whirl_figures`: four-pose motion without end marker runs into next.
- `scene/craft_motion`: ground wrap `+1` dot and high-band cabin-front `-1`
  dot.

### Btlgfx

- `action_start`: `ACTION_NOTHING` leaves `ended` false (show loop waits as a
  state, not a busy loop).
- `battle_start_records`: weapon colours only in shown palette; leave no
  longer restores place palette.
- `battle_frame_work`: enemy action-line palette kept; own-colour remap is a
  no-op.
- `battle_open_close`: places handed back for every record.
- `effect_colours_and_parts`: last-quarter seven-colour writes spill into the
  next line.
- `window_line`: horizontal-right line leaves upper half untouched.
- `window_table_copies`: copies only lines `0..=215`.
- `window_shapes`, `window_triangles`, `screen_script_beams`: original
  fixed-point drawing and shared uncancelled carry/beam geometry.
- `screen_script_circle`: byte-wrapped move coordinates/radius and line-211
  clamp.
- `screen_script_triangle`: original fixed-point median-crossing middle.
- `screen_script_services`: ever-increasing `other_palettes_count`.
- `screen_specials`: large front-sprite byte wrap and line-213 hide threshold.
- `screen_frame`: special-enemy colour-change limit includes extra colour.
- `path_lines`/`path_circles`: high-leap height overwrite, past-goal
  termination removed, 8-bit wrapping and walk reset removed.
- `script_circles`, `script_curved_ways`, `script_arcs`, `script_leaps`,
  `script_walks`, `walk_paths`: original target-part progress, wait, length,
  speed-index, restart and byte-wrap quirks (safe guards where original ran
  past arrays).
- `target_groups`: line/band selection advances in both directions.
- `enemy_wander`: single shared orbit radius.
- `menu_turns`, `menu_input`, `menu_hands`: original queue shift/duplicate,
  quick-attack/target/list/command quirks and four rotating target hands.
- `party_panel`: absent member panel turn returns before gauge redraw.
- `battle_messages`: shared subject byte, explanation/speech precedence and
  marks preserved.
- `screen_script_scroll`: unsigned enemy-height offset, byte-wrapped winding
  path and odd-frame folding.
- `screen_line_waves`: shared u8 carry across bent-window edge sums.

## Safe-Rust exceptions (original memory corruption/UB not emulated)

These original fixes remain as safe typed Rust because reproducing them would
require out-of-bounds accesses, raw work-RAM aliases or hardware banks:

- **Menu**: `button_setting` last-action rival table read past the end;
  `order_screen` unbounded recursion/search; `choose_file` potentially endless
  no-game search (bounded one round); stale work-RAM bytes for `equip_choice`
  help index 37 and `shop_steps` `cursor_before_high`.
- **Battle**: partner lookup past `who_stands` in
  `enemy_actions_strike`/`script_stat_changes`; stray `miss_ends` record byte
  in `attack_steps`; stale carry in `hit_chance`; poison-divisor high byte and
  stale work counters in `state_timers`; cross-enemy raw script arrays in
  `battle_turns`.
- **Field**: empty-party-member aliasing in `event_values`/`event_functions`;
  enemy-graphics pool overflow in `event_characters`; 12-enemy end-mark alias
  in `battle_handover`; stray battle-option byte in `battle_return`; fixed
  8-slot palette exhaustion in `sprite_palettes`; tile/sprite room overflow in
  `object_tile_buffer`/`sprite_slots`; missing layout ground rows (converter
  keeps closed padding); fifth-sprite cross-object list corruption in
  `object_sprite_place`.
- **Btlgfx**: out-of-bounds `fighter_present` read in `action_actors`; wrong
  data-bank write in `battle_interrupts`; enemy-kind name overflow in
  `battle_start_records`; light-style-2 OOB in `screen_script_circle`;
  fall-table past-end read in `screen_specials`; scratch alias/OOB in
  `fighter_questions`; enemy picture-wait array alias in `fighter_states`;
  nonexistent-fighter placement in `target_groups`; sprite-speed index past
  its table for sprites 4–7 in `script_leaps`; free-walk list overrun in
  `script_walks`.
- **World/Scene/System**: direction table past-end read in
  `world/geometry`; stray place read in `world/epoch_travel`; cross-object
  interlace angle in `world/script_layers`; backdrop line-list overrun in
  `world/era_map`; stray direction byte in `world/dactyl_followers`; original
  `song_send`/`data/sound_tables.h` overlap (Rust keeps separate data);
  converter-side world-1999/race mirrored-picture fixes; wrong-bank clear in
  `scene/flight_start`; integer DDA `system/four_corner_window`, fixed-point
  `scene/race_view` projection limit, replaced `scene/scene_numbers` multiply
  paths, `scene/whirl_map` tile-step arithmetic and the craft beam's original
  vector-circle edge offset remain on the native/safe implementations.
