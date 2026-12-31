//! `script_points.c`: the numbers by which animation scripts name a point of
//! the battle field, 0 to 71, and a direction to look in, 0 to 24.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureMotionState, FigurePicture,
};
use crate::btlgfx::numbers::{
    battle_gfx_angle_between, battle_gfx_facing_of, battle_gfx_sine_times,
};
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::scripts::{
    PART_ACTOR, PART_FIRST_TARGET, PART_HELPER_1, PART_HELPER_2, ScriptState,
};
use crate::btlgfx::ways::{
    Facing, Mover, Point, QUARTER_TURN, WaysData, WaysState, mover_place,
};
use crate::video::picture::SCREEN_WIDTH;

const FACE_LIKE: usize = 0;
const FACE_TOWARDS: usize = 10;
const FACE_FIXED: usize = 20;
const FACE_MIDDLE: usize = 24;

const POINT_FIGHTERS: usize = 0;
const POINT_BODIES: usize = 9;
const POINT_UNCHANGED: usize = 18;
const POINT_HALF_WAY_TARGET: usize = 19;
const POINT_HALF_WAY_HELPER_1: usize = 20;
const POINT_HALF_WAY_HELPER_2: usize = 21;
const POINT_BETWEEN_THREE: usize = 22;
const POINT_IN_FRONT: usize = 23;
const POINT_MIDDLE: usize = 24;
const POINT_START_PLACES: usize = 25;
const POINT_SPRITES: usize = 28;
const POINT_BETWEEN: usize = 36;
const POINT_STORED: usize = 42;
const POINT_BETWEEN_HELPER: usize = 50;
const POINT_BETWEEN_BODIES: usize = 57;
const POINT_HALF_WAY_HELPERS: usize = 64;
const POINT_BETWEEN_SPRITE: usize = 65;

const SHARE_BITS: u32 = 3;
const POINT_SHARES: [(i32, i32); 7] = [
    (7, 1),
    (6, 2),
    (5, 3),
    (3, 5),
    (2, 6),
    (1, 7),
    (4, 4),
];

/// The state that point and facing numbers look at.
pub struct ScriptPointContext<'a> {
    pub script: &'a ScriptState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub figures: &'a FigureMotionState,
    pub ways: &'a WaysState,
    pub bounds: BattleBounds,
    pub data: &'a WaysData<'a>,
}

/// `script_place_in_picture`: a place at the very side of the original's
/// screen is moved to the side of the wide picture.
#[must_use]
pub fn script_place_in_picture(x: i32, y: i32, bounds: BattleBounds) -> Point {
    const NEAR: i32 = 2;
    let mut x = x;
    let width = SCREEN_WIDTH as i32;
    if x > 0 && x <= NEAR {
        x += bounds.first_column;
    } else if x >= width - 1 - NEAR && x < width {
        x += bounds.last_column - (width - 1);
    }
    Point {
        x: x as i16,
        y: y as i16,
    }
}

/// `script_place_on_screen`: the same place back on the original's screen.
#[must_use]
pub fn script_place_on_screen(mut place: Point, bounds: BattleBounds) -> Point {
    let width = SCREEN_WIDTH as i32;
    let x = i32::from(place.x);
    if x < 0 {
        place.x = (x - bounds.first_column) as i16;
    } else if x >= width {
        place.x = (x - (bounds.last_column - (width - 1))) as i16;
    }
    place
}

fn mover_at(ways: &WaysState, mover: usize) -> Mover {
    ways.movers.get(mover).copied().unwrap_or_default()
}

fn fighter_of(context: &ScriptPointContext<'_>, number: usize) -> u8 {
    let fighter = context.script.script_actor(number);
    if fighter == FIGHTER_NONE {
        context.script.action_show.actor
    } else {
        fighter
    }
}

fn fighter_place(context: &ScriptPointContext<'_>, fighter: usize) -> Point {
    context
        .ways
        .figure_mover(fighter)
        .map_or(Point::default(), mover_place)
}

/// `BattleGfxPointFighter`: points 0 to 8, where a fighter stands.
fn point_fighter(context: &ScriptPointContext<'_>, number: usize) -> Point {
    fighter_place(context, usize::from(fighter_of(context, number)))
}

/// `BattleGfxPointFighterBody`: points 9 to 17, the middle of a figure's
/// body, held on the field.
fn point_fighter_body(context: &ScriptPointContext<'_>, number: usize) -> Point {
    let fighter = usize::from(fighter_of(context, number));
    let mover = fighter_place(context, fighter);
    let body = context
        .pictures
        .get(fighter)
        .copied()
        .unwrap_or_default();
    let down = i32::from(mover.y) + i32::from(body.body_y);
    let down = down.clamp(0, 255) as i16;
    Point {
        x: (i32::from(mover.x) + i32::from(body.body_x)) as i16,
        y: down,
    }
}

/// `BattleGfxPointSprite`: points 28 to 35, where an effect sprite is, with
/// the shift of its picture.
fn point_sprite(context: &ScriptPointContext<'_>, sprite: usize) -> Point {
    let mover = context
        .ways
        .sprite_mover(sprite)
        .copied()
        .unwrap_or_default();
    let shift = context
        .figures
        .effect_sprites
        .get(sprite)
        .map_or((0i16, 0i16), |own| (own.shift_x, own.shift_y));
    Point {
        x: (i32::from(mover.x) + i32::from(shift.0)) as i16,
        y: (i32::from(mover.y) + i32::from(shift.1)) as i16,
    }
}

/// `BattleGfxPointHalfWay`: half way between two fighters of the action.
fn point_half_way(context: &ScriptPointContext<'_>, one: usize, other: usize) -> Point {
    let from = point_fighter(context, one);
    let to = point_fighter(context, other);
    Point {
        x: ((i32::from(from.x) + i32::from(to.x)) >> 1) as i16,
        y: ((i32::from(from.y) + i32::from(to.y)) >> 1) as i16,
    }
}

/// `BattleGfxPointBetweenThree`: between who acts and both helpers.
fn point_between_three(context: &ScriptPointContext<'_>) -> Point {
    let mut across = 0i32;
    for number in PART_ACTOR..=PART_HELPER_2 {
        across += i32::from(point_fighter(context, number).x);
    }
    Point {
        x: (across / 3) as i16,
        y: (across / 3) as i16,
    }
}

/// `BattleGfxPointBetween`: part of the way from one place to another.
fn point_between(from: Point, to: Point, shares: usize) -> Point {
    let (first, second) = POINT_SHARES
        .get(shares)
        .copied()
        .unwrap_or(POINT_SHARES[6]);
    Point {
        x: ((i32::from(from.x) * first + i32::from(to.x) * second) >> SHARE_BITS) as i16,
        y: ((i32::from(from.y) * first + i32::from(to.y) * second) >> SHARE_BITS) as i16,
    }
}

/// `BattleGfxPointInFront`: 24 dots in front of who asks, the way they head.
fn point_in_front(mover: &Mover, data: &WaysData<'_>) -> Point {
    const IN_FRONT: i32 = 24;
    Point {
        x: (i32::from(mover.x)
            + i32::from(battle_gfx_sine_times(
                mover.walk_heading.wrapping_add(QUARTER_TURN),
                IN_FRONT,
                data.fine_sine_table,
            ))) as i16,
        y: (i32::from(mover.y)
            + i32::from(battle_gfx_sine_times(
                mover.walk_heading,
                IN_FRONT,
                data.fine_sine_table,
            ))) as i16,
    }
}

/// `BattleGfxScriptPoint`: works out the point that a script command names.
#[must_use]
pub fn battle_gfx_script_point(
    context: &ScriptPointContext<'_>,
    number: usize,
    mover: usize,
) -> Point {
    if number < POINT_BODIES {
        return point_fighter(context, number - POINT_FIGHTERS);
    }
    if number < POINT_UNCHANGED {
        return point_fighter_body(context, number - POINT_BODIES);
    }
    match number {
        POINT_UNCHANGED => return mover_place(&mover_at(context.ways, mover)),
        POINT_HALF_WAY_TARGET => {
            return point_half_way(context, PART_ACTOR, PART_FIRST_TARGET);
        }
        POINT_HALF_WAY_HELPER_1 => {
            return point_half_way(context, PART_ACTOR, PART_HELPER_1);
        }
        POINT_HALF_WAY_HELPER_2 => {
            return point_half_way(context, PART_ACTOR, PART_HELPER_2);
        }
        POINT_BETWEEN_THREE => return point_between_three(context),
        POINT_IN_FRONT => {
            return point_in_front(&mover_at(context.ways, mover), context.data);
        }
        POINT_MIDDLE => return Point { x: 128, y: 128 },
        POINT_HALF_WAY_HELPERS => {
            return point_half_way(context, PART_HELPER_1, PART_HELPER_2);
        }
        _ => {}
    }
    if number < POINT_SPRITES {
        return context
            .script
            .action_show
            .start_places
            .get(number - POINT_START_PLACES)
            .copied()
            .unwrap_or_default();
    }
    if number < POINT_BETWEEN {
        return point_sprite(context, number - POINT_SPRITES);
    }
    if number < POINT_STORED {
        return point_between(
            point_fighter(context, PART_ACTOR),
            point_fighter(context, PART_FIRST_TARGET),
            number - POINT_BETWEEN,
        );
    }
    if number < POINT_BETWEEN_HELPER {
        let stored = context
            .script
            .script_variable_point(number - POINT_STORED)
            .unwrap_or_default();
        return script_place_in_picture(
            i32::from(stored.x),
            i32::from(stored.y),
            context.bounds,
        );
    }
    if number < POINT_BETWEEN_BODIES {
        return point_between(
            point_fighter(context, PART_HELPER_1),
            point_fighter(context, PART_FIRST_TARGET),
            number - POINT_BETWEEN_HELPER,
        );
    }
    if number < POINT_HALF_WAY_HELPERS {
        return point_between(
            point_fighter_body(context, PART_ACTOR),
            point_fighter_body(context, PART_FIRST_TARGET),
            number - POINT_BETWEEN_BODIES,
        );
    }
    point_between(
        point_fighter(context, PART_ACTOR),
        mover_place(&mover_at(context.ways, crate::btlgfx::ways::MOVER_FIGURES)),
        (number.saturating_sub(POINT_BETWEEN_SPRITE)) % POINT_SHARES.len(),
    )
}

/// `BattleGfxScriptFacing`: works out the direction that a script command
/// names: as a fighter of the action looks, towards one, one of the four, or
/// towards the middle of the field.
#[must_use]
pub fn battle_gfx_script_facing(
    context: &ScriptPointContext<'_>,
    number: usize,
    mover: usize,
) -> Facing {
    let field_middle = Point { x: 128, y: 112 };
    let from = mover_place(&mover_at(context.ways, mover));
    if number < FACE_TOWARDS {
        let fighter = usize::from(fighter_of(context, number - FACE_LIKE));
        return context
            .ways
            .figure_mover(fighter)
            .map_or(Facing::default(), |own| own.facing);
    }
    if number < FACE_FIXED {
        let to = point_fighter(context, number - FACE_TOWARDS);
        let angle = battle_gfx_angle_between(from, to, context.data.quarter_directions);
        return battle_gfx_facing_of(angle, context.data.facing_of_angle)
            .unwrap_or_default();
    }
    if number < FACE_MIDDLE {
        return Facing::from_u8((number - FACE_FIXED) as u8).unwrap_or_default();
    }
    let angle = battle_gfx_angle_between(from, field_middle, context.data.quarter_directions);
    battle_gfx_facing_of(angle, context.data.facing_of_angle).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::ActionShow;
    use crate::btlgfx::ways::{MOVER_FIGURES, Mover};
    use crate::data::tables::field::QUARTER_STEPS;

    struct Fixture {
        script: ScriptState,
        pictures: [FigurePicture; FIGHTERS],
        figures: FigureMotionState,
        ways: WaysState,
        bounds: BattleBounds,
        fine: Vec<u8>,
        quarter: Vec<[u8; QUARTER_STEPS]>,
        facing: Vec<u8>,
    }

    impl Fixture {
        fn new() -> Self {
            let mut fine = vec![0u8; 1024];
            for (index, slot) in fine.iter_mut().enumerate() {
                *slot = ((index / 4) as u8).wrapping_mul(2);
            }
            let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
            for (row, line) in quarter.iter_mut().enumerate() {
                for (column, slot) in line.iter_mut().enumerate() {
                    *slot = if row == 0 && column == 0 {
                        0
                    } else if row == 0 {
                        192
                    } else {
                        128
                    };
                }
            }
            let mut facing = vec![0u8; 256];
            for (angle, slot) in facing.iter_mut().enumerate() {
                *slot = match angle {
                    0..=31 => 0,
                    32..=95 => 3,
                    96..=159 => 1,
                    _ => 2,
                };
            }
            let script = ScriptState {
                action_show: ActionShow {
                    actor: 0,
                    helpers: [1, 2],
                    targets: [3, 4, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    start_places: [
                        Point { x: 10, y: 20 },
                        Point { x: 30, y: 40 },
                        Point { x: 50, y: 60 },
                    ],
                    ..ActionShow::default()
                },
                ..ScriptState::default()
            };
            let mut pictures = [FigurePicture::default(); FIGHTERS];
            pictures[0].body_x = 5;
            pictures[0].body_y = 100;
            let mut figures = FigureMotionState::default();
            figures.effect_sprites[0].shift_x = 3;
            figures.effect_sprites[0].shift_y = -4;
            let mut ways = WaysState::default();
            ways.movers[0] = Mover {
                x: 100,
                y: 80,
                walk_heading: 0,
                ..Mover::default()
            };
            ways.movers[1] = Mover {
                x: 40,
                y: 20,
                ..Mover::default()
            };
            ways.movers[2] = Mover {
                x: 60,
                y: 20,
                ..Mover::default()
            };
            ways.movers[3] = Mover {
                x: 200,
                y: 80,
                ..Mover::default()
            };
            ways.movers[MOVER_FIGURES] = Mover {
                x: 100,
                y: 100,
                ..Mover::default()
            };
            let bounds = BattleBounds {
                first_column: -32,
                last_column: 287,
                first_line: -16,
                last_line: 239,
            };
            Self {
                script,
                pictures,
                figures,
                ways,
                bounds,
                fine,
                quarter,
                facing,
            }
        }

    }

    fn with_context<R>(
        fixture: &Fixture,
        action: impl FnOnce(&ScriptPointContext<'_>) -> R,
    ) -> R {
        let data = WaysData {
            fine_sine_table: &fixture.fine,
            quarter_directions: &fixture.quarter,
            facing_of_angle: &fixture.facing,
        };
        let context = ScriptPointContext {
            script: &fixture.script,
            pictures: &fixture.pictures,
            figures: &fixture.figures,
            ways: &fixture.ways,
            bounds: fixture.bounds,
            data: &data,
        };
        action(&context)
    }

    #[test]
    fn places_convert_near_screen_edges() {
        let bounds = BattleBounds {
            first_column: -32,
            last_column: 287,
            ..BattleBounds::default()
        };
        assert_eq!(
            script_place_in_picture(2, 10, bounds),
            Point { x: -30, y: 10 }
        );
        assert_eq!(
            script_place_in_picture(254, 10, bounds),
            Point { x: 286, y: 10 }
        );
        assert_eq!(
            script_place_in_picture(100, 10, bounds),
            Point { x: 100, y: 10 }
        );
        assert_eq!(
            script_place_on_screen(Point { x: -30, y: 10 }, bounds),
            Point { x: 2, y: 10 }
        );
        assert_eq!(
            script_place_on_screen(Point { x: 286, y: 10 }, bounds),
            Point { x: 254, y: 10 }
        );
        assert_eq!(
            script_place_on_screen(Point { x: 100, y: 10 }, bounds),
            Point { x: 100, y: 10 }
        );
    }

    #[test]
    fn script_points_cover_fighters_bodies_sprites_and_between_places() {
        let mut fixture = Fixture::new();
        fixture.script.script.variables[0] = 2;
        fixture.script.script.variables[1] = 50;
        with_context(&fixture, |context| {
            assert_eq!(battle_gfx_script_point(context, 0, 0), Point { x: 100, y: 80 });
            assert_eq!(battle_gfx_script_point(context, 9, 0), Point { x: 105, y: 180 });
            assert_eq!(battle_gfx_script_point(context, 18, 1), Point { x: 40, y: 20 });
            assert_eq!(battle_gfx_script_point(context, 19, 0), Point { x: 150, y: 80 });
            assert_eq!(battle_gfx_script_point(context, 20, 0), Point { x: 70, y: 50 });
            assert_eq!(battle_gfx_script_point(context, 24, 0), Point { x: 128, y: 128 });
            assert_eq!(battle_gfx_script_point(context, 25, 0), Point { x: 10, y: 20 });
            assert_eq!(battle_gfx_script_point(context, 28, 0), Point { x: 103, y: 96 });
            assert_eq!(battle_gfx_script_point(context, 36, 0), Point { x: 112, y: 80 });
            assert_eq!(battle_gfx_script_point(context, 42, 0), Point { x: -30, y: 50 });
            assert_eq!(battle_gfx_script_point(context, 64, 0), Point { x: 50, y: 20 });
            assert_eq!(battle_gfx_script_point(context, 65, 0), Point { x: 100, y: 82 });
            assert_eq!(battle_gfx_script_point(context, 23, 0), Point { x: 112, y: 80 });
        });
        fixture.pictures[0].body_y = -100;
        with_context(&fixture, |context| {
            assert_eq!(battle_gfx_script_point(context, 9, 0).y, 0);
        });
    }

    #[test]
    fn script_facings_cover_like_towards_fixed_and_middle() {
        let fixture = Fixture::new();
        with_context(&fixture, |context| {
            assert_eq!(battle_gfx_script_facing(context, 0, 1), Facing::Up);
            assert_eq!(battle_gfx_script_facing(context, 10 + 3, 0), Facing::Right);
            assert_eq!(battle_gfx_script_facing(context, 20, 0), Facing::Up);
            assert_eq!(battle_gfx_script_facing(context, 21, 0), Facing::Down);
            assert_eq!(battle_gfx_script_facing(context, 22, 0), Facing::Left);
            assert_eq!(battle_gfx_script_facing(context, 23, 0), Facing::Right);
            assert_eq!(battle_gfx_script_facing(context, 24, 0), Facing::Down);
        });
    }
}
