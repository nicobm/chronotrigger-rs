//! `party_follow.c`: the party on the map: the leader's steps are recorded, and
//! the second and third member walk them after the leader.

use crate::data::tables::field::{GroundSlope, HEIGHT_CLOSED};
use crate::field::party_pictures::{party_move_by_speeds, party_picture_climb};
use crate::field::walk_ground::map_ground_at_spot;
use crate::field::{
    map_inside, party_object, FieldMap, FieldObject, FieldState, TrailStep, WalkStep, PARTY_IS_THERE,
    PARTY_TWO_GO, STEP_DOT, TRAIL_STEPS,
};
use crate::system::game::{Game, PARTY};

const MIDDLE: u16 = 0x80;
const LOWEST: u16 = 0xFF;

fn trail_after(place: u8) -> u8 {
    (place + 1) % u8::try_from(TRAIL_STEPS).unwrap_or(0)
}

fn set_priorities(state: &mut FieldState, member: usize, upper: u8, lower: u8) {
    if let Some(object) = party_object(state, member)
        && let Some(of) = state.field_objects.get_mut(object)
    {
        of.upper_priority = upper;
        of.lower_priority = lower;
    }
}

/// `PartyTrailStart`: sets the party up on a new map.
pub fn party_trail_start(
    state: &mut FieldState,
    game: &Game,
    field_map: &FieldMap,
    slopes: &[GroundSlope],
    walk_step: &mut WalkStep,
) {
    let tile = map_inside(
        field_map,
        i32::from(game.arrival.x),
        i32::from(game.arrival.y),
    );
    let spot = (
        (u16::from(tile.column) << 8) | MIDDLE,
        (u16::from(tile.row) << 8) | LOWEST,
    );
    let ground = map_ground_at_spot(field_map, slopes, tile, spot);
    for member in 0..PARTY {
        if let Some(place) = state.field_party.trail_places.get_mut(member) {
            *place = 0;
        }
        set_priorities(
            state,
            member,
            if member == 0 {
                ground.upper_depth
            } else {
                ground.lower_depth
            },
            ground.lower_depth,
        );
    }
    state.field_party.trail[0] = TrailStep::default();
    walk_step.leader_height = if ground.level.height == HEIGHT_CLOSED {
        1
    } else {
        ground.level.height
    };
    walk_step.on_ladder = ground.ladder;
    walk_step.is_pushed = false;
}

/// `PartyTrailRestart`: the followers' trail begins anew at the leader.
pub fn party_trail_restart(state: &mut FieldState) {
    let newest = state.field_party.trail_places[0];
    state.field_party.trail_places[1] = newest;
    state.field_party.trail_places[2] = newest;
    if let Some(slot) = state.field_party.trail.get_mut(usize::from(newest)) {
        *slot = TrailStep::default();
    }
}

fn hold_picture(member: &mut FieldObject) {
    member.animation_step = 0;
    member.pose_ticks = 0;
}

fn picture_on_ladder(state: &mut FieldState, member: usize, down: i8) {
    if down == 0 {
        if let Some(object) = state.field_objects.get_mut(member) {
            hold_picture(object);
        }
    } else {
        party_picture_climb(state, member);
    }
}

fn leader_picture(
    state: &mut FieldState,
    leader: usize,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    if walk_step.on_ladder {
        picture_on_ladder(state, leader, walk_step.pad_y);
    } else {
        party_move_by_speeds(
            state,
            leader,
            walk_step.pad_x,
            walk_step.pad_y,
            walk_step.is_pushed,
            walk_step,
            random_numbers,
        );
    }
}

/// `PartyLeaderStep`: the leader's frame: chooses its picture, gives it its
/// step, and records that for the others.
pub fn party_leader_step(
    state: &mut FieldState,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    let Some(leader) = party_object(state, 0) else {
        return;
    };
    leader_picture(state, leader, walk_step, random_numbers);
    if let Some(object) = state.field_objects.get_mut(leader) {
        object.step_x = i16::from(walk_step.leader_x);
        object.step_y = i16::from(walk_step.leader_y);
    }
    if walk_step.leader_x == 0 && walk_step.leader_y == 0 {
        return;
    }
    let place = trail_after(state.field_party.trail_places[0]);
    state.field_party.trail_places[0] = place;
    let upper = state.field_objects[leader].upper_priority;
    let lower = state.field_objects[leader].lower_priority;
    if let Some(slot) = state.field_party.trail.get_mut(usize::from(place)) {
        *slot = TrailStep {
            step_x: walk_step.leader_x,
            step_y: walk_step.leader_y,
            pad_x: walk_step.pad_x,
            pad_y: walk_step.pad_y,
            upper_priority: upper,
            lower_priority: lower,
            on_ladder: walk_step.on_ladder,
            is_pushed: walk_step.is_pushed,
        };
    }
}

fn whole_dots(movement: i8) -> i32 {
    let half = STEP_DOT / 2;
    if movement & half as i8 == 0 {
        return i32::from(movement);
    }
    if movement < 0 {
        i32::from(movement) - half
    } else {
        i32::from(movement) + half
    }
}

fn wait_picture(
    state: &mut FieldState,
    member: usize,
    step: &TrailStep,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    if step.on_ladder {
        if (step.pad_y == 0 || step.step_y == 0 || step.step_y == step.pad_y)
            && let Some(object) = state.field_objects.get_mut(member)
        {
            hold_picture(object);
        }
    } else if step.is_pushed {
        let across = (i32::from(step.pad_x) - whole_dots(step.step_x)) as i8;
        let down = (i32::from(step.pad_y) - whole_dots(step.step_y)) as i8;
        party_move_by_speeds(state, member, across, down, false, walk_step, random_numbers);
    } else {
        party_move_by_speeds(state, member, 0, 0, false, walk_step, random_numbers);
    }
}

fn walk_recorded(
    state: &mut FieldState,
    member: usize,
    step: &TrailStep,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    if let Some(object) = state.field_objects.get_mut(member) {
        object.step_x = i16::from(step.step_x);
        object.step_y = i16::from(step.step_y);
        object.upper_priority = step.upper_priority;
        object.lower_priority = step.lower_priority;
    }
    if step.on_ladder {
        picture_on_ladder(state, member, step.pad_y);
    } else {
        party_move_by_speeds(
            state,
            member,
            step.pad_x,
            step.pad_y,
            false,
            walk_step,
            random_numbers,
        );
    }
}

/// `PartyFollowerStep`: a follower's frame: walks the leader's steps after the
/// one before it, at a distance.
pub fn party_follower_step(
    state: &mut FieldState,
    member: usize,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    const GAP_WALKING: u32 = 24;
    const GAP_STANDING: u32 = 16;
    let Some(object) = party_object(state, member) else {
        return;
    };
    if let Some(of) = state.field_objects.get_mut(object) {
        of.step_x = 0;
        of.step_y = 0;
    }
    let leader_moves = walk_step.leader_x != 0 || walk_step.leader_y != 0;
    let place = state.field_party.trail_places[member];
    let before = state.field_party.trail_places[member - 1];
    let behind = ((i32::from(before) - i32::from(place) + TRAIL_STEPS as i32)
        % TRAIL_STEPS as i32) as u32;
    if behind < (if leader_moves { GAP_WALKING } else { GAP_STANDING }) {
        let step = state.field_party.trail[usize::from(place)];
        wait_picture(state, object, &step, walk_step, random_numbers);
        return;
    }
    let place = trail_after(place);
    state.field_party.trail_places[member] = place;
    let step = state.field_party.trail[usize::from(place)];
    walk_recorded(state, object, &step, walk_step, random_numbers);
}

const _: () = {
    let _ = (PARTY_IS_THERE, PARTY_TWO_GO);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{GroundLevel, GroundShape, MapGround};
    use crate::field::{
        FieldMap, FieldObject, FieldState, MapLayer, WalkStep, ANIMATION_CLIMB, ANIMATION_STAND,
        ANIMATION_WALK, FACE_RIGHT, NO_OBJECT,
    };
    use crate::system::game::{Arrival, Game};

    fn open_map() -> FieldMap {
        FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ground: [[MapGround {
                shape: GroundShape::First as u8,
                levels: [
                    GroundLevel {
                        height: 2,
                        apart: false,
                    },
                    GroundLevel {
                        height: 2,
                        apart: false,
                    },
                ],
                upper_in_front: true,
                lower_in_front: false,
                ..MapGround::default()
            }; 64]; 64],
            ..FieldMap::default()
        }
    }

    #[test]
    fn trail_start_leader_and_follower_steps_work() {
        let slopes: Vec<GroundSlope> = Vec::new();
        let mut map = open_map();
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[0] = FieldObject::default();
        state.field_objects[1] = FieldObject::default();
        let game = Game {
            arrival: Arrival {
                x: 2,
                y: 3,
                ..Arrival::default()
            },
            ..Game::default()
        };
        let mut walk = WalkStep {
            is_pushed: true,
            on_ladder: true,
            leader_height: 9,
            ..WalkStep::default()
        };
        party_trail_start(&mut state, &game, &map, &slopes, &mut walk);
        assert_eq!(state.field_party.trail_places, [0, 0, 0]);
        assert_eq!(state.field_objects[0].upper_priority, 3);
        assert_eq!(state.field_objects[0].lower_priority, 2);
        assert_eq!(state.field_objects[1].upper_priority, 2);
        assert_eq!(state.field_objects[1].lower_priority, 2);
        assert_eq!(walk.leader_height, 2);
        assert!(!walk.on_ladder);
        assert!(!walk.is_pushed);
        map.ground[3][2].shape = GroundShape::Ladder as u8;
        party_trail_start(&mut state, &game, &map, &slopes, &mut walk);
        assert!(walk.on_ladder);
        map.ground[3][2].levels[0].height = HEIGHT_CLOSED;
        party_trail_start(&mut state, &game, &map, &slopes, &mut walk);
        assert_eq!(walk.leader_height, 1);
        state.field_party.trail_places[0] = 5;
        state.field_party.trail[5] = TrailStep {
            pad_x: 7,
            ..TrailStep::default()
        };
        party_trail_restart(&mut state);
        assert_eq!(state.field_party.trail_places, [5, 5, 5]);
        assert_eq!(state.field_party.trail[5], TrailStep::default());
        state.field_party.trail_places[0] = 0;
        state.field_objects[0] = FieldObject {
            upper_priority: 3,
            lower_priority: 2,
            ..FieldObject::default()
        };
        state.field_party.player_control = false;
        let random = [0u8; 16];
        let walk = WalkStep {
            pad_x: 16,
            leader_x: 16,
            ..WalkStep::default()
        };
        party_leader_step(&mut state, &walk, &random);
        assert_eq!(state.field_objects[0].facing, FACE_RIGHT);
        assert_eq!(state.field_objects[0].animation, ANIMATION_WALK);
        assert_eq!(state.field_objects[0].step_x, 16);
        assert_eq!(state.field_objects[0].step_y, 0);
        assert_eq!(state.field_party.trail_places[0], 1);
        let recorded = state.field_party.trail[1];
        assert_eq!(recorded.step_x, 16);
        assert_eq!(recorded.pad_x, 16);
        assert_eq!(recorded.upper_priority, 3);
        assert_eq!(recorded.lower_priority, 2);
        state.field_party.trail_places[0] = 30;
        state.field_party.trail_places[1] = 0;
        state.field_party.trail[1] = TrailStep {
            step_x: 16,
            step_y: 0,
            pad_x: 16,
            pad_y: 0,
            upper_priority: 3,
            lower_priority: 2,
            on_ladder: false,
            is_pushed: false,
        };
        let walk = WalkStep {
            pad_x: 16,
            leader_x: 16,
            ..WalkStep::default()
        };
        party_follower_step(&mut state, 1, &walk, &random);
        assert_eq!(state.field_party.trail_places[1], 1);
        assert_eq!(state.field_objects[1].step_x, 16);
        assert_eq!(state.field_objects[1].step_y, 0);
        assert_eq!(state.field_objects[1].upper_priority, 3);
        assert_eq!(state.field_objects[1].lower_priority, 2);
        assert_eq!(state.field_objects[1].facing, FACE_RIGHT);
        assert_eq!(state.field_objects[1].animation, ANIMATION_WALK);
        state.field_party.trail_places[0] = 30;
        state.field_party.trail_places[1] = 29;
        let walk = WalkStep::default();
        party_follower_step(&mut state, 1, &walk, &random);
        assert_eq!(state.field_party.trail_places[1], 29);
        assert_eq!(state.field_objects[1].step_x, 0);
        assert_eq!(state.field_objects[1].step_y, 0);
        assert_eq!(state.field_objects[1].animation, ANIMATION_STAND);
        state.field_party.trail_places[0] = 40;
        state.field_party.trail_places[1] = 10;
        state.field_party.trail[11] = TrailStep {
            step_x: 0,
            step_y: 16,
            pad_x: 0,
            pad_y: 1,
            upper_priority: 3,
            lower_priority: 2,
            on_ladder: true,
            is_pushed: false,
        };
        let walk = WalkStep {
            leader_x: 1,
            ..WalkStep::default()
        };
        party_follower_step(&mut state, 1, &walk, &random);
        assert_eq!(state.field_party.trail_places[1], 11);
        assert_eq!(state.field_objects[1].step_y, 16);
        assert_eq!(state.field_objects[1].animation, ANIMATION_CLIMB);
        state.field_party.trail_places[0] = 30;
        state.field_party.trail_places[1] = 29;
        state.field_party.trail[29] = TrailStep {
            pad_x: 32,
            step_x: 8,
            pad_y: 0,
            step_y: 0,
            upper_priority: 2,
            lower_priority: 2,
            on_ladder: false,
            is_pushed: true,
        };
        let walk = WalkStep::default();
        party_follower_step(&mut state, 1, &walk, &random);
        assert_eq!(state.field_objects[1].facing, FACE_RIGHT);
        assert_eq!(state.field_objects[1].animation, ANIMATION_WALK);
        assert_eq!(whole_dots(8), 16);
        assert_eq!(whole_dots(-8), -16);
        assert_eq!(whole_dots(16), 16);
    }
}
