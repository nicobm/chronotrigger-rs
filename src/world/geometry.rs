//! `native/ct/src/world/geometry.c`: sums for the world map: sines, the
//! direction from one place to another, chance numbers, and whether two
//! things touch.

use crate::system::game::Spot;
use crate::world::tables::WorldTables;
use crate::world::types::{
    WorldBox, WorldState, FINE_TURN, WORLD_HEIGHT, WORLD_WIDTH,
};

#[must_use]
pub const fn world_whole(value: i32) -> i32 {
    value >> 16
}

/// The short way across the world, less than half of it; back is negative.
#[must_use]
pub const fn world_way_across(from: i32, to: i32) -> i32 {
    (((to - from) % WORLD_WIDTH) + WORLD_WIDTH + WORLD_WIDTH / 2) % WORLD_WIDTH - WORLD_WIDTH / 2
}

#[must_use]
pub const fn world_way_down(from: i32, to: i32) -> i32 {
    ((to - from + WORLD_HEIGHT / 2) & (WORLD_HEIGHT - 1)) - WORLD_HEIGHT / 2
}

#[must_use]
pub const fn world_wrap_x(x: i32) -> i32 {
    let mut x = x % WORLD_WIDTH;
    if x < 0 {
        x += WORLD_WIDTH;
    }
    x
}

#[must_use]
pub const fn world_wrap_y(y: i32) -> i32 {
    y & (WORLD_HEIGHT - 1)
}

/// `WorldSineFine`: sine with 1024 steps to a turn, -255 to 255.
#[must_use]
pub fn world_sine_fine(tables: &WorldTables<'_>, angle: i32) -> i16 {
    let step = (angle & (FINE_TURN - 1)) as usize;
    let sine = tables.world_fine_sines.get(step).copied().unwrap_or(0) as i16;
    if step < (FINE_TURN / 2) as usize {
        sine
    } else {
        -sine
    }
}

#[must_use]
pub fn world_cosine_fine(tables: &WorldTables<'_>, angle: i32) -> i16 {
    world_sine_fine(tables, angle + FINE_TURN / 4)
}

/// `WorldSine`: sine with 256 steps to a turn, -128 to 128.
#[must_use]
pub fn world_sine(tables: &WorldTables<'_>, angle: u8) -> i16 {
    if angle == 0x40 {
        return 128;
    }
    if angle == 0xC0 {
        return -128;
    }
    tables
        .world_sines
        .get(usize::from(angle))
        .copied()
        .unwrap_or(0) as i16
}

#[must_use]
pub fn world_cosine(tables: &WorldTables<'_>, angle: u8) -> i16 {
    world_sine(tables, angle.wrapping_add(0x40))
}

/// `WorldDirectionBetween`: the direction from one place to another, 256 steps
/// to a turn, the short way round the world (0 right, 0x40 down).
#[must_use]
pub fn world_direction_between(tables: &WorldTables<'_>, from: Spot, to: Spot) -> u8 {
    const DOTS_A_STEP: i32 = 4;
    const REACH: i32 = 32 * DOTS_A_STEP;
    const HALF_TURN: i32 = 0x80;

    let across = world_way_across(i32::from(to.x), i32::from(from.x));
    let down = world_way_down(i32::from(to.y), i32::from(from.y));
    let mut wide = across.abs();
    let mut high = down.abs();
    while wide >= REACH || high >= REACH {
        wide /= 2;
        high /= 2;
    }
    let row = (high / DOTS_A_STEP) as usize;
    let column = (wide / DOTS_A_STEP) as usize;
    let mut angle = i32::from(
        tables
            .world_quarter_directions
            .get(row)
            .and_then(|line| line.get(column))
            .copied()
            .unwrap_or(0),
    );
    if (across < 0) != (down < 0) {
        angle = (if across < 0 { 0x100 } else { 0x80 }) - angle;
    } else if across >= 0 {
        angle += HALF_TURN;
    }
    angle as u8
}

/// `WorldSeedChance`: sets the chance numbers back to their start.
pub fn world_seed_chance(world: &mut WorldState) {
    world.world_map.chance_place = 0;
}

/// `WorldChanceNumber`: the next of the 256 chance numbers, round and round.
pub fn world_chance_number(world: &mut WorldState, tables: &WorldTables<'_>) -> u8 {
    let index = usize::from(world.world_map.chance_place);
    world.world_map.chance_place = world.world_map.chance_place.wrapping_add(1);
    tables
        .world_chance_numbers
        .get(index)
        .copied()
        .unwrap_or(0)
}

/// One side of `WorldThingsTouch`: the original compares plain unsigned 16-bit
/// distances, so two things on opposite sides of the world's edge do not touch,
/// and subtracts the two reaches with wrapping arithmetic.
fn within(distance: u16, near: u16, far: u16) -> bool {
    distance.wrapping_sub(near).wrapping_sub(far) & 0x8000 != 0
}

fn touch_across(first: u16, first_box: &WorldBox, second: u16, second_box: &WorldBox) -> bool {
    if second == first {
        return true;
    }
    if second > first {
        within(second.wrapping_sub(first), first_box.right, second_box.left)
    } else {
        within(first.wrapping_sub(second), first_box.left, second_box.right)
    }
}

fn touch_down(first: u16, first_box: &WorldBox, second: u16, second_box: &WorldBox) -> bool {
    if second == first {
        return true;
    }
    if second > first {
        within(second.wrapping_sub(first), first_box.down, second_box.up)
    } else {
        within(first.wrapping_sub(second), first_box.up, second_box.down)
    }
}

/// `WorldThingsTouch`: whether two things on the map touch. The original does
/// not consider the map's edges.
#[must_use]
pub fn world_things_touch(
    first: Spot,
    first_box: &WorldBox,
    second: Spot,
    second_box: &WorldBox,
) -> bool {
    touch_across(first.x, first_box, second.x, second_box)
        && touch_down(first.y, first_box, second.y, second_box)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::Spot;
    use crate::world::types::{WorldBox, WorldState};

    fn sine_tables() -> (Vec<i8>, Vec<u8>, Vec<[u8; 32]>) {
        let fine: Vec<u8> = (0..1024)
            .map(|i| {
                let angle = f64::from(i) * std::f64::consts::TAU / 1024.0;
                (angle.sin().abs() * 255.0).round() as u8
            })
            .collect();
        let coarse: Vec<i8> = (0..256)
            .map(|i| {
                let angle = f64::from(i) * std::f64::consts::TAU / 256.0;
                (angle.sin() * 127.0).round() as i8
            })
            .collect();
        let quarter: Vec<[u8; 32]> = (0..32)
            .map(|row| {
                let mut line = [0u8; 32];
                for (column, slot) in line.iter_mut().enumerate() {
                    let across = column as f64 * 4.0;
                    let down = row as f64 * 4.0;
                    *slot = (down.atan2(across) / std::f64::consts::TAU * 256.0).round() as u8;
                }
                line
            })
            .collect();
        (coarse, fine, quarter)
    }

    #[test]
    fn angles_and_wrapping_match_geometry_c() {
        assert_eq!(world_wrap_x(-1), WORLD_WIDTH - 1);
        assert_eq!(world_wrap_y(-1), WORLD_HEIGHT - 1);
        assert_eq!(world_way_across(0, 10), 10);
        assert_eq!(world_way_across(10, 0), -10);
        assert_eq!(world_way_down(0, 10), 10);
        assert_eq!(world_way_down(10, 0), -10);
        assert_eq!(world_way_down(0, WORLD_HEIGHT - 1), -1);
        assert_eq!(world_whole(0x0001_8000), 1);
    }

    #[test]
    fn fine_sine_is_odd_and_peaks_near_a_quarter() {
        let (coarse, fine, quarter) = sine_tables();
        let tables = WorldTables {
            world_sines: &coarse,
            world_fine_sines: &fine,
            world_quarter_directions: &quarter,
            ..WorldTables::minimal()
        };
        assert_eq!(world_sine_fine(&tables, 0), 0);
        assert_eq!(world_sine_fine(&tables, 256), 255);
        assert_eq!(world_sine_fine(&tables, 256 + 512), -255);
        assert_eq!(world_cosine_fine(&tables, 0), 255);
        assert_eq!(world_sine(&tables, 0x40), 128);
        assert_eq!(world_sine(&tables, 0xC0), -128);
        assert_eq!(world_sine(&tables, 0), 0);
    }

    #[test]
    fn direction_between_uses_quarter_table_and_wraps() {
        let (coarse, fine, quarter) = sine_tables();
        let tables = WorldTables {
            world_sines: &coarse,
            world_fine_sines: &fine,
            world_quarter_directions: &quarter,
            ..WorldTables::minimal()
        };
        // 0 is right, a quarter (0x40) is down, 0x80 left, 0xC0 up.
        let right = world_direction_between(&tables, Spot { x: 100, y: 100 }, Spot { x: 200, y: 100 });
        assert_eq!(right, 0x00);
        let left = world_direction_between(&tables, Spot { x: 200, y: 100 }, Spot { x: 100, y: 100 });
        assert_eq!(left, 0x80);
        let down = world_direction_between(&tables, Spot { x: 100, y: 100 }, Spot { x: 100, y: 200 });
        assert_eq!(down, 0x40);
        // Wraps across the edge: 0 to 1535 is left one dot.
        let wrap = world_direction_between(&tables, Spot { x: 0, y: 100 }, Spot { x: WORLD_WIDTH as u16 - 1, y: 100 });
        assert_eq!(wrap, 0x80);
    }

    #[test]
    fn chance_numbers_cycle_the_table() {
        let numbers: Vec<u8> = (0..256).map(|n| n as u8).collect();
        let tables = WorldTables {
            world_chance_numbers: &numbers,
            ..WorldTables::minimal()
        };
        let mut world = WorldState::default();
        world_seed_chance(&mut world);
        assert_eq!(world_chance_number(&mut world, &tables), 0);
        assert_eq!(world_chance_number(&mut world, &tables), 1);
        world.world_map.chance_place = 255;
        assert_eq!(world_chance_number(&mut world, &tables), 255);
        assert_eq!(world.world_map.chance_place, 0);
    }

    #[test]
    fn boxes_touch_without_wrapping_the_world_edge() {
        let box8 = WorldBox {
            left: 8,
            right: 8,
            up: 8,
            down: 8,
        };
        let a = Spot { x: 0, y: 100 };
        let b = Spot { x: 6, y: 100 };
        let wrap = Spot {
            x: WORLD_WIDTH as u16 - 2,
            y: 100,
        };
        assert!(world_things_touch(a, &box8, b, &box8));
        // The original's touch test does not wrap across the map edge.
        assert!(!world_things_touch(a, &box8, wrap, &box8));
        assert!(!world_things_touch(
            a,
            &box8,
            Spot { x: 20, y: 100 },
            &box8
        ));
    }
}
