//! `event_object_animation.c`: event commands that choose an object's
//! animation, and the choice made when an object walks.

use crate::field::{
    event_byte, event_go_on, event_stop, EventNext, FieldObject, FieldState, ANIMATE_BY_MOVEMENT,
    ANIMATE_COUNTED, ANIMATE_LOOP, ANIMATE_STILL, ANIMATION_RUN, ANIMATION_STAND, ANIMATION_WALK,
    NO_POSE, OBJECT_APART, STEP_DOT,
};

const NO_LOOP: u8 = 0xFF;
const PLAY_NOT_BEGUN: u8 = 0;
const PLAY_DONE: u8 = 1;

fn begin_animation(object: &mut FieldObject) {
    object.animation_step = 0;
    object.pose_ticks = 0;
}

fn animate(object: &mut FieldObject, kind: u8, animation: u8) {
    object.animation = animation;
    object.animation_kind = kind;
    object.animation_turns = PLAY_NOT_BEGUN;
    begin_animation(object);
}

/// `EventLoopAnimation`: repeats an animation.
pub fn event_loop_animation(state: &mut FieldState, at: u16) -> EventNext {
    let animation = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        animate(object, ANIMATE_LOOP, animation);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventLoopStanding`: repeats the standing animation.
pub fn event_loop_standing(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        animate(object, ANIMATE_LOOP, ANIMATION_STAND);
    }
    event_go_on(at.wrapping_add(1))
}

/// `EventLoopWalking`: repeats the walking animation.
pub fn event_loop_walking(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        animate(object, ANIMATE_LOOP, ANIMATION_WALK);
    }
    event_go_on(at.wrapping_add(1))
}

/// `EventResetAnimation`: follows movement again.
pub fn event_reset_animation(state: &mut FieldState, at: u16) -> EventNext {
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        animate(object, ANIMATE_BY_MOVEMENT, ANIMATION_STAND);
    }
    event_go_on(at.wrapping_add(1))
}

fn end_play(object: &mut FieldObject) {
    if object.animation != NO_LOOP {
        let animation = object.animation;
        animate(object, ANIMATE_LOOP, animation);
    } else {
        animate(object, ANIMATE_BY_MOVEMENT, ANIMATION_STAND);
    }
}

fn leave_movement(object: &mut FieldObject, kind: u8) {
    if object.animation_kind == ANIMATE_BY_MOVEMENT {
        object.animation = NO_LOOP;
    }
    object.animation_kind = kind;
    begin_animation(object);
}

fn play(state: &mut FieldState, at: u16, times: u8, after: u16) -> EventNext {
    let current = usize::from(state.current_object);
    let animation = event_byte(state, at.wrapping_add(1));
    let Some(object) = state.field_objects.get_mut(current) else {
        return event_go_on(after);
    };
    if object.animation_turns == PLAY_DONE {
        end_play(object);
        return event_go_on(after);
    }
    if object.animation_turns == PLAY_NOT_BEGUN || animation != object.counted_animation {
        object.counted_animation = animation;
        leave_movement(object, ANIMATE_COUNTED);
        object.animation_turns = times.wrapping_add(PLAY_DONE);
    }
    event_stop(at)
}

/// `EventPlayAnimation`: plays an animation once and waits.
pub fn event_play_animation(state: &mut FieldState, at: u16) -> EventNext {
    play(state, at, 1, at.wrapping_add(2))
}

/// `EventPlayAnimationTimes`: plays an animation a number of times.
pub fn event_play_animation_times(state: &mut FieldState, at: u16) -> EventNext {
    let times = event_byte(state, at.wrapping_add(2));
    play(state, at, times, at.wrapping_add(3))
}

/// `EventShowStillPicture`: the object stands in one fixed picture.
pub fn event_show_still_picture(state: &mut FieldState, at: u16) -> EventNext {
    let fixed = event_byte(state, at.wrapping_add(1));
    if let Some(object) = state.field_objects.get_mut(usize::from(state.current_object)) {
        object.fixed_pose = fixed;
        leave_movement(object, ANIMATE_STILL);
    }
    event_stop(at.wrapping_add(2))
}

fn follow_movement(object: &mut FieldObject, animation: u8) {
    if object.animation != animation {
        object.animation = animation;
        begin_animation(object);
    }
}

fn size_of(speed: i16) -> i32 {
    i32::from(speed).abs()
}

/// `ObjectAnimateWalk`: picks the animation that goes with movement.
pub fn object_animate_walk(object: &mut FieldObject) {
    let running_speed = 2 * STEP_DOT;
    let speed = size_of(object.step_x) + size_of(object.step_y);
    if object.animation_kind == ANIMATE_STILL {
        if object.animation != NO_LOOP {
            object.animation_kind = ANIMATE_LOOP;
            return;
        }
        object.animation_kind = ANIMATE_BY_MOVEMENT;
    } else if object.animation_kind != ANIMATE_BY_MOVEMENT {
        return;
    }
    if speed == 0 {
        follow_movement(object, ANIMATION_STAND);
    } else if speed >= running_speed
        && object.object_type <= OBJECT_APART
        && !object.out_of_play
    {
        follow_movement(object, ANIMATION_RUN);
    } else {
        follow_movement(object, ANIMATION_WALK);
    }
}

/// `ObjectAnimateStand`: lets an arrived object stand still.
pub fn object_animate_stand(object: &mut FieldObject) {
    if object.animation_kind == ANIMATE_BY_MOVEMENT {
        follow_movement(object, ANIMATION_STAND);
    }
}

const _: () = {
    let _ = NO_POSE;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState};

    #[test]
    fn animation_commands_and_walking_choose_animations() {
        let mut state = FieldState::default();
        state.script_data[1] = 4;
        event_loop_animation(&mut state, 0);
        assert_eq!(state.field_objects[0].animation, 4);
        assert_eq!(state.field_objects[0].animation_kind, ANIMATE_LOOP);
        event_loop_standing(&mut state, 0);
        assert_eq!(state.field_objects[0].animation, ANIMATION_STAND);
        event_loop_walking(&mut state, 0);
        assert_eq!(state.field_objects[0].animation, ANIMATION_WALK);
        event_reset_animation(&mut state, 0);
        assert_eq!(state.field_objects[0].animation_kind, ANIMATE_BY_MOVEMENT);
        state.script_data[11] = 2;
        let next = event_play_animation(&mut state, 10);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].animation_turns, 2);
        state.field_objects[0].animation_turns = PLAY_DONE;
        let next = event_play_animation(&mut state, 10);
        assert!(next.more);
        assert_eq!(next.at, 12);
        state.script_data[21] = 9;
        let next = event_show_still_picture(&mut state, 20);
        assert!(!next.more);
        assert_eq!(state.field_objects[0].fixed_pose, 9);
        assert_eq!(state.field_objects[0].animation_kind, ANIMATE_STILL);
        let mut walker = FieldObject {
            object_type: crate::field::OBJECT_LEADER,
            step_x: 16,
            step_y: 16,
            ..FieldObject::default()
        };
        object_animate_walk(&mut walker);
        assert_eq!(walker.animation, ANIMATION_RUN);
        walker.step_x = 0;
        walker.step_y = 16;
        object_animate_walk(&mut walker);
        assert_eq!(walker.animation, ANIMATION_WALK);
        walker.step_y = 0;
        object_animate_walk(&mut walker);
        assert_eq!(walker.animation, ANIMATION_STAND);
    }
}
