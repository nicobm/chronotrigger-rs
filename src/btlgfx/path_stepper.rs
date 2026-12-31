//! `path_stepper.c`: once a frame all that is on a way in a battle goes on.

use crate::btlgfx::figures::{ENEMIES, FIRST_ENEMY, FigureMotionState};
use crate::btlgfx::numbers::battle_gfx_sine_times;
use crate::btlgfx::path_circles::{
    battle_gfx_effect_circle, battle_gfx_effect_fly_out, battle_gfx_effect_orbit,
    battle_gfx_figure_circle, battle_gfx_figure_fly_out, battle_gfx_figure_oval,
    battle_gfx_shake,
};
use crate::btlgfx::path_homing::{battle_gfx_effect_homing, battle_gfx_figure_homing};
use crate::btlgfx::path_lines::{
    battle_gfx_effect_leap_line, battle_gfx_effect_leap_to, battle_gfx_effect_line,
    battle_gfx_figure_leap_line, battle_gfx_figure_leap_to, battle_gfx_figure_line,
};
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::ways::{
    MOVER_FIGURES, MOVER_SPRITES, MotionKind, QUARTER_TURN, WaysData, WaysState,
};

fn battle_gfx_walk_enemies(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    data: &WaysData<'_>,
) {
    const WALK_LENGTH: u8 = 8;
    for index in (0..ENEMIES).rev() {
        let mut enemy = figures.enemy_motion[index];
        if !enemy.walks {
            continue;
        }
        enemy.step_countdown = enemy.step_countdown.wrapping_sub(1);
        if enemy.step_countdown != 0 {
            figures.enemy_motion[index] = enemy;
            continue;
        }
        enemy.step_countdown = figures.usual_delay[FIRST_ENEMY + index];
        let way = enemy.walk_step.wrapping_add(figures.usual_speed[FIRST_ENEMY + index]);
        enemy.walk_step = way;
        if way >= WALK_LENGTH {
            enemy.walks = false;
            enemy.walk_step = 0;
        }
        if let Some(mover) = ways.figure_mover_mut(FIRST_ENEMY + index) {
            let across = battle_gfx_sine_times(
                enemy.heading.wrapping_add(QUARTER_TURN),
                i32::from(way),
                data.fine_sine_table,
            );
            let down = battle_gfx_sine_times(
                enemy.heading,
                i32::from(way),
                data.fine_sine_table,
            );
            mover.x = i32::from(enemy.walk_from.x).wrapping_add(i32::from(across)) as i16;
            mover.y = i32::from(enemy.walk_from.y).wrapping_add(i32::from(down)) as i16;
        }
        figures.enemy_motion[index] = enemy;
    }
}

#[allow(clippy::too_many_arguments)]
fn step_mover(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    data: &WaysData<'_>,
    bounds: BattleBounds,
    number: usize,
    sprite: bool,
) {
    let motion = if sprite {
        let Some(mover) = ways.sprite_mover_mut(number) else {
            return;
        };
        if !mover.moving {
            return;
        }
        mover.step_countdown = mover.step_countdown.wrapping_sub(1);
        if mover.step_countdown != 0 {
            return;
        }
        mover.step_countdown = mover.step_delay;
        mover.motion
    } else {
        let Some(mover) = ways.figure_mover_mut(number) else {
            return;
        };
        if !mover.moving {
            return;
        }
        mover.step_countdown = mover.step_countdown.wrapping_sub(1);
        if mover.step_countdown != 0 {
            return;
        }
        mover.step_countdown = mover.step_delay;
        mover.motion
    };
    if sprite {
        match motion {
            MotionKind::Line => battle_gfx_effect_line(ways, number),
            MotionKind::Arc => battle_gfx_effect_leap_line(ways, number),
            MotionKind::Walk => battle_gfx_effect_fly_out(ways, number, bounds, data),
            MotionKind::Circle => battle_gfx_effect_circle(ways, number, data),
            MotionKind::HighLeap => battle_gfx_effect_leap_to(ways, number),
            MotionKind::Ellipse => battle_gfx_effect_orbit(ways, figures, number, data),
            MotionKind::Shake => {}
            MotionKind::Curve => battle_gfx_effect_homing(ways, number, data),
        }
    } else {
        match motion {
            MotionKind::Line => battle_gfx_figure_line(ways, number),
            MotionKind::Arc => {
                battle_gfx_figure_leap_line(ways, &mut figures.shifts, number);
            }
            MotionKind::Walk => battle_gfx_figure_fly_out(ways, number, bounds, data),
            MotionKind::Circle => {
                battle_gfx_figure_circle(ways, figures, number, data);
            }
            MotionKind::HighLeap => {
                battle_gfx_figure_leap_to(ways, &mut figures.shifts, number);
            }
            MotionKind::Ellipse => {
                battle_gfx_figure_oval(ways, figures, number, data);
            }
            MotionKind::Shake => battle_gfx_shake(ways, figures, number, data),
            MotionKind::Curve => battle_gfx_figure_homing(ways, number, data),
        }
    }
}

/// `BattleGfxStepPaths`: moves every figure and effect sprite on a way.
pub fn battle_gfx_step_paths(
    ways: &mut WaysState,
    figures: &mut FigureMotionState,
    data: &WaysData<'_>,
    bounds: BattleBounds,
) {
    if !figures.action_playing {
        if !figures.walks_held {
            battle_gfx_walk_enemies(ways, figures, data);
        }
        return;
    }
    for figure in (0..MOVER_FIGURES).rev() {
        step_mover(ways, figures, data, bounds, figure, false);
    }
    for sprite in (0..MOVER_SPRITES).rev() {
        step_mover(ways, figures, data, bounds, sprite, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{EnemyMotion, FigureMotionState};
    use crate::btlgfx::ways::{Facing, Mover, Point};
    use crate::data::tables::field::QUARTER_STEPS;

    fn fixture() -> (Vec<u8>, Vec<[u8; QUARTER_STEPS]>, Vec<u8>) {
        let mut fine = vec![0u8; 1024];
        for (index, slot) in fine.iter_mut().enumerate() {
            let angle = index / 4;
            *slot = match angle {
                64 => 255,
                _ => 0,
            };
        }
        (fine, vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS], vec![0u8; 256])
    }

    #[test]
    fn enemy_walks_between_actions_while_held_ones_do_not() {
        let (fine, quarter, facing) = fixture();
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut ways = WaysState::default();
        let mut figures = FigureMotionState {
            enemy_motion: [EnemyMotion {
                walks: true,
                step_countdown: 1,
                walk_step: 0,
                heading: 0,
                walk_from: Point { x: 10, y: 20 },
                ..EnemyMotion::default()
            }; ENEMIES],
            ..FigureMotionState::default()
        };
        figures.usual_delay[FIRST_ENEMY] = 2;
        figures.usual_speed[FIRST_ENEMY] = 8;
        battle_gfx_step_paths(&mut ways, &mut figures, &data, BattleBounds::default());
        assert_eq!(figures.enemy_motion[0].walk_step, 0);
        assert_eq!(figures.enemy_motion[0].step_countdown, 2);
        let mover = ways.figure_mover(FIRST_ENEMY).expect("enemy mover");
        assert_eq!((mover.x, mover.y), (17, 20));
        figures.walks_held = true;
        figures.enemy_motion[0].walks = true;
        figures.enemy_motion[0].step_countdown = 1;
        battle_gfx_step_paths(&mut ways, &mut figures, &data, BattleBounds::default());
        assert_eq!(figures.enemy_motion[0].step_countdown, 1);
    }

    #[test]
    fn playing_action_steps_movers_by_motion_kind() {
        let (fine, quarter, facing) = fixture();
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 10,
            from: Point { x: 10, y: 10 },
            goal: Point { x: 20, y: 10 },
            step_x: 256,
            step_y: 0,
            line_steps: 2,
            moving: true,
            motion: MotionKind::Line,
            step_countdown: 1,
            facing: Facing::Right,
            ..Mover::default()
        };
        ways.movers[MOVER_FIGURES] = Mover {
            moving: true,
            motion: MotionKind::Shake,
            step_countdown: 1,
            ..Mover::default()
        };
        let mut figures = FigureMotionState {
            action_playing: true,
            ..FigureMotionState::default()
        };
        battle_gfx_step_paths(&mut ways, &mut figures, &data, BattleBounds::default());
        assert_eq!(ways.figure_mover(0).map(|mover| mover.x), Some(11));
        assert_eq!(ways.sprite_mover(0).map(|mover| mover.x), Some(0));
    }
}
