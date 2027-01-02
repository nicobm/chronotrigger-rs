//! `enemy_wander.c`: how the enemies move about the field while nobody
//! acts: standing, coming closer, circling somebody, pacing round a spot.

use crate::btlgfx::battle_state::{
    FightersState, MOVE_ALONG_Y, MOVE_KEEPS_AWAY, MOVE_NONE, MOVE_ORBIT_FLYING,
    MOVE_ORBIT_STANDING, MOVE_ORBIT_WIDE, MOVE_PACE_FLYING, MOVE_PACE_SMALL,
    MOVE_UP, MOVE_UP_RIGHT, MOVE_WITHIN_32, MOVE_WITHIN_4, MOVE_WITHIN_64,
};
use crate::btlgfx::fighter_boxes::{
    BoxesState, battle_gfx_find_box, battle_gfx_touches_anybody,
    battle_gfx_touches_obstacle,
};
use crate::btlgfx::fighter_questions::battle_gfx_places_are_within;
use crate::btlgfx::figures::{
    ENEMIES, FIGHTER_NONE, FIGHTERS, FIRST_ENEMY, FigureMotionState, FigurePicture,
};
use crate::btlgfx::numbers::{
    battle_gfx_angle_between, battle_gfx_facing_of, battle_gfx_sine_times,
};
use crate::btlgfx::ways::{
    Facing, Point, QUARTER_TURN, WaysData, WaysState, mover_place,
};
use crate::data::tables::battle_gfx::EnemyMove;

const STEP: i32 = 8;
const ROUND_ON: u8 = 0x10;
const ANGLE_RIGHT: u8 = 0x00;
const ANGLE_DOWN: u8 = 0x40;
const ANGLE_LEFT: u8 = 0x80;
const ANGLE_UP: u8 = 0xC0;
const HALF_TURN: u8 = 0x80;
const ROUTINE_STANDS: u8 = 0;
const ROUTINE_COMES_CLOSER: u8 = 1;
const ROUTINE_CHARGES: u8 = 2;
const ROUTINE_COMES_ABREAST: u8 = 3;
const ROUTINE_KEEPS_DISTANCE: u8 = 4;
const ROUTINE_ORBITS: u8 = 5;
const ROUTINE_PACES_ROUND: u8 = 6;
const ROUTINE_GOES_STRAIGHT: u8 = 7;
const ROUTINE_GOES_TO_MIDDLE: u8 = 8;

/// The state and tables that enemy wandering needs.
pub struct EnemyWanderContext<'a> {
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub ways: &'a mut WaysState,
    pub boxes: &'a mut BoxesState,
    pub fighters: &'a mut FightersState,
    pub data: &'a WaysData<'a>,
    pub enemy_moves: &'a [EnemyMove],
    pub setup: u8,
}

fn figure_place(context: &EnemyWanderContext<'_>, fighter: usize) -> Point {
    context
        .ways
        .figure_mover(fighter)
        .map_or(Point::default(), mover_place)
}

fn target_place(context: &EnemyWanderContext<'_>, enemy: usize) -> Point {
    let target = usize::from(context.figures.enemy_motion[enemy].target);
    if target < FIGHTERS {
        figure_place(context, target)
    } else {
        Point::default()
    }
}

/// The original has the spots that an enemy makes for in bytes: one that
/// would lie beyond the field's edge lies at the other side of it.
fn point_round(context: &EnemyWanderContext<'_>, middle: Point, angle: u8, across: i32, down: i32) -> Point {
    let across = battle_gfx_sine_times(
        angle.wrapping_add(QUARTER_TURN),
        across,
        context.data.fine_sine_table,
    );
    let down = battle_gfx_sine_times(angle, down, context.data.fine_sine_table);
    Point {
        x: ((i32::from(middle.x) + i32::from(across)) as u8) as i16,
        y: ((i32::from(middle.y) + i32::from(down)) as u8) as i16,
    }
}

/// The next step leads along an angle, and the enemy looks that way.
fn turn_along(context: &mut EnemyWanderContext<'_>, enemy: usize, angle: u8) {
    let fighter = FIRST_ENEMY + enemy;
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.heading = angle;
    }
    let facing = battle_gfx_facing_of(angle, context.data.facing_of_angle);
    if let Some(facing) = facing
        && let Some(mover) = context.ways.figure_mover_mut(fighter)
    {
        mover.facing = facing;
    }
}

/// Is there a wall or a hole a step on, or another fighter?
fn way_is_closed(context: &mut EnemyWanderContext<'_>, enemy: usize, passes_holes: bool, passes_fighters: bool) -> bool {
    let fighter = FIRST_ENEMY + enemy;
    let angle = context.figures.enemy_motion[enemy].heading;
    let Some(mover) = context.ways.figure_mover(fighter) else {
        return true;
    };
    let place = Point {
        x: (i32::from(mover.x)
            + i32::from(battle_gfx_sine_times(
                angle.wrapping_add(QUARTER_TURN),
                STEP,
                context.data.fine_sine_table,
            ))) as i16,
        y: (i32::from(mover.y)
            + i32::from(battle_gfx_sine_times(
                angle,
                STEP,
                context.data.fine_sine_table,
            ))) as i16,
    };
    if let Some(slot) = context.boxes.box_places.get_mut(fighter) {
        *slot = place;
    }
    battle_gfx_find_box(context.pictures, context.boxes, fighter, context.setup);
    context.boxes.ground_free = passes_holes;
    let closed = battle_gfx_touches_obstacle(context.boxes, fighter)
        || (!passes_fighters
            && battle_gfx_touches_anybody(context.figures, context.boxes, fighter)
                != FIGHTER_NONE);
    context.boxes.ground_free = false;
    closed
}

/// The enemy stops, and remembers where the one it goes by stood.
fn stand_and_watch(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    let fighter = FIRST_ENEMY + enemy;
    if let Some(slot) = context.fighters.stands_watching.get_mut(fighter) {
        *slot = true;
    }
    let kept = context
        .fighters
        .fighter_wanted_moves
        .get(fighter)
        .copied()
        .unwrap_or(0);
    let watched = target_place(context, enemy);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.kept_move = kept;
        own.watched = watched;
        own.walks = false;
    }
}

/// The enemy walks, if the way is free. Else it stays, and next time it
/// tries the next of the four straight ways.
fn walk_or_turn_aside(context: &mut EnemyWanderContext<'_>, enemy: usize, closed: bool) {
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        if closed {
            own.heading = own.heading.wrapping_add(QUARTER_TURN) & 0xC0;
            own.turned_aside = own.turned_aside.wrapping_add(1);
            own.walks = false;
        } else {
            own.turned_aside = 0;
            own.walks = true;
        }
    }
}

/// `BattleGfxEnemyStand`: an enemy that stands still.
fn battle_gfx_enemy_stand(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    let fighter = FIRST_ENEMY + enemy;
    if !context.fighters.stands_watching[figure_index(fighter)] {
        return;
    }
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
    }
    let watched = context.figures.enemy_motion[enemy].watched;
    let now = target_place(context, enemy);
    if now.x != watched.x || now.y != watched.y {
        let kept = context.figures.enemy_motion[enemy].kept_move;
        if let Some(slot) = context.fighters.fighter_wanted_moves.get_mut(fighter) {
            *slot = kept;
        }
        if let Some(slot) = context.fighters.stands_watching.get_mut(fighter) {
            *slot = false;
        }
    }
}

fn figure_index(fighter: usize) -> usize {
    fighter
}

/// `BattleGfxEnemyComeCloser`: an enemy that walks up to the fighter it goes
/// by and stops within reach.
fn battle_gfx_enemy_come_closer(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    let fighter = FIRST_ENEMY + enemy;
    let place = figure_place(context, fighter);
    let target = target_place(context, enemy);
    let mut angle = context.figures.enemy_motion[enemy].heading;
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    let passes = move_kind == MOVE_WITHIN_4;
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
    }
    if context.figures.enemy_motion[enemy].turned_aside == 0 {
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            own.walk_from = place;
        }
        angle = battle_gfx_angle_between(place, target, context.data.quarter_directions);
    }
    turn_along(context, enemy, angle);
    if let Some(slot) = context.boxes.box_places.get_mut(fighter) {
        *slot = place;
    }
    let arrived = match move_kind {
        MOVE_WITHIN_32 => battle_gfx_places_are_within(place, target, 32),
        MOVE_WITHIN_64 => battle_gfx_places_are_within(place, target, 64),
        MOVE_WITHIN_4 => battle_gfx_places_are_within(place, target, 4),
        _ => true,
    };
    if arrived {
        stand_and_watch(context, enemy);
    } else {
        let closed = way_is_closed(context, enemy, passes, passes);
        walk_or_turn_aside(context, enemy, closed);
    }
}

/// `BattleGfxEnemyCharge`: an enemy that walks straight at the fighter it
/// goes by until something is in the way, and stops there.
fn battle_gfx_enemy_charge(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    let fighter = FIRST_ENEMY + enemy;
    let place = figure_place(context, fighter);
    let target = target_place(context, enemy);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
        own.walk_from = place;
    }
    let angle = battle_gfx_angle_between(place, target, context.data.quarter_directions);
    turn_along(context, enemy, angle);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walks = true;
    }
    if way_is_closed(context, enemy, false, false) {
        stand_and_watch(context, enemy);
    }
}

/// `BattleGfxEnemyComeAbreast`: an enemy that walks only up and down, or
/// only left and right, until it is level with the fighter it goes by.
fn battle_gfx_enemy_come_abreast(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const STRIP_SHIFT: i32 = 5;
    let fighter = FIRST_ENEMY + enemy;
    let place = figure_place(context, fighter);
    let target = target_place(context, enemy);
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
        own.walk_from = place;
    }
    let level = if move_kind == MOVE_ALONG_Y {
        let angle = if target.y < place.y { ANGLE_UP } else { ANGLE_DOWN };
        turn_along(context, enemy, angle);
        (i32::from(target.y) >> STRIP_SHIFT) == (i32::from(place.y) >> STRIP_SHIFT)
    } else {
        let angle = if target.x < place.x { ANGLE_LEFT } else { ANGLE_RIGHT };
        turn_along(context, enemy, angle);
        (i32::from(target.x) >> STRIP_SHIFT) == (i32::from(place.x) >> STRIP_SHIFT)
    };
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walks = true;
    }
    if way_is_closed(context, enemy, false, false) || level {
        stand_and_watch(context, enemy);
    }
}

/// Chooses the spot at a distance from the fighter the enemy goes by, on the
/// line through both, and gives the way to it.
fn way_to_spot(context: &mut EnemyWanderContext<'_>, enemy: usize, distance: i32) -> u8 {
    let fighter = FIRST_ENEMY + enemy;
    let target = target_place(context, enemy);
    let place = figure_place(context, fighter);
    let angle = battle_gfx_angle_between(target, place, context.data.quarter_directions);
    let spot = point_round(context, target, angle, distance, distance);
    let right = place.x >= spot.x;
    let below = if right { place.y >= spot.y } else { place.y > spot.y };
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walk_from = place;
        own.spot = spot;
    }
    let past = match angle / QUARTER_TURN {
        0 => right || below,
        1 => !right || below,
        2 => !right || !below,
        _ => right || !below,
    };
    if past { angle.wrapping_add(HALF_TURN) } else { angle }
}

/// `BattleGfxEnemyKeepDistance`: an enemy that walks to a spot 64 dots from
/// the fighter it goes by, and stops there.
fn battle_gfx_enemy_keep_distance(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const DISTANCE: i32 = 0x40;
    const FAR_AWAY: i32 = 0x80;
    const THERE: u32 = 4;
    let fighter = FIRST_ENEMY + enemy;
    let keeps_away = context.figures.enemy_motion[enemy].wanted_move == MOVE_KEEPS_AWAY;
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
    }
    let angle = if context.figures.enemy_motion[enemy].turned_aside != 0 {
        context.figures.enemy_motion[enemy].heading
    } else {
        way_to_spot(context, enemy, if keeps_away { FAR_AWAY } else { DISTANCE })
    };
    turn_along(context, enemy, angle);
    let spot = context.figures.enemy_motion[enemy].spot;
    let place = context
        .boxes
        .box_places
        .get(fighter)
        .copied()
        .unwrap_or_default();
    if !keeps_away && battle_gfx_places_are_within(place, spot, THERE) {
        stand_and_watch(context, enemy);
    } else {
        let closed = way_is_closed(context, enemy, false, false);
        walk_or_turn_aside(context, enemy, closed);
    }
}

/// On the circle: the way to a point of it a little further round.
fn way_round(context: &mut EnemyWanderContext<'_>, enemy: usize, radius: i32, small_radius: i32) -> u8 {
    let fighter = FIRST_ENEMY + enemy;
    let target = target_place(context, enemy);
    let place = figure_place(context, fighter);
    let before = battle_gfx_angle_between(target, place, context.data.quarter_directions);
    let back = context.figures.enemy_motion[enemy].orbits_back;
    let angle = if back {
        before.wrapping_sub(ROUND_ON)
    } else {
        before.wrapping_add(ROUND_ON)
    };
    let spot = point_round(context, target, angle, radius, radius);
    let mut way = battle_gfx_angle_between(place, spot, context.data.quarter_directions);
    if way == before.wrapping_add(HALF_TURN) {
        way = way.wrapping_add(if radius == small_radius { 2 } else { 1 });
    }
    way
}

/// `BattleGfxEnemyOrbit`: an enemy that goes to a circle round the fighter
/// it goes by and then walks round him.
fn battle_gfx_enemy_orbit(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const RADIUS: i32 = 0x20;
    const WIDE_RADIUS: i32 = 0x40;
    const ON_CIRCLE: u32 = 16;
    let fighter = FIRST_ENEMY + enemy;
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    let flies = move_kind == MOVE_ORBIT_FLYING;
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.pace.kept = false;
    }
    // The original kept one radius for all orbiting enemies, set only when
    // an enemy had not turned aside; one that had went on with whatever
    // radius another had set last.
    let radius = if context.figures.enemy_motion[enemy].turned_aside != 0 {
        i32::from(context.ways.orbit_radius)
    } else {
        let radius = if move_kind == MOVE_ORBIT_WIDE { WIDE_RADIUS } else { RADIUS };
        context.ways.orbit_radius = radius as u8;
        radius
    };
    let angle = if context.figures.enemy_motion[enemy].turned_aside != 0 {
        context.figures.enemy_motion[enemy].heading
    } else {
        way_to_spot(context, enemy, radius)
    };
    turn_along(context, enemy, angle);
    let spot = context.figures.enemy_motion[enemy].spot;
    let place = context
        .boxes
        .box_places
        .get(fighter)
        .copied()
        .unwrap_or_default();
    if battle_gfx_places_are_within(place, spot, ON_CIRCLE) {
        let now = figure_place(context, fighter);
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            own.turned_aside = 0;
            own.walk_from = now;
        }
        let way = way_round(context, enemy, radius, RADIUS);
        turn_along(context, enemy, way);
        let closed = way_is_closed(context, enemy, flies, flies);
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            if closed {
                own.orbits_back = !own.orbits_back;
            } else {
                own.walks = true;
            }
        }
    } else if move_kind == MOVE_ORBIT_STANDING {
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            own.walks = false;
        }
    } else {
        let closed = way_is_closed(context, enemy, flies, flies);
        walk_or_turn_aside(context, enemy, closed);
    }
}

/// `BattleGfxEnemyPaceRound`: an enemy that walks round and round the place
/// where it began, whoever is near.
fn battle_gfx_enemy_pace_round(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const MIDDLE_BELOW: i16 = 16;
    const HEIGHT: i32 = 0x20;
    const SMALL_HEIGHT: i32 = 0x10;
    const WIDER_BY: i32 = 0x20;
    const SKIPS: u8 = 0x58;
    const SMALL_SKIPS: u8 = 0x30;
    let fighter = FIRST_ENEMY + enemy;
    let place = figure_place(context, fighter);
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    let small = move_kind == MOVE_PACE_SMALL;
    let flies = move_kind == MOVE_PACE_FLYING;
    let height = if small { SMALL_HEIGHT } else { HEIGHT };
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walk_from = place;
        if !own.pace.kept {
            own.pace.kept = true;
            own.pace.middle = Point {
                x: place.x,
                y: place.y.wrapping_add(MIDDLE_BELOW),
            };
            own.pace.angle = ANGLE_UP;
            own.pace.back = false;
        }
        own.pace.angle = if own.pace.back {
            own.pace.angle.wrapping_sub(ROUND_ON)
        } else {
            own.pace.angle.wrapping_add(ROUND_ON)
        };
    }
    let pace = context.figures.enemy_motion[enemy].pace;
    let spot = point_round(context, pace.middle, pace.angle, height + WIDER_BY, height);
    let angle = battle_gfx_angle_between(place, spot, context.data.quarter_directions);
    turn_along(context, enemy, angle);
    if way_is_closed(context, enemy, flies, flies) {
        let skips = if small { SMALL_SKIPS } else { SKIPS };
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            own.pace.angle = if own.pace.back {
                own.pace.angle.wrapping_add(skips)
            } else {
                own.pace.angle.wrapping_sub(skips)
            };
            own.pace.back = !own.pace.back;
        }
    } else if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walks = true;
    }
}

/// `BattleGfxEnemyGoStraight`: an enemy that walks one fixed way, one of
/// eight, and stops when something is in front.
fn battle_gfx_enemy_go_straight(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const WAYS: [(u8, Facing); 8] = [
        (ANGLE_UP, Facing::Up),
        (ANGLE_DOWN, Facing::Down),
        (ANGLE_RIGHT, Facing::Right),
        (ANGLE_LEFT, Facing::Left),
        (0x20, Facing::Right),
        (0x60, Facing::Down),
        (0xA0, Facing::Left),
        (0xE0, Facing::Up),
    ];
    let fighter = FIRST_ENEMY + enemy;
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    let way = if (MOVE_UP..MOVE_UP_RIGHT).contains(&move_kind) {
        usize::from(move_kind - MOVE_UP)
    } else {
        usize::from(MOVE_UP_RIGHT - MOVE_UP)
    };
    let place = figure_place(context, fighter);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walk_from = place;
        own.heading = WAYS[way].0;
        own.walks = true;
    }
    if let Some(mover) = context.ways.figure_mover_mut(fighter) {
        mover.facing = WAYS[way].1;
    }
    if way_is_closed(context, enemy, false, false) {
        if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
            own.walks = false;
        }
        if let Some(slot) = context.fighters.stands_watching.get_mut(fighter) {
            *slot = true;
        }
    }
}

/// `BattleGfxEnemyGoToMiddle`: an enemy that walks towards the middle of the
/// field, whatever is in the way.
fn battle_gfx_enemy_go_to_middle(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    const MIDDLE: Point = Point { x: 128, y: 112 };
    let fighter = FIRST_ENEMY + enemy;
    let place = figure_place(context, fighter);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walk_from = place;
    }
    let angle = battle_gfx_angle_between(place, MIDDLE, context.data.quarter_directions);
    turn_along(context, enemy, angle);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.walks = true;
    }
}

/// `BattleGfxEnemyStep`: one enemy's next step, by the way it moves.
pub fn battle_gfx_enemy_step(context: &mut EnemyWanderContext<'_>, enemy: usize) {
    if !context.figures.present[FIRST_ENEMY + enemy] {
        return;
    }
    let target = context.fighters.enemy_aims.get(enemy).copied().unwrap_or(FIGHTER_NONE);
    if let Some(own) = context.figures.enemy_motion.get_mut(enemy) {
        own.target = target;
    }
    if context.figures.enemy_motion[enemy].wanted_move & 0x80 != 0 {
        return;
    }
    let move_kind = context.figures.enemy_motion[enemy].wanted_move;
    let routine = context
        .enemy_moves
        .get(usize::from(move_kind))
        .map_or(ROUTINE_STANDS, |movement| movement.routine);
    if routine <= ROUTINE_ORBITS && usize::from(target) >= FIGHTERS {
        return;
    }
    match routine {
        ROUTINE_STANDS => battle_gfx_enemy_stand(context, enemy),
        ROUTINE_COMES_CLOSER => battle_gfx_enemy_come_closer(context, enemy),
        ROUTINE_CHARGES => battle_gfx_enemy_charge(context, enemy),
        ROUTINE_COMES_ABREAST => battle_gfx_enemy_come_abreast(context, enemy),
        ROUTINE_KEEPS_DISTANCE => battle_gfx_enemy_keep_distance(context, enemy),
        ROUTINE_ORBITS => battle_gfx_enemy_orbit(context, enemy),
        ROUTINE_PACES_ROUND => battle_gfx_enemy_pace_round(context, enemy),
        ROUTINE_GOES_STRAIGHT => battle_gfx_enemy_go_straight(context, enemy),
        ROUTINE_GOES_TO_MIDDLE => battle_gfx_enemy_go_to_middle(context, enemy),
        _ => {}
    }
}

/// `BattleGfxEnemiesWander`: lets the enemies move of their own accord while
/// nobody acts.
pub fn battle_gfx_enemies_wander(context: &mut EnemyWanderContext<'_>) {
    if context.fighters.battle_waits {
        return;
    }
    for enemy in 0..ENEMIES {
        let own = context.figures.enemy_motion[enemy];
        if own.wanted_move != MOVE_NONE {
            let next = own.walk_countdown.wrapping_sub(1);
            if let Some(slot) = context.figures.enemy_motion.get_mut(enemy) {
                slot.walk_countdown = next;
            }
            if next == 0 {
                if let Some(slot) = context.figures.enemy_motion.get_mut(enemy) {
                    slot.walk_countdown = own.walk_pause;
                }
                battle_gfx_enemy_step(context, enemy);
            }
        }
    }
}

/// `MOVE_NONE` re-export for callers that filter by it.
pub const NO_MOVE: u8 = MOVE_NONE;

/// Number of routines in the reference's switch.
pub const ROUTINES: u8 = ROUTINE_GOES_TO_MIDDLE + 1;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigurePicture;
    use crate::btlgfx::ways::Mover;
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn enemy_steps_toward_or_stops_at_target() {
        let mut figures = FigureMotionState::default();
        figures.present[FIRST_ENEMY] = true;
        figures.enemy_motion[0].wanted_move = MOVE_WITHIN_32;
        figures.enemy_motion[0].walk_countdown = 1;
        figures.enemy_motion[0].walk_pause = 1;
        let pictures = [FigurePicture::default(); FIGHTERS];
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 20,
            y: 100,
            ..Mover::default()
        };
        ways.movers[FIRST_ENEMY] = Mover {
            x: 100,
            y: 100,
            ..Mover::default()
        };
        let mut boxes = BoxesState::default();
        let mut fighters = FightersState::default();
        fighters.enemy_aims[0] = 0;
        fighters.fighter_wanted_moves[FIRST_ENEMY] = MOVE_WITHIN_32;
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let moves = vec![EnemyMove { frames: 0, routine: ROUTINE_COMES_CLOSER }; 26];
        let mut context = EnemyWanderContext {
            figures: &mut figures,
            pictures: &pictures,
            ways: &mut ways,
            boxes: &mut boxes,
            fighters: &mut fighters,
            data: &data,
            enemy_moves: &moves,
            setup: 0,
        };
        battle_gfx_enemies_wander(&mut context);
        assert!(context.figures.enemy_motion[0].walks);
        assert_eq!(context.figures.enemy_motion[0].wanted_move, MOVE_WITHIN_32);
        assert_eq!(context.figures.enemy_motion[0].target, 0);
        assert_eq!(NO_MOVE, 0);
        assert_eq!(ROUTINES, 9);
    }
}
