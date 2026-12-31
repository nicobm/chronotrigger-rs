//! `palette_fade.c`, `screen_fade.c`, `tilted_ground.c` and the era
//! backdrop (`era_map.c`): colours and brightness that change, and the plane
//! of the world seen from the air.

use crate::video::lines::{GroundEdge, LineValues, LINES_FIRST, LINES_LAST};
use crate::video::picture::{Ground, LAYER_1};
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
            if let Some(value) = to.get(n) {
                if let Some(slot) = ctx.picture.colours.get_mut(start + n) {
                    *slot = *value;
                }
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

fn another_works(ctx: &WorldCtx<'_, '_>, index: usize, kind: crate::data::tables::WorldObjectKind) -> bool {
    for other_index in 0..WORLD_OBJECTS {
        if other_index == index {
            continue;
        }
        if let Some(other) = ctx.world.world_objects.get(other_index) {
            if other.kind == kind as u8 && other.state == AT_WORK {
                return true;
            }
        }
    }
    false
}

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
        if another_works(ctx, index, crate::data::tables::WorldObjectKind::FadeOut) {
            return true;
        }
        ctx.world.world_objects[index].state = AT_WORK;
    }
    if ctx.world.world_objects[index].numbers[0] == 0 {
        ctx.picture.brightness = 0;
        return true;
    }
    let due = step_is_due(&mut ctx.world.world_objects[index]);
    if due && ctx.picture.brightness != 0 {
        ctx.picture.brightness = ctx.picture.brightness.saturating_sub(1);
        return ctx.picture.brightness == 0;
    }
    ctx.picture.brightness == 0
}

/// `WorldFadeInRun`.
pub fn world_fade_in_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if another_works(ctx, index, crate::data::tables::WorldObjectKind::FadeOut) {
        return true;
    }
    if ctx.world.world_objects[index].state == 0 {
        if another_works(ctx, index, crate::data::tables::WorldObjectKind::FadeIn) {
            return true;
        }
        ctx.world.world_objects[index].state = AT_WORK;
    }
    if ctx.world.world_objects[index].numbers[0] == 0 {
        ctx.picture.brightness = BRIGHTEST;
        return true;
    }
    let due = step_is_due(&mut ctx.world.world_objects[index]);
    if due && ctx.picture.brightness < BRIGHTEST {
        ctx.picture.brightness += 1;
    }
    ctx.picture.brightness == BRIGHTEST
}

fn size_of_blocks(ctx: &WorldCtx<'_, '_>) -> u32 {
    let mut size = 1u32;
    for layer in 0..LAYERS {
        let mosaic = u32::from(ctx.picture.layer[layer].mosaic);
        if mosaic > size {
            size = mosaic;
        }
    }
    size
}

fn set_blocks(ctx: &mut WorldCtx<'_, '_>, index: usize, size: u32) {
    let layers = ctx.world.world_objects[index].numbers[1];
    for layer in 0..LAYERS {
        if ctx.picture.layer[layer].mosaic != 0 || (layers >> layer) & 1 != 0 {
            ctx.picture.layer[layer].mosaic = size as u8;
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

fn step_at(ctx: &WorldCtx<'_, '_>, ground: &WorldTiltedGround, further: f32) -> TiltedStep {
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
    let middle = step_at(ctx, &ground, 0.0);
    let x = ground.x + middle.across_x * ground.ahead_x + middle.down_x * ground.ahead_y;
    let y = ground.y + middle.across_y * ground.ahead_x + middle.down_y * ground.ahead_y;
    let tiles = ctx.world.world_plane_tiles;
    let map = ctx.world.world_plane_map;
    let edges = ctx
        .picture
        .ground(tiles, map, LINES_FIRST, LINES_LAST + 1);
    let mut updates = Vec::new();
    for row in LINES_FIRST..=LINES_LAST + 1 {
        let step = step_at(ctx, &ground, tilt * (row as f32 / 2.0 - HALF_TO_MIDDLE));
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
    for (index, edge) in updates {
        if let Some(slot) = edges.get_mut(index) {
            *slot = edge;
        }
    }
    ctx.picture.ground.layer = LAYER_1 as u8;
    ctx.picture.ground.outside = GROUND_ENDS;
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

const _: () = {
    let _ = Ground::default;
    let _: Option<LineValues<'static>> = None;
};
