//! `walk_walls.c`: the leader against the walls and objects: whether the
//! frame's step can be made, sliding around a corner, and slanting steps.

use crate::data::tables::field::{GroundSlope, PlaceExit};
use crate::field::party_object;
use crate::field::walk_ground::{
    map_chest_on, map_ground_at_spot, map_height_closes, map_object_blocks_step,
    map_step_taken,
};
use crate::field::{map_inside, FieldMap, FieldState, WalkStep, STEP_DOT};

const BODY: i32 = 7 * 16;
const MIDDLE: i32 = 4 * 16;
const SLIDE: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpotTest {
    Open,
    Closed,
    Chest,
}

fn test_spot(
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    walk_step: &mut WalkStep,
    x: i32,
    y: i32,
) -> SpotTest {
    let spot = (x as u16, y as u16);
    let tile = map_inside(
        field_map,
        i32::from((spot.0 >> 8) as u8),
        i32::from((spot.1 >> 8) as u8),
    );
    if map_chest_on(field_map, tile) {
        return SpotTest::Chest;
    }
    let ground = map_ground_at_spot(field_map, slopes, tile, spot);
    if ground.ladder && walk_step.y != 0 {
        walk_step.y = if walk_step.y < 0 {
            -(STEP_DOT as i16)
        } else {
            STEP_DOT as i16
        };
    }
    if map_height_closes(ground.level, walk_step.leader_height) {
        SpotTest::Closed
    } else {
        SpotTest::Open
    }
}

fn closed(
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    walk_step: &mut WalkStep,
    x: i32,
    y: i32,
) -> bool {
    test_spot(field_map, slopes, walk_step, x, y) != SpotTest::Open
}

fn object_blocks(state: &mut FieldState, x: i32, y: i32) -> bool {
    map_object_blocks_step(state, (x as u16, y as u16))
}

fn stop(walk_step: &mut WalkStep) {
    walk_step.x = 0;
    walk_step.y = 0;
}

#[allow(clippy::too_many_arguments)]
fn slide_up_or_down(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    at: (u16, u16),
    side: i32,
    still: i32,
    closed_row: i32,
    open_row: i32,
    slide: i32,
) {
    walk_step.y = slide as i16;
    if closed(field_map, slopes, walk_step, side, closed_row + slide) {
        walk_step.x = 0;
        if closed(field_map, slopes, walk_step, still, open_row + slide) {
            walk_step.y = 0;
            return;
        }
    } else if closed(field_map, slopes, walk_step, side, open_row + slide) {
        stop(walk_step);
        return;
    }
    map_step_taken(state, field_map, slopes, exits, walk_step, at);
}

#[allow(clippy::too_many_arguments)]
fn slide_aside(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    at: (u16, u16),
    side: i32,
    still: i32,
    closed_column: i32,
    open_column: i32,
    slide: i32,
) {
    walk_step.x = slide as i16;
    if closed(field_map, slopes, walk_step, closed_column + slide, side) {
        walk_step.y = 0;
        if closed(field_map, slopes, walk_step, open_column + slide, still) {
            walk_step.x = 0;
            return;
        }
    } else if closed(field_map, slopes, walk_step, open_column + slide, side) {
        stop(walk_step);
        return;
    }
    map_step_taken(state, field_map, slopes, exits, walk_step, at);
}

#[allow(clippy::too_many_arguments)]
fn step_sideways(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    at: (u16, u16),
) {
    let still = i32::from(at.0)
        + if walk_step.x < 0 {
            -BODY
        } else {
            BODY
        };
    let side = still + i32::from(walk_step.x);
    let foot = i32::from(at.1);
    let top = foot - BODY;
    if object_blocks(state, side, i32::from(at.1) - MIDDLE) {
        walk_step.x = 0;
        return;
    }
    let lower = test_spot(field_map, slopes, walk_step, side, foot);
    if lower == SpotTest::Chest {
        walk_step.x = 0;
        return;
    }
    let upper_closed = closed(field_map, slopes, walk_step, side, top);
    if lower == SpotTest::Closed {
        if upper_closed {
            walk_step.x = 0;
        } else {
            slide_up_or_down(
                state,
                field_map,
                slopes,
                exits,
                walk_step,
                at,
                side,
                still,
                foot,
                top,
                -SLIDE,
            );
        }
    } else if !upper_closed {
        map_step_taken(state, field_map, slopes, exits, walk_step, at);
    } else if closed(field_map, slopes, walk_step, side, foot + SLIDE) {
        stop(walk_step);
    } else {
        slide_up_or_down(
            state,
            field_map,
            slopes,
            exits,
            walk_step,
            at,
            side,
            still,
            top,
            foot,
            SLIDE,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn step_up_or_down(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    at: (u16, u16),
) {
    let still = if walk_step.y < 0 {
        i32::from(at.1) - BODY
    } else {
        i32::from(at.1)
    };
    let side = still + i32::from(walk_step.y);
    let left = i32::from(at.0) - BODY;
    let right = i32::from(at.0) + BODY;
    if object_blocks(state, i32::from(at.0), side) {
        walk_step.y = 0;
        return;
    }
    let left_test = test_spot(field_map, slopes, walk_step, left, side);
    if left_test == SpotTest::Chest {
        walk_step.y = 0;
        return;
    }
    let right_test = test_spot(field_map, slopes, walk_step, right, side);
    if right_test == SpotTest::Chest
        || (left_test == SpotTest::Closed && right_test == SpotTest::Closed)
    {
        walk_step.y = 0;
    } else if left_test == SpotTest::Closed {
        slide_aside(
            state,
            field_map,
            slopes,
            exits,
            walk_step,
            at,
            side,
            still,
            left,
            right,
            SLIDE,
        );
    } else if right_test == SpotTest::Closed {
        slide_aside(
            state,
            field_map,
            slopes,
            exits,
            walk_step,
            at,
            side,
            still,
            right,
            left,
            -SLIDE,
        );
    } else {
        map_step_taken(state, field_map, slopes, exits, walk_step, at);
    }
}

#[allow(clippy::too_many_arguments)]
fn step_slanting(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    at: (u16, u16),
) {
    let goes_up = walk_step.y < 0;
    let body = if walk_step.x < 0 { -BODY } else { BODY };
    let lead_x = i32::from(at.0) + body + i32::from(walk_step.x);
    let lead_y = i32::from(at.1) - if goes_up { BODY } else { 0 } + i32::from(walk_step.y);
    let behind = i32::from(at.1) - if goes_up { 0 } else { BODY };
    if object_blocks(state, lead_x, lead_y) {
        stop(walk_step);
        return;
    }
    let corner_closed = closed(field_map, slopes, walk_step, lead_x, lead_y);
    if closed(
        field_map,
        slopes,
        walk_step,
        i32::from(at.0) - body + i32::from(walk_step.x),
        lead_y,
    ) {
        if closed(
            field_map,
            slopes,
            walk_step,
            lead_x,
            behind + i32::from(walk_step.y),
        ) {
            stop(walk_step);
            return;
        }
        walk_step.y = 0;
        step_sideways(state, field_map, slopes, exits, walk_step, at);
        return;
    }
    if closed(
        field_map,
        slopes,
        walk_step,
        lead_x,
        behind + i32::from(walk_step.y),
    ) {
        walk_step.x = 0;
        step_up_or_down(state, field_map, slopes, exits, walk_step, at);
        return;
    }
    if corner_closed {
        stop(walk_step);
        return;
    }
    map_step_taken(state, field_map, slopes, exits, walk_step, at);
}

/// `MapStepAgainstWalls`: tests the frame's step against the map and the
/// objects, by the way it goes.
pub fn map_step_against_walls(
    state: &mut FieldState,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
) {
    let Some(leader) = party_object(state, 0).and_then(|index| state.field_objects.get(index)) else {
        return;
    };
    let at = (leader.x, leader.y);
    if walk_step.x != 0 && walk_step.y != 0 {
        step_slanting(state, field_map, slopes, exits, walk_step, at);
    } else if walk_step.x != 0 {
        step_sideways(state, field_map, slopes, exits, walk_step, at);
    } else if walk_step.y != 0 {
        step_up_or_down(state, field_map, slopes, exits, walk_step, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{GroundLevel, GroundShape, MapGround};
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer, WalkStep};
    use crate::field::NO_CHEST;

    fn open_map() -> FieldMap {
        let ground = MapGround {
            shape: GroundShape::First as u8,
            levels: [
                GroundLevel {
                    height: 1,
                    apart: false,
                },
                GroundLevel {
                    height: 1,
                    apart: false,
                },
            ],
            ..MapGround::default()
        };
        FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ground: [[ground; 64]; 64],
            chests: [[NO_CHEST; 64]; 64],
            ..FieldMap::default()
        }
    }

    #[test]
    fn walls_walk_slide_stop_and_slant() {
        let slopes = vec![];
        let exits: Vec<PlaceExit> = Vec::new();
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_party.members = [0, crate::field::NO_OBJECT, crate::field::NO_OBJECT];
        let mut map = open_map();
        let mut walk = WalkStep {
            x: 16,
            leader_height: 1,
            ..WalkStep::default()
        };
        state.field_objects[0] = FieldObject {
            x: 0x04F0,
            y: 0x0400,
            ..FieldObject::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (16, 0));
        map.ground[4][5].levels[0].height = 0;
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (16, -16));
        let mut walk = WalkStep {
            x: 16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map.ground[4][5].levels[0].height = 1;
        map.chests[4][5] = 1;
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!(walk.x, 0);
        map.chests[4][5] = NO_CHEST;
        state.field_objects[1] = FieldObject {
            x: 0x0570,
            y: 0x03C0,
            on_screen: true,
            solid: true,
            ..FieldObject::default()
        };
        let mut walk = WalkStep {
            x: 16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!(walk.x, 0);
        assert_eq!(state.field_party.talk, 1);
        state.field_objects[1].on_screen = false;
        state.field_objects[0].x = 0x0400;
        state.field_objects[0].y = 0x04F0;
        map.chests[5][3] = 1;
        let mut walk = WalkStep {
            y: 16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!(walk.y, 0);
        map.chests[5][3] = NO_CHEST;
        let mut walk = WalkStep {
            y: 16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!(walk.y, 16);
        state.field_objects[0].x = 0x0400;
        state.field_objects[0].y = 0x0400;
        let mut walk = WalkStep {
            x: 16,
            y: -16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (16, -16));
        map.ground[3][4].levels[0].height = 0;
        map.ground[3][3].levels[0].height = 0;
        let mut walk = WalkStep {
            x: 16,
            y: -16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (0, 0));
    }
}
