//! `dactyl_followers.c` and `dactyl_shadows.c`: the two Dactyls that carry
//! the followers, how they keep their places beside the leader's, and their
//! shadows.

use crate::system::game::PARTY;
use crate::world::context::WorldCtx;
use crate::world::geometry::{
    world_cosine, world_direction_between, world_sine, world_way_across, world_way_down,
    world_wrap_x, world_wrap_y, world_whole,
};
use crate::world::objects::{
    world_move_object, world_picture_script, world_put_object, world_spot_of, world_wrap_place,
};
use crate::world::people::{
    world_object_speed_for_48_frames, world_spot_below, world_walker_look,
};
use crate::world::types::*;

const ANY_WAY: u8 = 0xFF;
const PICTURE_FIRST_FLAPPING: u8 = 0x6F;
const PICTURE_SECOND_FLAPPING: u8 = 0x74;
const PICTURE_ON_GROUND: u8 = 0x4E;
const PICTURE_IN_AIR: u8 = 0x1F;
const BELOW: i32 = 24;
const ABOVE: i32 = 24;

fn get_obj(ctx: &WorldCtx<'_, '_>, index: usize) -> WorldObject {
    ctx.world
        .world_objects
        .get(index)
        .copied()
        .unwrap_or_default()
}

fn set_obj(ctx: &mut WorldCtx<'_, '_>, index: usize, object: WorldObject) {
    if let Some(slot) = ctx.world.world_objects.get_mut(index) {
        *slot = object;
    }
}

fn which(object: &WorldObject) -> usize {
    usize::from(object.numbers[NUMBER_WHICH])
}

fn set_picture(ctx: &mut WorldCtx<'_, '_>, index: usize, number: u8) {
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

// ---- dactyl_followers.c ----

fn note_place(ctx: &mut WorldCtx<'_, '_>, wing: &WorldObject) {
    let n = which(wing).saturating_sub(1).min(PARTY - 2);
    if let Some(slot) = ctx.game.travel.wings.get_mut(n) {
        *slot = world_spot_of(wing);
    }
    if let Some(slot) = ctx.world.world_wings_exact.get_mut(n) {
        *slot = WorldExactPlace {
            x: wing.x,
            y: wing.y,
        };
    }
}

fn show_way(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let wing = get_obj(ctx, index);
    if wing.walk.way != wing.walk.old_way {
        let number = ctx
            .tables
            .world_wing_pictures
            .get(which(&wing).saturating_sub(1))
            .and_then(|row| row.get(usize::from(wing.walk.way)))
            .copied()
            .unwrap_or(0);
        set_picture(ctx, index, number);
    }
}

fn show_flapping(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let picture = if which(&get_obj(ctx, index)) == 1 {
        PICTURE_FIRST_FLAPPING
    } else {
        PICTURE_SECOND_FLAPPING
    };
    set_picture(ctx, index, picture);
}

/// `WorldWingDactylHoldSpeed`'s original clamp. It compares only the whole
/// pixel of the speed, uses raw pixel differences, and treats the world as
/// 1024 dots across when wrapping a distance over half of it.
fn hold_speed_down(speed: i32, target: i16, place: i32, half_way: u16) -> i32 {
    let bits = speed as u32;
    let fraction = bits as u16;
    let whole = (bits >> 16) as u16;
    let negative = whole & 0x8000 != 0;
    let pixels = if negative {
        let carry = (u32::from(!fraction) + 1) > 0xFFFF;
        u32::from(!whole).wrapping_add(u32::from(carry)) as u16
    } else {
        whole
    };
    let mut distance = (target as u16).wrapping_sub(world_whole(place) as u16);
    if distance & 0x8000 != 0 {
        distance = distance.wrapping_neg();
    }
    if distance >= half_way {
        distance = distance.wrapping_sub(0x400).wrapping_neg();
    }
    if distance >= pixels {
        return speed;
    }
    let value = i32::from(distance) << 16;
    if negative { -value } else { value }
}

fn target_beside_leader(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const WAY: u8 = 3;
    const TILE: i32 = 8;
    let mut wing = get_obj(ctx, index);
    let facing = usize::from(ctx.game.arrival.facing & WAY);
    let n = which(&wing).saturating_sub(1).min(1);
    let beside = ctx
        .tables
        .world_wing_places
        .get(facing)
        .and_then(|row| row.get(n))
        .copied()
        .unwrap_or_default();
    wing.walk.target_x = (world_wrap_x(i32::from(ctx.game.travel.dactyl.x) + i32::from(beside.x)) / TILE * TILE) as i16;
    wing.walk.target_y = (world_wrap_y(i32::from(ctx.game.travel.dactyl.y) + i32::from(beside.y)) / TILE * TILE) as i16;
    set_obj(ctx, index, wing);
}

fn take_course(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const AS_GOOD_AS_THERE: i32 = 4;
    const WAY: u8 = 3;
    const TWO_DOTS: i32 = WORLD_DOT * 2 / 128;
    let mut wing = get_obj(ctx, index);
    let here = world_spot_of(&wing);
    let target = crate::system::game::Spot {
        x: wing.walk.target_x as u16,
        y: wing.walk.target_y as u16,
    };
    wing.walk.old_way = wing.walk.way;
    if world_way_across(i32::from(here.x), i32::from(target.x)).abs() < AS_GOOD_AS_THERE
        && world_way_down(i32::from(here.y), i32::from(target.y)).abs() < AS_GOOD_AS_THERE
    {
        wing.x_speed = 0;
        wing.y_speed = 0;
        wing.walk.way = ctx.game.arrival.facing & WAY;
        set_obj(ctx, index, wing);
        return;
    }
    let angle = world_direction_between(ctx.tables, here, target);
    wing.x_speed = i32::from(world_cosine(ctx.tables, angle)) * TWO_DOTS;
    wing.y_speed = i32::from(world_sine(ctx.tables, angle)) * TWO_DOTS;
    wing.walk.way = ctx
        .tables
        .world_facing_of_angle
        .get(usize::from(angle))
        .copied()
        .unwrap_or(0);
    set_obj(ctx, index, wing);
}

fn hold_speed(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let mut wing = get_obj(ctx, index);
    wing.x_speed = hold_speed_down(
        wing.x_speed,
        wing.walk.target_x,
        wing.x,
        0x0300,
    );
    wing.y_speed = hold_speed_down(
        wing.y_speed,
        wing.walk.target_y,
        wing.y,
        0x0200,
    );
    set_obj(ctx, index, wing);
}

fn move_and_note(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let mut wing = get_obj(ctx, index);
    world_move_object(&mut wing);
    world_wrap_place(&mut wing);
    note_place(ctx, &wing);
    set_obj(ctx, index, wing);
    world_picture_script(ctx, index);
}

fn wing_flies_on(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    hold_speed(ctx, index);
    move_and_note(ctx, index);
    false
}

fn wing_turns(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.dactyl_status & DACTYLS_COME_DOWN != 0 {
        let mut wing = get_obj(ctx, index);
        wing.y = wing.y.wrapping_sub(i32::from(DACTYL_HEIGHT) * WORLD_DOT);
        world_object_speed_for_48_frames(&mut wing, ctx.game.travel.dactyl);
        wing.frames = 0;
        wing.walk.old_way = wing.walk.way;
        wing.walk.way = WorldWay::Down as u8;
        set_obj(ctx, index, wing);
        show_flapping(ctx, index);
        world_picture_script(ctx, index);
        ctx.world.world_objects[index].state = 5;
        return false;
    }
    target_beside_leader(ctx, index);
    take_course(ctx, index);
    show_way(ctx, index);
    ctx.world.world_objects[index].frames = 0;
    ctx.world.world_objects[index].state = 4;
    wing_flies_on(ctx, index)
}

fn wing_flies(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const COURSE_FRAMES: u16 = 4;
    if get_obj(ctx, index).frames < COURSE_FRAMES {
        wing_flies_on(ctx, index)
    } else {
        wing_turns(ctx, index)
    }
}

fn wing_takes_off(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const ABOVE_OTHERS: u16 = 8;
    if get_obj(ctx, index).frames == ABOVE_OTHERS {
        ctx.world.world_objects[index].depth = DEPTH_IN_AIR;
    }
    if get_obj(ctx, index).frames < DACTYL_RISE_FRAMES {
        move_and_note(ctx, index);
        return false;
    }
    let mut wing = get_obj(ctx, index);
    wing.y = wing.y.wrapping_add(i32::from(DACTYL_HEIGHT) * WORLD_DOT);
    world_wrap_place(&mut wing);
    wing.x_speed = 0;
    wing.y_speed = 0;
    wing.walk.old_way = ANY_WAY;
    set_obj(ctx, index, wing);
    show_way(ctx, index);
    wing_turns(ctx, index)
}

fn wing_stands(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.by != WorldTravelBy::Dactyls as u8 {
        return false;
    }
    let mut wing = get_obj(ctx, index);
    wing.x_speed = if which(&wing) == 1 {
        WORLD_DOT / 2
    } else {
        -WORLD_DOT / 2
    };
    wing.y_speed = -WORLD_DOT;
    wing.frames = 0;
    set_obj(ctx, index, wing);
    show_flapping(ctx, index);
    ctx.world.world_objects[index].state = 2;
    wing_takes_off(ctx, index)
}

fn wing_lands(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if get_obj(ctx, index).frames < DACTYL_SINK_FRAMES {
        move_and_note(ctx, index);
        return false;
    }
    let mut wing = get_obj(ctx, index);
    wing.x_speed = 0;
    wing.y_speed = 0;
    let target_x = i32::from(wing.walk.target_x);
    let target_y = i32::from(wing.walk.target_y);
    world_put_object(&mut wing, target_x, target_y);
    wing.depth = DEPTH_ON_GROUND;
    set_obj(ctx, index, wing);
    world_picture_script(ctx, index);
    ctx.world.world_objects[index].state = 1;
    false
}

fn wing_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let in_air = ctx.game.travel.dactyl_status & DACTYLS_UNDER_WAY != 0;
    let mut wing = get_obj(ctx, index);
    let member = which(&wing);
    world_walker_look(
        &mut wing,
        if in_air { DEPTH_IN_AIR } else { DEPTH_ON_GROUND },
        4 + member as u8,
        0,
    );
    world_put_object(
        &mut wing,
        i32::from(ctx.game.travel.dactyl.x),
        i32::from(ctx.game.travel.dactyl.y),
    );
    wing.walk.way = WorldWay::Down as u8;
    if !in_air {
        wing.state = 1;
        set_obj(ctx, index, wing);
        set_picture(ctx, index, PICTURE_DACTYL_ON_GROUND);
        return false;
    }
    wing.walk.old_way = ANY_WAY;
    set_obj(ctx, index, wing);
    show_way(ctx, index);
    let wing = get_obj(ctx, index);
    note_place(ctx, &wing);
    world_picture_script(ctx, index);
    ctx.world.world_objects[index].state = 3;
    false
}

/// `WorldWingDactylRun`.
pub fn world_wing_dactyl_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        0 => wing_begins(ctx, index),
        1 => wing_stands(ctx, index),
        2 => wing_takes_off(ctx, index),
        3 => wing_turns(ctx, index),
        4 => wing_flies(ctx, index),
        5 => wing_lands(ctx, index),
        _ => false,
    }
}

// ---- dactyl_shadows.c ----

fn place_on_ground(ctx: &WorldCtx<'_, '_>) -> crate::system::game::Spot {
    world_spot_below(ctx.game.travel.dactyl, -ABOVE)
}

fn put_on_ground(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let place = place_on_ground(ctx);
    let mut shadow = get_obj(ctx, index);
    world_put_object(&mut shadow, i32::from(place.x), i32::from(place.y));
    set_obj(ctx, index, shadow);
    set_picture(ctx, index, PICTURE_ON_GROUND);
}

fn go_along(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let wing = get_obj(ctx, index);
    let n = which(&wing).saturating_sub(1).min(PARTY - 2);
    let exact = ctx
        .world
        .world_wings_exact
        .get(n)
        .copied()
        .unwrap_or_default();
    let mut shadow = get_obj(ctx, index);
    shadow.x = exact.x;
    shadow.y = exact.y.wrapping_add(BELOW * WORLD_DOT);
    world_wrap_place(&mut shadow);
    set_obj(ctx, index, shadow);
}

fn shadow_in_air(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.dactyl_status & DACTYLS_COME_DOWN == 0 {
        go_along(ctx, index);
        world_picture_script(ctx, index);
        return false;
    }
    let target = place_on_ground(ctx);
    let mut shadow = get_obj(ctx, index);
    shadow.y = shadow
        .y
        .wrapping_sub((BELOW + ABOVE) * WORLD_DOT);
    world_object_speed_for_48_frames(&mut shadow, target);
    shadow.frames = 0;
    set_obj(ctx, index, shadow);
    set_picture(ctx, index, PICTURE_ON_GROUND);
    world_picture_script(ctx, index);
    ctx.world.world_objects[index].state = 4;
    false
}

fn shadow_rises(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if get_obj(ctx, index).frames < DACTYL_RISE_FRAMES {
        let mut shadow = get_obj(ctx, index);
        world_move_object(&mut shadow);
        world_wrap_place(&mut shadow);
        set_obj(ctx, index, shadow);
        world_picture_script(ctx, index);
        return false;
    }
    let mut shadow = get_obj(ctx, index);
    shadow.x_speed = 0;
    shadow.y_speed = 0;
    set_obj(ctx, index, shadow);
    go_along(ctx, index);
    set_picture(ctx, index, PICTURE_IN_AIR);
    ctx.world.world_objects[index].state = 3;
    shadow_in_air(ctx, index)
}

fn shadow_waits(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.by != WorldTravelBy::Dactyls as u8 {
        return false;
    }
    let mut shadow = get_obj(ctx, index);
    shadow.x_speed = if which(&shadow) == 1 {
        WORLD_DOT / 2
    } else {
        -WORLD_DOT / 2
    };
    shadow.y_speed = -WORLD_DOT / 2;
    shadow.frames = 0;
    set_obj(ctx, index, shadow);
    ctx.world.world_objects[index].state = 2;
    shadow_rises(ctx, index)
}

fn shadow_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut shadow = get_obj(ctx, index);
    world_walker_look(&mut shadow, DEPTH_IN_AIR, 0, 0);
    set_obj(ctx, index, shadow);
    if ctx.game.travel.dactyl_status & DACTYLS_UNDER_WAY != 0 {
        go_along(ctx, index);
        set_picture(ctx, index, PICTURE_IN_AIR);
        ctx.world.world_objects[index].state = 3;
        return false;
    }
    put_on_ground(ctx, index);
    ctx.world.world_objects[index].state = 1;
    shadow_waits(ctx, index)
}

fn shadow_sinks(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if get_obj(ctx, index).frames < DACTYL_SINK_FRAMES {
        let mut shadow = get_obj(ctx, index);
        world_move_object(&mut shadow);
        world_wrap_place(&mut shadow);
        set_obj(ctx, index, shadow);
    } else {
        let mut shadow = get_obj(ctx, index);
        shadow.x_speed = 0;
        shadow.y_speed = 0;
        let target_x = i32::from(shadow.walk.target_x);
        let target_y = i32::from(shadow.walk.target_y);
        world_put_object(&mut shadow, target_x, target_y);
        shadow.state = 1;
        set_obj(ctx, index, shadow);
    }
    world_picture_script(ctx, index);
    false
}

/// `WorldWingShadowRun`.
pub fn world_wing_shadow_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        0 => shadow_begins(ctx, index),
        1 => shadow_waits(ctx, index),
        2 => shadow_rises(ctx, index),
        3 => shadow_in_air(ctx, index),
        4 => shadow_sinks(ctx, index),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::WorldObjectKind;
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
    fn wing_dactyl_begins_on_the_ground_at_the_leaders_craft() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.game.travel.dactyl = crate::system::game::Spot { x: 100, y: 120 };
        ctx.game.travel.dactyl_status = 0;
        let index = slot_of(&ctx, WorldObjectKind::WingDactyl);
        ctx.world.world_objects[index].kind = WorldObjectKind::WingDactyl as u8;
        ctx.world.world_objects[index].numbers[NUMBER_WHICH] = 1;
        assert!(!world_wing_dactyl_run(&mut ctx, index));
        let wing = ctx.world.world_objects[index];
        assert_eq!(wing.state, 1);
        assert_eq!(wing.depth, DEPTH_ON_GROUND);
        assert_eq!(world_spot_of(&wing), crate::system::game::Spot { x: 100, y: 120 });
    }

    #[test]
    fn wing_hold_speed_uses_the_original_1024_dot_map_width() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = slot_of(&ctx, WorldObjectKind::WingDactyl);
        let mut wing = ctx.world.world_objects[index];
        wing.x = 100 * WORLD_DOT;
        wing.walk.target_x = 900;
        wing.x_speed = 300 * WORLD_DOT;
        ctx.world.world_objects[index] = wing;
        hold_speed(&mut ctx, index);
        // 800 dots away wraps as if the map were 1024 across, to +224.
        assert_eq!(ctx.world.world_objects[index].x_speed, 224 * WORLD_DOT);
    }

    #[test]
    fn wing_shadow_waits_above_its_dactyl_on_the_ground() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.game.travel.dactyl = crate::system::game::Spot { x: 40, y: 60 };
        ctx.game.travel.dactyl_status = 0;
        ctx.game.travel.by = WorldTravelBy::Foot as u8;
        let index = slot_of(&ctx, WorldObjectKind::WingShadow);
        ctx.world.world_objects[index].kind = WorldObjectKind::WingShadow as u8;
        ctx.world.world_objects[index].numbers[NUMBER_WHICH] = 1;
        assert!(!world_wing_shadow_run(&mut ctx, index));
        let shadow = ctx.world.world_objects[index];
        assert_eq!(shadow.state, 1);
        assert_eq!(
            world_spot_of(&shadow),
            crate::system::game::Spot { x: 40, y: 36 }
        );
    }
}
