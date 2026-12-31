//! `path_homing.c`: movers that fly to their goal in a curve.

use crate::btlgfx::numbers::{
    battle_gfx_angle_between, battle_gfx_facing_of, battle_gfx_sine_times,
};
use crate::btlgfx::path_sums::battle_gfx_is_near;
use crate::btlgfx::ways::{Mover, Point, QUARTER_TURN, WaysData, WaysState};

fn turn_to_goal(mover: &mut Mover, goal: u8) -> u8 {
    let mut angle = mover.homing.angle;
    if mover.homing.straight || angle == goal {
        return goal;
    }
    for _ in 0..mover.speed {
        angle = if mover.homing.shrinks {
            angle.wrapping_sub(1)
        } else {
            angle.wrapping_add(1)
        };
        if angle == goal {
            mover.homing.straight = true;
            break;
        }
    }
    angle
}

fn home_in(mover: &mut Mover, data: &WaysData<'_>) {
    const NEAR: i32 = 16;
    let place = Point {
        x: mover.x.max(0),
        y: mover.y.max(0),
    };
    if battle_gfx_is_near(place, mover.goal, NEAR) {
        mover.over = true;
        return;
    }
    let goal = battle_gfx_angle_between(place, mover.goal, data.quarter_directions);
    mover.homing.angle = turn_to_goal(mover, goal);
    if let Some(facing) = battle_gfx_facing_of(mover.homing.angle, data.facing_of_angle) {
        mover.facing = facing;
    }
    let across = battle_gfx_sine_times(
        mover.homing.angle.wrapping_add(QUARTER_TURN),
        i32::from(mover.speed),
        data.fine_sine_table,
    );
    let down = battle_gfx_sine_times(
        mover.homing.angle,
        i32::from(mover.speed),
        data.fine_sine_table,
    );
    mover.x = mover.x.wrapping_add(across);
    mover.y = mover.y.wrapping_add(down);
}

/// `BattleGfxFigureHoming`: moves a figure a step along its curve.
pub fn battle_gfx_figure_homing(
    ways: &mut WaysState,
    number: usize,
    data: &WaysData<'_>,
) {
    if let Some(mover) = ways.figure_mover_mut(number) {
        home_in(mover, data);
    }
}

/// `BattleGfxEffectHoming`: the same for an effect sprite.
pub fn battle_gfx_effect_homing(
    ways: &mut WaysState,
    number: usize,
    data: &WaysData<'_>,
) {
    if let Some(mover) = ways.sprite_mover_mut(number) {
        home_in(mover, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::MoverHoming;
    use crate::data::tables::field::QUARTER_STEPS;

    fn data() -> (Vec<u8>, Vec<[u8; QUARTER_STEPS]>, Vec<u8>) {
        let mut fine = vec![0u8; 1024];
        for (index, slot) in fine.iter_mut().enumerate() {
            let angle = index / 4;
            let value = match angle {
                0 => 0,
                64 => 255,
                128 => 0,
                192 => 0,
                _ => 64,
            };
            *slot = value;
        }
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        quarter[0][7] = 64;
        let facing = vec![0u8; 256];
        (fine, quarter, facing)
    }

    #[test]
    fn homing_turns_moves_and_finishes_near_the_goal() {
        let (fine, quarter, facing) = data();
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut ways = WaysState::default();
        let mover = ways.figure_mover_mut(0).expect("mover");
        mover.x = 0;
        mover.y = 0;
        mover.goal = Point { x: 1, y: 2 };
        mover.speed = 8;
        mover.homing = MoverHoming {
            angle: 0,
            straight: false,
            shrinks: false,
        };
        battle_gfx_figure_homing(&mut ways, 0, &data);
        assert!(ways.figure_mover(0).is_some_and(|mover| mover.over));
    }

    #[test]
    fn homing_moves_a_sprite_towards_its_goal() {
        let (fine, quarter, facing) = data();
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut ways = WaysState::default();
        let mover = ways.sprite_mover_mut(2).expect("sprite mover");
        mover.x = -10;
        mover.y = 0;
        mover.goal = Point { x: 60, y: 0 };
        mover.speed = 4;
        mover.homing = MoverHoming {
            angle: 0,
            straight: false,
            shrinks: false,
        };
        battle_gfx_effect_homing(&mut ways, 2, &data);
        let mover = ways.sprite_mover(2).expect("sprite mover");
        assert!(!mover.over);
        assert_eq!(mover.homing.angle, 4);
        assert_eq!(mover.x, -9);
        assert_eq!(mover.y, 1);
    }
}
