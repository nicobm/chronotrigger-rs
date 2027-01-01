//! `party_pictures.c`: the party members' facing and pictures on the map,
//! chosen by the speeds and the ground.

use crate::field::object_heading::field_random;
use crate::field::{
    party_object, FieldObject, FieldState, WalkStep, ANIMATION_CHOOSES, ANIMATION_CLIMB,
    ANIMATION_IDLE, ANIMATION_RUN, ANIMATION_RUN_HELD, ANIMATION_STAND, ANIMATION_WALK, CHOICE_OPEN,
    FACE_DOWN, FACE_LEFT, FACE_RIGHT, FACE_UP, STEP_DOT,
};

fn set_picture(state: &mut FieldState, member: usize, picture: u8) {
    let Some(object) = state.field_objects.get_mut(member) else {
        return;
    };
    if object.animation != picture {
        object.animation = picture;
        object.animation_step = 0;
        object.pose_ticks = 0;
    }
}

fn restart_idle_time(state: &mut FieldState) {
    state.field_party.still_frames = 0;
    state.field_party.long_still = false;
}

fn picture_walk(state: &mut FieldState, member: usize) {
    restart_idle_time(state);
    set_picture(state, member, ANIMATION_WALK);
}

fn picture_run(state: &mut FieldState, member: usize, pushed: bool, walk_step: &WalkStep) {
    let gets_on = walk_step.leader_x != 0 || walk_step.leader_y != 0;
    let is_leader = party_object(state, 0) == Some(member);
    restart_idle_time(state);
    let picture = if is_leader && !gets_on && !pushed {
        ANIMATION_RUN_HELD
    } else {
        ANIMATION_RUN
    };
    set_picture(state, member, picture);
}

fn picture_stand(state: &mut FieldState, member: usize, random_numbers: &[u8]) {
    const IDLE_FROM: u16 = 767;
    const DRAW_EVERY: u16 = 128;
    const IDLES_BELOW: u8 = 8;
    if state.dialogue.choice == CHOICE_OPEN && party_object(state, 0) == Some(member) {
        set_picture(state, member, ANIMATION_CHOOSES);
        return;
    }
    if state.field_party.player_control
        && (state.field_party.long_still || state.field_party.still_frames >= IDLE_FROM)
    {
        if state.field_party.still_frames % DRAW_EVERY != DRAW_EVERY - 1 {
            return;
        }
        state.field_party.long_still = true;
        if field_random(state, random_numbers) < IDLES_BELOW {
            set_picture(state, member, ANIMATION_IDLE);
            return;
        }
    }
    set_picture(state, member, ANIMATION_STAND);
}

/// `PartyPictureClimb`: gives a member the climbing picture of a ladder.
pub fn party_picture_climb(state: &mut FieldState, member: usize) {
    set_picture(state, member, ANIMATION_CLIMB);
}

fn pace(speed: i8) -> u32 {
    let size = i32::from(speed).unsigned_abs() / STEP_DOT as u32;
    if size > 2 { 2 } else { size }
}

/// `PartyMoveBySpeeds`: turns a member the way it moves and gives it the
/// picture of walking or running.
pub fn party_move_by_speeds(
    state: &mut FieldState,
    member: usize,
    across: i8,
    down: i8,
    pushed: bool,
    walk_step: &WalkStep,
    random_numbers: &[u8],
) {
    let pace_across = pace(across);
    let pace_down = pace(down);
    let aside = if across < 0 { FACE_LEFT } else { FACE_RIGHT };
    let ahead = if down < 0 { FACE_UP } else { FACE_DOWN };
    if pace_across == 0 && pace_down == 0 {
        picture_stand(state, member, random_numbers);
        return;
    }
    let Some(object) = state.field_objects.get_mut(member) else {
        return;
    };
    if pace_across == 0 {
        object.facing = ahead;
    } else if pace_down == 0 || object.facing != ahead {
        object.facing = aside;
    }
    if pace_across == 2 || pace_down == 2 {
        picture_run(state, member, pushed, walk_step);
    } else {
        picture_walk(state, member);
    }
}

const _: () = {
    let _ = FieldObject::default;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState, WalkStep, NO_OBJECT};

    #[test]
    fn party_pictures_follow_speeds_facing_and_idling() {
        let mut state = FieldState::default();
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_party.player_control = true;
        state.field_objects[0] = FieldObject::default();
        state.field_objects[1] = FieldObject::default();
        let mut walk_step = WalkStep::default();
        let random = [0u8, 7, 9];
        party_move_by_speeds(&mut state, 0, 16, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].facing, FACE_RIGHT);
        assert_eq!(state.field_objects[0].animation, ANIMATION_WALK);
        state.field_party.still_frames = 20;
        party_move_by_speeds(&mut state, 0, 32, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_RUN_HELD);
        assert_eq!(state.field_party.still_frames, 0);
        walk_step.leader_x = 8;
        party_move_by_speeds(&mut state, 0, 32, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_RUN);
        party_move_by_speeds(&mut state, 0, 32, 0, true, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_RUN);
        party_move_by_speeds(&mut state, 0, 0, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_STAND);
        state.field_party.still_frames = 767;
        party_move_by_speeds(&mut state, 0, 0, 0, false, &walk_step, &random);
        assert!(state.field_party.long_still);
        assert_eq!(state.field_objects[0].animation, ANIMATION_IDLE);
        party_move_by_speeds(&mut state, 0, 0, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_STAND);
        state.dialogue.choice = CHOICE_OPEN;
        party_move_by_speeds(&mut state, 0, 0, 0, false, &walk_step, &random);
        assert_eq!(state.field_objects[0].animation, ANIMATION_CHOOSES);
        state.dialogue.choice = 0;
        state.field_objects[1].facing = FACE_UP;
        party_move_by_speeds(&mut state, 1, -16, -16, false, &walk_step, &random);
        assert_eq!(state.field_objects[1].facing, FACE_UP);
        assert_eq!(state.field_objects[1].animation, ANIMATION_WALK);
        party_picture_climb(&mut state, 1);
        assert_eq!(state.field_objects[1].animation, ANIMATION_CLIMB);
    }
}
