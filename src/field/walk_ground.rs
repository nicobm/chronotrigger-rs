//! `walk_ground.c`: what the map says about a spot that somebody steps on:
//! objects near it, chests, the shape of its walls, its height, exits, doors and
//! the push of moving ground.

use crate::data::tables::field::{
    GroundLevel, GroundShape, GroundSlope, MapGround, PlaceExit, PushWay, GROUND_SLOPES,
    HEIGHT_ANY, HEIGHT_CLOSED,
};
use crate::field::{
    map_inside, party_object, FieldMap, FieldState, SpotGround, TileSpot, WalkStep, NO_CHEST,
    NO_EXIT, NO_OBJECT, STEP_DOT,
};
use crate::system::game::Arrival;

const MIDDLE_OF_TILE: u8 = 0x80;

fn sub16(a: u16, b: u16, carry: bool) -> u16 {
    (u32::from(a) + u32::from(!b) + u32::from(carry)) as u16
}

/// `MapObjectBlocksStep`: looks for an object that the leader would run into at
/// the spot stepped to.
pub fn map_object_blocks_step(state: &mut FieldState, spot: (u16, u16)) -> bool {
    const NEAR: i32 = 14 * 16;
    state.field_party.talk = NO_OBJECT;
    let count = usize::from(state.object_count).min(crate::field::FIELD_OBJECTS);
    for number in (1..count).rev() {
        let object = &state.field_objects[number];
        if !object.on_screen
            || object.out_of_play
            || state
                .field_party
                .members
                .iter()
                .any(|&member| usize::from(member) == number && member != NO_OBJECT)
        {
            continue;
        }
        let third = state.field_party.members[2];
        let carry = number as u8 >= third;
        let dy = sub16(object.y, spot.1, carry);
        let dy = if dy & 0x8000 != 0 {
            dy.wrapping_neg()
        } else {
            dy
        };
        if dy < NEAR as u16 {
            let dx = sub16(object.x, spot.0, false);
            let dx = if dx & 0x8000 != 0 {
                dx.wrapping_neg()
            } else {
                dx
            };
            if dx < NEAR as u16 {
                state.field_party.talk = number as u8;
                return state.field_objects[number].solid;
            }
        }
    }
    false
}

/// `MapChestOn`: tells whether a tile holds a chest.
#[must_use]
pub fn map_chest_on(field_map: &FieldMap, tile: TileSpot) -> bool {
    field_map
        .chests
        .get(usize::from(tile.row))
        .and_then(|line| line.get(usize::from(tile.column)))
        .is_some_and(|&chest| chest != NO_CHEST)
}

fn beyond_slope(slope: &GroundSlope, across: u8, down: u8) -> bool {
    let mut way = across >> slope.shift;
    if slope.from_right {
        way = !way;
    }
    let height = slope.beginning.wrapping_add(way).wrapping_sub(down >> 2);
    ((height & 0x80) != 0) != slope.second_beyond
}

fn on_second_ground(
    shape: u8,
    across: u8,
    down: u8,
    slopes: &[GroundSlope],
) -> bool {
    let left = across < MIDDLE_OF_TILE;
    let upper = down < MIDDLE_OF_TILE;
    let slope = GroundShape::Slope as u8;
    if (slope..slope + GROUND_SLOPES as u8).contains(&shape) {
        return slopes
            .get(usize::from(shape - slope))
            .is_some_and(|slope| beyond_slope(slope, across, down));
    }
    if shape == GroundShape::Second as u8 {
        true
    } else if shape == GroundShape::LeftHalf as u8 {
        left
    } else if shape == GroundShape::UpperHalf as u8 {
        upper
    } else if shape == GroundShape::LowerLeft as u8 {
        left && !upper
    } else if shape == GroundShape::LowerRight as u8 {
        !left && !upper
    } else if shape == GroundShape::UpperRight as u8 {
        !left && upper
    } else if shape == GroundShape::UpperLeft as u8 {
        left && upper
    } else {
        false
    }
}

/// `MapGroundAtSpot`: works out what the ground is at one exact spot of a tile.
#[must_use]
pub fn map_ground_at_spot(
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    tile: TileSpot,
    spot: (u16, u16),
) -> SpotGround {
    let ground = map_ground_of(field_map, tile);
    let second = on_second_ground(
        ground.shape,
        spot.0 as u8,
        spot.1 as u8,
        slopes,
    );
    SpotGround {
        level: ground.levels[usize::from(second)],
        upper_depth: if ground.upper_in_front { 3 } else { 2 },
        lower_depth: if ground.lower_in_front { 3 } else { 2 },
        ladder: ground.shape == GroundShape::Ladder as u8,
    }
}

/// The map ground at a tile.
#[must_use]
pub fn map_ground_of(field_map: &FieldMap, tile: TileSpot) -> MapGround {
    field_map
        .ground
        .get(usize::from(tile.row))
        .and_then(|line| line.get(usize::from(tile.column)))
        .copied()
        .unwrap_or_default()
}

/// `MapHeightCloses`: tells whether the height of the ground at a spot keeps
/// the leader from it.
#[must_use]
pub fn map_height_closes(level: GroundLevel, leader_height: u8) -> bool {
    if level.apart {
        return leader_height == HEIGHT_ANY;
    }
    if level.height == HEIGHT_CLOSED {
        return true;
    }
    level.height != HEIGHT_ANY
        && level.height != leader_height
        && leader_height != HEIGHT_ANY
}

fn take_exit(
    state: &mut FieldState,
    exits: &[PlaceExit],
    number: u8,
    column: u8,
    row: u8,
) {
    let Some(exit) = exits.get(usize::from(number)) else {
        return;
    };
    if exit.column != column && exit.row != row {
        return;
    }
    state.exit_taken = Arrival {
        place: exit.place,
        x: exit.to_column,
        y: exit.to_row,
        facing: exit.facing,
    };
    state.field_requests.leave = true;
}

fn take_push(ground: &MapGround, walk_step: &mut WalkStep) {
    let step = ground.push_step as i8;
    walk_step.push_x = 0;
    walk_step.push_y = 0;
    walk_step.is_pushed = step != 0;
    if ground.push_way == PushWay::Up as u8 {
        walk_step.push_y = step.wrapping_neg();
    } else if ground.push_way == PushWay::Down as u8 {
        walk_step.push_y = step;
    } else if ground.push_way == PushWay::Left as u8 {
        walk_step.push_x = step.wrapping_neg();
    } else if ground.push_way == PushWay::Right as u8 {
        walk_step.push_x = step;
    }
}

/// `MapStepTaken`: the step is made: looks at the ground the leader comes to,
/// for exits, doors, height and push.
pub fn map_step_taken(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    leader: (u16, u16),
) {
    let spot = (
        leader.0.wrapping_add(walk_step.x as u16),
        leader.1.wrapping_add(walk_step.y as u16),
    );
    let column = (spot.0 >> 8) as u8;
    let row = (spot.1 >> 8) as u8;
    let tile = map_inside(field_map, i32::from(column), i32::from(row));
    let door = map_inside(
        field_map,
        i32::from(column),
        i32::from(row) + if walk_step.y < 0 { -1 } else { 1 },
    );
    let ground = map_ground_at_spot(field_map, slopes, tile, spot);
    let leader_object = party_object(state, 0);
    let exit = field_map
        .exits
        .get(usize::from(tile.row))
        .and_then(|line| line.get(usize::from(tile.column)))
        .copied()
        .unwrap_or(NO_EXIT);
    if ground.ladder && walk_step.y != 0 {
        walk_step.y = if walk_step.y < 0 {
            -(STEP_DOT as i16)
        } else {
            STEP_DOT as i16
        };
    }
    if map_height_closes(ground.level, walk_step.leader_height) {
        walk_step.x = 0;
        walk_step.y = 0;
        return;
    }
    if !state.field_requests.leave && exit != NO_EXIT {
        take_exit(state, exits, exit, column, row);
    }
    if map_ground_of(field_map, door).door {
        state.field_doors.asked = door;
        state.field_requests.door = true;
    }
    if !ground.level.apart {
        walk_step.leader_height = ground.level.height;
        if let Some(index) = leader_object
            && let Some(object) = state.field_objects.get_mut(index)
        {
            object.upper_priority = ground.upper_depth;
            object.lower_priority = ground.lower_depth;
        }
    }
    walk_step.on_ladder = ground.ladder;
    let ground_tile = map_ground_of(field_map, tile);
    take_push(&ground_tile, walk_step);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{GroundLevel, GroundShape, MapGround, PlaceExit, PushWay};
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer, TileSpot, WalkStep};

    #[test]
    fn ground_shapes_heights_objects_exits_doors_and_push_work() {
        let mut slopes = vec![GroundSlope::default(); GROUND_SLOPES];
        slopes[0] = GroundSlope {
            shift: 0,
            from_right: false,
            beginning: 0,
            second_beyond: true,
        };
        let mut map = FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let tile = TileSpot { column: 1, row: 1 };
        map.ground[1][1] = MapGround {
            shape: GroundShape::Second as u8,
            levels: [
                GroundLevel {
                    height: 1,
                    apart: false,
                },
                GroundLevel {
                    height: 2,
                    apart: false,
                },
            ],
            upper_in_front: true,
            lower_in_front: false,
            push_way: PushWay::Right as u8,
            push_step: 3,
            door: true,
            ..MapGround::default()
        };
        let ground = map_ground_at_spot(&map, &slopes, tile, (0x10, 0x10));
        assert_eq!(ground.level.height, 2);
        assert_eq!(ground.upper_depth, 3);
        assert_eq!(ground.lower_depth, 2);
        assert!(!ground.ladder);
        map.ground[1][1].shape = GroundShape::LeftHalf as u8;
        assert_eq!(map_ground_at_spot(&map, &slopes, tile, (0x10, 0x10)).level.height, 2);
        assert_eq!(map_ground_at_spot(&map, &slopes, tile, (0x90, 0x10)).level.height, 1);
        map.ground[1][1].shape = GroundShape::Ladder as u8;
        assert!(map_ground_at_spot(&map, &slopes, tile, (0x10, 0x10)).ladder);
        map.ground[1][1].shape = GroundShape::Slope as u8;
        assert_eq!(map_ground_at_spot(&map, &slopes, tile, (0x10, 0x10)).level.height, 2);
        assert!(map_height_closes(
            GroundLevel {
                height: HEIGHT_CLOSED,
                apart: false
            },
            2
        ));
        assert!(!map_height_closes(
            GroundLevel {
                height: 2,
                apart: false
            },
            2
        ));
        assert!(map_height_closes(
            GroundLevel {
                height: 1,
                apart: false
            },
            2
        ));
        assert!(map_height_closes(
            GroundLevel {
                height: 1,
                apart: true
            },
            HEIGHT_ANY
        ));
        assert!(map_chest_on(
            &{
                let mut chest_map = map.clone();
                chest_map.chests[1][1] = 2;
                chest_map
            },
            tile
        ));
        let mut state = FieldState {
            object_count: 4,
            ..FieldState::default()
        };
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.field_objects[0] = FieldObject::default();
        state.field_objects[1] = FieldObject {
            x: 0x0110,
            y: 0x0110,
            on_screen: true,
            solid: true,
            ..FieldObject::default()
        };
        assert!(map_object_blocks_step(&mut state, (0x0118, 0x0110)));
        assert_eq!(state.field_party.talk, 1);
        state.field_objects[1].solid = false;
        assert!(!map_object_blocks_step(&mut state, (0x0118, 0x0110)));
        state.field_objects[1].on_screen = false;
        assert!(!map_object_blocks_step(&mut state, (0x0118, 0x0110)));
        assert_eq!(state.field_party.talk, NO_OBJECT);
        // Column difference has the carry cleared, so exactly 0xE0 is within range.
        state.field_objects[1].on_screen = true;
        state.field_objects[1].solid = true;
        state.field_objects[1].x = 0x0110 + 0xE0;
        state.field_objects[1].y = 0x0110;
        assert!(map_object_blocks_step(&mut state, (0x0110, 0x0110)));
        state.field_objects[1].x = 0x0110 + 0xE1;
        assert!(!map_object_blocks_step(&mut state, (0x0110, 0x0110)));
        // Row difference is one smaller when the object precedes the third member.
        state.field_objects[1].x = 0x0110;
        state.field_objects[1].y = 0x0110 + 0xE0;
        state.field_party.members = [0, 3, 2];
        assert!(map_object_blocks_step(&mut state, (0x0110, 0x0110)));
        // With the third member at object 0, object 1 has the carry set and
        // exactly 0xE0 is outside the range.
        state.field_party.members[2] = 0;
        assert!(!map_object_blocks_step(&mut state, (0x0110, 0x0110)));
        state.field_objects[1].y = 0x0110 + 0xDF;
        assert!(map_object_blocks_step(&mut state, (0x0110, 0x0110)));
        state.field_objects[1].on_screen = false;
        let exits = vec![PlaceExit {
            column: 1,
            row: 1,
            length: 1,
            down: false,
            place: 9,
            to_column: 4,
            to_row: 5,
            facing: 2,
            end: 0,
        }];
        map.exits[1][1] = 0;
        map.ground[2][1].door = true;
        let mut walk = WalkStep {
            x: 0,
            y: 0,
            leader_height: 1,
            ..WalkStep::default()
        };
        let mut state_leader = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state_leader.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        map.ground[1][1] = MapGround {
            shape: GroundShape::First as u8,
            levels: [
                GroundLevel {
                    height: 1,
                    apart: false,
                },
                GroundLevel::default(),
            ],
            upper_in_front: true,
            lower_in_front: false,
            push_way: PushWay::Right as u8,
            push_step: 3,
            ..MapGround::default()
        };
        map_step_taken(
            &mut state_leader,
            &map,
            &slopes,
            &exits,
            &mut walk,
            (0x0118, 0x0110),
        );
        assert!(state_leader.field_requests.leave);
        assert_eq!(state_leader.exit_taken.place, 9);
        assert!(state_leader.field_requests.door);
        assert_eq!(state_leader.field_doors.asked.row, 2);
        assert_eq!(walk.push_x, 3);
        assert_eq!(state_leader.field_objects[0].upper_priority, 3);
        assert_eq!(state_leader.field_objects[0].lower_priority, 2);
        map.ground[1][1].shape = GroundShape::Ladder as u8;
        state_leader.field_requests.leave = true;
        let mut walk = WalkStep {
            y: -4,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_taken(
            &mut state_leader,
            &map,
            &slopes,
            &exits,
            &mut walk,
            (0x0118, 0x0110),
        );
        assert_eq!(walk.y, -16);
        assert!(walk.on_ladder);
        map.ground[1][1].levels[0].height = HEIGHT_CLOSED;
        map.ground[1][1].shape = GroundShape::First as u8;
        let mut walk = WalkStep {
            x: 4,
            y: 4,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_taken(
            &mut state_leader,
            &map,
            &slopes,
            &exits,
            &mut walk,
            (0x0118, 0x0110),
        );
        assert_eq!((walk.x, walk.y), (0, 0));
    }
}
