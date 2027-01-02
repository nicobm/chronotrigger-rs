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

fn add16(a: u16, b: u16, carry: bool) -> (u16, bool) {
    let sum = u32::from(a) + u32::from(b) + u32::from(carry);
    (sum as u16, sum > 0xFFFF)
}

fn sub16(a: u16, b: u16, carry: bool) -> (u16, bool) {
    add16(a, !b, carry)
}

fn right_side(x: u16, step_x: i16) -> u16 {
    let (side, carry) = add16(x, BODY as u16, false);
    add16(side, step_x as u16, carry).0
}

fn right_side_plain(x: u16, step_x: i16) -> u16 {
    x.wrapping_add(BODY as u16).wrapping_add(step_x as u16)
}

fn left_side(x: u16, step_x: i16) -> u16 {
    x.wrapping_sub(BODY as u16).wrapping_add(step_x as u16)
}

fn left_side_and_carry(x: u16, step_x: i16) -> u16 {
    let (side, carry) = sub16(x, BODY as u16, true);
    add16(side, step_x as u16, carry).0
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
    foot: i32,
    top: i32,
    slide: i32,
) {
    walk_step.y = slide as i16;
    if slide < 0 {
        if closed(field_map, slopes, walk_step, side, foot + slide) {
            walk_step.x = 0;
            if closed(field_map, slopes, walk_step, still, top + slide) {
                walk_step.y = 0;
                return;
            }
        } else if closed(field_map, slopes, walk_step, side, top + slide) {
            stop(walk_step);
            return;
        }
    } else {
        if closed(field_map, slopes, walk_step, side, foot + slide) {
            stop(walk_step);
            return;
        }
        if closed(field_map, slopes, walk_step, side, top + slide) {
            walk_step.x = 0;
            if closed(field_map, slopes, walk_step, still, foot + slide) {
                walk_step.y = 0;
                return;
            }
        }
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
    if closed(field_map, slopes, walk_step, closed_column, side) {
        walk_step.y = 0;
        if closed(field_map, slopes, walk_step, open_column, still) {
            walk_step.x = 0;
            return;
        }
    } else if closed(field_map, slopes, walk_step, open_column, side) {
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
    let side_value = if walk_step.x < 0 {
        left_side(at.0, walk_step.x)
    } else {
        right_side(at.0, walk_step.x)
    };
    let still = i32::from(side_value.wrapping_sub(walk_step.x as u16));
    let side = i32::from(side_value);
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
        let closed_at = left + SLIDE;
        let open_at = i32::from(right_side(at.0, SLIDE as i16));
        slide_aside(
            state,
            field_map,
            slopes,
            exits,
            walk_step,
            at,
            side,
            still,
            closed_at,
            open_at,
            SLIDE,
        );
    } else if right_test == SpotTest::Closed {
        let (first, carry) = add16((-SLIDE) as u16, at.0, false);
        let (closed_value, _) = add16(first, BODY as u16, carry);
        let closed_at = i32::from(closed_value);
        let open_at = i32::from(left_side(at.0, (-SLIDE) as i16));
        slide_aside(
            state,
            field_map,
            slopes,
            exits,
            walk_step,
            at,
            side,
            still,
            closed_at,
            open_at,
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
    let right = walk_step.x >= 0;
    let step_x = walk_step.x;
    let lead_x = match (right, goes_up) {
        (true, true) => right_side(at.0, step_x),
        (false, _) => left_side(at.0, step_x),
        (true, false) => right_side_plain(at.0, step_x),
    };
    let lead_y = i32::from(at.1)
        - if goes_up { BODY } else { 0 }
        + i32::from(walk_step.y);
    let behind = i32::from(at.1) - if goes_up { 0 } else { BODY };
    let behind_y = behind + i32::from(walk_step.y);
    if object_blocks(state, i32::from(lead_x), lead_y) {
        stop(walk_step);
        return;
    }
    let corner_closed = closed(field_map, slopes, walk_step, i32::from(lead_x), lead_y);
    let opposite_x = match (right, goes_up) {
        (true, true) => left_side(at.0, step_x),
        (false, _) => right_side(at.0, step_x),
        (true, false) => left_side_and_carry(at.0, step_x),
    };
    if closed(
        field_map,
        slopes,
        walk_step,
        i32::from(opposite_x),
        lead_y,
    ) {
        if closed(
            field_map,
            slopes,
            walk_step,
            i32::from(lead_x),
            behind_y,
        ) {
            stop(walk_step);
            return;
        }
        walk_step.y = 0;
        step_sideways(state, field_map, slopes, exits, walk_step, at);
        return;
    }
    let second_x = match (right, goes_up) {
        (true, true) => lead_x,
        (false, _) => left_side_and_carry(at.0, step_x),
        (true, false) => right_side(at.0, step_x),
    };
    if closed(
        field_map,
        slopes,
        walk_step,
        i32::from(second_x),
        behind_y,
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

    #[test]
    fn wall_carry_helpers_and_slant_shift_match_the_original() {
        assert_eq!(right_side(0xFFF0, 1), 0x62);
        assert_eq!(left_side_and_carry(0x100, 0x10), 0xA1);
        assert_eq!(left_side_and_carry(0x60, 0x10), 0x00);
        let slopes = vec![];
        let exits: Vec<PlaceExit> = Vec::new();
        let mut state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state.field_party.members = [0, crate::field::NO_OBJECT, crate::field::NO_OBJECT];
        let mut map = open_map();
        // Up-left slant: the second left-corner test is one sixteenth right
        // when the leader's x is at least BODY.
        state.field_objects[0] = FieldObject {
            x: 0x027F,
            y: 0x0250,
            ..FieldObject::default()
        };
        map.chests[2][2] = 1;
        let mut walk = WalkStep {
            x: -16,
            y: -16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (0, -16));

        // Up step with only the right corner closed: the slide-left test
        // takes the carry of SLIDE_BACK + x when x >= 16.
        let mut map = open_map();
        state.field_objects[0] = FieldObject {
            x: 0x019F,
            y: 0x0100,
            ..FieldObject::default()
        };
        map.ground[0][2].levels[0].height = 0;
        let mut walk = WalkStep {
            y: -16,
            leader_height: 1,
            ..WalkStep::default()
        };
        map_step_against_walls(&mut state, &map, &slopes, &exits, &mut walk);
        assert_eq!((walk.x, walk.y), (-16, 0));
    }
}
