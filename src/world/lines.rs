//! `script_lines.c`, `native_lines.c` and `native_shapes.c`: the per-line
//! effects of the world map, the shapes that windows take, light, wipes and
//! the moving layers.

use crate::system::window_shapes::{
    window_round_draw, window_round_span, window_wipe_draw, window_wipe_start, window_wipe_step,
    WipeWay,
};
use crate::video::lines::{
    LINE_FIXED, LINE_SCROLL_X, LINE_SCROLL_X_SUB, LINE_SCROLL_Y, LINE_SCROLL_Y_SUB, LINE_WIN1_LEFT,
    LINE_WIN1_RIGHT,
};
use crate::video::picture::{RoundForm, WindowRound, SCREEN_LINES};
use crate::world::context::WorldCtx;
use crate::world::geometry::{world_chance_number, world_sine_fine};
use crate::world::types::*;

const PART_DOTS: i32 = 256;
const WHITE_SHADE: i32 = 0x0421;
const FULL_LIGHT: i32 = 31;
const HEAVE_OF_LINE: i32 = 8;
const WAVE_ABOVE: i32 = 128;
const WAVE_LINES: i32 = WAVE_ABOVE + 224;
const WAVE_OF_LINE: i32 = 16;

const FIELD_WINDOW: u16 = 1;
const FIELD_WIPE: u16 = 4;
const FIELD_LIGHT: u16 = 8;
const FIELD_ACROSS: u16 = 0x10;
const FIELD_DOWN: u16 = 0x80;
const FIELDS: u16 = 10;

fn field_off(ctx: &mut WorldCtx<'_, '_>, field: u16) {
    if field == FIELD_WINDOW {
        ctx.picture.window_edges_off(0);
    } else if field == FIELD_WINDOW << 1 {
        ctx.picture.window_edges_off(1);
    } else if field == FIELD_WIPE {
        ctx.picture.lines_off(LINE_WIN1_LEFT);
        ctx.picture.lines_off(LINE_WIN1_RIGHT);
    } else if field == FIELD_LIGHT {
        ctx.picture.lines_off(LINE_FIXED);
    } else {
        for layer in 0..=2u32 {
            if field == FIELD_ACROSS << layer {
                ctx.picture.lines_off(LINE_SCROLL_X + layer);
                ctx.picture.lines_off(LINE_SCROLL_X_SUB + layer);
            }
            if field == FIELD_DOWN << layer {
                ctx.picture.lines_off(LINE_SCROLL_Y + layer);
                ctx.picture.lines_off(LINE_SCROLL_Y_SUB + layer);
            }
        }
    }
}

fn keep_fields(ctx: &mut WorldCtx<'_, '_>, fields: u16) {
    let old = ctx.world.fields_on;
    for n in 0..FIELDS {
        let bit = 1u16 << n;
        if old & !fields & bit != 0 {
            field_off(ctx, bit);
        }
    }
    ctx.world.fields_on = fields;
}

fn first_line(ctx: &WorldCtx<'_, '_>) -> i32 {
    ctx.picture.first_line(ctx.view)
}

fn last_line(ctx: &WorldCtx<'_, '_>) -> i32 {
    ctx.picture.last_line(ctx.view)
}

fn layer_place(ctx: &WorldCtx<'_, '_>, layer: usize, down: bool) -> i32 {
    let shown = &ctx.picture.layer[layer];
    if down {
        let base = if layer == 2 {
            i32::from(shown.scroll_y)
        } else {
            i32::from(ctx.world.world_map.layers[layer].y)
        };
        base * 256 + i32::from(shown.scroll_y_part)
    } else {
        let base = if layer == 2 {
            i32::from(shown.scroll_x)
        } else {
            i32::from(ctx.world.world_map.layers[layer].x)
        };
        base * 256 + i32::from(shown.scroll_x_part)
    }
}

/// Draws one layer's per-line scroll table from a swing per line.
fn write_layer_scroll(
    ctx: &mut WorldCtx<'_, '_>,
    layer: usize,
    down: bool,
    swings: &[(i32, i32)],
) {
    let place = layer_place(ctx, layer, down);
    let (dots_field, parts_field) = if down {
        (LINE_SCROLL_Y + layer as u32, LINE_SCROLL_Y_SUB + layer as u32)
    } else {
        (LINE_SCROLL_X + layer as u32, LINE_SCROLL_X_SUB + layer as u32)
    };
    let mut dots = Vec::with_capacity(swings.len());
    let mut parts = Vec::with_capacity(swings.len());
    for &(line, swing) in swings {
        let value = place + swing;
        dots.push((line, value >> 8));
        parts.push((line, value & 0xFF));
    }
    {
        let mut table = ctx.picture.lines_tall(dots_field);
        for (line, value) in dots {
            table.set(line, value);
        }
    }
    let mut table = ctx.picture.lines_tall(parts_field);
    for (line, value) in parts {
        table.set(line, value);
    }
}

fn swings_for(ctx: &WorldCtx<'_, '_>, f: impl Fn(i32) -> i32) -> Vec<(i32, i32)> {
    let first = first_line(ctx);
    let last = last_line(ctx);
    (first..=last).map(|line| (line, f(line))).collect()
}

/// `WorldLinesOff`: all line effects end and their fields are taken away.
pub fn world_lines_off(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.world_line_channels = [WorldLineChannel::default(); LINE_CHANNELS];
    keep_fields(ctx, 0);
}

/// `WorldStartLines`.
pub(crate) fn start_lines<'a>(
    ctx: &'a mut WorldCtx<'_, '_>,
    channel: usize,
    kind: WorldLinesKind,
) -> &'a mut WorldLineChannel {
    let slot = &mut ctx.world.world_line_channels[channel.min(LINE_CHANNELS - 1)];
    *slot = WorldLineChannel {
        kind: kind as u8,
        shown: true,
        ..WorldLineChannel::default()
    };
    slot
}

// ---- shapes (`native_shapes.c`) ----

const NUMBER_RADIUS: usize = 0;
const NUMBER_LENGTH: usize = 2;

fn set_round(
    ctx: &mut WorldCtx<'_, '_>,
    channel: usize,
    form: RoundForm,
    object: &WorldObject,
    radius: u16,
    length: u16,
) {
    if let Some(slot) = ctx.world.world_line_channels.get_mut(channel) {
        slot.round = WindowRound {
            form,
            x: crate::world::geometry::world_whole(object.x) as i16,
            y: crate::world::geometry::world_whole(object.y) as i16,
            radius,
            length,
        };
    }
}

fn set_circle(ctx: &mut WorldCtx<'_, '_>, channel: usize, form: RoundForm, index: usize) {
    let object = ctx.world.world_objects[index];
    let radius = u16::from(object.numbers[NUMBER_RADIUS]);
    set_round(ctx, channel, form, &object, radius, 0);
}

fn set_beam(ctx: &mut WorldCtx<'_, '_>, channel: usize, index: usize) {
    let object = ctx.world.world_objects[index];
    let radius = crate::world::objects::world_number_pair(&object, NUMBER_RADIUS) as u16;
    let length = crate::world::objects::world_number_pair(&object, NUMBER_LENGTH) as u16;
    set_round(ctx, channel, RoundForm::Long, &object, radius, length);
}

/// `WorldCircleDraw`.
pub fn world_circle_draw(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_circle(ctx, LINE_CHANNEL_1, RoundForm::Circle, index);
}

/// `WorldSecondCircleDraw`.
pub fn world_second_circle_draw(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_circle(ctx, LINE_CHANNEL_2, RoundForm::FlatBelow, index);
}

/// `WorldFlatCircleWindow1`.
pub fn world_flat_circle_window1(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_circle(ctx, LINE_CHANNEL_1, RoundForm::Flat, index);
}

/// `WorldFlatCircleWindow2`.
pub fn world_flat_circle_window2(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_circle(ctx, LINE_CHANNEL_2, RoundForm::Flat, index);
}

/// `WorldLongCircleWindow1`.
pub fn world_long_circle_window1(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_beam(ctx, LINE_CHANNEL_1, index);
}

/// `WorldLongCircleWindow2`.
pub fn world_long_circle_window2(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    set_beam(ctx, LINE_CHANNEL_2, index);
}

/// `WorldPlaceOnRim`.
pub fn world_place_on_rim(ctx: &mut WorldCtx<'_, '_>, index: usize, _given: i32) {
    const MIDDLE: i32 = 0x88;
    const ABOVE_PLACE: i32 = 8;
    const RIGHT: u8 = 0x80;
    let height = u32::from(ctx.world.world_objects[index].numbers[0]);
    let first = world_chance_number(ctx.world, ctx.tables);
    let second = world_chance_number(ctx.world, ctx.tables);
    let mut down = (u32::from(first) * height + 0x80) >> 8;
    let right = (second & RIGHT) != 0;
    if down >= height && down != 0 {
        down -= 1;
    }
    let y = MIDDLE + down as i32;
    let rim = window_round_span(
        &ctx.world.world_line_channels[LINE_CHANNEL_2].round,
        y - ABOVE_PLACE,
    );
    let x = if right { i32::from(rim.right) } else { i32::from(rim.left) };
    crate::world::objects::world_put_object(&mut ctx.world.world_objects[index], x, y);
}

/// `WorldDrawRound`: extends a beam off the screen to the picture's edge.
pub fn world_draw_round(ctx: &mut WorldCtx<'_, '_>, window: usize, round: &WindowRound) {
    let mut shown = *round;
    if round.form == RoundForm::Long {
        let foot = i32::from(round.y) + i32::from(round.length) + i32::from(round.radius);
        if i32::from(round.y) - i32::from(round.radius) <= 0 {
            let above = i32::from(round.radius) - first_line(ctx);
            shown.y = (i32::from(shown.y) - above) as i16;
            shown.length = (i32::from(shown.length) + above) as u16;
        }
        if foot >= SCREEN_LINES as i32 {
            let extra = i32::from(round.radius) + last_line(ctx) + 1 - SCREEN_LINES as i32;
            shown.length = (i32::from(shown.length) + extra) as u16;
        }
    }
    window_round_draw(ctx.picture, window, &shown);
}

// ---- native lines (`native_lines.c`) ----

/// `WorldStartWindow1`.
pub fn world_start_window1(ctx: &mut WorldCtx<'_, '_>) {
    start_lines(ctx, LINE_CHANNEL_1, WorldLinesKind::Window1);
}

/// `WorldStartWindow2`.
pub fn world_start_window2(ctx: &mut WorldCtx<'_, '_>) {
    start_lines(ctx, LINE_CHANNEL_2, WorldLinesKind::Window2);
}

/// `WorldLightListStart`.
pub fn world_light_list_start(ctx: &mut WorldCtx<'_, '_>) {
    start_lines(ctx, LINE_CHANNEL_1, WorldLinesKind::LightList);
}

/// `WorldLightListMove`.
pub fn world_light_list_move(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(channel) = ctx.world.world_line_channels.get_mut(LINE_CHANNEL_1) {
        channel.phase = channel.phase.wrapping_add(8);
    }
}

/// `WorldDrawLightList`.
fn world_draw_light_list(ctx: &mut WorldCtx<'_, '_>, channel: &WorldLineChannel) {
    const SHADE_LINES: i32 = 8;
    const FALL: i32 = (FULL_LIGHT - 1) * SHADE_LINES;
    const WHOLE_WAY: i32 = SCREEN_LINES as i32 + FALL;
    let first = first_line(ctx);
    let height = last_line(ctx) + 1 - first;
    let gone = i32::from(channel.phase) * (height + FALL) / WHOLE_WAY;
    let mut values = Vec::with_capacity(height as usize);
    for line in first..first + height {
        let into_fall = line - first + gone - height;
        let shades = if into_fall >= FALL {
            0
        } else if into_fall >= 0 {
            FULL_LIGHT - 1 - into_fall / SHADE_LINES
        } else {
            FULL_LIGHT
        };
        values.push((line, shades * WHITE_SHADE));
    }
    let mut light = ctx.picture.lines_tall(LINE_FIXED);
    for (line, value) in values {
        light.set(line, value);
    }
}

/// Writes the original 48-byte falling light pattern at `offset` in the
/// ground's byte list, leaving whatever was behind it untouched.
fn write_falling_light(list: &mut [u8], offset: usize) {
    let mut light = 0xF0u8;
    let mut at = offset;
    for _ in 0..8 {
        for _ in 0..2 {
            if let Some(slot) = list.get_mut(at) {
                *slot = light;
            }
            at += 1;
        }
        light = light.wrapping_sub(1);
    }
    for _ in 0..8 {
        for _ in 0..4 {
            if let Some(slot) = list.get_mut(at) {
                *slot = light;
            }
            at += 1;
        }
        light = light.wrapping_sub(1);
    }
}

/// `WorldGroundLightStart`.
pub fn world_ground_light_start(ctx: &mut WorldCtx<'_, '_>) {
    let channel = start_lines(ctx, LINE_CHANNEL_2, WorldLinesKind::GroundLight);
    channel.phase = (SCREEN_LINES / 2) as i16;
    let list = &mut ctx.world.ground_light;
    list.fill(0);
    for slot in list.iter_mut().take(112) {
        *slot = 0xFF;
    }
    for slot in list.iter_mut().skip(112) {
        *slot = 0xE0;
    }
    write_falling_light(list, 112);
}

/// `WorldGroundLightMove`.
pub fn world_ground_light_move(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let phase = crate::world::objects::world_number_pair(&ctx.world.world_objects[index], 0);
    if let Some(channel) = ctx.world.world_line_channels.get_mut(LINE_CHANNEL_2) {
        channel.phase = phase;
    }
    let offset = usize::try_from(phase).unwrap_or(0);
    write_falling_light(&mut ctx.world.ground_light, offset);
}

/// `WorldDrawGroundLight`.
fn world_draw_ground_light(ctx: &mut WorldCtx<'_, '_>, _channel: &WorldLineChannel) {
    let first = first_line(ctx);
    let last = last_line(ctx);
    let list = ctx.world.ground_light;
    let mut values = Vec::new();
    for line in first..=last {
        let at = line.clamp(0, list.len() as i32 - 1) as usize;
        let shades = i32::from(list.get(at).copied().unwrap_or(0xE0) & 0x1F);
        values.push((line, shades * WHITE_SHADE));
    }
    let mut light = ctx.picture.lines_tall(LINE_FIXED);
    for (line, value) in values {
        light.set(line, value);
    }
}

/// `WorldLineWipeStart`.
pub fn world_line_wipe_start(ctx: &mut WorldCtx<'_, '_>, index: usize, _given: i32) {
    start_lines(ctx, LINE_CHANNEL_2, WorldLinesKind::Wipe);
    let way = WipeWay::from_u8(ctx.world.world_objects[index].numbers[0]);
    window_wipe_start(ctx.wipe, way);
    world_line_wipe_step(ctx);
}

/// `WorldLineWipeStep`.
pub fn world_line_wipe_step(ctx: &mut WorldCtx<'_, '_>) {
    let _ = window_wipe_step(ctx.wipe, ctx.random, &ctx.game.time);
}

/// `WorldLayer1HeaveStart`.
pub fn world_layer1_heave_start(ctx: &mut WorldCtx<'_, '_>) {
    let channel = start_lines(ctx, LINE_CHANNEL_LAYER_1, WorldLinesKind::Heave1);
    channel.phase = -(HEAVE_OF_LINE as i16);
}

/// `WorldLayer1HeaveMove`.
pub fn world_layer1_heave_move(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(channel) = ctx.world.world_line_channels.get_mut(LINE_CHANNEL_LAYER_1) {
        channel.phase = channel.phase.wrapping_add(HEAVE_OF_LINE as i16);
    }
}

/// The original's table lookup for layer 1's heave, in whole dots. At an
/// angle of exactly half a circle the original sign-extension leaves $FF00,
/// which moves that line by -256 dots instead of 0.
fn layer1_heave(tables: &crate::world::tables::WorldTables<'_>, angle: i32) -> i32 {
    let at = (angle & (FINE_TURN - 1)) as usize;
    let raw = u32::from(tables.world_fine_sines.get(at).copied().unwrap_or(0));
    let value = (raw << 2) as u16;
    if at < (FINE_TURN / 2) as usize {
        i32::from(value >> 8)
    } else {
        let negative = 0u16.wrapping_sub(value);
        i32::from(((negative >> 8) | 0xFF00) as i16)
    }
}

/// `WorldDrawLayer1Heave`.
fn world_draw_layer1_heave(ctx: &mut WorldCtx<'_, '_>, channel: &WorldLineChannel) {
    let swings = swings_for(ctx, |line| {
        layer1_heave(
            ctx.tables,
            i32::from(channel.phase) + HEAVE_OF_LINE * line,
        ) * PART_DOTS
    });
    write_layer_scroll(ctx, 0, true, &swings);
}

// ---- script lines (`script_lines.c`) ----

/// `WorldStartLines` for the layer-3 wave.
pub fn world_draw_layer3_wave(ctx: &mut WorldCtx<'_, '_>, channel: &WorldLineChannel) {
    const A_LINE: i32 = 16;
    let swings = swings_for(ctx, |line| {
        i32::from(world_sine_fine(
            ctx.tables,
            i32::from(channel.phase) + A_LINE * line,
        )) * PART_DOTS
            / 4
    });
    write_layer_scroll(ctx, 2, false, &swings);
}

/// `WorldDrawLayer3Interlace`.
pub fn world_draw_layer3_interlace(ctx: &mut WorldCtx<'_, '_>, channel: &WorldLineChannel) {
    let swings = swings_for(ctx, |line| {
        if line & 1 != 0 {
            i32::from(world_sine_fine(
                ctx.tables,
                i32::from(channel.phase) + (line >> 1),
            )) * PART_DOTS
        } else {
            0
        }
    });
    write_layer_scroll(ctx, 2, false, &swings);
}

/// `WorldNoiseStart`.
pub fn world_noise_start(ctx: &mut WorldCtx<'_, '_>) {
    start_lines(ctx, LINE_CHANNEL_1, WorldLinesKind::Noise1);
    start_lines(ctx, LINE_CHANNEL_2, WorldLinesKind::Noise2);
}

fn set_noise(ctx: &mut WorldCtx<'_, '_>, phase: i16, strength: i16) {
    for channel in LINE_CHANNEL_1..=LINE_CHANNEL_2 {
        if let Some(slot) = ctx.world.world_line_channels.get_mut(channel) {
            slot.phase = phase;
            slot.strength = strength;
        }
    }
}

/// `WorldNoiseMove`.
pub fn world_noise_move(ctx: &mut WorldCtx<'_, '_>) {
    const FURTHER: i32 = 32;
    let phase = ctx.world.world_line_channels[LINE_CHANNEL_1].phase;
    let strength = ctx.world.world_line_channels[LINE_CHANNEL_1].strength;
    let next = ((i32::from(phase) + FURTHER) % 224).rem_euclid(224) as i16;
    set_noise(ctx, next, strength);
}

/// `WorldNoiseShow`.
pub fn world_noise_show(ctx: &mut WorldCtx<'_, '_>) {
    set_noise(ctx, 0, 1);
}

/// `WorldNoiseRest`.
pub fn world_noise_rest(ctx: &mut WorldCtx<'_, '_>) {
    set_noise(ctx, 0, 0);
}

fn draw_noise(ctx: &mut WorldCtx<'_, '_>, channel: &WorldLineChannel, layer: usize) {
    const NOISE_ROUND: i32 = 512;
    const WORLD_NOISE_LINES: usize = 224;
    let place = layer_place(ctx, layer, false);
    let phase = i32::from(channel.phase);
    let swings = swings_for(ctx, |line| {
        let at = (line + phase).rem_euclid(WORLD_NOISE_LINES as i32) as usize;
        let noise = ctx.tables.world_noise.get(at).copied().unwrap_or(0);
        let mut way = i32::from(noise) - (place >> 8);
        way = ((way + NOISE_ROUND / 2) & (NOISE_ROUND - 1)) - NOISE_ROUND / 2;
        way * 256
    });
    write_layer_scroll(ctx, layer, false, &swings);
}

fn start_wave(ctx: &mut WorldCtx<'_, '_>, channel: usize, kind: WorldLinesKind) {
    start_lines(ctx, channel, kind);
    if let Some(lines) = ctx.world.waves.get_mut(channel) {
        lines.fill(0);
    }
}

fn move_wave(ctx: &mut WorldCtx<'_, '_>, channel: usize, index: usize) {
    const NUMBER_STRENGTH: usize = 0;
    const NUMBER_ANGLE: usize = 2;
    let object = ctx.world.world_objects[index];
    let phase = crate::world::objects::world_number_pair(&object, NUMBER_ANGLE)
        .wrapping_add(WAVE_OF_LINE as i16);
    let strength = i16::from(object.numbers[NUMBER_STRENGTH]);
    if let Some(moved) = ctx.world.world_line_channels.get_mut(channel) {
        moved.phase = phase;
        moved.strength = strength;
    }
    crate::world::objects::world_number_pair_set(
        &mut ctx.world.world_objects[index],
        NUMBER_ANGLE,
        i32::from(phase),
    );
    let last = i32::from(world_sine_fine(ctx.tables, i32::from(phase))) * i32::from(strength);
    if let Some(lines) = ctx.world.waves.get_mut(channel) {
        lines.copy_within(1..WAVE_LINES as usize, 0);
        if let Some(slot) = lines.get_mut(WAVE_LINES as usize - 1) {
            *slot = last;
        }
    }
}

fn draw_wave(ctx: &mut WorldCtx<'_, '_>, channel: usize, down: bool) {
    let shown = ctx.world.world_line_channels[channel];
    let swings = swings_for(ctx, |line| {
        let at = line + WAVE_ABOVE;
        if at >= WAVE_LINES {
            i32::from(world_sine_fine(
                ctx.tables,
                i32::from(shown.phase) + (at - WAVE_LINES + 1) * WAVE_OF_LINE,
            )) * i32::from(shown.strength)
        } else {
            let index = at.max(0) as usize;
            ctx.world
                .waves
                .get(channel)
                .and_then(|lines| lines.get(index))
                .copied()
                .unwrap_or(0)
        }
    });
    write_layer_scroll(ctx, 1, down, &swings);
}

/// `WorldSwayStart`.
pub fn world_sway_start(ctx: &mut WorldCtx<'_, '_>) {
    start_wave(ctx, LINE_CHANNEL_1, WorldLinesKind::Sway);
}

/// `WorldHeaveStart`.
pub fn world_heave_start(ctx: &mut WorldCtx<'_, '_>) {
    start_wave(ctx, LINE_CHANNEL_2, WorldLinesKind::Heave2);
}

/// `WorldSwayMove`.
pub fn world_sway_move(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    move_wave(ctx, LINE_CHANNEL_1, index);
}

/// `WorldHeaveMove`.
pub fn world_heave_move(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    move_wave(ctx, LINE_CHANNEL_2, index);
}

fn show_channel(ctx: &mut WorldCtx<'_, '_>, channel: usize) -> u16 {
    let Some(shown) = ctx.world.world_line_channels.get(channel).copied() else {
        return 0;
    };
    if !shown.shown {
        return 0;
    }
    match WorldLinesKind::from_u8(shown.kind) {
        WorldLinesKind::Window1 => {
            world_draw_round(ctx, 0, &shown.round);
            FIELD_WINDOW
        }
        WorldLinesKind::Window2 => {
            world_draw_round(ctx, 1, &shown.round);
            FIELD_WINDOW << 1
        }
        WorldLinesKind::Wipe => {
            window_wipe_draw(ctx.picture, ctx.view, ctx.wipe, 0);
            FIELD_WIPE
        }
        WorldLinesKind::LightList => {
            world_draw_light_list(ctx, &shown);
            FIELD_LIGHT
        }
        WorldLinesKind::GroundLight => {
            world_draw_ground_light(ctx, &shown);
            FIELD_LIGHT
        }
        WorldLinesKind::Noise1 | WorldLinesKind::Noise2 => {
            if shown.strength == 0 {
                return 0;
            }
            let layer = if shown.kind == WorldLinesKind::Noise1 as u8 {
                0
            } else {
                1
            };
            draw_noise(ctx, &shown, layer);
            FIELD_ACROSS << layer
        }
        WorldLinesKind::Sway => {
            draw_wave(ctx, channel, false);
            FIELD_ACROSS << 1
        }
        WorldLinesKind::Heave1 => {
            world_draw_layer1_heave(ctx, &shown);
            FIELD_DOWN
        }
        WorldLinesKind::Heave2 => {
            draw_wave(ctx, channel, true);
            FIELD_DOWN << 1
        }
        WorldLinesKind::Wave3 => {
            world_draw_layer3_wave(ctx, &shown);
            FIELD_ACROSS << 2
        }
        WorldLinesKind::Interlace3 => {
            world_draw_layer3_interlace(ctx, &shown);
            FIELD_ACROSS << 2
        }
        WorldLinesKind::None => 0,
    }
}

/// `WorldShowLines`: brings what the channels have into the picture.
pub fn world_show_lines(ctx: &mut WorldCtx<'_, '_>) {
    let mut fields = 0u16;
    for channel in 0..LINE_CHANNELS {
        if ctx
            .world
            .world_line_channels
            .get(channel)
            .is_some_and(|shown| shown.shown)
        {
            fields |= show_channel(ctx, channel);
        }
    }
    keep_fields(ctx, fields);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn round_window_sets_edges_and_lines_off_takes_fields_away() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_start_window1(&mut ctx);
        ctx.world.world_line_channels[LINE_CHANNEL_1].round = WindowRound {
            form: RoundForm::Circle,
            x: 128,
            y: 112,
            radius: 20,
            length: 0,
        };
        world_show_lines(&mut ctx);
        assert_ne!(ctx.world.fields_on & FIELD_WINDOW, 0);
        let edge = ctx.picture.window_edge_at(0, 112);
        assert!(edge.left < edge.right);
        world_lines_off(&mut ctx);
        assert_eq!(ctx.world.fields_on, 0);
        assert_eq!(ctx.world.world_line_channels[LINE_CHANNEL_1].kind, 0);
        assert_eq!(
            ctx.picture.window_has_edges[0],
            crate::video::picture::WINDOW_HAS_COLUMNS
        );
    }

    #[test]
    fn light_list_and_layer_heave_write_their_line_tables() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_light_list_start(&mut ctx);
        world_show_lines(&mut ctx);
        assert_ne!(ctx.world.fields_on & FIELD_LIGHT, 0);
        assert_eq!(
            ctx.picture.lines_tall(LINE_FIXED).get(0),
            Some(FULL_LIGHT * WHITE_SHADE)
        );

        let mut fixture = Fixture::new();
        let mut ctx = fixture.ctx(&tables);
        world_layer1_heave_start(&mut ctx);
        world_show_lines(&mut ctx);
        assert_ne!(ctx.world.fields_on & FIELD_DOWN, 0);
        assert!(ctx.picture.lines_tall(LINE_SCROLL_Y).get(0).is_some());
    }

    #[test]
    fn ground_light_leaves_the_old_falling_light_behind_after_moving_up() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_ground_light_start(&mut ctx);
        assert_eq!(ctx.world.ground_light[0], 0xFF);
        assert_eq!(ctx.world.ground_light[112], 0xF0);
        let index = 0;
        crate::world::objects::world_number_pair_set(
            &mut ctx.world.world_objects[index],
            0,
            104,
        );
        world_ground_light_move(&mut ctx, index);
        world_show_lines(&mut ctx);
        // Lines below the new light are not cleared by the original, which
        // only rewrites the 48 bytes from the new line on.
        assert_eq!(
            ctx.picture.lines_tall(LINE_FIXED).get(152),
            Some(2 * WHITE_SHADE)
        );
    }

    #[test]
    fn layer1_heave_half_circle_line_moves_by_256_dots() {
        let mut fixture = Fixture::new();
        let sines = vec![128u8; FINE_TURN as usize];
        let mut table = sines.clone();
        table[512] = 0;
        let tables = WorldTables {
            world_fine_sines: &table,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_layer1_heave_start(&mut ctx);
        world_show_lines(&mut ctx);
        assert_eq!(
            ctx.picture.lines_tall(LINE_SCROLL_Y).get(65),
            Some(-256)
        );
        assert_eq!(
            ctx.picture.lines_tall(LINE_SCROLL_Y).get(57),
            Some(2)
        );
    }

    #[test]
    fn noise_moves_phase_and_hides_when_at_rest() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_noise_start(&mut ctx);
        world_noise_show(&mut ctx);
        world_show_lines(&mut ctx);
        assert_ne!(ctx.world.fields_on & FIELD_ACROSS, 0);
        assert_eq!(ctx.world.world_line_channels[LINE_CHANNEL_1].strength, 1);
        world_noise_move(&mut ctx);
        assert_eq!(ctx.world.world_line_channels[LINE_CHANNEL_1].phase, 32);
        world_noise_rest(&mut ctx);
        world_show_lines(&mut ctx);
        assert_eq!(ctx.world.fields_on & FIELD_ACROSS, 0);
    }

    #[test]
    fn wipe_routine_starts_and_advances_the_window_wipe() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == 0)
            .unwrap_or(0);
        ctx.world.world_objects[index].numbers[0] = 1;
        world_line_wipe_start(&mut ctx, index, 0);
        assert_eq!(
            ctx.world.world_line_channels[LINE_CHANNEL_2].kind,
            WorldLinesKind::Wipe as u8
        );
        let steps = ctx.wipe.steps();
        world_line_wipe_step(&mut ctx);
        assert_ne!(ctx.wipe.steps(), steps);
    }
}
