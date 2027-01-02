//! `object_poses_run.c`: when an object needs a new picture: its animation
//! counts down here, and whose has gone a step on gets the next pose.

use crate::data::tables::field::{
    FieldFiguresTables, FigureLook, ANIMATION_STEPS,
};
use crate::field::object_poses::{
    object_pose_make, object_pose_restore, object_pose_stuck_fixed_large,
};
use crate::field::{
    FieldState, ANIMATE_COUNTED, ANIMATE_LOOP, ANIMATION_POSE_END, ANIMATION_RESTARTS,
    FACINGS, FACE_RIGHT, FIELD_OBJECTS, NO_POSE, OBJECT_SECOND, OBJECT_THIRD,
};
use crate::video::picture::{TileSetId, VideoResources};

/// `ObjectAnimationTick`: one frame of an object's animation.
pub fn object_animation_tick(
    state: &mut FieldState,
    tables: &FieldFiguresTables<'_>,
    object_index: usize,
) {
    const TURNS_DONE: u8 = 1;
    const TURNS_LAST: u8 = 2;
    const JUST_PLACED: u8 = 2;
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    let Some(all) = tables
        .figure_animations
        .get(usize::from(object.look.animation))
    else {
        return;
    };
    let animation = if object.animation_kind <= ANIMATE_LOOP {
        object.animation
    } else {
        object.counted_animation
    };
    let time_base = usize::from(all.time_first) + usize::from(animation) * ANIMATION_STEPS;
    let times = &tables.figure_animation_times;
    if object.pose_ticks > 1 {
        if let Some(object) = state.field_objects.get_mut(object_index) {
            object.pose_ticks -= 1;
        }
        return;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.pose_ticks = 0;
    }
    if object.out_of_play {
        return;
    }
    if (object.object_type == OBJECT_SECOND || object.object_type == OBJECT_THIRD)
        && state.field_party.placed == JUST_PLACED
    {
        state.field_party.placed = 0;
    }
    let Some(object) = state.field_objects.get_mut(object_index) else {
        return;
    };
    object.pose_waits = true;
    object.animation_step = object.animation_step.wrapping_add(1);
    let step = usize::from(object.animation_step);
    object.pose_ticks = times.get(time_base + step).copied().unwrap_or(0);
    if object.pose_ticks != 0 {
        return;
    }
    object.pose_ticks = times.get(time_base).copied().unwrap_or(0);
    if object.animation_kind == ANIMATE_COUNTED {
        if object.animation_turns == TURNS_DONE || object.animation_turns == TURNS_LAST {
            object.animation_turns = TURNS_DONE;
            object.animation_step = object.animation_step.wrapping_sub(1);
            return;
        }
        object.animation_turns = object.animation_turns.wrapping_sub(2);
    }
    object.animation_step = 0;
}

/// `ObjectPoseLookUp`: finds the pose an object's animation shows at its
/// present step.
pub fn object_pose_look_up(
    state: &mut FieldState,
    tables: &FieldFiguresTables<'_>,
    object_index: usize,
) -> u8 {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return NO_POSE;
    };
    let Some(all) = tables
        .figure_animations
        .get(usize::from(object.look.animation))
    else {
        return NO_POSE;
    };
    let counted = object.animation_kind == ANIMATE_COUNTED;
    let facing = if object.facing < FACINGS as u8 {
        usize::from(object.facing)
    } else {
        usize::from(FACE_RIGHT)
    };
    let step = if object.animation_step == ANIMATION_RESTARTS {
        0
    } else {
        usize::from(object.animation_step)
    };
    let animation = if counted {
        object.counted_animation
    } else {
        object.animation
    };
    let base = usize::from(all.pose_first)
        + facing * usize::from(all.steps)
        + usize::from(animation) * ANIMATION_STEPS;
    let poses = &tables.figure_animation_poses;
    let pose = poses.get(base + step).copied().unwrap_or(ANIMATION_POSE_END);
    if pose != ANIMATION_POSE_END {
        return pose;
    }
    if counted {
        if object.animation_turns > 1 && object.on_screen
            && let Some(object) = state.field_objects.get_mut(object_index)
        {
            object.animation_turns -= 1;
        }
        return NO_POSE;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.animation_step = ANIMATION_RESTARTS;
    }
    poses.get(base).copied().unwrap_or(NO_POSE)
}

fn looks_new(state: &mut FieldState, number: usize) -> bool {
    let Some(now) = state.field_objects.get(number).map(|object| object.look) else {
        return false;
    };
    let old = state
        .object_looks
        .get(number)
        .copied()
        .unwrap_or_default();
    let is_new = now.figure != old.figure || now.poses != old.poses || now.size != old.size;
    if let Some(slot) = state.object_looks.get_mut(number) {
        *slot = now;
    }
    is_new
}

/// `ObjectPosesRun`: makes the new poses of all objects that wait for one.
pub fn object_poses_run(
    state: &mut FieldState,
    resources: &mut VideoResources,
    field_sprite_tiles: TileSetId,
    tables: &FieldFiguresTables<'_>,
) {
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for number in 0..count {
        if looks_new(state, number)
            && let Some(object) = state.field_objects.get_mut(number)
        {
            object.has_sprites = false;
        }
        if state
            .field_objects
            .get(number)
            .is_some_and(|object| object.pose_waits)
        {
            if state
                .field_objects
                .get(number)
                .is_some_and(object_pose_stuck_fixed_large)
            {
                return;
            }
            object_pose_make(state, resources, field_sprite_tiles, tables, number);
        }
        if state
            .field_objects
            .get(number)
            .is_some_and(|object| !object.has_sprites)
        {
            object_pose_restore(state, resources, field_sprite_tiles, tables, number);
        }
    }
    let _ = (FigureLook::default, FACE_RIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{FigureAnimations, FigureLook};
    use crate::field::{FieldObject, FieldState};

    fn tables(times: Vec<u8>, poses: Vec<u8>) -> FieldFiguresTables<'static> {
        FieldFiguresTables {
            figure_tiles: BlockSet::from_parts(vec![0], &[]),
            figure_poses: BlockSet::from_parts(vec![0], &[]),
            figure_animations: vec![FigureAnimations {
                pose_first: 0,
                steps: 4,
                time_first: 0,
            }],
            figure_animation_poses: poses,
            figure_animation_times: times,
            figure_colours: vec![[0; 12]],
            character_looks: vec![],
            person_looks: vec![],
            enemy_looks: vec![],
            enemy_bodies: vec![],
        }
    }

    #[test]
    fn animation_ticks_lookup_and_poses_run_update_objects() {
        let mut state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            animation: 0,
            animation_kind: crate::field::ANIMATE_BY_MOVEMENT,
            pose_ticks: 0,
            on_screen: true,
            drawing_state: 1,
            ..FieldObject::default()
        };
        let tables = tables(vec![1, 5, 5, 5], vec![0, 1, 2, 0xFF]);
        object_animation_tick(&mut state, &tables, 0);
        assert_eq!(state.field_objects[0].pose_ticks, 5);
        state.field_objects[0].pose_ticks = 1;
        object_animation_tick(&mut state, &tables, 0);
        assert!(state.field_objects[0].pose_waits);
        assert_eq!(state.field_objects[0].animation_step, 2);
        state.field_objects[0].animation_step = 0;
        assert_eq!(object_pose_look_up(&mut state, &tables, 0), 0);
        state.field_objects[0].animation_step = 3;
        assert_eq!(object_pose_look_up(&mut state, &tables, 0), 0);
        assert_eq!(state.field_objects[0].animation_step, ANIMATION_RESTARTS);
        let mut resources = crate::video::picture::VideoResources::new();
        let tiles = resources.add_tile_set(16, 1024);
        object_poses_run(&mut state, &mut resources, tiles, &tables);
        assert_eq!(state.object_looks[0], FigureLook::default());
    }

    #[test]
    fn fixed_large_pose_blocks_the_pose_queue() {
        let tables = tables(vec![1, 5, 5, 5], vec![0, 1, 2, 0xFF]);
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            animation_kind: crate::field::ANIMATE_STILL,
            drawing_state: 1,
            on_screen: true,
            pose_waits: true,
            pose: NO_POSE,
            look: FigureLook {
                size: 2,
                ..FigureLook::default()
            },
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            animation_kind: crate::field::ANIMATE_STILL,
            drawing_state: 1,
            on_screen: true,
            pose_waits: true,
            pose: 9,
            look: FigureLook::default(),
            ..FieldObject::default()
        };
        let mut resources = crate::video::picture::VideoResources::new();
        let tiles = resources.add_tile_set(16, 1024);
        object_poses_run(&mut state, &mut resources, tiles, &tables);
        assert!(!state.field_objects[0].has_sprites);
        assert_eq!(state.field_objects[0].pose, NO_POSE);
        assert!(state.field_objects[0].pose_waits);
        assert!(!state.field_objects[1].has_sprites);
        assert_eq!(state.field_objects[1].pose, 9);
        assert!(state.field_objects[1].pose_waits);
    }
}
