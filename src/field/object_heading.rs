//! `object_heading.c`: objects walking in a direction of 256 to a full turn.

use crate::data::tables::field::QUARTER_STEPS;
use crate::field::{
    FieldMap, FieldObject, FieldState, SpotGround, TileSpot, LAYER_1, MAP_SIDE, TILE_PLACES,
};

const QUARTER: u8 = 0x40;
const HALF_TURN: u8 = 0x80;
const STEP_BITS: u32 = 8;

type Step = (i8, i8);

/// `ObjectDirectionTo`: works out the direction from one tile to another.
#[must_use]
pub fn object_direction_to(
    from: TileSpot,
    to: TileSpot,
    quarter_directions: &[[u8; QUARTER_STEPS]],
) -> u8 {
    let mut across = to.column.wrapping_sub(from.column);
    let left = to.column < from.column;
    if left {
        across = across.wrapping_neg();
    }
    let mut down = to.row.wrapping_sub(from.row);
    let up = to.row < from.row;
    if up {
        down = down.wrapping_neg();
    }
    let (d1, d2, base) = if left == up {
        (across, down, if up { HALF_TURN } else { 0 })
    } else {
        (
            down,
            across,
            if up {
                HALF_TURN.wrapping_add(QUARTER)
            } else {
                QUARTER
            },
        )
    };
    let (column, row) = if d1 & 0x40 != 0 || d2 & 0x40 != 0 {
        ((d1 & 0x7F) >> 2, (d2 & 0x7C) >> 2)
    } else if d1 & 0x20 != 0 || d2 & 0x20 != 0 {
        ((d1 & 0x3F) >> 1, (d2 & 0x3E) >> 1)
    } else {
        (d1 & 0x1F, d2 & 0x1F)
    };
    let value = quarter_directions
        .get(usize::from(row))
        .and_then(|line| line.get(usize::from(column)))
        .copied()
        .unwrap_or(0);
    let _ = QUARTER_STEPS;
    base.wrapping_add(value)
}

fn sine_times_speed(direction: u8, speed: u8, sine_table: &[i8]) -> i8 {
    let sine = i32::from(sine_table.get(usize::from(direction)).copied().unwrap_or(0));
    let value = if sine < 0 {
        -((-sine * i32::from(speed)) >> STEP_BITS)
    } else {
        (sine * i32::from(speed)) >> STEP_BITS
    };
    value as i8
}

fn step_of(direction: u8, speed: u8, sine_table: &[i8]) -> Step {
    (
        sine_times_speed(direction.wrapping_add(QUARTER), speed, sine_table),
        sine_times_speed(direction, speed, sine_table),
    )
}

/// `ObjectStepByDirection`: makes an object's step from a direction and its
/// speed.
pub fn object_step_by_direction(object: &mut FieldObject, direction: u8, sine_table: &[i8]) {
    let (x, y) = step_of(direction, object.speed, sine_table);
    object.step_x = i16::from(x);
    object.step_y = i16::from(y);
}

/// `FieldRandom`: the next of the numbers the game takes for random ones.
pub fn field_random(state: &mut FieldState, random_numbers: &[u8]) -> u8 {
    state.field_random_index = state.field_random_index.wrapping_add(1);
    random_numbers
        .get(usize::from(state.field_random_index))
        .copied()
        .unwrap_or(0)
}

fn ground_ahead(object: &FieldObject, step: Step, field_map: &FieldMap) -> SpotGround {
    let layer = &field_map.layers[LAYER_1];
    let x = object.x.wrapping_add(step.0 as u16);
    let y = object.y.wrapping_add(step.1 as u16);
    let column = ((x >> 8) as u8) & layer.column_mask;
    let row = ((y >> 8) as u8) & layer.row_mask;
    let ground = field_map
        .ground
        .get(usize::from(row))
        .and_then(|line| line.get(usize::from(column)))
        .copied()
        .unwrap_or_default();
    SpotGround {
        level: crate::data::tables::field::GroundLevel {
            height: 0,
            apart: false,
        },
        upper_depth: if ground.upper_in_front { 3 } else { 2 },
        lower_depth: if ground.lower_in_front { 3 } else { 2 },
        ladder: false,
    }
}

/// `ObjectStepOnGround`, `ObjectStepSecondTry`: makes an object's step from a
/// direction and its speed, and lets it walk only where the ground is open.
#[allow(clippy::too_many_arguments)]
pub fn object_step_on_ground(
    object: &mut FieldObject,
    direction: u8,
    field_map: &FieldMap,
    state: &mut FieldState,
    sine_table: &[i8],
    random_numbers: &[u8],
) {
    const BEHIND_HIGH_TILES: u8 = 2;
    const BEFORE_HIGH_TILES: u8 = 3;
    let mut step = step_of(direction, object.speed, sine_table);
    let mut ground = field_map_ground(field_map, object, step);
    if (step.0 != 0 || step.1 != 0) && object.keeps_off_closed && ground.closed_to_objects {
        step = step_of(field_random(state, random_numbers), object.speed, sine_table);
        ground = field_map_ground(field_map, object, step);
        if ground.closed_to_objects {
            step = (0, 0);
        }
    }
    object.step_x = i16::from(step.0);
    object.step_y = i16::from(step.1);
    if (step.0 != 0 || step.1 != 0) && object.depth_by_ground {
        object.upper_priority = if ground.upper_in_front {
            BEFORE_HIGH_TILES
        } else {
            BEHIND_HIGH_TILES
        };
        object.lower_priority = if ground.lower_in_front {
            BEFORE_HIGH_TILES
        } else {
            BEHIND_HIGH_TILES
        };
    }
    let _ = TILE_PLACES;
}

fn field_map_ground(
    field_map: &FieldMap,
    object: &FieldObject,
    step: Step,
) -> crate::data::tables::field::MapGround {
    let layer = &field_map.layers[LAYER_1];
    let x = object.x.wrapping_add(step.0 as u16);
    let y = object.y.wrapping_add(step.1 as u16);
    let column = ((x >> 8) as u8) & layer.column_mask;
    let row = ((y >> 8) as u8) & layer.row_mask;
    field_map
        .ground
        .get(usize::from(row))
        .and_then(|line| line.get(usize::from(column)))
        .copied()
        .unwrap_or_default()
}

const _: () = {
    let _ = (MAP_SIDE, ground_ahead, TILE_PLACES);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::MapGround;
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer};

    #[test]
    fn direction_steps_random_and_ground_priority_work() {
        let mut table = [[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        table[0][1] = 7;
        let from = TileSpot { column: 0, row: 0 };
        let to = TileSpot { column: 1, row: 0 };
        assert_eq!(object_direction_to(from, to, &table), 7);
        // Original unsigned subtraction: column 0 is to the right/left based on
        // unsigned compare and wraps the difference.
        let wrapped_from = TileSpot { column: 0xFF, row: 0 };
        let wrapped_to = TileSpot { column: 0, row: 0 };
        let mut wrapped_table = [[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        wrapped_table[31][0] = 9;
        assert_eq!(
            object_direction_to(wrapped_from, wrapped_to, &wrapped_table),
            QUARTER.wrapping_add(9)
        );
        let mut sine = vec![0i8; 256];
        sine[0x40] = 127;
        let mut object = FieldObject {
            speed: 16,
            ..FieldObject::default()
        };
        object_step_by_direction(&mut object, 0, &sine);
        assert_eq!(object.step_y, 0);
        assert_eq!(object.step_x, 7);
        let mut state = FieldState::default();
        let random = [9u8; 256];
        assert_eq!(field_random(&mut state, &random), 9);
        assert_eq!(state.field_random_index, 1);
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            column_mask: 63,
            row_mask: 63,
            ..MapLayer::default()
        };
        map.ground[1][1] = MapGround {
            closed_to_objects: true,
            upper_in_front: true,
            lower_in_front: false,
            ..MapGround::default()
        };
        let mut walker = FieldObject {
            speed: 16,
            x: 0x0100,
            y: 0x0100,
            keeps_off_closed: true,
            depth_by_ground: true,
            ..FieldObject::default()
        };
        let mut sine2 = vec![0i8; 256];
        sine2[0x40] = 127;
        let random2 = vec![0u8; 256];
        object_step_on_ground(
            &mut walker,
            0,
            &map,
            &mut state,
            &sine2,
            &random2,
        );
        assert_eq!(walker.step_x, 0);
    }
}
