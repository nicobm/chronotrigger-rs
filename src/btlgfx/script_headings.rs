//! `script_headings.c`: the animation scripts' commands that turn somebody:
//! the way they look, one of four, and the way they head, one of 256 angles,
//! by which walks and shakes go.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureMotionState, FigurePicture,
};
use crate::btlgfx::numbers::battle_gfx_angle_between;
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::script_points::{
    ScriptPointContext, battle_gfx_script_facing, battle_gfx_script_point,
};
use crate::btlgfx::scripts::{
    PART_HELPER_1, PART_TARGETS, ScriptState,
};
use crate::btlgfx::ways::{MOVER_SPRITES, WaysData, WaysState};

/// The state that the heading commands read and change.
pub struct ScriptHeadingState<'a> {
    pub script: &'a mut ScriptState,
    pub ways: &'a mut WaysState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub figures: &'a FigureMotionState,
    pub bounds: BattleBounds,
    pub data: &'a WaysData<'a>,
}

impl ScriptHeadingState<'_> {
    fn point_context(&self) -> ScriptPointContext<'_> {
        ScriptPointContext {
            script: &*self.script,
            pictures: self.pictures,
            figures: self.figures,
            ways: &*self.ways,
            bounds: self.bounds,
            data: self.data,
        }
    }
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `BattleGfxScriptTurn`: makes a figure or a sprite look some way.
pub fn battle_gfx_script_turn(
    state: &mut ScriptHeadingState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = state.script.script_movers(part, &mut list);
    let command_facing = operand(command, 1);
    for &mover in list.iter().take(count) {
        let facing = {
            let context = state.point_context();
            battle_gfx_script_facing(&context, usize::from(command_facing), usize::from(mover))
        };
        if let Some(own) = state.ways.movers.get_mut(usize::from(mover)) {
            own.facing = facing;
        }
    }
    2
}

fn heading_movers(state: &ScriptHeadingState<'_>, part: usize, list: &mut [u8; FIGHTERS]) -> usize {
    if part != PART_TARGETS {
        return state.script.script_movers(part, list);
    }
    let mut count = 0;
    while count < FIGHTERS {
        let actor = state.script.script_actor(PART_HELPER_1 + count);
        if actor == FIGHTER_NONE {
            break;
        }
        list[count] = actor;
        count += 1;
    }
    count
}

fn set_heading(state: &mut ScriptHeadingState<'_>, part: usize, heading: u8) {
    let mut list = [0u8; FIGHTERS];
    let count = heading_movers(state, part, &mut list);
    for &mover in list.iter().take(count) {
        if let Some(own) = state.ways.movers.get_mut(usize::from(mover)) {
            own.heading = heading;
        }
    }
}

/// `BattleGfxScriptHeadAs`: makes somebody head the same way as another.
pub fn battle_gfx_script_head_as(
    state: &mut ScriptHeadingState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_SPRITE_NAMED: u8 = 10;
    let named = operand(command, 1);
    let leader_heading = if named >= FIRST_SPRITE_NAMED {
        let sprite = usize::from((named - FIRST_SPRITE_NAMED) % MOVER_SPRITES as u8);
        state
            .ways
            .sprite_mover(sprite)
            .map_or(0, |mover| mover.heading)
    } else {
        let actor = state.script.script_actor(usize::from(named));
        let leader = if actor != FIGHTER_NONE {
            actor
        } else {
            state.script.action_show.actor
        };
        state
            .ways
            .figure_mover(usize::from(leader))
            .map_or(0, |mover| mover.heading)
    };
    set_heading(state, part, leader_heading);
    state.script.script.run_on = true;
    2
}

/// `BattleGfxScriptHeadAlong`: makes somebody head the way from one point to
/// another, both named by their numbers.
pub fn battle_gfx_script_head_along(
    state: &mut ScriptHeadingState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mover = state.script.script_mover(part);
    let heading = {
        let context = state.point_context();
        let from = battle_gfx_script_point(&context, usize::from(operand(command, 1)), mover);
        let to = battle_gfx_script_point(&context, usize::from(operand(command, 2)), mover);
        battle_gfx_angle_between(from, to, state.data.quarter_directions)
    };
    set_heading(state, part, heading);
    state.script.script.run_on = true;
    3
}

/// `BattleGfxScriptHeadAside`: turns somebody's heading by an angle.
pub fn battle_gfx_script_head_aside(
    state: &mut ScriptHeadingState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = heading_movers(state, part, &mut list);
    let aside = operand(command, 1);
    for &mover in list.iter().take(count) {
        if let Some(own) = state.ways.movers.get_mut(usize::from(mover)) {
            own.heading = own.heading.wrapping_add(aside);
        }
    }
    state.script.script.run_on = true;
    2
}

/// `BattleGfxScriptHead`: sets the heading of a figure, a sprite or all
/// targets.
pub fn battle_gfx_script_head(
    state: &mut ScriptHeadingState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mut list = [0u8; FIGHTERS];
    let count = state.script.script_movers(part, &mut list);
    let heading = operand(command, 1);
    for &mover in list.iter().take(count) {
        if let Some(own) = state.ways.movers.get_mut(usize::from(mover)) {
            own.heading = heading;
        }
    }
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, PART_FIRST_TARGET, PART_HELPER_2, PART_SPRITES};
    use crate::btlgfx::ways::{Facing, Mover};
    use crate::data::tables::field::QUARTER_STEPS;

    struct Fixture {
        script: ScriptState,
        ways: WaysState,
        pictures: [FigurePicture; FIGHTERS],
        figures: FigureMotionState,
        bounds: BattleBounds,
        fine: Vec<u8>,
        quarter: Vec<[u8; QUARTER_STEPS]>,
        facing: Vec<u8>,
    }

    impl Fixture {
        fn new() -> Self {
            let fine = vec![0u8; 1024];
            let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
            for (row, line) in quarter.iter_mut().enumerate() {
                for (column, slot) in line.iter_mut().enumerate() {
                    *slot = if row == 0 && column == 0 {
                        0
                    } else if row == 0 {
                        192
                    } else {
                        128
                    };
                }
            }
            let mut facing = vec![0u8; 256];
            for (angle, slot) in facing.iter_mut().enumerate() {
                *slot = match angle {
                    0..=31 => 0,
                    32..=95 => 3,
                    96..=159 => 1,
                    _ => 2,
                };
            }
            let script = ScriptState {
                action_show: ActionShow {
                    actor: 0,
                    helpers: [1, 2],
                    targets: [3, 4, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    ..ActionShow::default()
                },
                ..ScriptState::default()
            };
            let mut ways = WaysState::default();
            ways.movers[0] = Mover {
                x: 100,
                y: 80,
                heading: 30,
                ..Mover::default()
            };
            ways.movers[1] = Mover {
                x: 40,
                y: 20,
                heading: 10,
                ..Mover::default()
            };
            ways.movers[2] = Mover {
                x: 60,
                y: 20,
                ..Mover::default()
            };
            ways.movers[3] = Mover {
                x: 200,
                y: 80,
                ..Mover::default()
            };
            ways.movers[crate::btlgfx::ways::MOVER_FIGURES] = Mover {
                heading: 70,
                ..Mover::default()
            };
            Self {
                script,
                ways,
                pictures: [FigurePicture::default(); FIGHTERS],
                figures: FigureMotionState::default(),
                bounds: BattleBounds::default(),
                fine,
                quarter,
                facing,
            }
        }

        fn run<R>(&mut self, action: impl FnOnce(&mut ScriptHeadingState<'_>) -> R) -> R {
            let data = WaysData {
                fine_sine_table: &self.fine,
                quarter_directions: &self.quarter,
                facing_of_angle: &self.facing,
            };
            let mut state = ScriptHeadingState {
                script: &mut self.script,
                ways: &mut self.ways,
                pictures: &self.pictures,
                figures: &self.figures,
                bounds: self.bounds,
                data: &data,
            };
            action(&mut state)
        }
    }

    #[test]
    fn turn_head_and_aside_change_movers() {
        let mut fixture = Fixture::new();
        fixture.run(|state| {
            assert_eq!(battle_gfx_script_turn(state, PART_ACTOR, &[0, 23]), 2);
            assert_eq!(state.ways.movers[0].facing, Facing::Right);
            assert_eq!(battle_gfx_script_head(state, PART_SPRITES + 2, &[0, 99]), 2);
            assert_eq!(state.ways.movers[crate::btlgfx::ways::MOVER_FIGURES + 2].heading, 99);
            assert_eq!(battle_gfx_script_head_aside(state, PART_ACTOR, &[0, 200]), 2);
            assert_eq!(state.ways.movers[0].heading, 230);
            assert_eq!(state.ways.movers[1].heading, 10);
            assert!(state.script.script.run_on);
            state.script.script.run_on = false;
            assert_eq!(battle_gfx_script_head_aside(state, PART_TARGETS, &[0, 5]), 2);
            assert_eq!(state.ways.movers[0].heading, 230);
            assert_eq!(state.ways.movers[1].heading, 15);
            assert_eq!(state.ways.movers[2].heading, 5);
            assert_eq!(state.ways.movers[3].heading, 5);
            assert_eq!(state.ways.movers[4].heading, 5);
            assert!(state.script.script.run_on);
        });
    }

    #[test]
    fn head_as_and_along_take_leaders_and_points() {
        let mut fixture = Fixture::new();
        fixture.run(|state| {
            assert_eq!(battle_gfx_script_head_as(state, PART_ACTOR, &[0, 0]), 2);
            assert_eq!(state.ways.movers[0].heading, 30);
            assert_eq!(battle_gfx_script_head_as(state, PART_HELPER_2, &[0, 10]), 2);
            assert_eq!(state.ways.movers[2].heading, 70);
            assert_eq!(battle_gfx_script_head_as(state, PART_FIRST_TARGET, &[0, 10]), 2);
            assert_eq!(state.ways.movers[3].heading, 70);
            assert_eq!(battle_gfx_script_head_as(state, PART_ACTOR, &[0, 5]), 2);
            assert_eq!(state.ways.movers[0].heading, 30);
            assert_eq!(battle_gfx_script_head_along(state, PART_ACTOR, &[0, 0, 3]), 3);
            assert_eq!(state.ways.movers[0].heading, 64);
            assert_eq!(state.ways.movers[1].heading, 10);
        });
    }
}
