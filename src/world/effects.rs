//! `palette_fade.c`, `screen_fade.c`, `tilted_ground.c` and the era
//! backdrop (`era_map.c`): colours and brightness that change, and the plane
//! of the world seen from the air.

use crate::data::tables::world::GROUND_TILTS;
use crate::video::lines::{LINES_FIRST, LINES_LAST};
use crate::video::picture::{GroundEdge, LAYER_1, LAYER_3};
use crate::world::context::WorldCtx;
use crate::world::types::*;

// ---- palette_fade.c ----

/// `WorldClearColours`.
pub fn world_clear_colours(ctx: &mut WorldCtx<'_, '_>) {
    ctx.picture.colours.fill(0);
    ctx.world.world_fades = [WorldFade::default(); COLOUR_LINES];
}

/// `WorldChangeColours`.
pub fn world_change_colours(
    ctx: &mut WorldCtx<'_, '_>,
    line: usize,
    to: &[u16],
    frames_a_step: u8,
) {
    if line >= COLOUR_LINES {
        return;
    }
    if frames_a_step == 0 {
        ctx.world.world_fades[line].on = false;
        let start = line * LINE_COLOURS;
        for n in 0..LINE_COLOURS {
            if let Some(value) = to.get(n)
                && let Some(slot) = ctx.picture.colours.get_mut(start + n)
            {
                *slot = *value;
            }
        }
        return;
    }
    let mut fade = WorldFade {
        on: true,
        frames_a_step,
        ..WorldFade::default()
    };
    let start = line * LINE_COLOURS;
    for n in 0..LINE_COLOURS {
        fade.from[n] = ctx
            .picture
            .colours
            .get(start + n)
            .copied()
            .unwrap_or(0);
        fade.to[n] = to.get(n).copied().unwrap_or(0);
    }
    ctx.world.world_fades[line] = fade;
}

fn colour_after(from: u16, to: u16, steps: i32) -> u16 {
    const PART: i32 = 31;
    let mut colour = 0u16;
    for at in [0u32, 5, 10] {
        let mut part = i32::from((from >> at) & 0x1F);
        let way = i32::from((to >> at) & 0x1F) - part;
        if way < 0 {
            part -= if steps < -way { steps } else { -way };
        } else if steps > i32::from(FADE_STEPS) - way {
            part += steps - (i32::from(FADE_STEPS) - way);
        }
        colour |= ((part & PART) as u16) << at;
    }
    colour
}

/// `WorldRunFades`: a frame of all changes under way.
pub fn world_run_fades(ctx: &mut WorldCtx<'_, '_>) {
    for line in 0..COLOUR_LINES {
        let mut fade = ctx.world.world_fades[line];
        if !fade.on {
            continue;
        }
        if fade.frames >= fade.frames_a_step {
            fade.frames = 0;
            fade.step = fade.step.wrapping_add(1);
            for n in 0..LINE_COLOURS {
                let colour = colour_after(fade.from[n], fade.to[n], i32::from(fade.step));
                if let Some(slot) = ctx.picture.colours.get_mut(line * LINE_COLOURS + n) {
                    *slot = colour;
                }
            }
            fade.on = fade.step < FADE_STEPS;
        }
        fade.frames = fade.frames.wrapping_add(1);
        ctx.world.world_fades[line] = fade;
    }
}

// ---- screen_fade.c ----

const AT_WORK: u8 = 1;
const BRIGHTEST: u8 = 15;
const LARGEST_BLOCKS: u32 = 16;
const FADING_IN: u8 = 0x01;
const FADING_OUT: u8 = 0x02;

fn step_is_due(object: &mut WorldObject) -> bool {
    if object.frames < u16::from(object.numbers[0]) {
        return false;
    }
    object.frames = 0;
    true
}

/// `WorldFadeOutRun`.
pub fn world_fade_out_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let state = ctx.world.world_objects[index].state;
    if state == 0 {
        if ctx.world.screen_fades & FADING_OUT != 0 {
            return true;
        }
        ctx.world.screen_fades |= FADING_OUT;
        ctx.world.world_objects[index].state = AT_WORK;
    }
    if ctx.world.world_objects[index].numbers[0] == 0 {
        // The original sets the darkening flag before seeing that this fade is
        // instant, and never clears it. Later fades then do nothing until the
        // flags are reset.
        ctx.picture.brightness = 0;
        return true;
    }
    let due = step_is_due(&mut ctx.world.world_objects[index]);
    if due && ctx.picture.brightness != 0 {
        ctx.picture.brightness = ctx.picture.brightness.saturating_sub(1);
        if ctx.picture.brightness == 0 {
            ctx.world.screen_fades &= !FADING_OUT;
            return true;
        }
    }
    if ctx.picture.brightness == 0 {
        ctx.world.screen_fades &= !FADING_OUT;
        return true;
    }
    false
}

/// `WorldFadeInRun`.
pub fn world_fade_in_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    // Only a darkening fade blocks a fade-in; the fading-in flag is this very
    // object and must not cancel itself on the next frame.
    if ctx.world.screen_fades & FADING_OUT != 0 {
        ctx.world.screen_fades &= !FADING_IN;
        return true;
    }
    if ctx.world.world_objects[index].state == 0 {
        ctx.world.screen_fades |= FADING_IN;
        ctx.world.world_objects[index].state = AT_WORK;
    }
    if ctx.world.world_objects[index].numbers[0] == 0 {
        ctx.picture.brightness = BRIGHTEST;
        ctx.world.screen_fades &= !FADING_IN;
        return true;
    }
    let due = step_is_due(&mut ctx.world.world_objects[index]);
    if due && ctx.picture.brightness < BRIGHTEST {
        ctx.picture.brightness += 1;
    }
    if ctx.picture.brightness == BRIGHTEST {
        ctx.world.screen_fades &= !FADING_IN;
        return true;
    }
    false
}

fn size_of_blocks(ctx: &WorldCtx<'_, '_>) -> u32 {
    let mut size = 1u32;
    for layer in &ctx.picture.layer {
        let mosaic = u32::from(layer.mosaic);
        if mosaic > size {
            size = mosaic;
        }
    }
    size
}

fn set_blocks(ctx: &mut WorldCtx<'_, '_>, index: usize, size: u32) {
    let layers = ctx.world.world_objects[index].numbers[1];
    for (layer, shown) in ctx.picture.layer.iter_mut().enumerate() {
        if shown.mosaic != 0 || (layers >> layer) & 1 != 0 {
            shown.mosaic = size as u8;
        }
    }
}

/// `WorldIntoBlocksRun`.
pub fn world_into_blocks_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut size = size_of_blocks(ctx);
    ctx.world.world_objects[index].state = AT_WORK;
    if ctx.world.world_objects[index].numbers[0] == 0 {
        size = LARGEST_BLOCKS;
    } else if step_is_due(&mut ctx.world.world_objects[index]) && size < LARGEST_BLOCKS {
        size += 1;
    }
    set_blocks(ctx, index, size);
    size == LARGEST_BLOCKS
}

/// `WorldFromBlocksRun`.
pub fn world_from_blocks_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut size = size_of_blocks(ctx);
    ctx.world.world_objects[index].state = AT_WORK;
    if ctx.world.world_objects[index].numbers[0] == 0 {
        size = 1;
    } else if step_is_due(&mut ctx.world.world_objects[index]) && size > 1 {
        size -= 1;
    }
    set_blocks(ctx, index, size);
    size == 1
}

// ---- tilted_ground.c ----

struct TiltedStep {
    across_x: f32,
    across_y: f32,
    down_x: f32,
    down_y: f32,
}

fn step_at(ground: &WorldTiltedGround, further: f32) -> TiltedStep {
    const REACH: f32 = 255.0 / 256.0;
    const NEAREST: f32 = 1.0;
    let turn = ((ground.angle % FINE_TURN as i16) as f32)
        * (2.0 * std::f32::consts::PI / FINE_TURN as f32);
    let size = f32::from(ground.size as u8);
    let along = REACH * size * turn.cos();
    let aside = REACH * size * turn.sin();
    let near = (ground.near + further).max(NEAREST);
    let far = (ground.far + further).max(NEAREST);
    TiltedStep {
        across_x: along / near,
        across_y: -aside / far,
        down_x: aside / near,
        down_y: along / far,
    }
}

/// `WorldTiltedGroundDraw`.
pub fn world_tilted_ground_draw(ctx: &mut WorldCtx<'_, '_>, _index: usize, _given: i32) {
    const MIDDLE_COLUMN: f32 = 128.0;
    const LINES_TO_FOOT: f32 = 224.0;
    const HALF_TO_MIDDLE: f32 = 56.0;
    const FIRST_COLUMN: f32 = 16.0;
    const FIRST_ROW: f32 = 48.0;
    const DOTS_ACROSS: f32 = 16.0;
    const DOTS_DOWN: f32 = 8.0;

    if !ctx.world.world_tilted_ground.on {
        return;
    }
    let tilt = ctx
        .tables
        .world_ground_tilts
        .get(usize::from(ctx.world.world_tilted_ground.tilt) % GROUND_TILTS)
        .copied()
        .unwrap_or(0);
    let tilt = f32::from(tilt) / 256.0;
    let ground = ctx.world.world_tilted_ground;
    let middle = step_at(&ground, 0.0);
    let x = ground.x + middle.across_x * ground.ahead_x + middle.down_x * ground.ahead_y;
    let y = ground.y + middle.across_y * ground.ahead_x + middle.down_y * ground.ahead_y;
    let tiles = ctx.world.world_plane_tiles;
    let map = ctx.world.world_plane_map;
    let mut updates = Vec::new();
    for row in LINES_FIRST..=LINES_LAST + 1 {
        let step = step_at(&ground, tilt * (row as f32 / 2.0 - HALF_TO_MIDDLE));
        let down = row as f32 + 1.0 - LINES_TO_FOOT;
        let left_x = x - step.across_x * MIDDLE_COLUMN + step.down_x * down;
        let left_y = y - step.across_y * MIDDLE_COLUMN + step.down_y * down;
        updates.push((
            line_index(row),
            GroundEdge {
                x: (left_x - FIRST_COLUMN) * DOTS_ACROSS,
                y: (left_y - FIRST_ROW) * DOTS_DOWN,
                across_x: step.across_x * DOTS_ACROSS,
                across_y: step.across_y * DOTS_DOWN,
            },
        ));
    }
    ctx.picture.ground.layer = LAYER_1 as u8;
    ctx.picture.ground.outside = GROUND_ENDS;
    let edges = ctx
        .picture
        .ground(tiles, map, LINES_FIRST, LINES_LAST + 1);
    for (index, edge) in updates {
        if let Some(slot) = edges.get_mut(index) {
            *slot = edge;
        }
    }
}

/// `WorldTiltedGroundStart`.
pub fn world_tilted_ground_start(ctx: &mut WorldCtx<'_, '_>, index: usize, given: i32) {
    ctx.world.world_tilted_ground = WorldTiltedGround {
        on: true,
        angle: 0,
        size: 0x80,
        tilt: 0,
        near: 0xA0 as f32,
        far: 0x60 as f32,
        x: 0x40 as f32,
        y: 0x70 as f32,
        ahead_x: 0.0,
        ahead_y: 0x70 as f32,
    };
    world_tilted_ground_draw(ctx, index, given);
}

/// `WorldTiltedGroundTurn`.
pub fn world_tilted_ground_turn(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    let angle = ctx.world.world_tilted_ground.angle;
    ctx.world.world_tilted_ground.angle = (i32::from(angle) + given) as i16;
}

// ---- era backdrop (`era_map.c`) ----

/// `WorldShowEraBackdrop`.
pub fn world_show_era_backdrop(ctx: &mut WorldCtx<'_, '_>) {
    const LINES_A_SHADE: i32 = 7;
    const SHADES: i32 = 32;
    let mut values = vec![0i32; (LINES_LAST - LINES_FIRST + 1) as usize];
    for line in LINES_FIRST..=LINES_LAST {
        let shade = if line < 0 { 0 } else { line / LINES_A_SHADE };
        let value = if shade < SHADES { shade } else { SHADES - 1 } << 10;
        if let Some(slot) = values.get_mut(line_index(line)) {
            *slot = value;
        }
    }
    let mut lines = ctx.picture.lines_tall(crate::video::lines::LINE_FIXED);
    for (offset, value) in values.into_iter().enumerate() {
        lines.set(LINES_FIRST + offset as i32, value);
    }
}

/// `WorldSetEraBackdrop`.
pub fn world_set_era_backdrop(ctx: &mut WorldCtx<'_, '_>) {
    world_show_era_backdrop(ctx);
}

// ---- script_layers.c: layer 3 and layer 1 by themselves ----

fn whole_dots(part: &mut u8, way: i32) -> i32 {
    let place = i32::from(*part) + way;
    *part = place as u8;
    place >> 8
}

/// `WorldMoveLayer`: moves a picture layer by 256ths of a dot.
pub fn world_move_layer(ctx: &mut WorldCtx<'_, '_>, layer: usize, across: i32, down: i32) {
    if layer >= 4 {
        return;
    }
    let mut x_part = ctx.picture.layer[layer].scroll_x_part;
    let mut y_part = ctx.picture.layer[layer].scroll_y_part;
    let dots_across = whole_dots(&mut x_part, across);
    let dots_down = whole_dots(&mut y_part, down);
    if layer == LAYER_3 {
        ctx.picture.layer[layer].scroll_x = ctx.picture.layer[layer]
            .scroll_x
            .wrapping_add(dots_across as i16);
        ctx.picture.layer[layer].scroll_y = ctx.picture.layer[layer]
            .scroll_y
            .wrapping_add(dots_down as i16);
    } else if layer < 2 {
        crate::world::map::world_scroll_across(ctx, layer, dots_across);
        crate::world::map::world_scroll_up_or_down(ctx, layer, dots_down);
    }
    ctx.picture.layer[layer].scroll_x_part = x_part;
    ctx.picture.layer[layer].scroll_y_part = y_part;
}

fn all_rests(ctx: &WorldCtx<'_, '_>) -> bool {
    ctx.game.travel.epoch_status & EPOCH_IN_TIME != 0
}

fn go_along_with_map(ctx: &mut WorldCtx<'_, '_>) {
    let moved_x = i32::from(ctx.world.world_map.moved_x);
    let moved_y = i32::from(ctx.world.world_map.moved_y);
    world_move_layer(ctx, LAYER_3, moved_x * 256, moved_y * 256);
    ctx.world.world_map.moved_x = 0;
    ctx.world.world_map.moved_y = 0;
}

/// `WorldLayer3Drift`.
pub fn world_layer3_drift(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    if !all_rests(ctx) {
        world_move_layer(ctx, LAYER_3, -256 / 4, 256 / 8);
        go_along_with_map(ctx);
    }
    false
}

/// `WorldLayer3WaveDrift`.
pub fn world_layer3_wave_drift(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    const WAVE_OF_LINE: i32 = 16;
    if !all_rests(ctx) {
        let moved_y = i32::from(ctx.world.world_map.moved_y);
        if let Some(channel) = ctx
            .world
            .world_line_channels
            .get_mut(LINE_CHANNEL_LAYER_3)
        {
            channel.phase = channel.phase.wrapping_add((moved_y * WAVE_OF_LINE) as i16);
        }
        world_move_layer(ctx, LAYER_3, -256 / 4, 256 / 4);
        go_along_with_map(ctx);
    }
    false
}

fn slide(ctx: &mut WorldCtx<'_, '_>, index: usize, x_speed: i32, y_speed: i32) {
    if all_rests(ctx) {
        return;
    }
    let mut object = ctx.world.world_objects[index];
    if object.state == 0 {
        object.state = 1;
        object.x = 0;
        object.y = 0;
        object.x_speed = x_speed;
        object.y_speed = y_speed;
    }
    crate::world::objects::world_move_object(&mut object);
    let across = object.x >> 8;
    let down = object.y >> 8;
    object.x &= 255;
    object.y &= 255;
    ctx.world.world_objects[index] = object;
    world_move_layer(ctx, LAYER_3, across, down);
    go_along_with_map(ctx);
}

/// `WorldLayer3Slide`.
pub fn world_layer3_slide(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const ACROSS: i32 = -0x376CF;
    const DOWN: i32 = 2 * WORLD_DOT;
    slide(ctx, index, ACROSS, DOWN);
    false
}

/// `WorldLayer3SlideFast`.
pub fn world_layer3_slide_fast(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const ACROSS: i32 = -0x11520C;
    const DOWN: i32 = -10 * WORLD_DOT;
    slide(ctx, index, ACROSS, DOWN);
    false
}

/// `WorldLayer1Creep`.
pub fn world_layer1_creep(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    world_move_layer(ctx, LAYER_1, 256 / 4, 0);
    false
}

fn go_on_waving(
    ctx: &mut WorldCtx<'_, '_>,
    index: usize,
    kind: WorldLinesKind,
    steps: i16,
) {
    if all_rests(ctx) {
        return;
    }
    if ctx.world.world_objects[index].state == 0 {
        ctx.world.world_objects[index].state = 1;
        let _ = crate::world::lines::start_lines(ctx, LINE_CHANNEL_LAYER_3, kind);
    } else if let Some(channel) = ctx
        .world
        .world_line_channels
        .get_mut(LINE_CHANNEL_LAYER_3)
    {
        channel.phase = channel.phase.wrapping_add(steps);
    }
}

/// `WorldLayer3Wave`.
pub fn world_layer3_wave(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    go_on_waving(ctx, index, WorldLinesKind::Wave3, 1);
    false
}

/// `WorldLayer3Interlace`.
pub fn world_layer3_interlace(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    go_on_waving(ctx, index, WorldLinesKind::Interlace3, 4);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::WorldObjectKind;
    use crate::video::lines::LINE_FIXED;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    fn slot_of(ctx: &WorldCtx<'_, '_>, kind: WorldObjectKind) -> usize {
        ctx.world
            .world_objects
            .iter()
            .position(|object| object.kind == kind as u8)
            .unwrap_or(0)
    }

    #[test]
    fn colours_change_at_once_and_fade_in_32_steps() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let mut to = [0u16; LINE_COLOURS];
        to[0] = 0x03E0;
        world_change_colours(&mut ctx, 2, &to, 0);
        assert_eq!(ctx.picture.colours[32], 0x03E0);
        assert!(!ctx.world.world_fades[2].on);

        ctx.picture.colours[32] = 0x001F;
        world_change_colours(&mut ctx, 2, &to, 1);
        assert!(ctx.world.world_fades[2].on);
        for _ in 0..33 {
            world_run_fades(&mut ctx);
        }
        assert_eq!(ctx.picture.colours[32], 0x03E0);
        assert!(!ctx.world.world_fades[2].on);

        world_clear_colours(&mut ctx);
        assert_eq!(ctx.picture.colours[32], 0);
        assert!(ctx.world.world_fades.iter().all(|fade| !fade.on));
    }

    #[test]
    fn brightness_blocks_and_fade_in_out_run_to_their_ends() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = slot_of(&ctx, WorldObjectKind::FadeOut);
        ctx.world.world_objects[index].kind = WorldObjectKind::FadeOut as u8;
        ctx.world.world_objects[index].numbers[0] = 0;
        assert!(world_fade_out_run(&mut ctx, index));
        assert_eq!(ctx.picture.brightness, 0);

        // The original leaves the darkening flag set after an instant fade
        // out, so later fades do nothing until the flags are reset.
        let index = slot_of(&ctx, WorldObjectKind::FadeIn);
        ctx.world.world_objects[index].kind = WorldObjectKind::FadeIn as u8;
        ctx.world.world_objects[index].numbers[0] = 0;
        assert!(world_fade_in_run(&mut ctx, index));
        assert_eq!(ctx.picture.brightness, 0);
        ctx.world.screen_fades = 0;
        assert!(world_fade_in_run(&mut ctx, index));
        assert_eq!(ctx.picture.brightness, 15);

        // A normal fade-in keeps its own flag while it steps up to brightest.
        ctx.picture.brightness = 0;
        let index = slot_of(&ctx, WorldObjectKind::FadeIn);
        let mut object = ctx.world.world_objects[index];
        object.kind = WorldObjectKind::FadeIn as u8;
        object.state = 0;
        object.frames = 0;
        object.numbers[0] = 1;
        ctx.world.world_objects[index] = object;
        assert!(!world_fade_in_run(&mut ctx, index));
        assert_eq!(ctx.picture.brightness, 0);
        assert_ne!(ctx.world.screen_fades & FADING_IN, 0);
        for _ in 0..40 {
            if let Some(object) = ctx.world.world_objects.get_mut(index) {
                object.frames = 1;
            }
            if world_fade_in_run(&mut ctx, index) {
                break;
            }
        }
        assert_eq!(ctx.picture.brightness, 15);
        assert_eq!(ctx.world.screen_fades & FADING_IN, 0);

        let index = slot_of(&ctx, WorldObjectKind::IntoBlocks);
        ctx.world.world_objects[index].kind = WorldObjectKind::IntoBlocks as u8;
        ctx.world.world_objects[index].numbers[0] = 0;
        ctx.world.world_objects[index].numbers[1] = 1;
        assert!(world_into_blocks_run(&mut ctx, index));
        assert_eq!(ctx.picture.layer[0].mosaic, 16);
        let index = slot_of(&ctx, WorldObjectKind::FromBlocks);
        ctx.world.world_objects[index].kind = WorldObjectKind::FromBlocks as u8;
        ctx.world.world_objects[index].numbers[0] = 0;
        ctx.world.world_objects[index].numbers[1] = 1;
        assert!(world_from_blocks_run(&mut ctx, index));
        assert_eq!(ctx.picture.layer[0].mosaic, 1);
    }

    #[test]
    fn tilted_ground_and_era_backdrop_fill_edges_and_lines() {
        let mut fixture = Fixture::new();
        let tilts = [64u8];
        let tables = WorldTables {
            world_ground_tilts: &tilts,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_tilted_ground_start(&mut ctx, 0, 0);
        assert!(ctx.world.world_tilted_ground.on);
        assert!(ctx.picture.ground.on);
        assert_eq!(ctx.picture.ground.outside, GROUND_ENDS);
        let edge = ctx.picture.ground_edge(0);
        assert_ne!(edge.across_x, 0.0);
        world_tilted_ground_turn(&mut ctx, 16);
        assert_eq!(ctx.world.world_tilted_ground.angle, 16);
        world_show_era_backdrop(&mut ctx);
        assert_eq!(
            ctx.picture.lines_tall(LINE_FIXED).get(LINES_LAST),
            Some(31 << 10)
        );
    }

    #[test]
    fn layer_motion_moves_scrolls_and_phase() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.picture.layer[2].scroll_x_part = 250;
        world_move_layer(&mut ctx, 2, 10, 0);
        assert_eq!(ctx.picture.layer[2].scroll_x_part, 4);
        assert_eq!(ctx.picture.layer[2].scroll_x, 1);

        let index = slot_of(&ctx, WorldObjectKind::Layer3Wave);
        ctx.world.world_objects[index].kind = WorldObjectKind::Layer3Wave as u8;
        assert!(!world_layer3_wave(&mut ctx, index));
        assert_eq!(ctx.world.world_objects[index].state, 1);
        assert_eq!(
            ctx.world.world_line_channels[LINE_CHANNEL_LAYER_3].kind,
            WorldLinesKind::Wave3 as u8
        );
        assert!(!world_layer3_wave(&mut ctx, index));
        assert_eq!(ctx.world.world_line_channels[LINE_CHANNEL_LAYER_3].phase, 1);
    }
}
