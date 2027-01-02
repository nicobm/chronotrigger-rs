//! The Epoch, the leader's Dactyl, the dial of time, the era's map and its
//! marks: `epoch_travel.c`, `epoch_flight.c`, `epoch_shadow.c`,
//! `epoch_dial.c`, `epoch_dial_graphics.c`, `epoch_needle.c`,
//! `epoch_ripple.c`, `epoch_signs.c`, `era_map.c`, `era_map_objects.c` and
//! `dactyl_leader.c`.

use crate::data::tables::enums::{WorldEngineScript, WorldObjectKind};
use crate::data::tables::world::{
    DialCorner, EraMapSize, ERAS, ERA_MAP_TURN_STEPS, PICTURE_ERA_CRAFT, PICTURE_ERA_PARTY,
};
use crate::input::pads::{
    BUTTON_A, BUTTON_B, BUTTON_DOWN, BUTTON_L, BUTTON_LEFT, BUTTON_R, BUTTON_RIGHT, BUTTON_SELECT,
    BUTTON_UP, BUTTON_X, BUTTON_Y,
};
use crate::sound::{
    sound_request, SOUND_EFFECT, SOUND_FULL, SOUND_MIDDLE, SOUND_SONG, SOUND_TEMPO,
};
use crate::system::flow::{flow_done, flow_wait, flow_wait_frames, Flow, FlowChain};
use crate::system::game::story_byte::{EPOCH_ARRIVAL, EPOCH_SCENE, PROGRESS};
use crate::system::game::{Arrival, Spot};
use crate::video::lines::{ColourRegion, LINE_FIXED, LINES_FIRST, LINES_LAST};
use crate::video::picture::{
    GroundEdge, WindowEdge, GROUND_ENDS, GROUND_REPEATS, LAYER_BACKDROP, SCREEN_WIDTH, SHOW_1,
    SHOW_2, SHOW_3, SHOW_BACKDROP, SHOW_SPRITES,
};
use crate::world::context::WorldCtx;
use crate::world::geometry::{world_things_touch, world_whole};
use crate::world::objects::{
    world_move_object, world_picture_script, world_put_object, world_set_picture as set_picture,
    world_spot_of, world_start_engine_script, world_start_object, world_wrap_place,
};
use crate::world::people::{
    world_at_target, world_craft_look, world_ground_below, world_ground_round,
    world_object_speed_for_48_frames, world_spot_below, world_target_next_tile, world_walker_look,
};
use crate::world::types::*;

const ON_GROUND_WITH_WINGS: u8 = 0x18;
const TAKING_OFF: u8 = 0x19;
const LANDING: u8 = 0x1A;
const RISE_FRAMES: u16 = 48;
const SINK_FRAMES: u16 = 49;
const HEIGHT: i32 = 24;
const WAY_BITS: u8 = 3;

const SONG_OF_EPOCH: u8 = 0x13;
const NO_WAY: u8 = 0xFF;
const WORLD_OF_DACTYLS: u16 = 0x1F3;
const WORLD_WITH_OTHERS: u16 = 0x1F3;
const WORLD_WITH_ONE_LAYER: u16 = 0x1F5;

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

fn first_line(ctx: &WorldCtx<'_, '_>) -> i32 {
    ctx.picture.first_line(ctx.view)
}

fn last_line(ctx: &WorldCtx<'_, '_>) -> i32 {
    ctx.picture.last_line(ctx.view)
}

fn edge_index(row: i32) -> Option<usize> {
    let index = row.checked_sub(LINES_FIRST)?;
    usize::try_from(index).ok()
}

// ---- epoch_travel.c ----

fn can_fly(ctx: &WorldCtx<'_, '_>) -> bool {
    ctx.game.travel.epoch_status & EPOCH_CAN_FLY != 0
}

/// `WorldEpochNotePlace`.
pub fn world_epoch_note_place(ctx: &mut WorldCtx<'_, '_>, epoch: &WorldObject) {
    ctx.game.travel.epoch = world_spot_of(epoch);
    ctx.world.world_epoch_part = Spot {
        x: epoch.x as u16,
        y: epoch.y as u16,
    };
}

/// `WorldEpochStill`.
pub fn world_epoch_still(epoch: &mut WorldObject) {
    epoch.x_speed = 0;
    epoch.y_speed = 0;
    epoch.frames = 0;
}

fn stands_again(ctx: &mut WorldCtx<'_, '_>, index: usize, state: EpochState) {
    ctx.game.travel.epoch_status &= !EPOCH_UNDER_WAY;
    set_picture(ctx, index, PICTURE_EPOCH_ON_GROUND_PLAIN);
    let mut epoch = get_obj(ctx, index);
    epoch.state = state as u8;
    world_epoch_still(&mut epoch);
    set_obj(ctx, index, epoch);
}

struct EpochLeadsTo {
    chosen: u16,
    place: u16,
    x: u8,
    y: u8,
    story_bits: u8,
}

const WITH_WINGS: [EpochLeadsTo; 2] = [
    EpochLeadsTo {
        chosen: 0x1D9,
        place: 0x1D9,
        x: 7,
        y: 8,
        story_bits: 0,
    },
    EpochLeadsTo {
        chosen: 0x1F7,
        place: 0x1B0,
        x: 7,
        y: 24,
        story_bits: 0,
    },
];

const WITHOUT_WINGS: [EpochLeadsTo; 3] = [
    EpochLeadsTo {
        chosen: 0x1D9,
        place: 0x1D9,
        x: 7,
        y: 8,
        story_bits: 0,
    },
    EpochLeadsTo {
        chosen: 0x1F7,
        place: 0x1D8,
        x: 7,
        y: 8,
        story_bits: 0,
    },
    EpochLeadsTo {
        chosen: 0x1F2,
        place: 0x0F3,
        x: 8,
        y: 12,
        story_bits: 1,
    },
];

fn sets_out(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let places: &[EpochLeadsTo] = if can_fly(ctx) {
        &WITH_WINGS
    } else {
        &WITHOUT_WINGS
    };
    let mut epoch = get_obj(ctx, index);
    epoch.state = EpochState::Comes as u8;
    epoch.step = ctx
        .tables
        .world_engine_scripts
        .get(WorldEngineScript::EpochLeaves as usize)
        .copied()
        .unwrap_or(0xFFFF);
    epoch.wait = 0;
    epoch.command_state = 0;
    set_obj(ctx, index, epoch);
    for place in places {
        if place.chosen == ctx.game.travel.chosen_time {
            ctx.game.travel.chosen_time = place.place;
            ctx.game.arrival = Arrival {
                place: ctx.game.arrival.place,
                x: place.x,
                y: place.y,
                facing: WorldWay::Down as u8,
            };
            if let Some(slot) = ctx.game.story.get_mut(EPOCH_SCENE) {
                *slot = 0;
            }
            if let Some(slot) = ctx.game.story.get_mut(EPOCH_ARRIVAL) {
                *slot |= place.story_bits;
            }
            return;
        }
    }
    let epoch = get_obj(ctx, index);
    ctx.game.arrival.x = (world_whole(epoch.x) / 8) as u8;
    ctx.game.arrival.y = (world_whole(epoch.y) / 8) as u8;
    ctx.game.arrival.facing = epoch.walk.way;
}

/// `WorldEpochLeaveInTime`.
pub fn world_epoch_leave_in_time(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.chosen_time == STAY_IN_THIS_TIME {
        ctx.game.travel.epoch_status &= !EPOCH_IN_TIME;
        if can_fly(ctx) {
            ctx.world.world_objects[index].state = EpochState::Hovers as u8;
        } else {
            stands_again(ctx, index, EpochState::WaitsExit);
        }
    } else if ctx.game.travel.chosen_time != NO_TIME_CHOSEN {
        sets_out(ctx, index);
    }
    let epoch = get_obj(ctx, index);
    world_epoch_note_place(ctx, &epoch);
    ctx.world.world_map.frames_still = 0;
    world_picture_script(ctx, index);
    false
}

/// `WorldEpochFollowScript`.
pub fn world_epoch_follow_script(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if crate::world::script::world_run_script(ctx, index) {
        ctx.game.travel.epoch_status &= !EPOCH_IN_TIME;
        if can_fly(ctx) {
            ctx.world.world_objects[index].state = EpochState::Hovers as u8;
        } else {
            stands_again(ctx, index, EpochState::Begins);
        }
        world_picture_script(ctx, index);
    }
    let epoch = get_obj(ctx, index);
    world_epoch_note_place(ctx, &epoch);
    ctx.world.world_map.frames_still = 0;
    false
}

/// `WorldEpochWaitExit`.
pub fn world_epoch_wait_exit(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.by == WorldTravelBy::GettingOff as u8 {
        ctx.world.world_objects[index].state = EpochState::Begins as u8;
    }
    world_picture_script(ctx, index);
    false
}

/// `WorldEpochShowPicture`.
pub fn world_epoch_show_picture(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let epoch = get_obj(ctx, index);
    let fly = usize::from(can_fly(ctx));
    let way = usize::from(epoch.walk.way % 4);
    let picture = ctx
        .tables
        .world_epoch_pictures
        .get(fly)
        .and_then(|row| row.get(way))
        .copied()
        .unwrap_or(PICTURE_EPOCH_ON_GROUND_PLAIN);
    set_picture(ctx, index, picture);
}

/// `WorldEpochShowWay`.
pub fn world_epoch_show_way(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    world_epoch_show_picture(ctx, index);
}

/// `WorldEpochLeapAhead`.
pub fn world_epoch_leap_ahead(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const LEAP: i32 = 512;
    let mut object = get_obj(ctx, index);
    let leap = if object.x_speed < 0 { -LEAP } else { LEAP } * WORLD_DOT;
    object.x = object.x.wrapping_add(leap);
    world_wrap_place(&mut object);
    set_obj(ctx, index, object);
}

/// `WorldEpochIsHere`.
#[must_use]
pub fn world_epoch_is_here(ctx: &WorldCtx<'_, '_>, place: Spot, box_: &WorldBox) -> bool {
    let travel = &ctx.game.travel;
    travel.epoch_status & EPOCH_THERE != 0
        && ctx.world.is_world(travel.world_of_epoch)
        && world_things_touch(place, box_, travel.epoch, &WORLD_CRAFT_BOX)
}

/// `WorldDactylsAreHere`.
#[must_use]
pub fn world_dactyls_are_here(ctx: &WorldCtx<'_, '_>, place: Spot, box_: &WorldBox) -> bool {
    let travel = &ctx.game.travel;
    travel.dactyl_status & DACTYLS_THERE != 0
        && ctx.world.is_world(WORLD_OF_DACTYLS)
        && world_things_touch(place, box_, travel.dactyl, &WORLD_CRAFT_BOX)
}

/// `WorldEpochCanLand`.
#[must_use]
pub fn world_epoch_can_land(ctx: &WorldCtx<'_, '_>) -> bool {
    let place = ctx.game.travel.epoch;
    let ground = world_ground_round(ctx, i32::from(place.x), i32::from(place.y)).any()
        | world_ground_below(ctx, i32::from(place.x), i32::from(place.y)).any();
    ground & GROUND_NO_LANDING == 0
        && !world_dactyls_are_here(ctx, place, &WORLD_CRAFT_BOX)
        && !crate::world::script::world_epoch_may_not_land(ctx, place)
}

/// `WorldDactylsCanLand`.
#[must_use]
pub fn world_dactyls_can_land(ctx: &WorldCtx<'_, '_>) -> bool {
    let place = ctx.game.travel.dactyl;
    world_ground_round(ctx, i32::from(place.x), i32::from(place.y)).any() & GROUND_NO_LANDING == 0
        && !world_epoch_is_here(ctx, place, &WORLD_CRAFT_BOX)
        && !crate::world::script::world_epoch_may_not_land(ctx, place)
}

/// `WorldEpochMusic`.
pub fn world_epoch_music(ctx: &mut WorldCtx<'_, '_>) {
    if !crate::world::main_loop::world_order_sound(
        ctx,
        SOUND_SONG,
        SONG_OF_EPOCH,
        SOUND_FULL,
        SOUND_MIDDLE,
        0,
    ) {
        ctx.game.travel.song = SONG_OF_EPOCH;
    }
}

// ---- epoch_flight.c ----

fn party_looks_along(ctx: &mut WorldCtx<'_, '_>, epoch: &WorldObject) {
    ctx.game.arrival.facing = (ctx.game.arrival.facing & !WAY_BITS) | epoch.walk.way;
}

fn rise(epoch: &mut WorldObject, speed: i32) {
    epoch.x_speed = 0;
    epoch.y_speed = speed;
    epoch.frames = 0;
}

fn go_up_or_down(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let mut epoch = get_obj(ctx, index);
    world_move_object(&mut epoch);
    world_wrap_place(&mut epoch);
    set_obj(ctx, index, epoch);
    world_picture_script(ctx, index);
}

fn epoch_begin(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let place = ctx.game.travel.epoch;
    let mut epoch = get_obj(ctx, index);
    world_put_object(&mut epoch, i32::from(place.x), i32::from(place.y));
    ctx.world.world_epoch_part = Spot { x: 0, y: 0 };
    if ctx.game.travel.epoch_status & EPOCH_UNDER_WAY == 0 {
        epoch.state = EpochState::Stands as u8;
        world_craft_look(&mut epoch, true, DEPTH_ON_GROUND);
        epoch.walk.way = WorldWay::Down as u8;
        epoch.walk.old_way = WorldWay::Down as u8;
        ctx.world.world_map.epoch_is_up = false;
        set_obj(ctx, index, epoch);
        let picture = if can_fly(ctx) {
            ON_GROUND_WITH_WINGS
        } else {
            PICTURE_EPOCH_ON_GROUND_PLAIN
        };
        set_picture(ctx, index, picture);
        world_picture_script(ctx, index);
        return;
    }
    world_craft_look(&mut epoch, true, DEPTH_IN_AIR);
    epoch.walk.way = ctx.game.arrival.facing & WAY_BITS;
    epoch.walk.old_way = epoch.walk.way;
    set_obj(ctx, index, epoch);
    ctx.world.world_map.epoch_is_up = true;
    ctx.game.travel.epoch_status &= !(EPOCH_PLACE_BELOW | EPOCH_VISIT_ASKED);
    if ctx.game.travel.epoch_status & EPOCH_IN_TIME == 0 {
        ctx.world.world_objects[index].state = EpochState::Hovers as u8;
        world_epoch_show_picture(ctx, index);
        world_picture_script(ctx, index);
        return;
    }
    let _ = crate::world::main_loop::world_order_sound(ctx, SOUND_TEMPO, 0, 0, 0, 0);
    let mut epoch = get_obj(ctx, index);
    epoch.state = EpochState::Comes as u8;
    epoch.step = ctx
        .tables
        .world_engine_scripts
        .get(WorldEngineScript::EpochArrives as usize)
        .copied()
        .unwrap_or(0xFFFF);
    epoch.wait = 0;
    epoch.command_state = 0;
    set_obj(ctx, index, epoch);
}

fn ask_time(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    ctx.game.travel.epoch_status |= EPOCH_IN_TIME;
    ctx.game.travel.chosen_time = NO_TIME_CHOSEN;
    ctx.world.world_map.main_state = WorldMainState::OpensDial;
    ctx.world.world_objects[index].state = EpochState::GoesInTime as u8;
}

fn fly(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let mut epoch = get_obj(ctx, index);
    let across = world_whole(epoch.x_speed);
    let down = world_whole(epoch.y_speed);
    world_move_object(&mut epoch);
    world_wrap_place(&mut epoch);
    set_obj(ctx, index, epoch);
    crate::world::map::world_scroll_both(ctx, across, down);
    ctx.world.world_map.moved_x = across as i16;
    ctx.world.world_map.moved_y = down as i16;
    world_picture_script(ctx, index);
    let epoch = get_obj(ctx, index);
    world_epoch_note_place(ctx, &epoch);
    if world_at_target(&epoch) {
        ctx.world.world_objects[index].state = EpochState::Hovers as u8;
    }
}

fn set_out(ctx: &mut WorldCtx<'_, '_>, index: usize, way: WorldWay) {
    let way_b = way as u8;
    let mut epoch = get_obj(ctx, index);
    epoch.walk.old_way = epoch.walk.way;
    epoch.walk.way = way_b;
    let pace = ctx
        .tables
        .world_epoch_speeds
        .get(usize::from(way_b))
        .copied()
        .unwrap_or_default();
    epoch.x_speed = i32::from(pace.x) * WORLD_DOT;
    epoch.y_speed = i32::from(pace.y) * WORLD_DOT;
    let changed = epoch.walk.way != epoch.walk.old_way;
    if changed {
        party_looks_along(ctx, &epoch);
    }
    set_obj(ctx, index, epoch);
    if changed {
        world_epoch_show_picture(ctx, index);
    }
    let mut epoch = get_obj(ctx, index);
    world_target_next_tile(&mut epoch);
    set_obj(ctx, index, epoch);
    ctx.world.world_map.frames_still = 0;
    ctx.world.world_objects[index].state = EpochState::Flies as u8;
    fly(ctx, index);
}

fn land_or_visit(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.epoch_status & EPOCH_PLACE_BELOW != 0 {
        if ctx.game.travel.epoch_status & EPOCH_VISIT_ASKED == 0 {
            ctx.world.world_map.main_state = WorldMainState::Scene;
            ctx.game.travel.epoch_status |= EPOCH_VISIT_ASKED;
            let _ = world_start_engine_script(ctx, WorldEngineScript::EpochVisit);
        }
        return true;
    }
    if !world_epoch_can_land(ctx) {
        return false;
    }
    let mut epoch = get_obj(ctx, index);
    rise(&mut epoch, WORLD_DOT / 2);
    epoch.y = epoch.y.wrapping_sub(HEIGHT * WORLD_DOT);
    world_wrap_place(&mut epoch);
    epoch.walk.way = WorldWay::Down as u8;
    set_obj(ctx, index, epoch);
    let epoch = get_obj(ctx, index);
    party_looks_along(ctx, &epoch);
    set_picture(ctx, index, LANDING);
    ctx.world.world_map.epoch_is_up = false;
    crate::world::main_loop::world_order_picture_song(ctx);
    ctx.world.world_objects[index].state = EpochState::Lands as u8;
    true
}

fn hover(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let ways = [
        (BUTTON_UP, WorldWay::Up),
        (BUTTON_DOWN, WorldWay::Down),
        (BUTTON_LEFT, WorldWay::Left),
        (BUTTON_RIGHT, WorldWay::Right),
    ];
    let mut answers = ctx.world.world_map.main_state == WorldMainState::Walks;
    let held = ctx.buttons.held;
    if answers && held & BUTTON_A != 0 && land_or_visit(ctx, index) {
        answers = false;
    }
    if answers && held & BUTTON_Y != 0 {
        ask_time(ctx, index);
    } else if answers && held & BUTTON_X != 0 {
        ctx.world.world_map.main_state = WorldMainState::OpensMenu;
    } else if answers && held & BUTTON_SELECT != 0 {
        ctx.world.world_map.main_state = WorldMainState::OpensEraMap;
    } else if answers {
        for (button, way) in ways {
            if held & button != 0 {
                set_out(ctx, index, way);
                return;
            }
        }
    }
    world_picture_script(ctx, index);
}

fn take_off(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const IN_FRONT_FROM: u16 = 8;
    const STORY_GOES_TO_ITS_PLACE: u8 = 0xD3;
    let frames = get_obj(ctx, index).frames;
    if frames == IN_FRONT_FROM {
        let mut epoch = get_obj(ctx, index);
        world_craft_look(&mut epoch, true, DEPTH_IN_AIR);
        set_obj(ctx, index, epoch);
    }
    if frames < RISE_FRAMES {
        go_up_or_down(ctx, index);
        return;
    }
    if ctx.game.story.get(PROGRESS).copied().unwrap_or(0) == STORY_GOES_TO_ITS_PLACE {
        if ctx.world.world_map.main_state == WorldMainState::Walks {
            ctx.world.world_map.main_state = WorldMainState::Scene;
            let _ = world_start_engine_script(ctx, WorldEngineScript::EpochToItsPlace);
            world_picture_script(ctx, index);
        }
        return;
    }
    ctx.world.world_objects[index].state = EpochState::Hovers as u8;
    world_epoch_show_picture(ctx, index);
    world_epoch_music(ctx);
    ctx.world.world_map.epoch_is_up = true;
    let mut epoch = get_obj(ctx, index);
    epoch.y = epoch.y.wrapping_add(HEIGHT * WORLD_DOT);
    world_wrap_place(&mut epoch);
    world_epoch_still(&mut epoch);
    set_obj(ctx, index, epoch);
    let epoch = get_obj(ctx, index);
    party_looks_along(ctx, &epoch);
    hover(ctx, index);
}

fn stand(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    if ctx.game.travel.by != WorldTravelBy::Epoch as u8 {
        world_picture_script(ctx, index);
        return;
    }
    ctx.game.travel.epoch_status |= EPOCH_UNDER_WAY;
    if !can_fly(ctx) {
        ask_time(ctx, index);
        world_picture_script(ctx, index);
        return;
    }
    ctx.world.world_objects[index].state = EpochState::TakesOff as u8;
    world_epoch_music(ctx);
    let mut epoch = get_obj(ctx, index);
    rise(&mut epoch, -WORLD_DOT / 2);
    set_obj(ctx, index, epoch);
    set_picture(ctx, index, TAKING_OFF);
    take_off(ctx, index);
}

fn land(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const NEAR_GROUND: u16 = 32;
    let frames = get_obj(ctx, index).frames;
    if frames == NEAR_GROUND {
        let mut epoch = get_obj(ctx, index);
        world_craft_look(&mut epoch, true, DEPTH_ON_GROUND);
        set_obj(ctx, index, epoch);
    }
    if frames < SINK_FRAMES {
        go_up_or_down(ctx, index);
        return;
    }
    ctx.game.travel.epoch_status &= !EPOCH_UNDER_WAY;
    ctx.world.world_objects[index].state = EpochState::Begins as u8;
    set_picture(ctx, index, ON_GROUND_WITH_WINGS);
    let mut epoch = get_obj(ctx, index);
    world_epoch_still(&mut epoch);
    set_obj(ctx, index, epoch);
    world_picture_script(ctx, index);
}

/// `WorldEpochRun`.
pub fn world_epoch_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match EpochState::from_u8(get_obj(ctx, index).state) {
        Some(EpochState::Begins) | None => {
            epoch_begin(ctx, index);
            false
        }
        Some(EpochState::Stands) => {
            stand(ctx, index);
            false
        }
        Some(EpochState::TakesOff) => {
            take_off(ctx, index);
            false
        }
        Some(EpochState::Hovers) => {
            hover(ctx, index);
            false
        }
        Some(EpochState::Flies) => {
            fly(ctx, index);
            false
        }
        Some(EpochState::Lands) => {
            land(ctx, index);
            false
        }
        Some(EpochState::GoesInTime) => world_epoch_leave_in_time(ctx, index),
        Some(EpochState::Comes) => world_epoch_follow_script(ctx, index),
        Some(EpochState::WaitsExit) => world_epoch_wait_exit(ctx, index),
    }
}

// ---- epoch_shadow.c ----

/// `WorldEpochShadowRun`.
pub fn world_epoch_shadow_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const ON_GROUND: u8 = 0x4E;
    const IN_AIR: u8 = 0x1F;
    let flies = ctx.game.travel.epoch_status & EPOCH_CAN_FLY != 0 && ctx.world.world_map.epoch_is_up;
    if ctx.world.world_objects[index].state == 0 {
        if !ctx.world.is_world(ctx.game.travel.world_of_epoch) {
            return true;
        }
        let mut shadow = get_obj(ctx, index);
        shadow.state = 1;
        world_craft_look(&mut shadow, true, DEPTH_IN_AIR);
        set_obj(ctx, index, shadow);
    }
    let mut shadow = get_obj(ctx, index);
    world_put_object(
        &mut shadow,
        i32::from(ctx.game.travel.epoch.x),
        i32::from(ctx.game.travel.epoch.y) + if flies { HEIGHT } else { -HEIGHT },
    );
    shadow.x = shadow.x.wrapping_add(i32::from(ctx.world.world_epoch_part.x));
    shadow.y = shadow.y.wrapping_add(i32::from(ctx.world.world_epoch_part.y));
    set_obj(ctx, index, shadow);
    set_picture(ctx, index, if flies { IN_AIR } else { ON_GROUND });
    world_picture_script(ctx, index);
    false
}

/// `WorldEpochPlaceWatch`.
pub fn world_epoch_place_watch(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    const NAME_OF_PLACE_IN_AIR: u8 = 0x4C;
    if ctx.game.travel.by != WorldTravelBy::Epoch as u8
        || ctx.game.travel.epoch_status & EPOCH_IN_TIME != 0
    {
        return false;
    }
    if world_things_touch(
        ctx.game.travel.epoch,
        &WORLD_CRAFT_BOX,
        ctx.game.travel.air_place,
        &WORLD_CRAFT_BOX,
    ) {
        ctx.game.travel.epoch_status |= EPOCH_PLACE_BELOW;
        ctx.world.world_map.place_name = NAME_OF_PLACE_IN_AIR;
        ctx.game.travel.place_signs |= SIGN_ON_MARK;
    } else {
        ctx.game.travel.epoch_status &= !EPOCH_PLACE_BELOW;
        ctx.world.world_map.place_name = 0;
        ctx.game.travel.place_signs &= !SIGN_ON_MARK;
    }
    false
}

// ---- epoch_dial.c ----

/// `WorldShowEpochDial`.
pub fn world_show_epoch_dial(ctx: &mut WorldCtx<'_, '_>, flow: &mut FlowChain) -> Flow {
    const BEGIN: u16 = 0;
    const COMES: u16 = 1;
    const IS_THERE: u16 = 2;
    const GOES: u16 = 3;
    const FRAMES: u16 = 18;
    const MODE: u8 = 3;
    const SMALL: u8 = 8;
    const LARGE: u8 = 16;
    const LIGHT: u16 = 15;
    #[derive(Clone, Default)]
    struct Keep {
        left: u16,
    }
    let (mut at, mut k) = flow.enter::<Keep>();
    let outcome = loop {
        match at {
            BEGIN => {
                ctx.picture.reset();
                ctx.picture.off = false;
                ctx.picture.brightness = 0;
                ctx.picture.wide = true;
                ctx.picture.tall = true;
                ctx.picture.mode = MODE;
                ctx.picture.sprite_tiles = Some(ctx.world.world_dial_sprite_tiles);
                ctx.picture.sprite_small = SMALL;
                ctx.picture.sprite_large = LARGE;
                ctx.picture.main = SHOW_1 | SHOW_SPRITES;
                ctx.picture.window_use[LAYER_BACKDROP] = 1;
                ctx.picture.math_off = ColourRegion::Outside;
                ctx.picture.math_layers = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
                ctx.picture.fixed_colour = LIGHT | (LIGHT << 5) | (LIGHT << 10);
                ctx.world.world_shown = WorldShown::Dial;
                world_epoch_load_dial(ctx);
                k.left = FRAMES;
                at = COMES;
            }
            COMES => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break Flow::Waits;
                }
                at = IS_THERE;
            }
            IS_THERE => {
                if ctx.world.world_map.main_state == WorldMainState::OpensDial {
                    break Flow::Waits;
                }
                let _ = world_start_engine_script(ctx, WorldEngineScript::DialLeave);
                k.left = FRAMES;
                at = GOES;
            }
            GOES => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break Flow::Waits;
                }
                ctx.picture.window_edges_off(0);
                ctx.picture.ground_off();
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, k, outcome)
}

/// `WorldEpochEraPlace`.
#[must_use]
pub fn world_epoch_era_place(ctx: &WorldCtx<'_, '_>, era: u8) -> u16 {
    const STORY_LATE: u8 = 0xCC;
    let late = usize::from(ctx.game.story.get(PROGRESS).copied().unwrap_or(0) >= STORY_LATE);
    ctx.tables
        .dial_places
        .get(late)
        .and_then(|row| row.get(usize::from(era)))
        .copied()
        .unwrap_or(0)
}

/// `WorldEpochFindEra`.
#[must_use]
pub fn world_epoch_find_era(ctx: &WorldCtx<'_, '_>) -> u8 {
    let mut era = 0u8;
    while era < (ERAS - 1) as u8 && !ctx.world.is_world(world_epoch_era_place(ctx, era)) {
        era += 1;
    }
    era
}

fn is_here(ctx: &WorldCtx<'_, '_>, era: u8) -> bool {
    ctx.world.is_world(world_epoch_era_place(ctx, era))
}

fn turn_to(ctx: &mut WorldCtx<'_, '_>, era: usize, forth: bool) {
    const NEEDLE_SPEED: i8 = 4;
    ctx.world.world_dial.goes_to = era as u8;
    ctx.world.world_dial.goal = ctx
        .tables
        .dial_angles
        .get(era)
        .copied()
        .unwrap_or(0);
    ctx.world.world_dial.speed = if forth { NEEDLE_SPEED } else { -NEEDLE_SPEED };
}

fn turn(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let forth = ctx.world.world_dial.speed > 0;
    let era = ctx.world.world_dial.goes_to;
    if ctx.world.world_dial.angle != ctx.world.world_dial.goal {
        ctx.world.world_dial.angle = ctx.world.world_dial
            .angle
            .wrapping_add(i16::from(ctx.world.world_dial.speed));
        return;
    }
    if !is_here(ctx, era) {
        ctx.world.world_dial.era = era;
        ctx.world.world_objects[index].state = 1;
        return;
    }
    let forth = if era == (if forth { ERAS as u8 - 1 } else { 0 }) {
        !forth
    } else {
        forth
    };
    let next = if forth {
        i32::from(era) + 1
    } else {
        i32::from(era) - 1
    };
    let next = next.clamp(0, ERAS as i32 - 1) as usize;
    turn_to(ctx, next, forth);
}

fn turn_of_buttons(ctx: &WorldCtx<'_, '_>) -> i32 {
    let turns = [
        (BUTTON_R, -1),
        (BUTTON_L, 1),
        (BUTTON_RIGHT, -1),
        (BUTTON_LEFT, 1),
        (BUTTON_UP, -1),
        (BUTTON_DOWN, 1),
    ];
    for (button, way) in turns {
        if ctx.buttons.held & button != 0 {
            return way;
        }
    }
    0
}

fn refuse() {
    const REFUSAL: u8 = 1;
    sound_request(SOUND_EFFECT, REFUSAL, SOUND_MIDDLE, 0);
}

fn dial_go(ctx: &mut WorldCtx<'_, '_>) {
    ctx.game.travel.chosen_time = world_epoch_era_place(ctx, ctx.world.world_dial.era);
    ctx.world.world_map.main_state = WorldMainState::Scene;
}

fn take_touched(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let touch = ctx.touch_choice;
    if touch.number == ctx.world.world_dial.touched {
        return;
    }
    ctx.world.world_dial.touched = touch.number;
    if touch.taken < 0 || touch.taken >= ERAS as i8 {
        return;
    }
    let taken = touch.taken as u8;
    let needle_state = ctx.world.world_objects[index].state;
    if is_here(ctx, taken) {
        refuse();
    } else if needle_state == 1 && taken == ctx.world.world_dial.era {
        dial_go(ctx);
    } else {
        let target = ctx
            .tables
            .dial_angles
            .get(usize::from(taken))
            .copied()
            .unwrap_or(0);
        turn_to(ctx, usize::from(taken), target > ctx.world.world_dial.angle);
        ctx.world.world_objects[index].state = 2;
    }
}

fn rest(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let way = turn_of_buttons(ctx);
    if way != 0 {
        let era = i32::from(ctx.world.world_dial.goes_to) + way;
        let era = era.clamp(0, ERAS as i32 - 1) as usize;
        turn_to(ctx, era, way > 0);
        ctx.world.world_objects[index].state = 2;
    } else if ctx.buttons.held & BUTTON_A != 0 {
        // While the button is held on the party's own era the original orders
        // its refusal sound every frame.
        if is_here(ctx, ctx.world.world_dial.era) {
            refuse();
        } else {
            dial_go(ctx);
        }
    } else if ctx.buttons.held & BUTTON_B != 0 {
        ctx.game.travel.chosen_time = STAY_IN_THIS_TIME;
        ctx.world.world_map.main_state = WorldMainState::Scene;
    }
}

/// `WorldEpochNeedle`.
pub fn world_epoch_needle(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.world.world_objects[index].state == 0 {
        let era = world_epoch_find_era(ctx);
        turn_to(ctx, usize::from(era), true);
        ctx.world.world_dial.era = era;
        ctx.world.world_dial.angle = ctx.world.world_dial.goal;
        ctx.world.world_dial.touched = ctx.touch_choice.number;
        ctx.world.world_objects[index].state = 1;
    }
    // The dial's objects keep running while the coroutine fades out, so the
    // pad can still change what was already chosen.
    take_touched(ctx, index);
    if ctx.world.world_objects[index].state == 1 {
        rest(ctx, index);
    }
    if ctx.world.world_objects[index].state == 2 {
        turn(ctx, index);
    }
    let angle = ctx.world.world_dial.angle;
    world_draw_needle(ctx, angle);
    false
}

/// `WorldScreenLanguageChanged`.
pub fn world_screen_language_changed(ctx: &mut WorldCtx<'_, '_>) {
    if ctx.world.world_shown == WorldShown::Dial {
        world_epoch_load_dial_sprites(ctx);
    } else if ctx.world.world_shown == WorldShown::EraMap {
        world_draw_era_name(ctx);
    }
}

// ---- epoch_dial_graphics.c ----

/// `WorldEpochLoadDialSprites`.
pub fn world_epoch_load_dial_sprites(ctx: &mut WorldCtx<'_, '_>) {
    const DIAL_SPRITE_TILES: usize = 512;
    let count = ctx.tables.dial_sprite_tiles.len().min(DIAL_SPRITE_TILES);
    if let Some(slice) = ctx.tables.dial_sprite_tiles.get(..count) {
        ctx.resources
            .tiles_write(ctx.world.world_dial_sprite_tiles, 0, slice);
    }
}

/// `WorldEpochLoadDial`.
pub fn world_epoch_load_dial(ctx: &mut WorldCtx<'_, '_>) {
    const DIAL_SPRITE_TILES: u32 = 512;
    const DIAL_GROUND_TILES: usize = 32;
    const DIAL_GROUND_SIDE: usize = 32;
    const COLOUR_WHITE_AT_FIRST: usize = 209;
    const WHITE: u16 = 0x7FFF;

    ctx.resources
        .tiles_clear(ctx.world.world_dial_sprite_tiles, 0, DIAL_SPRITE_TILES);
    world_epoch_load_dial_sprites(ctx);
    let ground_count = ctx
        .tables
        .dial_ground_tiles
        .len()
        .min(DIAL_GROUND_TILES);
    if let Some(slice) = ctx.tables.dial_ground_tiles.get(..ground_count) {
        ctx.resources
            .tiles_write(ctx.world.world_dial_ground_tiles, 0, slice);
    }
    for row in 0..DIAL_GROUND_SIDE {
        for column in 0..DIAL_GROUND_SIDE {
            let tile = ctx
                .tables
                .dial_ground
                .get(row)
                .and_then(|line| line.get(column))
                .copied()
                .unwrap_or(0);
            let cell = crate::video::lines::Cell {
                tile: u16::from(tile),
                ..crate::video::lines::Cell::default()
            };
            ctx.resources.map_put(
                ctx.world.world_dial_ground_map,
                column as u32,
                row as u32,
                cell,
            );
        }
    }
    ctx.resources
        .map_changed(ctx.world.world_dial_ground_map, 0, DIAL_GROUND_SIDE as u32);
    for (slot, value) in ctx.picture.colours.iter_mut().zip(ctx.tables.dial_colours.iter()) {
        *slot = *value;
    }
    if let Some(slot) = ctx.picture.colours.get_mut(COLOUR_WHITE_AT_FIRST) {
        *slot = WHITE;
    }

    let _ = world_start_object(ctx, WorldObjectKind::Needle);
    let _ = world_start_engine_script(ctx, WorldEngineScript::DialHand);
    let _ = world_start_engine_script(ctx, WorldEngineScript::DialColours);
    let _ = world_start_object(ctx, WorldObjectKind::Ripple);
    for era in 0..ERAS as u8 {
        if let Some(index) = world_start_object(ctx, WorldObjectKind::Sign) {
            ctx.world.world_objects[index].numbers[0] = era;
        }
    }
    let _ = world_start_engine_script(ctx, WorldEngineScript::DialIn);
}

// ---- epoch_needle.c ----

#[derive(Clone, Copy, Debug, Default)]
struct NeedlePoint {
    x: f32,
    y: f32,
}

fn needle_turn(angle: i16) -> f32 {
    f32::from(angle) * (2.0 * std::f32::consts::PI / FINE_TURN as f32)
}

fn take_in(edge: &mut WindowEdge, x: f32) {
    if edge.left > edge.right {
        edge.left = x;
        edge.right = x;
    } else if x < edge.left {
        edge.left = x;
    } else if x > edge.right {
        edge.right = x;
    }
}

fn crosses(from: NeedlePoint, to: NeedlePoint, height: f32) -> Option<f32> {
    if (from.y < height) == (to.y < height) {
        return None;
    }
    Some(from.x + (to.x - from.x) * (height - from.y) / (to.y - from.y))
}

/// `WorldDrawNeedle`.
pub fn world_draw_needle(ctx: &mut WorldCtx<'_, '_>, angle: i16) {
    const HALF: f32 = 0.5;
    const HAIR: f32 = 1.0 / 256.0;
    const NEEDLE_CORNERS: usize = 3;
    let across = needle_turn(angle).cos();
    let aside = needle_turn(angle).sin();
    let mut corners = [NeedlePoint::default(); NEEDLE_CORNERS];
    for (n, corner) in corners.iter_mut().enumerate() {
        let needle = ctx
            .tables
            .dial_needle
            .get(n)
            .copied()
            .unwrap_or(DialCorner { x: 0, y: 0 });
        let x = f32::from(needle.x);
        let y = f32::from(needle.y);
        corner.x = DIAL_MIDDLE_X + 0.5 + x * across + y * aside;
        corner.y = DIAL_MIDDLE_Y + 0.5 + y * across - x * aside;
    }
    let mut top = corners[0];
    let mut foot = corners[0];
    for corner in corners {
        if corner.y < top.y {
            top = corner;
        }
        if corner.y > foot.y {
            foot = corner;
        }
    }
    let first = top.y.floor() as i32;
    let end = foot.y.ceil() as i32;
    let mut rows: Vec<(i32, WindowEdge)> = Vec::new();
    for row in LINES_FIRST..=LINES_LAST + 1 {
        let mut edge = WindowEdge { left: 1.0, right: 0.0 };
        if row > first && row < end {
            for n in 0..NEEDLE_CORNERS {
                let from = corners[n];
                let to = corners[(n + 1) % NEEDLE_CORNERS];
                if let Some(x) = crosses(from, to, row as f32) {
                    take_in(&mut edge, x);
                }
            }
            if edge.left <= edge.right {
                edge.left -= HALF;
                edge.right += HALF;
            }
        }
        rows.push((row, edge));
    }
    if let Some(slot) = rows.iter_mut().find(|(row, _)| *row == first) {
        slot.1 = WindowEdge {
            left: top.x - HAIR,
            right: top.x + HAIR,
        };
    }
    if let Some(slot) = rows.iter_mut().find(|(row, _)| *row == end) {
        slot.1 = WindowEdge {
            left: foot.x - HAIR,
            right: foot.x + HAIR,
        };
    }
    let edges = ctx.picture.window_edges(0);
    for (row, edge) in rows {
        if let Some(index) = edge_index(row)
            && let Some(slot) = edges.get_mut(index)
        {
            *slot = edge;
        }
    }
}

// ---- epoch_ripple.c ----

/// `WorldEpochRipple`.
pub fn world_epoch_ripple(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const LINES_A_TURN: i32 = 256;
    const ROWS_TO_MIDDLE: i32 = 112;
    const REACH: f32 = 255.0 / 256.0;
    let eighth = std::f32::consts::PI / 4.0;
    let first = first_line(ctx);
    let end = last_line(ctx) + 1;
    let frames = i32::from(get_obj(ctx, index).frames);
    let tiles = ctx.world.world_dial_ground_tiles;
    let map = ctx.world.world_dial_ground_map;
    ctx.picture.ground.outside = GROUND_REPEATS;
    let edges = ctx.picture.ground(tiles, map, first, end);
    for row in first..=end {
        let turn = ((row + frames) % LINES_A_TURN) as f32 * (2.0 * std::f32::consts::PI / LINES_A_TURN as f32);
        let along = REACH * turn.cos();
        let aside = REACH * (turn + eighth).sin();
        let right = -(SCREEN_WIDTH as f32) / 2.0;
        let down = (row + 1 - ROWS_TO_MIDDLE) as f32;
        let edge = GroundEdge {
            x: along * right + aside * down,
            y: aside * right + along * down,
            across_x: along,
            across_y: aside,
        };
        if let Some(index) = edge_index(row)
            && let Some(slot) = edges.get_mut(index)
        {
            *slot = edge;
        }
    }
    false
}

// ---- epoch_signs.c ----

/// `WorldEpochSign`.
pub fn world_epoch_sign(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const SIGN_DARK: u8 = 1;
    const SIGN_LIGHTING: u8 = 2;
    const SIGN_LIT: u8 = 3;
    const SIGN_DARKENING: u8 = 4;
    const DEPTH: u8 = 3;
    let era = get_obj(ctx, index).numbers[0];
    let sign = match ctx.tables.dial_signs.get(usize::from(era)) {
        Some(sign) => *sign,
        None => return true,
    };
    let state = get_obj(ctx, index).state;
    let mut object = get_obj(ctx, index);
    match state {
        0 => {
            object.state = SIGN_DARK;
            world_craft_look(&mut object, false, DEPTH);
            world_put_object(&mut object, i32::from(sign.x), i32::from(sign.y));
            set_obj(ctx, index, object);
            if ctx.world.world_dial.era != era {
                return false;
            }
            ctx.world.world_objects[index].state = SIGN_LIGHTING;
            set_picture(ctx, index, sign.lighting);
        }
        SIGN_DARK => {
            if ctx.world.world_dial.era != era {
                return false;
            }
            object.state = SIGN_LIGHTING;
            set_obj(ctx, index, object);
            set_picture(ctx, index, sign.lighting);
        }
        SIGN_LIGHTING => {
            if object.picture_left == 0 {
                object.state = SIGN_LIT;
                set_obj(ctx, index, object);
            }
        }
        SIGN_LIT => {
            if ctx.world.world_dial.era != era {
                object.state = SIGN_DARKENING;
                set_obj(ctx, index, object);
                set_picture(ctx, index, sign.darkening);
            }
        }
        _ => {
            if object.picture_left == 0 {
                object.state = SIGN_DARK;
                set_obj(ctx, index, object);
            }
        }
    }
    world_picture_script(ctx, index);
    false
}

// ---- era_map.c ----

fn is_sea(ctx: &WorldCtx<'_, '_>, colour: u8) -> bool {
    if ctx.world.is_world(WORLD_WITH_OTHERS) {
        return (0x40..0x4F).contains(&colour);
    }
    colour == 0x0F || colour == 0x2F || (0x24..0x2C).contains(&colour)
}

fn draw_era(ctx: &mut WorldCtx<'_, '_>) {
    let layers = if ctx.world.is_world(WORLD_WITH_ONE_LAYER) {
        WorldPlaneLayers::Layer2Alone
    } else {
        WorldPlaneLayers::Layer1Over2
    };
    crate::world::map::world_draw_plane(ctx, layers);
    if ctx.world.is_world(WORLD_WITH_ONE_LAYER) {
        return;
    }
    let set = ctx.world.world_plane_tiles;
    let count = ctx.resources.tile_set(set).map_or(0, |s| s.count);
    let mut changed = false;
    for n in 0..count {
        let Some(tile) = ctx.resources.tile(set, n) else {
            continue;
        };
        if !tile.dots.iter().flatten().any(|&dot| is_sea(ctx, dot)) {
            continue;
        }
        let mut tile = tile;
        for row in &mut tile.dots {
            for dot in row {
                if is_sea(ctx, *dot) {
                    *dot = 0;
                }
            }
        }
        if let Some(slot) = ctx.resources.tile_at(set, n) {
            *slot = tile;
        }
        changed = true;
    }
    if changed {
        ctx.resources.tiles_changed(set, 0, count);
    }
}

/// `WorldDrawEraName`.
pub fn world_draw_era_name(ctx: &mut WorldCtx<'_, '_>) {
    const NAME_OF_FUTURE: u8 = 0x6C;
    const NAME_BY_FLAG: u8 = 0x6B;
    const NAME_UNKNOWN: u8 = 0x6F;
    const STORY_KNOWS_FUTURE: u8 = 0x36;
    const FLAGS: usize = 6;
    const KNOWN: u8 = 1;
    let mut name = ctx
        .tables
        .era_map_names
        .get(usize::from(ctx.world.world_map.number))
        .copied()
        .unwrap_or(NAME_UNKNOWN);
    let story = ctx.game.story.get(PROGRESS).copied().unwrap_or(0);
    if (name == NAME_OF_FUTURE && story < STORY_KNOWS_FUTURE)
        || (name == NAME_BY_FLAG
            && WorldState::event_flags(ctx.world)
                .get(FLAGS)
                .copied()
                .unwrap_or(0)
                & KNOWN
                == 0)
    {
        name = NAME_UNKNOWN;
    }
    let tiles = ctx.world.world_era_sprite_tiles;
    let canvas = crate::world::text::TextCanvas {
        tiles: Some(tiles),
        first: 32,
        row_apart: 16,
        columns: 16,
    };
    ctx.text.world_name.canvas = canvas;
    ctx.text.world_name.margin = crate::world::text::TEXT_MARGIN_NONE;
    // The original asks for 12 letters in English and 10 in Japanese, and
    // makes a single step: a longer era name loses its last letters.
    let language = ctx.language;
    ctx.text.world_name.letters_a_step = language.ver(12, 10);
    crate::world::text::text_canvas_clear(&canvas, ctx.resources);
    if let Some(names) = ctx.tables.world_place_names {
        crate::world::text::text_start(&mut ctx.text.world_name, names, u16::from(name));
    }
    let data = ctx.tables.text;
    let game = &*ctx.game;
    crate::world::text::text_step(
        &mut ctx.text.world_name,
        &data,
        game,
        language,
        ctx.resources,
    );
}

/// `WorldShowEraBackdrop`.
pub fn world_show_era_backdrop(ctx: &mut WorldCtx<'_, '_>) {
    const LINES_A_SHADE: i32 = 7;
    const SHADES: i32 = 32;
    let mut values = Vec::new();
    for line in LINES_FIRST..=LINES_LAST {
        let shade = if line < 0 { 0 } else { line / LINES_A_SHADE };
        values.push((line, if shade < SHADES { shade } else { SHADES - 1 } << 10));
    }
    let mut lines = ctx.picture.lines_tall(LINE_FIXED);
    for (line, value) in values {
        lines.set(line, value);
    }
}

/// `WorldSetEraBackdrop`.
pub fn world_set_era_backdrop(ctx: &mut WorldCtx<'_, '_>) {
    world_show_era_backdrop(ctx);
}

fn load_era_map(ctx: &mut WorldCtx<'_, '_>) {
    const MODE: u8 = 3;
    const SMALL: u8 = 16;
    const LARGE: u8 = 32;
    const MARKS: usize = 2;
    const MARK_TILES: u32 = 2;
    const SPRITE_COLOURS: usize = 128;
    const LINE_COLOURS: usize = 16;

    ctx.picture.reset();
    ctx.picture.off = false;
    ctx.picture.brightness = 0;
    ctx.picture.wide = true;
    ctx.picture.tall = true;
    ctx.picture.mode = MODE;
    ctx.picture.sprite_tiles = Some(ctx.world.world_era_sprite_tiles);
    ctx.picture.sprite_small = SMALL;
    ctx.picture.sprite_large = LARGE;
    ctx.picture.main = SHOW_1 | SHOW_SPRITES;
    ctx.picture.math_layers = SHOW_BACKDROP;
    ctx.world.world_shown = WorldShown::EraMap;

    ctx.picture.colours = ctx.world.world_map.colours;
    ctx.picture.colours[0] = 0;
    for (n, colour) in ctx
        .tables
        .era_map_colours
        .iter()
        .take(LINE_COLOURS)
        .enumerate()
    {
        if let Some(slot) = ctx.picture.colours.get_mut(SPRITE_COLOURS + n) {
            *slot = *colour;
        }
    }

    draw_era(ctx);
    world_show_era_backdrop(ctx);
    ctx.resources
        .tiles_clear(ctx.world.world_era_sprite_tiles, 0, 32);
    for mark in 0..MARKS {
        if let Some(tile) = ctx.tables.era_map_sprite_tiles.get(mark).copied() {
            ctx.resources
                .tiles_write(ctx.world.world_era_sprite_tiles, MARK_TILES * mark as u32, &[tile]);
        }
    }
    world_draw_era_name(ctx);
}

/// `WorldShowEraMap`.
pub fn world_show_era_map(ctx: &mut WorldCtx<'_, '_>, flow: &mut FlowChain) -> Flow {
    const BEGIN: u16 = 0;
    const IS_THERE: u16 = 1;
    const GOES: u16 = 2;
    const FRAMES: u16 = 17;
    #[derive(Clone, Default)]
    struct Keep {
        left: u16,
    }
    let (mut at, mut k) = flow.enter::<Keep>();
    let outcome = loop {
        match at {
            BEGIN => {
                load_era_map(ctx);
                let _ = world_start_object(ctx, WorldObjectKind::EraTurn);
                let _ = world_start_engine_script(ctx, WorldEngineScript::EraIn);
                at = IS_THERE;
                break flow_wait();
            }
            IS_THERE => {
                if ctx.world.world_map.main_state == WorldMainState::OpensEraMap {
                    break flow_wait();
                }
                k.left = FRAMES;
                at = GOES;
            }
            GOES => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break Flow::Waits;
                }
                ctx.picture.ground_off();
                ctx.picture.lines_off(LINE_FIXED);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, k, outcome)
}

// ---- era_map_objects.c ----

fn lay_era(ctx: &mut WorldCtx<'_, '_>, size: usize) {
    const MIDDLE_COLUMN: f32 = 32.0;
    const MIDDLE_ROW: f32 = 48.0;
    const DOTS_A_COLUMN: f32 = 8.0;
    let x = f32::from(ctx.game.travel.walkers[0].x);
    let y = f32::from(ctx.game.travel.walkers[0].y);
    let sizes: EraMapSize = ctx
        .tables
        .era_map_sizes
        .get(size)
        .copied()
        .unwrap_or(EraMapSize { across: 1, down: 1 });
    let across = 128.0 / f32::from(sizes.across.max(1));
    let down = 64.0 / f32::from(sizes.down.max(1));
    let column = x / DOTS_A_COLUMN + MIDDLE_COLUMN;
    let line = y / DOTS_A_COLUMN + MIDDLE_ROW;
    let first = first_line(ctx);
    let end = last_line(ctx) + 1;
    let tiles = ctx.world.world_plane_tiles;
    let map = ctx.world.world_plane_map;
    ctx.picture.ground.outside = GROUND_ENDS;
    let edges = ctx.picture.ground(tiles, map, first, end);
    for row in first..=end {
        let edge = GroundEdge {
            x: x - column * across,
            y: y + ((row + 1) as f32 - line) * down,
            across_x: across,
            across_y: 0.0,
        };
        if let Some(index) = edge_index(row)
            && let Some(slot) = edges.get_mut(index)
        {
            *slot = edge;
        }
    }
}

/// `WorldEraTurnObject`.
pub fn world_era_turn_object(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const COMES: u8 = 0;
    const WAITS: u8 = 1;
    const GOES: u8 = 2;
    const IS_GONE: u8 = 3;
    const LAST: u8 = (ERA_MAP_TURN_STEPS - 1) as u8;
    let mut object = get_obj(ctx, index);
    let mut size = object.numbers[0];
    match object.state {
        COMES => {
            size = if object.frames < u16::from(LAST) {
                object.frames as u8
            } else {
                LAST
            };
            if size == LAST {
                object.state = WAITS;
                object.numbers[0] = size;
                set_obj(ctx, index, object);
                let _ = world_start_engine_script(ctx, WorldEngineScript::EraMarks);
                lay_era(ctx, usize::from(size));
                return false;
            }
        }
        WAITS => {
            if ctx.buttons.pressed & BUTTON_B != 0 {
                object.state = GOES;
                object.numbers[0] = size;
                set_obj(ctx, index, object);
                let _ = world_start_engine_script(ctx, WorldEngineScript::EraOut);
                lay_era(ctx, usize::from(size));
                return false;
            }
        }
        GOES => {
            lay_era(ctx, usize::from(size));
            size = size.wrapping_sub(1);
            object.numbers[0] = size;
            if size == 0 {
                object.state = IS_GONE;
                set_obj(ctx, index, object);
                ctx.world.world_map.main_state = WorldMainState::Scene;
            } else {
                set_obj(ctx, index, object);
            }
            return false;
        }
        _ => {
            size = 1;
            object.numbers[0] = size;
            set_obj(ctx, index, object);
            lay_era(ctx, usize::from(size));
            return false;
        }
    }
    object.numbers[0] = size;
    set_obj(ctx, index, object);
    lay_era(ctx, usize::from(size));
    false
}

fn put_mark(ctx: &mut WorldCtx<'_, '_>, index: usize, place: Spot, number: u8) {
    const MIDDLE_COLUMN: i32 = 32;
    const MIDDLE_ROW: i32 = 48;
    const DOTS_A_COLUMN: i32 = 8;
    const DEPTH: u8 = 3;
    let mut mark = get_obj(ctx, index);
    mark.state = 1;
    world_craft_look(&mut mark, false, DEPTH);
    mark.x = i32::from(place.x) * (WORLD_DOT / DOTS_A_COLUMN) + MIDDLE_COLUMN * WORLD_DOT;
    mark.y = i32::from(place.y) * (WORLD_DOT / DOTS_A_COLUMN) + MIDDLE_ROW * WORLD_DOT;
    set_obj(ctx, index, mark);
    set_picture(ctx, index, number);
}

fn show_mark(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.world.world_map.mark != 0 {
        return true;
    }
    world_picture_script(ctx, index);
    false
}

/// `WorldEraPartyMark`.
pub fn world_era_party_mark(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if get_obj(ctx, index).state == 0 {
        let place = ctx.game.travel.walkers[0];
        put_mark(ctx, index, place, PICTURE_ERA_PARTY as u8);
    }
    show_mark(ctx, index)
}

/// `WorldEraMarkCraft`.
pub fn world_era_craft_mark(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if get_obj(ctx, index).state == 0 {
        if !ctx.world.is_world(ctx.game.travel.world_of_epoch) {
            return true;
        }
        let place = ctx.game.travel.epoch;
        put_mark(ctx, index, place, PICTURE_ERA_CRAFT as u8);
    }
    show_mark(ctx, index)
}

/// `WorldEraNameSprite`.
pub fn world_era_name_mark(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const PICTURE_ERA_NAME: u8 = 0x47;
    const LINE_OF_NAME: i32 = 0xC0;
    if get_obj(ctx, index).state == 0 {
        put_mark(ctx, index, Spot::default(), PICTURE_ERA_NAME);
        let place = ctx
            .tables
            .era_map_name_places
            .get(usize::from(ctx.world.world_map.number))
            .copied()
            .unwrap_or(0);
        let mut mark = get_obj(ctx, index);
        world_put_object(&mut mark, i32::from(place), LINE_OF_NAME);
        set_obj(ctx, index, mark);
    }
    show_mark(ctx, index)
}

// ---- dactyl_leader.c ----

const DACTYL_BEGINS: u8 = 0;
const DACTYL_STANDS: u8 = 1;
const DACTYL_TAKES_OFF: u8 = 2;
const DACTYL_HOVERS: u8 = 3;
const DACTYL_FLIES: u8 = 4;
const DACTYL_LANDS: u8 = 5;
const PICTURE_FLAPPING: u8 = 0x29;
const PICTURE_DACTYL_IN_AIR: u8 = 0x25;
const PICTURE_DACTYL_ON_GROUND: u8 = 0x24;

fn dactyl_party_looks_along(ctx: &mut WorldCtx<'_, '_>, dactyl: &WorldObject) {
    ctx.game.arrival.facing = (ctx.game.arrival.facing & !3) | dactyl.walk.way;
}

fn dactyl_goes_on(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    world_picture_script(ctx, index);
    false
}

fn dactyl_flies(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut dactyl = get_obj(ctx, index);
    let across = world_whole(dactyl.x_speed);
    let down = world_whole(dactyl.y_speed);
    world_move_object(&mut dactyl);
    world_wrap_place(&mut dactyl);
    let spot = world_spot_of(&dactyl);
    ctx.game.travel.dactyl = spot;
    crate::world::map::world_scroll_both(ctx, across, down);
    ctx.world.world_map.moved_x = across as i16;
    ctx.world.world_map.moved_y = down as i16;
    if world_at_target(&dactyl) {
        dactyl.state = DACTYL_HOVERS;
    }
    set_obj(ctx, index, dactyl);
    dactyl_goes_on(ctx, index)
}

fn dactyl_comes_down(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let place = ctx.game.travel.dactyl;
    if !world_dactyls_can_land(ctx) {
        return false;
    }
    let mut dactyl = get_obj(ctx, index);
    dactyl.y = dactyl.y.wrapping_sub(i32::from(DACTYL_HEIGHT) * WORLD_DOT);
    world_object_speed_for_48_frames(&mut dactyl, place);
    dactyl.frames = 0;
    dactyl.walk.way = WorldWay::Down as u8;
    set_obj(ctx, index, dactyl);
    set_picture(ctx, index, PICTURE_FLAPPING);
    let dactyl = get_obj(ctx, index);
    dactyl_party_looks_along(ctx, &dactyl);
    ctx.world.world_map.dactyl_is_up = false;
    ctx.game.travel.dactyl_status |= DACTYLS_COME_DOWN;
    ctx.world.world_objects[index].state = DACTYL_LANDS;
    true
}

fn dactyl_orders(ctx: &mut WorldCtx<'_, '_>) -> u8 {
    let held = ctx.buttons.held;
    if held & BUTTON_X != 0 {
        ctx.world.world_map.main_state = WorldMainState::OpensMenu;
        return NO_WAY;
    }
    if held & BUTTON_SELECT != 0 {
        ctx.world.world_map.main_state = WorldMainState::OpensEraMap;
        return NO_WAY;
    }
    if held & BUTTON_UP != 0 {
        return WorldWay::Up as u8;
    }
    if held & BUTTON_DOWN != 0 {
        return WorldWay::Down as u8;
    }
    if held & BUTTON_LEFT != 0 {
        return WorldWay::Left as u8;
    }
    if held & BUTTON_RIGHT != 0 {
        return WorldWay::Right as u8;
    }
    NO_WAY
}

fn dactyl_sets_out(ctx: &mut WorldCtx<'_, '_>, index: usize, way: u8) {
    let pace = ctx
        .tables
        .world_dactyl_speeds
        .get(usize::from(way))
        .copied()
        .unwrap_or_default();
    let mut dactyl = get_obj(ctx, index);
    dactyl.x_speed = i32::from(pace.x) * WORLD_DOT;
    dactyl.y_speed = i32::from(pace.y) * WORLD_DOT;
    let turned = dactyl.walk.way != way;
    if turned {
        dactyl.walk.way = way;
    }
    set_obj(ctx, index, dactyl);
    if turned {
        let dactyl = get_obj(ctx, index);
        dactyl_party_looks_along(ctx, &dactyl);
        let picture = ctx
            .tables
            .world_dactyl_pictures
            .get(usize::from(way))
            .copied()
            .unwrap_or(PICTURE_DACTYL_ON_GROUND);
        set_picture(ctx, index, picture);
    }
}

fn closed_to_all(ground: u8) -> bool {
    (ground & GROUND_NO_WALKING) == GROUND_NO_WALKING
}

fn dactyl_hovers(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.world.world_map.main_state != WorldMainState::Walks {
        return dactyl_goes_on(ctx, index);
    }
    if ctx.buttons.held & BUTTON_A != 0 && dactyl_comes_down(ctx, index) {
        return dactyl_goes_on(ctx, index);
    }
    let way = dactyl_orders(ctx);
    if way == NO_WAY {
        return dactyl_goes_on(ctx, index);
    }
    dactyl_sets_out(ctx, index, way);
    let mut dactyl = get_obj(ctx, index);
    world_target_next_tile(&mut dactyl);
    let target_x = i32::from(dactyl.walk.target_x);
    let target_y = i32::from(dactyl.walk.target_y);
    set_obj(ctx, index, dactyl);
    let ground = world_ground_round(ctx, target_x, target_y);
    if closed_to_all(ground.above_left)
        || closed_to_all(ground.above_right)
        || closed_to_all(ground.left)
        || closed_to_all(ground.right)
    {
        let mut dactyl = get_obj(ctx, index);
        dactyl.x_speed = 0;
        dactyl.y_speed = 0;
        set_obj(ctx, index, dactyl);
        return dactyl_goes_on(ctx, index);
    }
    ctx.world.world_map.frames_still = 0;
    ctx.world.world_objects[index].state = DACTYL_FLIES;
    dactyl_flies(ctx, index)
}

fn dactyl_takes_off(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const ABOVE_OTHERS: u16 = 8;
    if get_obj(ctx, index).frames == ABOVE_OTHERS {
        ctx.world.world_objects[index].depth = DEPTH_IN_AIR;
    }
    if get_obj(ctx, index).frames < DACTYL_RISE_FRAMES {
        let mut dactyl = get_obj(ctx, index);
        world_move_object(&mut dactyl);
        world_wrap_place(&mut dactyl);
        set_obj(ctx, index, dactyl);
        return dactyl_goes_on(ctx, index);
    }
    ctx.world.world_map.dactyl_is_up = true;
    let mut dactyl = get_obj(ctx, index);
    dactyl.x_speed = 0;
    dactyl.y_speed = 0;
    world_put_object(
        &mut dactyl,
        i32::from(ctx.game.travel.dactyl.x),
        i32::from(ctx.game.travel.dactyl.y),
    );
    dactyl.frames = 0;
    set_obj(ctx, index, dactyl);
    set_picture(ctx, index, PICTURE_DACTYL_IN_AIR);
    let dactyl = get_obj(ctx, index);
    dactyl_party_looks_along(ctx, &dactyl);
    ctx.world.world_objects[index].state = DACTYL_HOVERS;
    dactyl_hovers(ctx, index)
}

fn dactyl_stands(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.game.travel.by != WorldTravelBy::Dactyls as u8 {
        return dactyl_goes_on(ctx, index);
    }
    ctx.game.travel.dactyl_status |= DACTYLS_UNDER_WAY;
    let mut dactyl = get_obj(ctx, index);
    dactyl.x_speed = 0;
    dactyl.y_speed = -WORLD_DOT / 2;
    dactyl.frames = 0;
    set_obj(ctx, index, dactyl);
    set_picture(ctx, index, PICTURE_FLAPPING);
    ctx.world.world_objects[index].state = DACTYL_TAKES_OFF;
    dactyl_takes_off(ctx, index)
}

fn dactyl_lands(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const AMONG_OTHERS: u16 = 32;
    if get_obj(ctx, index).frames == AMONG_OTHERS {
        ctx.world.world_objects[index].depth = DEPTH_ON_GROUND;
    }
    if get_obj(ctx, index).frames < DACTYL_SINK_FRAMES {
        let mut dactyl = get_obj(ctx, index);
        world_move_object(&mut dactyl);
        world_wrap_place(&mut dactyl);
        set_obj(ctx, index, dactyl);
        return dactyl_goes_on(ctx, index);
    }
    ctx.game.travel.dactyl_status &= !(DACTYLS_UNDER_WAY | DACTYLS_COME_DOWN);
    let mut dactyl = get_obj(ctx, index);
    dactyl.x_speed = 0;
    dactyl.y_speed = 0;
    world_put_object(
        &mut dactyl,
        i32::from(ctx.game.travel.dactyl.x),
        i32::from(ctx.game.travel.dactyl.y),
    );
    dactyl.frames = 0;
    dactyl.state = DACTYL_STANDS;
    set_obj(ctx, index, dactyl);
    set_picture(ctx, index, PICTURE_DACTYL_ON_GROUND);
    dactyl_goes_on(ctx, index)
}

fn dactyl_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let in_air = ctx.game.travel.dactyl_status & DACTYLS_UNDER_WAY != 0;
    let mut dactyl = get_obj(ctx, index);
    world_walker_look(
        &mut dactyl,
        if in_air { DEPTH_IN_AIR } else { DEPTH_ON_GROUND },
        4,
        0,
    );
    world_put_object(
        &mut dactyl,
        i32::from(ctx.game.travel.dactyl.x),
        i32::from(ctx.game.travel.dactyl.y),
    );
    dactyl.walk.way = WorldWay::Down as u8;
    ctx.world.world_map.dactyl_is_up = in_air;
    dactyl.state = if in_air { DACTYL_HOVERS } else { DACTYL_STANDS };
    set_obj(ctx, index, dactyl);
    let picture = if in_air {
        ctx.tables
            .world_dactyl_pictures
            .get(WorldWay::Down as usize)
            .copied()
            .unwrap_or(PICTURE_DACTYL_ON_GROUND)
    } else {
        PICTURE_DACTYL_ON_GROUND
    };
    set_picture(ctx, index, picture);
    dactyl_goes_on(ctx, index)
}

/// `WorldDactylRun`.
pub fn world_dactyl_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        DACTYL_BEGINS => dactyl_begins(ctx, index),
        DACTYL_STANDS => dactyl_stands(ctx, index),
        DACTYL_TAKES_OFF => dactyl_takes_off(ctx, index),
        DACTYL_HOVERS => dactyl_hovers(ctx, index),
        DACTYL_FLIES => dactyl_flies(ctx, index),
        DACTYL_LANDS => dactyl_lands(ctx, index),
        _ => false,
    }
}

/// `WorldShadowRun`.
pub fn world_dactyl_shadow_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let up = usize::from(ctx.world.world_map.dactyl_is_up);
    let look = ctx.tables.world_dactyl_shadows.get(up).copied().unwrap_or_default();
    let place = world_spot_below(ctx.game.travel.dactyl, i32::from(look.below));
    if get_obj(ctx, index).state == 0 {
        let mut shadow = get_obj(ctx, index);
        world_walker_look(&mut shadow, DEPTH_IN_AIR, 0, 0);
        shadow.state = 1;
        set_obj(ctx, index, shadow);
    }
    let mut shadow = get_obj(ctx, index);
    world_put_object(&mut shadow, i32::from(place.x), i32::from(place.y));
    set_obj(ctx, index, shadow);
    set_picture(ctx, index, look.picture as u8);
    world_picture_script(ctx, index);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::world::{DialCorner, DialSign};
    use crate::video::lines::Tile;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn era_place_uses_the_story_row_and_find_era_matches_world() {
        let mut fixture = Fixture::new();
        let places = [[0x1F0, 0x1F1, 0x1F2, 0x1F3, 0x1F4, 0x1F5, 0x1F6], [0x1F6, 0x1F5, 0x1F4, 0x1F3, 0x1F2, 0x1F1, 0x1F0]];
        let tables = WorldTables {
            dial_places: &places,
            ..WorldTables::minimal()
        };
        let fixture_ctx = fixture.ctx(&tables);
        fixture_ctx.world.world_map.number = 1;
        assert_eq!(world_epoch_era_place(&fixture_ctx, 1), 0x1F1);
        assert_eq!(world_epoch_find_era(&fixture_ctx), 1);
        fixture_ctx.game.story[PROGRESS] = 0xCC;
        assert_eq!(world_epoch_era_place(&fixture_ctx, 1), 0x1F5);
        assert_eq!(world_epoch_find_era(&fixture_ctx), 5);
    }

    #[test]
    fn epoch_picture_follows_can_fly_and_facing() {
        let mut fixture = Fixture::new();
        let pictures = [[2, 3, 4, 0], [1, 2, 3, 4]];
        let scripts = [0u16, 10, 20, 30, 40];
        let tables = WorldTables {
            world_epoch_pictures: &pictures,
            world_picture_scripts: &scripts,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        ctx.game.travel.epoch_status = 0;
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == 0)
            .unwrap_or(0);
        ctx.world.world_objects[index].walk.way = 2;
        world_epoch_show_picture(&mut ctx, index);
        assert_eq!(ctx.world.world_objects[index].picture_step, 40);
        ctx.game.travel.epoch_status = EPOCH_CAN_FLY;
        world_epoch_show_picture(&mut ctx, index);
        assert_eq!(ctx.world.world_objects[index].picture_step, 30);
    }

    #[test]
    fn dial_loads_colours_and_its_objects() {
        let mut fixture = Fixture::new();
        let colours = vec![1u16; 256];
        let ground: Vec<[u8; 32]> = vec![[0; 32]; 32];
        let ground_tiles = vec![Tile::default(); 32];
        let signs = [
            DialSign { x: 1, y: 2, lighting: 3, darkening: 4 },
            DialSign::default(),
            DialSign::default(),
            DialSign::default(),
            DialSign::default(),
            DialSign::default(),
            DialSign::default(),
        ];
        let tables = WorldTables {
            dial_colours: &colours,
            dial_ground: &ground,
            dial_ground_tiles: &ground_tiles,
            dial_signs: &signs,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_epoch_load_dial(&mut ctx);
        assert_eq!(ctx.picture.colours[209], 0x7FFF);
        assert_eq!(ctx.picture.colours[3], 1);
        let signs = ctx
            .world
            .world_objects
            .iter()
            .filter(|object| object.kind == WorldObjectKind::Sign as u8)
            .count();
        assert_eq!(signs, ERAS);
        let kinds: Vec<u8> = ctx
            .world
            .world_objects
            .iter()
            .filter(|object| object.kind != 0)
            .map(|object| object.kind)
            .collect();
        assert!(kinds.contains(&(WorldObjectKind::Needle as u8)));
        assert!(kinds.contains(&(WorldObjectKind::Ripple as u8)));
    }

    #[test]
    fn needle_window_is_a_beam_around_the_dial_middle() {
        let mut fixture = Fixture::new();
        let needle = [
            DialCorner { x: 0, y: -20 },
            DialCorner { x: 4, y: 20 },
            DialCorner { x: -4, y: 20 },
        ];
        let tables = WorldTables {
            dial_needle: &needle,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_draw_needle(&mut ctx, 0);
        let middle = DIAL_MIDDLE_Y as i32;
        let edge = ctx.picture.window_edge_at(0, middle);
        assert!(edge.left < edge.right);
        assert!(edge.left > DIAL_MIDDLE_X - 10.0);
        assert!(edge.right < DIAL_MIDDLE_X + 10.0);
        let empty = ctx.picture.window_edge_at(0, LINES_FIRST);
        assert!(empty.left >= empty.right);
    }

    #[test]
    fn era_name_step_only_writes_the_original_number_of_letters() {
        use crate::data::format::BlockSet;
        use crate::data::tables::Glyph;
        use crate::world::tables::TextData;
        let words = [0xA1u8; 14];
        let names = BlockSet::from_parts(vec![0, 14], &words);
        let glyphs = vec![Glyph::default(); 260];
        let widths = vec![8u8; 260];
        let era_names = [0u8];
        let tables = WorldTables {
            world_place_names: Some(&names),
            era_map_names: &era_names,
            text: TextData {
                glyphs: &glyphs,
                glyph_widths: &widths,
                ..TextData::empty()
            },
            ..WorldTables::minimal()
        };
        let mut fixture = Fixture::new();
        let mut ctx = fixture.ctx(&tables);
        world_draw_era_name(&mut ctx);
        // Twelve English letters are drawn, so a fourteen-letter name loses
        // its last two letters in the original's single step.
        assert_eq!(ctx.text.world_name.letters_in_line, 12);
        assert_eq!(ctx.text.world_name.stop, crate::world::text::TextStop::StepDone);
    }

    #[test]
    fn dial_buttons_still_work_after_a_choice_was_made() {
        use crate::input::pads::BUTTON_B;
        let mut fixture = Fixture::new();
        let places = [[
            0x1F0, 0x1F1, 0x1F2, 0x1F3, 0x1F4, 0x1F5, 0x1F6,
        ]];
        let tables = WorldTables {
            dial_places: &places,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == WorldObjectKind::Needle as u8)
            .unwrap_or(0);
        ctx.world.world_objects[index].kind = WorldObjectKind::Needle as u8;
        ctx.world.world_objects[index].state = 1;
        ctx.world.world_dial.era = 1;
        ctx.world.world_dial.goes_to = 1;
        ctx.world.world_dial.touched = ctx.touch_choice.number;
        ctx.game.travel.chosen_time = 0x1F1;
        ctx.world.world_map.main_state = WorldMainState::Scene;
        ctx.buttons.held = BUTTON_B;
        assert!(!world_epoch_needle(&mut ctx, index));
        assert_eq!(ctx.game.travel.chosen_time, STAY_IN_THIS_TIME);
    }

    #[test]
    fn ripple_gives_a_repeating_ground_from_the_dial_tiles() {
        let mut fixture = Fixture::new();
        let ground: Vec<[u8; 32]> = vec![[0; 32]; 32];
        let ground_tiles = vec![Tile::default(); 32];
        let tables = WorldTables {
            dial_ground: &ground,
            dial_ground_tiles: &ground_tiles,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == 0)
            .unwrap_or(0);
        assert!(!world_epoch_ripple(&mut ctx, index));
        assert!(ctx.picture.ground.on);
        assert_eq!(ctx.picture.ground.outside, GROUND_REPEATS);
        let edge = ctx.picture.ground_edge(0);
        assert!(edge.across_x != 0.0 || edge.across_y != 0.0);
    }
}


