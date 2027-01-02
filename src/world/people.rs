//! `world_people.h`: everybody on the world map on foot or on a craft:
//! `walker_steps.c`, `leader_walk.c`, `leader_boarding.c`,
//! `leader_place_triggers.c`, `follower_walk.c`, `follower_path.c`,
//! `follower_boarding.c`, `travel_change.c` and `place_watch.c`.

use crate::input::pads::{BUTTON_A, BUTTON_DOWN, BUTTON_LEFT, BUTTON_RIGHT, BUTTON_SELECT, BUTTON_UP, BUTTON_X, BUTTON_Y};
use crate::system::game::{member_there, Spot, PARTY};
use crate::world::context::WorldCtx;
use crate::world::geometry::{
    world_things_touch, world_way_across, world_way_down, world_wrap_x, world_wrap_y, world_whole,
};
use crate::world::objects::{world_move_object, world_put_object, world_spot_of, world_start_script};
use crate::world::types::*;

const TILE_DOTS: i32 = 8;
const NO_WAY: u8 = 0xFF;
const NO_WORLD_STEP: u16 = 0xFFFF;
const STORY_PROGRESS: usize = 0x000;

const LEADER_BOX: WorldBox = WorldBox {
    left: 8,
    right: 8,
    up: 8,
    down: 8,
};
const EPOCH_BOX: WorldBox = WorldBox {
    left: 0,
    right: 0,
    up: 0,
    down: 8,
};
const DACTYLS_BOX: WorldBox = WorldBox {
    left: 0,
    right: 0,
    up: 0,
    down: 8,
};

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

fn image_step(ctx: &WorldCtx<'_, '_>, number: u8) -> u16 {
    ctx.tables
        .world_picture_scripts
        .get(usize::from(number))
        .copied()
        .unwrap_or(0)
}

fn set_picture(ctx: &mut WorldCtx<'_, '_>, index: usize, number: u8) {
    let step = image_step(ctx, number);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.picture_step = step;
        object.picture_left = 0;
    }
}

// ---- walker_steps.c ----

/// `WorldTrailFill`.
pub fn world_trail_fill(ctx: &mut WorldCtx<'_, '_>) {
    let place = ctx.game.travel.walkers[0];
    ctx.world.world_map.trail = [place; TRAIL_PLACES];
    ctx.world.world_map.trail_at = 0;
}

/// `WorldTrailAdd`.
pub fn world_trail_add(ctx: &mut WorldCtx<'_, '_>, leader: &WorldObject) {
    let place = world_spot_of(leader);
    let at = usize::from(ctx.world.world_map.trail_at) % TRAIL_PLACES;
    if let Some(slot) = ctx.world.world_map.trail.get_mut(at) {
        *slot = place;
    }
    ctx.world.world_map.trail_at = ((at + 1) % TRAIL_PLACES) as u8;
}

/// `WorldTrailPlace`.
#[must_use]
pub fn world_trail_place(ctx: &WorldCtx<'_, '_>, back: usize) -> Spot {
    let at = usize::from(ctx.world.world_map.trail_at);
    let index = (at + TRAIL_PLACES - back) % TRAIL_PLACES;
    ctx.world
        .world_map
        .trail
        .get(index)
        .copied()
        .unwrap_or_default()
}

/// `WorldWalkerDepth`.
#[must_use]
pub fn world_walker_depth(ctx: &WorldCtx<'_, '_>) -> u8 {
    if ctx.world.is_world(0x1F5) {
        DEPTH_IN_AIR
    } else {
        DEPTH_ON_GROUND
    }
}

/// `world_craft_look` (`world_craft.h`): a look on the map or the screen
/// with palette 0 and the pictures' own tiles.
pub fn world_craft_look(object: &mut WorldObject, on_map: bool, depth: u8) {
    object.on_map = on_map;
    object.depth = depth;
    object.palette = 0;
    object.tile = 0;
    object.in_front = false;
    object.unsorted = false;
    object.large = false;
    object.stopped = false;
}

/// `world_spot_below` (`world_people.h`).
#[must_use]
pub fn world_spot_below(spot: Spot, dots: i32) -> Spot {
    Spot {
        x: spot.x,
        y: world_wrap_y(i32::from(spot.y) + dots) as u16,
    }
}

/// `WorldWalkerLook`.
pub fn world_walker_look(object: &mut WorldObject, depth: u8, palette: u8, tile: u16) {
    object.on_map = true;
    object.in_front = false;
    object.unsorted = false;
    object.stopped = false;
    object.large = false;
    object.depth = depth;
    object.palette = palette;
    object.tile = tile;
}

fn of_character(picture: u8, character: u8) -> u8 {
    if character == 6 {
        picture.wrapping_add(12)
    } else {
        picture
    }
}

/// `WorldWalkerShowWalking`.
pub fn world_walker_show_walking(ctx: &mut WorldCtx<'_, '_>, index: usize, character: u8) {
    let mut object = get_obj(ctx, index);
    let foot = usize::from(object.numbers[NUMBER_STEPS] & 1);
    let walking = ctx
        .tables
        .world_walking_pictures
        .get(usize::from(object.walk.way))
        .and_then(|row| row.get(foot))
        .copied()
        .unwrap_or(0);
    object.walk.moves = true;
    set_obj(ctx, index, object);
    let number = of_character(walking, character);
    set_picture(ctx, index, number);
}

/// `WorldWalkerShowStanding`.
pub fn world_walker_show_standing(ctx: &mut WorldCtx<'_, '_>, index: usize, character: u8) {
    let mut object = get_obj(ctx, index);
    let standing = ctx
        .tables
        .world_standing_pictures
        .get(usize::from(object.walk.way))
        .copied()
        .unwrap_or(0);
    object.walk.moves = false;
    set_obj(ctx, index, object);
    let number = of_character(standing, character);
    set_picture(ctx, index, number);
}

/// `WorldWalkerTurn`.
pub fn world_walker_turn(ctx: &mut WorldCtx<'_, '_>, index: usize, way: u8, character: u8) {
    let mut object = get_obj(ctx, index);
    if object.walk.moves && object.walk.way == way {
        return;
    }
    object.walk.way = way;
    set_obj(ctx, index, object);
    world_walker_show_walking(ctx, index, character);
}

/// `WorldWalkerIdles`.
pub fn world_walker_idles(ctx: &mut WorldCtx<'_, '_>, index: usize, member: usize, waiting_picture: u8) {
    const LONG_WAIT: u8 = 240;
    let frames = ctx
        .world
        .world_map
        .frames_idle
        .get(member)
        .copied()
        .unwrap_or(LONG_WAIT);
    if frames == LONG_WAIT {
        return;
    }
    let character = ctx.game.march.get(member).copied().unwrap_or(0);
    world_walker_show_standing(ctx, index, character);
    let next = frames.wrapping_add(1);
    if let Some(slot) = ctx.world.world_map.frames_idle.get_mut(member) {
        *slot = next;
    }
    if next == LONG_WAIT {
        set_picture(ctx, index, waiting_picture);
    }
}

/// `WorldGroundIsMarked`.
#[must_use]
pub fn world_ground_is_marked(ground: WorldGround) -> bool {
    (ground.above_left & ground.above_right & GROUND_MARKED) != 0
}

/// `WorldGroundBlocksWalking`.
#[must_use]
pub fn world_ground_blocks_walking(ground: WorldGround) -> bool {
    ((ground.above_left | ground.above_right) & GROUND_NO_WALKING) != 0
}

/// `WorldGroundRound`.
#[must_use]
pub fn world_ground_round(ctx: &WorldCtx<'_, '_>, x: i32, y: i32) -> WorldGround {
    let column = world_wrap_x(x) / TILE_DOTS;
    let row = world_wrap_y(y) / TILE_DOTS;
    WorldGround {
        above_left: crate::world::map::world_read_ground(ctx, column - 1, row - 1),
        above_right: crate::world::map::world_read_ground(ctx, column, row - 1),
        left: crate::world::map::world_read_ground(ctx, column - 1, row),
        right: crate::world::map::world_read_ground(ctx, column, row),
    }
}

/// `WorldGroundBelow`.
#[must_use]
pub fn world_ground_below(ctx: &WorldCtx<'_, '_>, x: i32, y: i32) -> WorldGround {
    let column = world_wrap_x(x) / TILE_DOTS;
    let row = world_wrap_y(y) / TILE_DOTS + 1;
    WorldGround {
        above_left: crate::world::map::world_read_ground(ctx, column - 1, row),
        above_right: crate::world::map::world_read_ground(ctx, column, row),
        left: 0,
        right: 0,
    }
}

/// `WorldWalkerSpeed`.
pub fn world_walker_speed(object: &mut WorldObject, way: u8) {
    object.x_speed = 0;
    object.y_speed = 0;
    match WorldWay::from_u8(way) {
        Some(WorldWay::Up) => object.y_speed = -WORLD_DOT,
        Some(WorldWay::Down) => object.y_speed = WORLD_DOT,
        Some(WorldWay::Left) => object.x_speed = -WORLD_DOT,
        Some(WorldWay::Right) => object.x_speed = WORLD_DOT,
        None => {}
    }
}

fn step_of(speed: i32) -> i32 {
    if speed == 0 {
        0
    } else if speed < 0 {
        -TILE_DOTS
    } else {
        TILE_DOTS
    }
}

/// `WorldTargetNextTile`.
pub fn world_target_next_tile(object: &mut WorldObject) {
    object.walk.target_x = world_wrap_x(world_whole(object.x) + step_of(object.x_speed)) as i16;
    object.walk.target_y = world_wrap_y(world_whole(object.y) + step_of(object.y_speed)) as i16;
}

/// `WorldAtTarget`.
#[must_use]
pub fn world_at_target(object: &WorldObject) -> bool {
    world_whole(object.x) == i32::from(object.walk.target_x)
        && world_whole(object.y) == i32::from(object.walk.target_y)
}

/// `WorldPictureGoesAlong`.
pub fn world_picture_goes_along(ctx: &mut WorldCtx<'_, '_>, object: &WorldObject) {
    let across = world_whole(object.x_speed);
    let down = world_whole(object.y_speed);
    crate::world::map::world_scroll_both(ctx, across, down);
    ctx.world.world_map.moved_x = across as i16;
    ctx.world.world_map.moved_y = down as i16;
}

/// `WorldPartyTileFromPlace`.
pub fn world_party_tile_from_place(ctx: &mut WorldCtx<'_, '_>) {
    ctx.game.arrival.x = (ctx.game.travel.walkers[0].x / TILE_DOTS as u16) as u8;
    ctx.game.arrival.y = (ctx.game.travel.walkers[0].y / TILE_DOTS as u16) as u8;
}

// ---- leader_walk.c ----

const LEADER_BEGINS: u8 = 0;
const LEADER_STANDS: u8 = 1;
const LEADER_STEPS: u8 = 2;

const WAITS_FOR_SCRIPT: u8 = 0;
const FOLLOWS_SCRIPT: u8 = 1;
const SCRIPT_IS_OVER: u8 = 2;

fn leader_steps(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut leader = get_obj(ctx, index);
    world_move_object(&mut leader);
    crate::world::objects::world_wrap_place(&mut leader);
    let across = world_whole(leader.x_speed);
    let down = world_whole(leader.y_speed);
    crate::world::map::world_scroll_both(ctx, across, down);
    ctx.world.world_map.moved_x = across as i16;
    ctx.world.world_map.moved_y = down as i16;
    let spot = world_spot_of(&leader);
    ctx.game.travel.walkers[0] = spot;
    ctx.game.arrival.x = (spot.x / TILE_DOTS as u16) as u8;
    ctx.game.arrival.y = (spot.y / TILE_DOTS as u16) as u8;
    set_obj(ctx, index, leader);
    crate::world::objects::world_picture_script(ctx, index);
    let leader = get_obj(ctx, index);
    if !world_at_target(&leader) {
        return false;
    }
    world_trail_add(ctx, &leader);
    ctx.world.world_objects[index].state = LEADER_STANDS;
    let ground = world_ground_round(
        ctx,
        i32::from(leader.walk.target_x),
        i32::from(leader.walk.target_y),
    );
    if world_ground_is_marked(ground) {
        ctx.game.travel.place_signs |= SIGN_LOOK | SIGN_ON_MARK;
    } else {
        ctx.game.travel.place_signs &= !SIGN_ON_MARK;
    }
    false
}

fn leader_orders_state(ctx: &mut WorldCtx<'_, '_>) -> u8 {
    const MEMBERS_CAN_CHANGE: u8 = 0x49;
    let held = ctx.buttons.held;
    if held & BUTTON_A != 0 && ctx.world.world_map.exit_found != NOTHING_FOUND {
        ctx.world.world_map.main_state = WorldMainState::Enters;
        return NO_WAY;
    }
    if held & BUTTON_X != 0 {
        ctx.world.world_map.main_state = WorldMainState::OpensMenu;
        return NO_WAY;
    }
    if held & BUTTON_Y != 0
        && ctx.game.story.get(STORY_PROGRESS).copied().unwrap_or(0) >= MEMBERS_CAN_CHANGE
    {
        ctx.world.world_map.main_state = WorldMainState::OpensExchange;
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

fn leader_stands(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const PICTURE_WAITING: u8 = 0xA2;
    if ctx.world.world_map.main_state != WorldMainState::Walks {
        crate::world::objects::world_picture_script(ctx, index);
        return false;
    }
    let way = leader_orders_state(ctx);
    if way == NO_WAY {
        world_walker_idles(ctx, index, 0, PICTURE_WAITING);
        crate::world::objects::world_picture_script(ctx, index);
        return false;
    }
    ctx.world.world_map.frames_idle[0] = 0;
    let mut leader = get_obj(ctx, index);
    world_walker_speed(&mut leader, way);
    world_target_next_tile(&mut leader);
    let target = (i32::from(leader.walk.target_x), i32::from(leader.walk.target_y));
    let blocked = world_ground_blocks_walking(world_ground_round(ctx, target.0, target.1));
    let character = ctx.game.march.first().copied().unwrap_or(0);
    if blocked {
        leader.x_speed = 0;
        leader.y_speed = 0;
        leader.walk.way = way;
        set_obj(ctx, index, leader);
        world_walker_show_standing(ctx, index, character);
        crate::world::objects::world_picture_script(ctx, index);
        return false;
    }
    set_obj(ctx, index, leader);
    world_walker_turn(ctx, index, way, character);
    ctx.world.world_map.frames_still = 0;
    ctx.world.world_objects[index].state = LEADER_STEPS;
    leader_steps(ctx, index)
}

fn leader_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let place = ctx.game.travel.walkers[0];
    let depth = world_walker_depth(ctx);
    let mut leader = get_obj(ctx, index);
    world_walker_look(&mut leader, depth, 4, 0);
    world_put_object(&mut leader, i32::from(place.x), i32::from(place.y));
    leader.x_speed = 0;
    leader.y_speed = 0;
    leader.numbers[NUMBER_STEPS] = 0;
    leader.walk.way = ctx.game.arrival.facing & 3;
    set_obj(ctx, index, leader);
    world_party_tile_from_place(ctx);
    world_trail_fill(ctx);
    let character = ctx.game.march.first().copied().unwrap_or(0);
    world_walker_show_standing(ctx, index, character);
    if world_ground_is_marked(world_ground_round(ctx, i32::from(place.x), i32::from(place.y))) {
        ctx.game.travel.place_signs |= SIGN_LOOK | SIGN_ON_MARK;
    }
    ctx.world.world_objects[index].state = LEADER_STANDS;
    leader_stands(ctx, index)
}

fn leader_by_pad(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        LEADER_BEGINS => leader_begins(ctx, index),
        LEADER_STANDS => leader_stands(ctx, index),
        LEADER_STEPS => leader_steps(ctx, index),
        _ => false,
    }
}

fn leader_by_script(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        WAITS_FOR_SCRIPT => {
            let script = ctx.world.world_map.walker_scripts[0];
            if script == NO_WORLD_STEP {
                return false;
            }
            let mut leader = get_obj(ctx, index);
            leader.step = script;
            leader.wait = 0;
            leader.command_state = 0;
            set_obj(ctx, index, leader);
            let over = crate::world::script::world_run_script(ctx, index);
            ctx.world.world_objects[index].state = if over { SCRIPT_IS_OVER } else { FOLLOWS_SCRIPT };
        }
        FOLLOWS_SCRIPT => {
            if crate::world::script::world_run_script(ctx, index) {
                ctx.world.world_objects[index].state = SCRIPT_IS_OVER;
            }
            let leader = get_obj(ctx, index);
            ctx.game.travel.walkers[0] = world_spot_of(&leader);
        }
        SCRIPT_IS_OVER => {}
        _ => {}
    }
    false
}

fn leader_on_foot(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.world.world_map.main_state != WorldMainState::Walks
        && ctx.world.world_map.main_state != WorldMainState::Begins
    {
        crate::world::objects::world_picture_script(ctx, index);
        return false;
    }
    if ctx.game.travel.guidance == WorldGuidance::LedByPad as u8 {
        leader_by_pad(ctx, index)
    } else {
        leader_by_script(ctx, index)
    }
}

/// `WorldLeaderRun`.
pub fn world_leader_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if !member_there(ctx.game, 0) {
        return false;
    }
    if ctx.game.travel.by != ctx.game.travel.by_before
        || ctx.game.travel.guidance != ctx.game.travel.guidance_before
    {
        ctx.world.world_objects[index].state = 0;
    }
    match WorldTravelBy::from_u8(ctx.game.travel.by) {
        Some(WorldTravelBy::Foot) => leader_on_foot(ctx, index),
        Some(WorldTravelBy::Nothing) => false,
        Some(WorldTravelBy::Epoch) => {
            ctx.game.travel.walkers[0] = ctx.game.travel.epoch;
            false
        }
        Some(WorldTravelBy::Dactyls) => {
            ctx.game.travel.walkers[0] = ctx.game.travel.dactyl;
            false
        }
        Some(WorldTravelBy::GettingOn) => world_leader_boards(ctx, index),
        Some(WorldTravelBy::GettingOff) => world_leader_leaves_craft(ctx, index),
        None => false,
    }
}

// ---- leader_boarding.c ----

const BOARDING_BEGINS: u8 = 0;
const WALKS_DOWN: u8 = 1;
const WALKS_ACROSS: u8 = 2;
const IS_ABOARD: u8 = 3;

/// `WorldCraftCountBoarder`.
pub fn world_craft_count_boarder(ctx: &mut WorldCtx<'_, '_>) {
    if ctx.game.travel.craft == WorldTravelBy::Epoch as u8 {
        ctx.game.travel.epoch_status = ctx.game.travel.epoch_status.wrapping_add(1);
    } else if ctx.game.travel.craft == WorldTravelBy::Dactyls as u8 {
        ctx.game.travel.dactyl_status = ctx.game.travel.dactyl_status.wrapping_add(1);
    }
}

fn leader_moves(ctx: &mut WorldCtx<'_, '_>, mut leader: WorldObject) -> WorldObject {
    world_move_object(&mut leader);
    crate::world::objects::world_wrap_place(&mut leader);
    let across = world_whole(leader.x_speed);
    let down = world_whole(leader.y_speed);
    crate::world::map::world_scroll_both(ctx, across, down);
    ctx.world.world_map.moved_x = across as i16;
    ctx.world.world_map.moved_y = down as i16;
    let spot = world_spot_of(&leader);
    ctx.game.travel.walkers[0] = spot;
    ctx.game.arrival.x = (spot.x / TILE_DOTS as u16) as u8;
    ctx.game.arrival.y = (spot.y / TILE_DOTS as u16) as u8;
    leader
}

fn leader_heads(ctx: &mut WorldCtx<'_, '_>, index: usize, distance: i32, back: u8, forth: u8) {
    let mut leader = get_obj(ctx, index);
    if distance == 0 {
        leader.x_speed = 0;
        leader.y_speed = 0;
    } else {
        let way = if distance < 0 { back } else { forth };
        leader.walk.way = way;
        world_walker_speed(&mut leader, way);
    }
    set_obj(ctx, index, leader);
    let character = ctx.game.march.first().copied().unwrap_or(0);
    world_walker_show_walking(ctx, index, character);
}

fn walks_down(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let leader = get_obj(ctx, index);
    let leader = leader_moves(ctx, leader);
    set_obj(ctx, index, leader);
    crate::world::objects::world_picture_script(ctx, index);
    let leader = get_obj(ctx, index);
    if world_whole(leader.y) == i32::from(leader.walk.target_y) {
        ctx.world.world_objects[index].state = WALKS_ACROSS;
        let distance = world_way_across(world_whole(leader.x), i32::from(leader.walk.target_x));
        leader_heads(ctx, index, distance, WorldWay::Left as u8, WorldWay::Right as u8);
    }
    false
}

fn walks_across(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let leader = get_obj(ctx, index);
    let leader = leader_moves(ctx, leader);
    set_obj(ctx, index, leader);
    crate::world::objects::world_picture_script(ctx, index);
    let leader = get_obj(ctx, index);
    if world_whole(leader.x) == i32::from(leader.walk.target_x) {
        ctx.world.world_objects[index].state = IS_ABOARD;
        world_craft_count_boarder(ctx);
    }
    false
}

fn boarding_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let craft = if ctx.game.travel.craft == WorldTravelBy::Epoch as u8 {
        ctx.game.travel.epoch
    } else {
        ctx.game.travel.dactyl
    };
    let mut leader = get_obj(ctx, index);
    leader.walk.target_x = craft.x as i16;
    leader.walk.target_y = craft.y as i16;
    leader.state = WALKS_DOWN;
    set_obj(ctx, index, leader);
    let distance = world_way_down(world_whole(get_obj(ctx, index).y), i32::from(craft.y));
    leader_heads(ctx, index, distance, WorldWay::Up as u8, WorldWay::Down as u8);
    walks_down(ctx, index)
}

/// `WorldLeaderBoards`.
pub fn world_leader_boards(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        BOARDING_BEGINS => boarding_begins(ctx, index),
        WALKS_DOWN => walks_down(ctx, index),
        WALKS_ACROSS => walks_across(ctx, index),
        _ => false,
    }
}

/// `WorldLeaderLeavesCraft`.
pub fn world_leader_leaves_craft(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let place = if ctx.game.travel.craft == WorldTravelBy::Epoch as u8 {
        let place = ctx.game.travel.epoch;
        ctx.game.travel.epoch_status = ctx.game.travel.epoch_status.wrapping_sub(1);
        place
    } else if ctx.game.travel.craft == WorldTravelBy::Dactyls as u8 {
        let place = ctx.game.travel.dactyl;
        ctx.game.travel.dactyl_status = ctx.game.travel.dactyl_status.wrapping_sub(1);
        place
    } else {
        return false;
    };
    let mut leader = get_obj(ctx, index);
    leader.state = 0;
    world_put_object(&mut leader, i32::from(place.x), i32::from(place.y));
    leader.numbers[NUMBER_STEPS] = 0;
    set_obj(ctx, index, leader);
    ctx.game.travel.walkers[0] = place;
    ctx.game.arrival.facing = WorldWay::Down as u8;
    world_party_tile_from_place(ctx);
    false
}

// ---- leader_place_triggers.c ----

fn hand_over_to_script(ctx: &mut WorldCtx<'_, '_>) {
    let script = crate::world::map::world_read_event_script(ctx);
    let _ = world_start_script(ctx, script);
    ctx.world.world_map.walker_scripts.fill(NO_WORLD_STEP);
    if let Ok(index) = usize::try_from(ctx.world.world_map.event_found)
        && let Some(event) = ctx.world.world_map.events.get_mut(index)
    {
        event.on = false;
    }
    ctx.world.world_map.event_over = false;
    ctx.game.travel.guidance = WorldGuidance::LedByScript as u8;
}

/// `WorldPlaceTriggersRun`.
pub fn world_place_triggers_run(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.world_map.place_name = 0;
    if ctx.world.world_map.exit_found != NOTHING_FOUND {
        crate::world::map::world_read_exit_name(ctx);
    }
    if ctx.world.world_map.event_found != NOTHING_FOUND {
        hand_over_to_script(ctx);
    } else if ctx.world.world_map.exit_found == NOTHING_FOUND
        && ctx.world.world_map.mark_found != NOTHING_FOUND
    {
        crate::world::map::world_read_mark(ctx);
        ctx.world.world_map.main_state = WorldMainState::Rests;
    }
}

// ---- place_watch.c ----

fn stand_on_nothing(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.world_map.exit_found = NOTHING_FOUND;
    ctx.world.world_map.event_found = NOTHING_FOUND;
    ctx.world.world_map.mark_found = NOTHING_FOUND;
}

fn find_places(ctx: &mut WorldCtx<'_, '_>) {
    const BIG_TILE: u16 = 16;
    let (exits, events, marks) = match ctx.world.record(ctx.tables) {
        Some(record) => (usize::from(record.exits), usize::from(record.events), usize::from(record.marks)),
        None => (0, 0, 0),
    };
    let x = ctx.game.travel.walkers[0].x / BIG_TILE;
    let y = ctx.game.travel.walkers[0].y / BIG_TILE;
    stand_on_nothing(ctx);
    for n in 0..exits.min(ctx.world.world_map.exits.len()) {
        if ctx.world.world_map.exit_found != NOTHING_FOUND {
            break;
        }
        let way_out = ctx.world.world_map.exits[n];
        if way_out.on && u16::from(way_out.x) == x && u16::from(way_out.y) == y {
            ctx.world.world_map.exit_found = n as i16;
        }
    }
    for n in 0..events.min(ctx.world.world_map.events.len()) {
        if ctx.world.world_map.event_found != NOTHING_FOUND {
            break;
        }
        let event = ctx.world.world_map.events[n];
        if event.on && u16::from(event.x) == x && u16::from(event.y) == y {
            ctx.world.world_map.event_found = n as i16;
        }
    }
    for n in 0..marks.min(ctx.world.world_map.marks.len()) {
        if ctx.world.world_map.mark_found != NOTHING_FOUND {
            break;
        }
        let mark = ctx.world.world_map.marks[n];
        if mark.on && u16::from(mark.x) == x && u16::from(mark.y) == y {
            ctx.world.world_map.mark_found = n as i16;
        }
    }
}

fn watch_walking(ctx: &mut WorldCtx<'_, '_>) {
    if ctx.game.travel.place_signs & SIGN_LOOK != 0 {
        ctx.game.travel.place_signs &= !SIGN_LOOK;
        find_places(ctx);
        world_place_triggers_run(ctx);
    }
    if ctx.game.travel.place_signs & SIGN_ON_MARK == 0 {
        ctx.world.world_map.place_name = 0;
        stand_on_nothing(ctx);
    }
}

/// `WorldPlaceWatchRun`.
pub fn world_place_watch_run(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    ctx.game.travel.guidance_before = ctx.game.travel.guidance;
    if ctx.game.travel.guidance == WorldGuidance::LedByPad as u8 {
        watch_walking(ctx);
    } else if ctx.world.world_map.event_over {
        ctx.game.travel.guidance = WorldGuidance::LedByPad as u8;
        stand_on_nothing(ctx);
    }
    false
}

// ---- follower_walk.c ----

const FOLLOWER_BEGINS: u8 = 0;
const FOLLOWER_WAITS: u8 = 1;
const FOLLOWER_WALKS: u8 = 2;
const PLAN_FRAMES: u16 = 8;

fn which(object: &WorldObject) -> usize {
    usize::from(object.numbers[NUMBER_WHICH])
}

fn character_of(ctx: &WorldCtx<'_, '_>, follower: &WorldObject) -> u8 {
    ctx.game.march.get(which(follower)).copied().unwrap_or(0)
}

/// `WorldFollowerShowStanding`.
pub fn world_follower_show_standing(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let character = character_of(ctx, &get_obj(ctx, index));
    world_walker_show_standing(ctx, index, character);
}

fn raw_distance(from_whole: i32, target: i16) -> u16 {
    (target as u16).wrapping_sub(from_whole as u16)
}

fn begin_leg(ctx: &mut WorldCtx<'_, '_>, index: usize, across: bool) {
    let follower = get_obj(ctx, index);
    let way = if across {
        if raw_distance(world_whole(follower.x), follower.walk.target_x) & 0x8000 != 0 {
            WorldWay::Left as u8
        } else {
            WorldWay::Right as u8
        }
    } else if raw_distance(world_whole(follower.y), follower.walk.target_y) & 0x8000 != 0 {
        WorldWay::Up as u8
    } else {
        WorldWay::Down as u8
    };
    let member = which(&follower);
    if let Some(slot) = ctx.world.world_map.frames_idle.get_mut(member) {
        *slot = 0;
    }
    let mut follower = get_obj(ctx, index);
    world_walker_speed(&mut follower, way);
    set_obj(ctx, index, follower);
    let character = character_of(ctx, &get_obj(ctx, index));
    world_walker_turn(ctx, index, way, character);
}

/// `WorldFollowerSetsOut`.
pub fn world_follower_sets_out(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let across = get_obj(ctx, index).walk.across_first;
    begin_leg(ctx, index, across);
}

fn goes_across(follower: &WorldObject) -> bool {
    follower.x_speed != 0
}

/// `WorldFollowerWalks`: true when it stands at the end of the last leg.
pub fn world_follower_walks(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let follower = get_obj(ctx, index);
    let across = goes_across(&follower);
    let there = if across {
        world_whole(follower.x) == i32::from(follower.walk.target_x)
    } else {
        world_whole(follower.y) == i32::from(follower.walk.target_y)
    };
    if !there {
        let mut follower = get_obj(ctx, index);
        world_move_object(&mut follower);
        crate::world::objects::world_wrap_place(&mut follower);
        set_obj(ctx, index, follower);
        return false;
    }
    let mut follower = get_obj(ctx, index);
    follower.walk.legs = follower.walk.legs.wrapping_sub(1);
    let legs = follower.walk.legs;
    set_obj(ctx, index, follower);
    if legs == 0 {
        return true;
    }
    begin_leg(ctx, index, !across);
    false
}

fn is_near(ctx: &WorldCtx<'_, '_>, follower: &WorldObject) -> bool {
    // The original box test does not wrap across the map's edges.
    const NEAR: u16 = 16;
    let reach = NEAR * which(follower) as u16;
    let leader = ctx.game.travel.walkers[0];
    let x = world_whole(follower.x) as u16;
    let y = world_whole(follower.y) as u16;
    let low_y = y.wrapping_sub(reach);
    let high_y = y.wrapping_add(reach).wrapping_add(1);
    if leader.y < low_y || leader.y >= high_y {
        return false;
    }
    let low_x = x.wrapping_sub(reach);
    let high_x = x.wrapping_add(reach).wrapping_add(1);
    leader.x >= low_x && leader.x < high_x
}

/// `WorldFollowerTargetTrail`.
pub fn world_follower_target_trail(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let follower = get_obj(ctx, index);
    let place = world_trail_place(ctx, which(&follower));
    let mut follower = get_obj(ctx, index);
    follower.walk.target_x = place.x as i16;
    follower.walk.target_y = place.y as i16;
    set_obj(ctx, index, follower);
}

fn follower_walks(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if world_follower_walks(ctx, index) {
        ctx.world.world_objects[index].state = FOLLOWER_WAITS;
        world_follower_show_standing(ctx, index);
    }
    crate::world::objects::world_picture_script(ctx, index);
    false
}

fn follower_waits(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const FIRST_PICTURE_WAITING: u8 = 0xA3;
    let follower = get_obj(ctx, index);
    let member = which(&follower);
    if follower.frames >= PLAN_FRAMES {
        ctx.world.world_objects[index].frames = 0;
        let follower = get_obj(ctx, index);
        if !is_near(ctx, &follower) {
            world_follower_target_trail(ctx, index);
            world_follower_plan(ctx, index);
            world_follower_sets_out(ctx, index);
            ctx.world.world_objects[index].state = FOLLOWER_WALKS;
            return follower_walks(ctx, index);
        }
    }
    let waiting = FIRST_PICTURE_WAITING + (member as u8).saturating_sub(1);
    world_walker_idles(ctx, index, member, waiting);
    crate::world::objects::world_picture_script(ctx, index);
    false
}

fn follower_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let member = which(&get_obj(ctx, index));
    let place = ctx.game.travel.walkers[0];
    let depth = world_walker_depth(ctx);
    let mut follower = get_obj(ctx, index);
    world_walker_look(&mut follower, depth, 4 + member as u8, (32 * member) as u16);
    world_put_object(&mut follower, i32::from(place.x), i32::from(place.y));
    follower.x_speed = 0;
    follower.y_speed = 0;
    follower.frames = 0;
    follower.walk.way = ctx.game.arrival.facing & 3;
    follower.numbers[NUMBER_STEPS] = 0;
    set_obj(ctx, index, follower);
    world_follower_show_standing(ctx, index);
    ctx.world.world_objects[index].state = FOLLOWER_WAITS;
    follower_waits(ctx, index)
}

fn plans_anew(follower: &WorldObject) -> bool {
    let place = world_whole(if goes_across(follower) {
        follower.x
    } else {
        follower.y
    });
    follower.frames >= PLAN_FRAMES && place % TILE_DOTS == 0
}

fn follower_by_pad(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        FOLLOWER_BEGINS => follower_begins(ctx, index),
        FOLLOWER_WAITS => follower_waits(ctx, index),
        FOLLOWER_WALKS => {
            if plans_anew(&get_obj(ctx, index)) {
                ctx.world.world_objects[index].state = FOLLOWER_WAITS;
                return follower_waits(ctx, index);
            }
            follower_walks(ctx, index)
        }
        _ => false,
    }
}

fn follower_by_script(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let member = which(&get_obj(ctx, index));
    match get_obj(ctx, index).state {
        WAITS_FOR_SCRIPT => {
            let script = ctx
                .world
                .world_map
                .walker_scripts
                .get(member)
                .copied()
                .unwrap_or(NO_WORLD_STEP);
            if script == NO_WORLD_STEP {
                return false;
            }
            let mut follower = get_obj(ctx, index);
            follower.step = script;
            follower.wait = 0;
            follower.command_state = 0;
            set_obj(ctx, index, follower);
            let over = crate::world::script::world_run_script(ctx, index);
            ctx.world.world_objects[index].state = if over { SCRIPT_IS_OVER } else { FOLLOWS_SCRIPT };
        }
        FOLLOWS_SCRIPT => {
            if crate::world::script::world_run_script(ctx, index) {
                ctx.world.world_objects[index].state = SCRIPT_IS_OVER;
            }
            let follower = get_obj(ctx, index);
            if let Some(slot) = ctx.game.travel.walkers.get_mut(member) {
                *slot = world_spot_of(&follower);
            }
        }
        SCRIPT_IS_OVER => {}
        _ => {}
    }
    false
}

fn follower_on_foot(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if ctx.world.world_map.main_state != WorldMainState::Walks
        && ctx.world.world_map.main_state != WorldMainState::Begins
    {
        world_follower_show_standing(ctx, index);
        crate::world::objects::world_picture_script(ctx, index);
        return false;
    }
    if ctx.game.travel.guidance == WorldGuidance::LedByPad as u8 {
        follower_by_pad(ctx, index)
    } else {
        follower_by_script(ctx, index)
    }
}

/// `WorldFollowerRun`.
pub fn world_follower_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let member = which(&get_obj(ctx, index));
    if !member_there(ctx.game, member) {
        return false;
    }
    if ctx.game.travel.by != ctx.game.travel.by_before
        || ctx.game.travel.guidance != ctx.game.travel.guidance_before
    {
        ctx.world.world_objects[index].state = 0;
    }
    match WorldTravelBy::from_u8(ctx.game.travel.by) {
        Some(WorldTravelBy::Foot) => follower_on_foot(ctx, index),
        Some(WorldTravelBy::Nothing | WorldTravelBy::Epoch | WorldTravelBy::Dactyls) | None => false,
        Some(WorldTravelBy::GettingOn) => world_follower_boards(ctx, index),
        Some(WorldTravelBy::GettingOff) => world_follower_leaves_craft(ctx, index),
    }
}

// ---- follower_path.c ----

#[derive(Clone, Copy, Debug, Default)]
struct WaysBlocked {
    across_first: bool,
    down_first: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct WalkerTile {
    column: u8,
    row: u8,
}

fn cannot_walk(ctx: &WorldCtx<'_, '_>, column: u8, row: u8) -> bool {
    (crate::world::map::world_read_ground(ctx, i32::from(column), i32::from(row))
        & GROUND_NO_WALKING)
        != 0
}

/// The original tries a leg across in 8-bit tile coordinates: the sign of an
/// 8-bit difference chooses the way, so a distance of 128 tiles or more goes
/// the wrong way, and the tile bytes run round 255 rather than the world.
fn blocked_across(ctx: &WorldCtx<'_, '_>, walker: &mut WalkerTile, to_column: u8) -> bool {
    walker.row = walker.row.wrapping_sub(1);
    let goal = to_column;
    let way = (goal.wrapping_sub(walker.column)) as i8;
    if way != 0 {
        loop {
            if way < 0 {
                walker.column = walker.column.wrapping_sub(1);
            } else {
                walker.column = walker.column.wrapping_add(1);
            }
            if cannot_walk(ctx, walker.column, walker.row) {
                walker.row = walker.row.wrapping_add(1);
                return true;
            }
            if walker.column == goal {
                break;
            }
        }
    }
    walker.row = walker.row.wrapping_add(1);
    false
}

/// The same for a leg up or down, checking the walker's own column and the one
/// before it.
fn blocked_down(ctx: &WorldCtx<'_, '_>, walker: &mut WalkerTile, to_row: u8) -> bool {
    walker.row = walker.row.wrapping_sub(1);
    let goal = to_row.wrapping_sub(1);
    let way = (goal.wrapping_sub(walker.row)) as i8;
    if way != 0 {
        loop {
            if way < 0 {
                walker.row = walker.row.wrapping_sub(1);
            } else {
                walker.row = walker.row.wrapping_add(1);
            }
            if cannot_walk(ctx, walker.column.wrapping_sub(1), walker.row)
                || cannot_walk(ctx, walker.column, walker.row)
            {
                walker.row = walker.row.wrapping_add(1);
                return true;
            }
            if walker.row == goal {
                break;
            }
        }
    }
    walker.row = walker.row.wrapping_add(1);
    false
}

fn try_ways(ctx: &WorldCtx<'_, '_>, from: Spot, to: Spot) -> WaysBlocked {
    let from_column = ((from.x as u32) >> 3) as u8;
    let from_row = ((from.y as u32) >> 3) as u8;
    let to_column = ((to.x as u32) >> 3) as u8;
    let to_row = ((to.y as u32) >> 3) as u8;
    let mut walker = WalkerTile {
        column: from_column,
        row: from_row,
    };
    let across_first = blocked_across(ctx, &mut walker, to_column)
        || blocked_down(ctx, &mut walker, to_row);
    let mut walker = WalkerTile {
        column: from_column,
        row: from_row,
    };
    let down_first =
        blocked_down(ctx, &mut walker, to_row) || blocked_across(ctx, &mut walker, to_column);
    WaysBlocked {
        across_first,
        down_first,
    }
}

fn size_of_u16(number: u16) -> u16 {
    if number & 0x8000 != 0 {
        number.wrapping_neg()
    } else {
        number
    }
}

fn plan_free(follower: &mut WorldObject) {
    let across = size_of_u16(raw_distance(world_whole(follower.x), follower.walk.target_x));
    let down = size_of_u16(raw_distance(world_whole(follower.y), follower.walk.target_y));
    follower.walk.legs = if across == 0 || down == 0 { 1 } else { 2 };
    follower.walk.across_first = across > down;
}

fn plan_by(follower: &mut WorldObject, blocked: WaysBlocked) {
    if !blocked.across_first && !blocked.down_first {
        plan_free(follower);
        return;
    }
    follower.walk.legs = 2;
    follower.walk.across_first = blocked.down_first;
}

fn plan_along_trail(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let follower = get_obj(ctx, index);
    for back in 1..=TRAIL_PLACES {
        let place = world_trail_place(ctx, back);
        let blocked = try_ways(ctx, world_spot_of(&follower), place);
        if !blocked.across_first || !blocked.down_first {
            let mut follower = get_obj(ctx, index);
            follower.walk.target_x = (i32::from(place.x) / TILE_DOTS * TILE_DOTS) as i16;
            follower.walk.target_y = (i32::from(place.y) / TILE_DOTS * TILE_DOTS) as i16;
            plan_by(&mut follower, blocked);
            set_obj(ctx, index, follower);
            return;
        }
    }
    world_follower_target_trail(ctx, index);
    let mut follower = get_obj(ctx, index);
    plan_free(&mut follower);
    set_obj(ctx, index, follower);
}

/// `WorldFollowerPlan`.
pub fn world_follower_plan(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let follower = get_obj(ctx, index);
    let blocked = try_ways(ctx, world_spot_of(&follower), ctx.game.travel.walkers[0]);
    if blocked.across_first && blocked.down_first {
        plan_along_trail(ctx, index);
    } else {
        let mut follower = get_obj(ctx, index);
        plan_by(&mut follower, blocked);
        set_obj(ctx, index, follower);
    }
}

// ---- follower_boarding.c ----

const F_BOARDING_BEGINS: u8 = 0;
const F_WALKS_THERE: u8 = 1;
const F_IS_ABOARD: u8 = 2;

fn walks_there(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    if world_follower_walks(ctx, index) {
        let here = world_spot_of(&get_obj(ctx, index));
        let party = ctx.game.travel.walkers[0];
        if here.x == party.x && here.y == party.y {
            world_craft_count_boarder(ctx);
            ctx.world.world_objects[index].state = F_IS_ABOARD;
        } else {
            ctx.world.world_objects[index].state = F_BOARDING_BEGINS;
            world_follower_show_standing(ctx, index);
        }
    }
    crate::world::objects::world_picture_script(ctx, index);
    false
}

fn follower_boarding_begins(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let party = ctx.game.travel.walkers[0];
    let mut follower = get_obj(ctx, index);
    follower.walk.target_x = (i32::from(party.x) / TILE_DOTS * TILE_DOTS) as i16;
    follower.walk.target_y = (i32::from(party.y) / TILE_DOTS * TILE_DOTS) as i16;
    set_obj(ctx, index, follower);
    world_follower_plan(ctx, index);
    world_follower_sets_out(ctx, index);
    ctx.world.world_objects[index].state = F_WALKS_THERE;
    walks_there(ctx, index)
}

/// `WorldFollowerBoards`.
pub fn world_follower_boards(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match get_obj(ctx, index).state {
        F_BOARDING_BEGINS => follower_boarding_begins(ctx, index),
        F_WALKS_THERE => walks_there(ctx, index),
        _ => false,
    }
}

/// `WorldFollowerLeavesCraft`.
pub fn world_follower_leaves_craft(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    let mut follower = get_obj(ctx, index);
    if ctx.game.travel.craft == WorldTravelBy::Epoch as u8 {
        world_put_object(
            &mut follower,
            i32::from(ctx.game.travel.epoch.x),
            i32::from(ctx.game.travel.epoch.y),
        );
        ctx.game.travel.epoch_status = ctx.game.travel.epoch_status.wrapping_sub(1);
    } else if ctx.game.travel.craft == WorldTravelBy::Dactyls as u8 {
        world_put_object(
            &mut follower,
            i32::from(ctx.game.travel.dactyl.x),
            i32::from(ctx.game.travel.dactyl.y),
        );
        ctx.game.travel.dactyl_status = ctx.game.travel.dactyl_status.wrapping_sub(1);
    } else {
        return false;
    }
    follower.state = 0;
    set_obj(ctx, index, follower);
    false
}

// ---- travel_change.c ----

/// `WorldEpochInReach`.
#[must_use]
pub fn world_epoch_in_reach(ctx: &WorldCtx<'_, '_>) -> bool {
    let travel = &ctx.game.travel;
    travel.epoch_status & EPOCH_THERE != 0
        && ctx.world.is_world(travel.world_of_epoch)
        && world_things_touch(travel.walkers[0], &LEADER_BOX, travel.epoch, &EPOCH_BOX)
}

/// `WorldDactylsInReach`.
#[must_use]
pub fn world_dactyls_in_reach(ctx: &WorldCtx<'_, '_>) -> bool {
    const WORLD_OF_DACTYLS: u16 = 0x1F3;
    let travel = &ctx.game.travel;
    travel.dactyl_status & DACTYLS_THERE != 0
        && ctx.world.is_world(WORLD_OF_DACTYLS)
        && world_things_touch(travel.walkers[0], &LEADER_BOX, travel.dactyl, &DACTYLS_BOX)
}

fn forget_places(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.world_map.place_name = 0;
    ctx.world.world_map.place_name_again = false;
    ctx.world.world_map.exit_found = NOTHING_FOUND;
    ctx.world.world_map.event_found = NOTHING_FOUND;
    ctx.world.world_map.mark_found = NOTHING_FOUND;
    ctx.game.travel.place_signs = 0;
}

fn get_on(ctx: &mut WorldCtx<'_, '_>, craft: WorldTravelBy) {
    forget_places(ctx);
    ctx.game.travel.craft = craft as u8;
    ctx.game.travel.by = WorldTravelBy::GettingOn as u8;
}

fn on_foot(ctx: &mut WorldCtx<'_, '_>) {
    const STORY_EPOCH_SCENE: u8 = 0xD2;
    if ctx.buttons.held & BUTTON_A == 0 {
        return;
    }
    if world_epoch_in_reach(ctx) {
        if ctx.game.story.get(STORY_PROGRESS).copied().unwrap_or(0) == STORY_EPOCH_SCENE {
            ctx.world.world_map.main_state = WorldMainState::Scene;
            let _ = crate::world::objects::world_start_engine_script(
                ctx,
                crate::data::tables::WorldEngineScript::EpochFirstFound,
            );
        } else {
            get_on(ctx, WorldTravelBy::Epoch);
        }
    } else if world_dactyls_in_reach(ctx) {
        get_on(ctx, WorldTravelBy::Dactyls);
    }
}

fn craft_status(ctx: &WorldCtx<'_, '_>) -> u8 {
    match WorldTravelBy::from_u8(ctx.game.travel.craft) {
        Some(WorldTravelBy::Epoch) => ctx.game.travel.epoch_status,
        Some(WorldTravelBy::Dactyls) => ctx.game.travel.dactyl_status,
        _ => 0,
    }
}

fn getting_on(ctx: &mut WorldCtx<'_, '_>) {
    let mut members = 0u8;
    for place in 0..PARTY {
        members = members.wrapping_add(u8::from(member_there(ctx.game, place)));
    }
    if ctx.game.travel.craft != 0 && (craft_status(ctx) & ABOARD) == members {
        ctx.game.travel.by = ctx.game.travel.craft;
    }
}

fn getting_off(ctx: &mut WorldCtx<'_, '_>) {
    if ctx.game.travel.craft != 0 && (craft_status(ctx) & ABOARD) == 0 {
        ctx.game.travel.by = WorldTravelBy::Foot as u8;
        ctx.game.travel.craft = 0;
    }
}

/// `WorldTravelRun`.
pub fn world_travel_run(ctx: &mut WorldCtx<'_, '_>, _index: usize) -> bool {
    if (ctx.world.world_map.main_state != WorldMainState::Walks
        && ctx.world.world_map.main_state != WorldMainState::Begins)
        || ctx.game.travel.guidance != WorldGuidance::LedByPad as u8
    {
        return false;
    }
    ctx.game.travel.by_before = ctx.game.travel.by;
    match WorldTravelBy::from_u8(ctx.game.travel.by) {
        Some(WorldTravelBy::Foot) => on_foot(ctx),
        Some(WorldTravelBy::Nothing) | None => {}
        Some(WorldTravelBy::Epoch) => {
            if ctx.game.travel.epoch_status & EPOCH_UNDER_WAY == 0 {
                ctx.game.travel.by = WorldTravelBy::GettingOff as u8;
            }
        }
        Some(WorldTravelBy::Dactyls) => {
            if ctx.game.travel.dactyl_status & DACTYLS_UNDER_WAY == 0 {
                ctx.game.travel.by = WorldTravelBy::GettingOff as u8;
            }
        }
        Some(WorldTravelBy::GettingOn) => getting_on(ctx),
        Some(WorldTravelBy::GettingOff) => getting_off(ctx),
    }
    false
}

/// One coordinate's speed from the original's hardware division. The distance
/// is the raw 16-bit pixel difference (no short way round the map), and its
/// bytes are swapped into the divider, so 256 dots or more comes out wrong.
fn speed_for_48_frames(from: i32, to: u16) -> i32 {
    const FRAMES: u16 = 48;
    let distance = to.wrapping_sub(world_whole(from) as u16);
    let negative = distance & 0x8000 != 0;
    let size = if negative { distance.wrapping_neg() } else { distance };
    let dividend = (size & 0x00FF) << 8 | (size >> 8);
    let quotient = dividend / FRAMES;
    let speed = i32::from(quotient) << 8;
    if negative { -speed } else { speed }
}

/// `WorldObjectSpeedFor48Frames` (`dactyl_followers.c`).
pub fn world_object_speed_for_48_frames(object: &mut WorldObject, to: Spot) {
    object.walk.target_x = to.x as i16;
    object.walk.target_y = to.y as i16;
    object.x_speed = speed_for_48_frames(object.x, to.x);
    object.y_speed = speed_for_48_frames(object.y, to.y);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::world::WorldGroundKinds;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn trail_fill_add_and_wrap_back() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.game.travel.walkers[0] = Spot { x: 80, y: 96 };
        world_trail_fill(&mut ctx);
        assert_eq!(world_trail_place(&ctx, 1), Spot { x: 80, y: 96 });
        assert_eq!(world_trail_place(&ctx, TRAIL_PLACES), Spot { x: 80, y: 96 });

        let mut leader = WorldObject::default();
        world_put_object(&mut leader, 20, 30);
        world_trail_add(&mut ctx, &leader);
        assert_eq!(world_trail_place(&ctx, 1), Spot { x: 20, y: 30 });
        assert_eq!(world_trail_place(&ctx, 2), Spot { x: 80, y: 96 });
        assert_eq!(ctx.world.world_map.trail_at, 1);
    }

    #[test]
    fn ground_round_reads_the_four_quarters_and_marks_and_blocks() {
        let mut fixture = Fixture::new();
        let mut kinds: WorldGroundKinds = std::array::from_fn(|_| [0; 4]);
        kinds[7] = [
            GROUND_MARKED | GROUND_NO_WALKING,
            GROUND_MARKED | GROUND_NO_WALKING,
            GROUND_NO_WALKING,
            GROUND_NO_WALKING,
        ];
        let records = [crate::data::tables::world::WorldRecord {
            ground_kinds: 0,
            ..Default::default()
        }];
        let tables = WorldTables {
            world_records: &records,
            world_ground_kinds: &[kinds],
            ..WorldTables::minimal()
        };
        let ctx = fixture.ctx(&tables);
        ctx.world.world_map.map[1][2][2] = 7;
        let ground = world_ground_round(&ctx, 40, 40);
        assert_eq!(ground.above_left, GROUND_MARKED | GROUND_NO_WALKING);
        assert_eq!(ground.above_right, GROUND_MARKED | GROUND_NO_WALKING);
        assert_eq!(ground.left, GROUND_NO_WALKING);
        assert_eq!(ground.right, GROUND_NO_WALKING);
        assert!(world_ground_is_marked(ground));
        assert!(world_ground_blocks_walking(ground));
        assert!(!world_ground_blocks_walking(WorldGround::default()));
    }

    #[test]
    fn follower_plans_without_the_world_edge_or_short_way() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        let mut follower = ctx.world.world_objects[index];
        follower.kind = crate::data::tables::WorldObjectKind::Follower as u8;
        follower.x = 80 * WORLD_DOT;
        follower.y = 80 * WORLD_DOT;
        follower.walk.target_x = 1440;
        follower.walk.target_y = 80;
        follower.numbers[NUMBER_WHICH] = 1;
        ctx.world.world_objects[index] = follower;
        world_follower_plan(&mut ctx, index);
        world_follower_sets_out(&mut ctx, index);
        // Across the edge the raw difference is positive, so the follower sets
        // off the long way round instead of taking the short way.
        assert_eq!(ctx.world.world_objects[index].x_speed, WORLD_DOT);
        assert_eq!(ctx.world.world_objects[index].y_speed, 0);
    }

    #[test]
    fn object_speed_for_48_frames_reaches_its_target() {
        let mut object = WorldObject {
            x: 5 * WORLD_DOT,
            y: 10 * WORLD_DOT,
            ..WorldObject::default()
        };
        world_object_speed_for_48_frames(&mut object, Spot { x: 53, y: 10 });
        assert_eq!(object.walk.target_x, 53);
        assert_eq!(object.x_speed, WORLD_DOT);
        assert_eq!(object.y_speed, 0);
        for _ in 0..48 {
            world_move_object(&mut object);
        }
        assert_eq!(world_whole(object.x), 53);
        assert_eq!(world_whole(object.y), 10);
    }

    #[test]
    fn object_speed_beyond_255_dots_uses_the_swapped_divider_bytes() {
        let mut object = WorldObject {
            x: 5 * WORLD_DOT,
            y: 10 * WORLD_DOT,
            ..WorldObject::default()
        };
        world_object_speed_for_48_frames(&mut object, Spot { x: 305, y: 10 });
        // size 300 gives dividend 0x2C01; /48 = 234; shifted into 16.16.
        assert_eq!(object.x_speed, 234 * 256);
        assert_eq!(object.y_speed, 0);
    }

    #[test]
    fn leader_begins_on_foot_at_the_party_place() {
        let mut fixture = Fixture::new();
        fixture.world.world_map.main_state = WorldMainState::Walks;
        fixture.game.travel.walkers[0] = Spot { x: 64, y: 48 };
        fixture.game.travel.guidance = WorldGuidance::LedByPad as u8;
        fixture.game.arrival.facing = WorldWay::Left as u8;
        fixture.buttons.held = 0;
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == 0)
            .unwrap_or(0);
        ctx.world.world_objects[index].kind = crate::data::tables::WorldObjectKind::Leader as u8;
        assert!(!world_leader_run(&mut ctx, index));
        let leader = ctx.world.world_objects[index];
        assert_eq!(leader.state, LEADER_STANDS);
        assert!(leader.on_map);
        assert_eq!(leader.walk.way, WorldWay::Left as u8);
        assert_eq!(world_spot_of(&leader), Spot { x: 64, y: 48 });
        assert_eq!(ctx.game.travel.walkers[0], Spot { x: 64, y: 48 });
    }
}


