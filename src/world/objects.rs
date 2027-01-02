//! `object_slots.c`, `object_pictures.c` and `sprites.c`: the objects of the
//! world maps, starting and running them, their picture scripts and movement,
//! and the sprites of a frame.

use crate::data::cursor::parse_records;
use crate::data::tables::enums::WorldEngineScript;
use crate::data::tables::world::WorldPictureStep;
use crate::video::lines::Tile;
use crate::video::picture::{Sprite, LAYER_2, SPRITES};
use crate::world::context::WorldCtx;
use crate::world::geometry::world_whole;
use crate::world::types::*;

pub const MOVING_SPRITES: u32 = 512;

const ORDER_IN_FRONT: u8 = 0;
const ORDER_BY_HEIGHT: u8 = 1;
const ORDER_BEHIND: u8 = 2;

/// `WorldClearObjects`.
pub fn world_clear_objects(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.clear_objects();
}

/// `WorldStartObject`.
pub fn world_start_object(ctx: &mut WorldCtx<'_, '_>, kind: crate::data::tables::WorldObjectKind) -> Option<usize> {
    ctx.world.fill_place(WORLD_KEPT_OBJECTS, kind)
}

/// `WorldStartInKeptPlace`.
pub fn world_start_in_kept_place(
    ctx: &mut WorldCtx<'_, '_>,
    kind: crate::data::tables::WorldObjectKind,
) -> Option<usize> {
    ctx.world.fill_place(0, kind)
}

fn give_script(ctx: &mut WorldCtx<'_, '_>, index: Option<usize>, first_step: u16) -> Option<usize> {
    let index = index?;
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.step = first_step;
        object.wait = 0;
        object.command_state = 0;
    }
    Some(index)
}

/// `WorldStartScript`.
pub fn world_start_script(ctx: &mut WorldCtx<'_, '_>, first_step: u16) -> Option<usize> {
    let index = world_start_object(ctx, crate::data::tables::WorldObjectKind::Script);
    give_script(ctx, index, first_step)
}

/// `WorldStartScriptInKeptPlace`.
pub fn world_start_script_in_kept_place(ctx: &mut WorldCtx<'_, '_>, first_step: u16) -> Option<usize> {
    let index = world_start_in_kept_place(ctx, crate::data::tables::WorldObjectKind::Script);
    give_script(ctx, index, first_step)
}

/// `WorldStartEngineScript`.
pub fn world_start_engine_script(ctx: &mut WorldCtx<'_, '_>, script: WorldEngineScript) -> Option<usize> {
    let first_step = ctx
        .tables
        .world_engine_scripts
        .get(script as usize)
        .copied()
        .unwrap_or(0xFFFF);
    world_start_script(ctx, first_step)
}

/// `WorldRunObjects`: gives every object its turn in the order of its place.
pub fn world_run_objects(ctx: &mut WorldCtx<'_, '_>) {
    for index in 0..WORLD_OBJECTS {
        let kind = ctx.world.world_objects[index].kind;
        if kind == crate::data::tables::WorldObjectKind::None as u8 {
            continue;
        }
        ctx.world.world_running = Some(index);
        let over = run_object(ctx, index);
        if over {
            ctx.world.world_objects[index].kind = crate::data::tables::WorldObjectKind::None as u8;
        } else {
            ctx.world.world_objects[index].frames = ctx.world.world_objects[index].frames.wrapping_add(1);
        }
    }
    ctx.world.world_running = None;
}

fn run_object(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let kind = ctx.world.world_objects[index].kind;
    match object_kind_from_u8(kind) {
        Some(crate::data::tables::WorldObjectKind::Script) => crate::world::script::world_run_script(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Music) => crate::world::main_loop::world_music_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Travel) => crate::world::people::world_travel_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::PlaceWatch) => crate::world::people::world_place_watch_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::PlaceName) => crate::world::main_loop::world_place_name_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Leader) => crate::world::people::world_leader_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Follower) => crate::world::people::world_follower_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Epoch) => crate::world::epoch::world_epoch_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::EpochShadow) => crate::world::epoch::world_epoch_shadow_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::AirPlaceWatch) => crate::world::epoch::world_epoch_place_watch(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Dactyl) => crate::world::epoch::world_dactyl_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::DactylShadow) => crate::world::epoch::world_dactyl_shadow_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::WingDactyl) => crate::world::dactyl::world_wing_dactyl_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::WingShadow) => crate::world::dactyl::world_wing_shadow_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3Drift) => crate::world::effects::world_layer3_drift(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3WaveDrift) => crate::world::effects::world_layer3_wave_drift(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3Wave) => crate::world::effects::world_layer3_wave(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3Slide) => crate::world::effects::world_layer3_slide(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3Interlace) => crate::world::effects::world_layer3_interlace(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer3SlideFast) => crate::world::effects::world_layer3_slide_fast(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Layer1Creep) => crate::world::effects::world_layer1_creep(ctx, index),
        Some(crate::data::tables::WorldObjectKind::FadeOut) => crate::world::effects::world_fade_out_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::FadeIn) => crate::world::effects::world_fade_in_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::IntoBlocks) => crate::world::effects::world_into_blocks_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::FromBlocks) => crate::world::effects::world_from_blocks_run(ctx, index),
        Some(crate::data::tables::WorldObjectKind::EraTurn) => crate::world::epoch::world_era_turn_object(ctx, index),
        Some(crate::data::tables::WorldObjectKind::EraParty) => crate::world::epoch::world_era_party_mark(ctx, index),
        Some(crate::data::tables::WorldObjectKind::EraCraft) => crate::world::epoch::world_era_craft_mark(ctx, index),
        Some(crate::data::tables::WorldObjectKind::EraName) => crate::world::epoch::world_era_name_mark(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Needle) => crate::world::epoch::world_epoch_needle(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Ripple) => crate::world::epoch::world_epoch_ripple(ctx, index),
        Some(crate::data::tables::WorldObjectKind::Sign) => crate::world::epoch::world_epoch_sign(ctx, index),
        _ => true,
    }
}

/// `WorldSetPicture`.
pub fn world_set_picture(ctx: &mut WorldCtx<'_, '_>, index: usize, number: u8) {
    let step = ctx
        .tables
        .world_picture_scripts
        .get(usize::from(number))
        .copied()
        .unwrap_or(0);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.picture_step = step;
        object.picture_left = 0;
    }
}

fn step_is_over(object: &mut WorldObject, step: &WorldPictureStep) -> bool {
    if object.picture_left == 0 {
        object.picture_left = step.x as u8;
        return false;
    }
    object.picture_left = object.picture_left.saturating_sub(1);
    object.picture_left == 0
}

/// `WorldPictureScript`: a frame of an object's picture script.
pub fn world_picture_script(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    loop {
        let step_index = match ctx.world.world_objects.get(index) {
            Some(object) => usize::from(object.picture_step),
            None => return,
        };
        let Some(step) = ctx.tables.world_picture_steps.get(step_index).copied() else {
            return;
        };
        match step.command {
            1 => {
                // PICTURE_SHOW
                let stopped = ctx.world.world_objects[index].stopped;
                if stopped || !step_is_over(&mut ctx.world.world_objects[index], &step) {
                    world_show_picture(ctx, index, step.to);
                    return;
                }
            }
            2 => {
                // PICTURE_NOTHING
                if !step_is_over(&mut ctx.world.world_objects[index], &step) {
                    return;
                }
            }
            3 => {
                // PICTURE_GO_TO
                ctx.world.world_objects[index].picture_step = step.to;
                continue;
            }
            4 => {
                // PICTURE_ADD
                let value = crate::world::script::world_value_get(ctx, index, step.to as u8);
                crate::world::script::world_value_set(ctx, index, step.to as u8, value + i32::from(step.x as i16));
            }
            5 => {
                // PICTURE_CLEAR
                crate::world::script::world_value_set(ctx, index, step.to as u8, 0);
            }
            6 => {
                // PICTURE_PUT_TILES
                let blocks = ctx.tables.world_sprite_blocks;
                if let Some(bytes) = crate::world::map::block_bytes(blocks, BLOCK_MOVING_SPRITES)
                    && let Ok(tiles) = parse_records::<Tile>(bytes)
                {
                    let first = usize::from(step.to);
                    let count = usize::from(step.count);
                    if let Some(slice) = tiles.get(first..first.saturating_add(count)) {
                        let set = ctx.world.world_sprite_tiles;
                        ctx.resources.tiles_write(set, u32::from(step.x), slice);
                    }
                }
            }
            _ => return,
        }
        let step_now = ctx.world.world_objects[index].picture_step;
        ctx.world.world_objects[index].picture_step = step_now.wrapping_add(1);
    }
}

/// `WorldMoveObject`.
pub fn world_move_object(object: &mut WorldObject) {
    object.x = object.x.wrapping_add(object.x_speed);
    object.y = object.y.wrapping_add(object.y_speed);
}

/// `WorldWrapPlace`.
pub fn world_wrap_place(object: &mut WorldObject) {
    let frac_x = object.x & (WORLD_DOT - 1);
    let frac_y = object.y & (WORLD_DOT - 1);
    object.x = crate::world::geometry::world_wrap_x(world_whole(object.x)) * WORLD_DOT + frac_x;
    object.y = crate::world::geometry::world_wrap_y(world_whole(object.y)) * WORLD_DOT + frac_y;
}

/// `world_put_object`.
pub fn world_put_object(object: &mut WorldObject, x: i32, y: i32) {
    object.x = x.wrapping_mul(WORLD_DOT);
    object.y = y.wrapping_mul(WORLD_DOT);
}

/// `world_spot_of`.
#[must_use]
pub fn world_spot_of(object: &WorldObject) -> crate::system::game::Spot {
    crate::system::game::Spot {
        x: world_whole(object.x) as u16,
        y: world_whole(object.y) as u16,
    }
}

/// `world_number_pair`.
#[must_use]
pub fn world_number_pair(object: &WorldObject, n: usize) -> i16 {
    let low = object.numbers.get(n).copied().unwrap_or(0);
    let high = object.numbers.get(n + 1).copied().unwrap_or(0);
    i16::from_le_bytes([low, high])
}

/// `world_number_pair_set`.
pub fn world_number_pair_set(object: &mut WorldObject, n: usize, value: i32) {
    if let Some(slot) = object.numbers.get_mut(n) {
        *slot = value as u8;
    }
    if let Some(slot) = object.numbers.get_mut(n + 1) {
        *slot = (value >> 8) as u8;
    }
}

// ---- sprites.c ----

/// `WorldClearSprites`.
pub fn world_clear_sprites(ctx: &mut WorldCtx<'_, '_>) {
    for sprite in &mut ctx.picture.sprites {
        sprite.shown = false;
    }
    ctx.picture.side_sprites.clear();
    ctx.world.sprites_used = 0;
    ctx.world.shown_count = 0;
}

/// `WorldShowPictureParts`.
pub fn world_show_picture_parts(ctx: &mut WorldCtx<'_, '_>, index: usize, number: u16, parts: u32) {
    let Some(object) = ctx.world.world_objects.get(index).copied() else {
        return;
    };
    let mut x = world_whole(object.x);
    let mut y = world_whole(object.y);
    let mut x_part = (object.x >> 8) & 0xFF;
    let mut y_part = (object.y >> 8) & 0xFF;
    if object.on_map {
        x = crate::world::map::world_on_screen_x(ctx, x);
        y = crate::world::map::world_on_screen_y(ctx, y);
        x_part -= i32::from(ctx.picture.layer[LAYER_2].scroll_x_part);
        y_part -= i32::from(ctx.picture.layer[LAYER_2].scroll_y_part);
        if x_part < 0 {
            x -= 1;
        }
        if y_part < 0 {
            y -= 1;
        }
    }
    let Some(slot) = ctx.world.shown.get_mut(ctx.world.shown_count) else {
        return;
    };
    *slot = ShownPicture {
        order: if object.in_front {
            ORDER_IN_FRONT
        } else if object.unsorted {
            ORDER_BEHIND
        } else {
            ORDER_BY_HEIGHT
        },
        // The original sorts the figures by the raw whole-pixel y of their
        // object, including across the map's upper edge.
        height: i32::from(world_whole(object.y) as u16),
        x: x as i16,
        y: y as i16,
        x_part: x_part as u8,
        y_part: y_part as u8,
        on_map: object.on_map,
        large: object.large,
        palette: object.palette,
        depth: object.depth,
        tile: object.tile,
        picture: number,
        parts: parts.min(u16::MAX as u32) as u16,
    };
    ctx.world.shown_count += 1;
}

/// `WorldShowPicture`.
pub fn world_show_picture(ctx: &mut WorldCtx<'_, '_>, index: usize, number: u16) {
    let count = ctx
        .tables
        .world_pictures
        .get(usize::from(number))
        .map_or(0, |picture| u32::from(picture.count));
    world_show_picture_parts(ctx, index, number, count);
}

/// Whether `new` goes before `existing` in the original's linked list.
/// Normal figures skip those in front and are placed by height; the original
/// compares against unsorted figures too, which lets a lower figure be placed
/// behind a shadow when its y is not above the shadow's.
fn goes_before(new: &ShownPicture, existing: &ShownPicture) -> bool {
    match new.order {
        ORDER_IN_FRONT => existing.order != ORDER_IN_FRONT,
        ORDER_BY_HEIGHT => existing.order != ORDER_IN_FRONT && new.height > existing.height,
        _ => false,
    }
}

fn sort_shown(ctx: &mut WorldCtx<'_, '_>) {
    let count = ctx.world.shown_count.min(ctx.world.shown.len());
    for n in 1..count {
        let moved = ctx.world.shown[n];
        if moved.order == ORDER_BEHIND {
            continue;
        }
        let mut to = n;
        for (place, existing) in ctx.world.shown[..n].iter().enumerate() {
            if goes_before(&moved, existing) {
                to = place;
                break;
            }
        }
        for place in (to..n).rev() {
            ctx.world.shown[place + 1] = ctx.world.shown[place];
        }
        ctx.world.shown[to] = moved;
    }
}

fn add_sprite(ctx: &mut WorldCtx<'_, '_>, sprite: Sprite) {
    let used = ctx.world.sprites_used;
    let max = SPRITES + 4 * SPRITES;
    if used >= max {
        return;
    }
    if used < SPRITES {
        if let Some(slot) = ctx.picture.sprites.get_mut(used) {
            *slot = sprite;
        }
    } else {
        let index = used - SPRITES;
        if ctx.picture.side_sprites.len() <= index {
            ctx.picture
                .side_sprites
                .resize(index + 1, Sprite::default());
        }
        if let Some(slot) = ctx.picture.side_sprites.get_mut(index) {
            *slot = sprite;
        }
    }
    ctx.world.sprites_used = used + 1;
}

fn lay_out(ctx: &mut WorldCtx<'_, '_>, of: &ShownPicture, x: i32, y: i32) {
    const KEPT_BEFORE: i32 = 15;
    let first = ctx
        .tables
        .world_pictures
        .get(usize::from(of.picture))
        .map_or(0, |picture| usize::from(picture.first));
    let first_col = ctx.picture.first_column(ctx.view);
    let last_col = ctx.picture.last_column(ctx.view);
    let first_line = ctx.picture.first_line(ctx.view);
    let last_line = ctx.picture.last_line(ctx.view);
    for n in 0..usize::from(of.parts) {
        let Some(part) = ctx.tables.world_parts.get(first.saturating_add(n)) else {
            break;
        };
        let left = x + i32::from(part.x);
        let top = y + i32::from(part.y);
        // The original keeps a fixed 15 dots before the edge for both 16- and
        // 32-dot sprites; a large sprite is therefore culled too early.
        if left < first_col - KEPT_BEFORE
            || left > last_col
            || top < first_line - KEPT_BEFORE
            || top > last_line
        {
            continue;
        }
        let tile = ((u32::from(part.tile) + u32::from(of.tile)) % MOVING_SPRITES) as u16;
        add_sprite(
            ctx,
            Sprite {
                x: left as i16,
                y: top as i16,
                tile,
                palette: of.palette,
                priority: of.depth,
                hflip: part.hflip,
                vflip: part.vflip,
                large: of.large,
                shown: true,
                wide: 0,
                high: 0,
                set: 0,
                x_part: of.x_part,
                y_part: of.y_part,
            },
        );
    }
}

fn beside_stick(ctx: &WorldCtx<'_, '_>, of: &ShownPicture) -> i32 {
    const LEFT_END: i32 = 64;
    const LOWER_END: i32 = 160;
    if !ctx.touch_shows || ctx.world.world_shown != WorldShown::World {
        return 0;
    }
    let x = i32::from(of.x);
    let y = i32::from(of.y);
    if x >= LEFT_END || y < LOWER_END {
        return 0;
    }
    let first = ctx
        .tables
        .world_pictures
        .get(usize::from(of.picture))
        .map_or(0, |picture| usize::from(picture.first));
    let mut left = x;
    for n in 0..usize::from(of.parts) {
        if let Some(part) = ctx.tables.world_parts.get(first.saturating_add(n)) {
            left = left.min(x + i32::from(part.x));
        }
    }
    let from = 0;
    if from > left { from - left } else { 0 }
}

/// `WorldLayOutSprites`.
pub fn world_lay_out_sprites(ctx: &mut WorldCtx<'_, '_>) {
    const REACH: i32 = 160;
    sort_shown(ctx);
    let count = ctx.world.shown_count.min(ctx.world.shown.len());
    for n in 0..count {
        let of = ctx.world.shown[n];
        let mut x = i32::from(of.x);
        let y = i32::from(of.y);
        let first_col = ctx.picture.first_column(ctx.view);
        if !of.on_map {
            let beside = beside_stick(ctx, &of);
            lay_out(ctx, &of, x + beside, y);
            continue;
        }
        let first_line = ctx.picture.first_line(ctx.view);
        while x - WORLD_WIDTH > first_col - REACH {
            x -= WORLD_WIDTH;
        }
        let mut down = y;
        while down - WORLD_HEIGHT > first_line - REACH {
            down -= WORLD_HEIGHT;
        }
        let last_line = ctx.picture.last_line(ctx.view);
        let last_col = ctx.picture.last_column(ctx.view);
        while down < last_line + REACH {
            let mut across = x;
            while across < last_col + REACH {
                lay_out(ctx, &of, across, down);
                across += WORLD_WIDTH;
            }
            down += WORLD_HEIGHT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::WorldObjectKind;
    use crate::data::tables::world::WorldPicture;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn engine_scripts_picture_and_numbers_are_set_on_the_object() {
        let mut fixture = Fixture::new();
        let engine = [42u16];
        let pictures = [0u16, 7, 9];
        let steps = [WorldPictureStep {
            command: 0,
            count: 0,
            to: 0,
            x: 1,
        }];
        let tables = WorldTables {
            world_engine_scripts: &engine,
            world_picture_scripts: &pictures,
            world_picture_steps: &steps,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = world_start_engine_script(&mut ctx, WorldEngineScript::FadeOut).expect("slot");
        assert_eq!(ctx.world.world_objects[index].kind, WorldObjectKind::Script as u8);
        assert_eq!(ctx.world.world_objects[index].step, 42);
        world_set_picture(&mut ctx, index, 2);
        assert_eq!(ctx.world.world_objects[index].picture_step, 9);
        world_number_pair_set(&mut ctx.world.world_objects[index], 2, 0x1234);
        assert_eq!(world_number_pair(&ctx.world.world_objects[index], 2), 0x1234);
        world_put_object(&mut ctx.world.world_objects[index], 20, 30);
        let mut object = ctx.world.world_objects[index];
        object.x_speed = -WORLD_DOT;
        world_move_object(&mut object);
        world_wrap_place(&mut object);
        assert_eq!(world_whole(object.x), 20 - 1);
        assert_eq!(world_whole(object.y), 30);
        assert_eq!(world_spot_of(&object).x, 20 - 1);
    }

    #[test]
    fn run_objects_increments_and_clears_and_shows_pictures() {
        let mut fixture = Fixture::new();
        let pictures = [0u16];
        let parts = [crate::data::tables::world::WorldPart::default()];
        let step = WorldPictureStep {
            command: 1,
            count: 1,
            to: 0,
            x: 1,
        };
        let tables = WorldTables {
            world_picture_scripts: &pictures,
            world_picture_steps: std::slice::from_ref(&step),
            world_pictures: &[WorldPicture { first: 0, count: 1 }],
            world_parts: &parts,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        ctx.world.world_objects[index].kind = WorldObjectKind::Layer3Drift as u8;
        world_run_objects(&mut ctx);
        assert_eq!(ctx.world.world_objects[index].frames, 1);
        assert_eq!(ctx.world.world_objects[index].kind, WorldObjectKind::Layer3Drift as u8);

        let index = 1;
        ctx.world.world_objects[index].kind = WorldObjectKind::Script as u8;
        ctx.world.world_objects[index].picture_step = 0;
        world_show_picture_parts(&mut ctx, index, 0, 1);
        assert_eq!(ctx.world.shown_count, 1);
        assert_eq!(ctx.world.shown[0].picture, 0);
        assert_eq!(ctx.world.shown[0].parts, 1);
        world_set_picture(&mut ctx, index, 0);
        world_picture_script(&mut ctx, index);
        assert_eq!(ctx.world.shown_count, 2);
        assert_eq!(ctx.world.shown[1].parts, 1);
        assert_eq!(ctx.world.shown[0].tile, 0);
    }

    fn plain_shown(order: u8, height: i32, picture: u16) -> ShownPicture {
        ShownPicture {
            order,
            height,
            picture,
            ..ShownPicture::default()
        }
    }

    #[test]
    fn sprites_sort_by_raw_object_y_and_normal_figures_can_lie_behind_shadows() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.world.shown[0] = plain_shown(ORDER_BEHIND, 100, 1);
        ctx.world.shown[1] = plain_shown(ORDER_BY_HEIGHT, 50, 2);
        ctx.world.shown[2] = plain_shown(ORDER_BY_HEIGHT, 1023, 3);
        ctx.world.shown[3] = plain_shown(ORDER_BY_HEIGHT, 0, 4);
        ctx.world.shown_count = 4;
        sort_shown(&mut ctx);
        assert_eq!(ctx.world.shown[0].picture, 3);
        assert_eq!(ctx.world.shown[1].picture, 1);
        assert_eq!(ctx.world.shown[2].picture, 2);
        assert_eq!(ctx.world.shown[3].picture, 4);
        // Raw y is what the original orders by, not the on-screen wrapped y.
        let mut fixture2 = Fixture::new();
        let mut ctx2 = fixture2.ctx(&tables);
        ctx2.world.shown[0] = plain_shown(ORDER_BY_HEIGHT, 5, 10);
        ctx2.world.shown[1] = plain_shown(ORDER_BY_HEIGHT, 1023, 11);
        ctx2.world.shown_count = 2;
        sort_shown(&mut ctx2);
        assert_eq!(ctx2.world.shown[0].picture, 11);
        assert_eq!(ctx2.world.shown[1].picture, 10);
    }

    #[test]
    fn large_world_sprites_keep_the_original_fixed_left_and_top_margin() {
        let mut fixture = Fixture::new();
        let parts = [crate::data::tables::world::WorldPart {
            x: -16,
            y: 0,
            ..crate::data::tables::world::WorldPart::default()
        }];
        let tables = WorldTables {
            world_parts: &parts,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        let mut object = ctx.world.world_objects[index];
        world_put_object(&mut object, 0, 10);
        object.on_map = false;
        object.large = true;
        ctx.world.world_objects[index] = object;
        world_show_picture_parts(&mut ctx, index, 0, 1);
        world_lay_out_sprites(&mut ctx);
        // The original hides even a 32-dot sprite once its left edge is 16
        // dots before the screen, leaving half of it still visible.
        assert!(!ctx.picture.sprites.iter().any(|sprite| sprite.shown));
    }
}
