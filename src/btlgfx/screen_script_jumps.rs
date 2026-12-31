//! `screen_script_jumps.c`: opcodes of the screen's scripts that go on
//! somewhere else: jumps, loops and calls.

use crate::btlgfx::battle_palettes::{
    BATTLE_MOVES, MOVING_COLOURS, MovingColours,
};
use crate::btlgfx::figures::SpecialEnemy;
use crate::btlgfx::screen::{EffectState, LivingScene, ScreenCircle, ScreenScript};
use crate::btlgfx::scripts::{SCRIPT_VARIABLES, ScriptState};
use crate::data::tables::field::ColourMove;

/// The shared state that the jump opcodes read and change.
pub struct ScreenJumpState<'a> {
    pub script: &'a ScriptState,
    pub effect: &'a mut EffectState,
    pub living_scene: &'a LivingScene,
    pub circles: &'a [ScreenCircle; 2],
    pub moving_colours: &'a [MovingColours; MOVING_COLOURS],
    pub special_enemy: &'a SpecialEnemy,
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn place_at(operands: &[u8]) -> u32 {
    u32::from(operand(operands, 0)) | (u32::from(operand(operands, 1)) << 8)
}

fn place_at_offset(operands: &[u8], offset: usize) -> u32 {
    u32::from(operand(operands, offset))
        | (u32::from(operand(operands, offset + 1)) << 8)
}

fn variable(state: &ScreenJumpState<'_>, operand_number: u8) -> u8 {
    let index = usize::from(operand_number) % SCRIPT_VARIABLES;
    state.script.script.variables[index] as u8
}

/// `screen_go_back`: a jump back, counted from the first operand.
pub fn screen_go_back(own: &mut ScreenScript, operands_place: u32, distance: u32) {
    own.place = u32::from((operands_place as i32 - distance as i32 + 1) as u16);
}

/// `BattleGfxScreenBackUntilSignal`: goes back until the signal comes.
pub fn battle_gfx_screen_back_until_signal(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    if !state.effect.signal {
        screen_go_back(own, operands_place, u32::from(operand(operands, 0)));
    }
    state.effect.signal = false;
}

/// `BattleGfxScreenBackWhileLoading`: goes back while the living background
/// has not got the picture yet.
pub fn battle_gfx_screen_back_while_loading(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    if state.living_scene.asked {
        screen_go_back(own, operands_place, u32::from(operand(operands, 0)));
    }
}

/// `BattleGfxScreenBackUntilWide`: goes back until a circle has grown to its
/// full radius.
pub fn battle_gfx_screen_back_until_wide(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    const FULL: u8 = 14;
    let circle = usize::from(operand(operands, 0) & 1);
    let radius = state.circles.get(circle).map_or(0, |circle| circle.radius);
    if radius != variable(state, FULL) {
        screen_go_back(own, operands_place, u32::from(operand(operands, 1)));
    }
}

/// `BattleGfxScreenBackUntilGone`: goes back until a circle has shrunk to
/// nothing.
pub fn battle_gfx_screen_back_until_gone(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    let circle = usize::from(operand(operands, 0) & 1);
    let radius = state.circles.get(circle).map_or(0, |circle| circle.radius);
    if radius != 0 {
        screen_go_back(own, operands_place, u32::from(operand(operands, 1)));
    }
}

/// `BattleGfxScreenBackWhileColors`: goes back while one of the battle's
/// own changes of colours still runs.
pub fn battle_gfx_screen_back_while_colours(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    for moving in state
        .moving_colours
        .iter()
        .skip(BATTLE_MOVES)
        .take(MOVING_COLOURS.saturating_sub(BATTLE_MOVES))
    {
        if moving.kind != ColourMove::Rest as u8 {
            screen_go_back(own, operands_place, u32::from(operand(operands, 0)));
            return;
        }
    }
}

/// `BattleGfxScreenBackUntilVariable`: goes back until a shared variable is
/// no longer 0.
pub fn battle_gfx_screen_back_until_variable(
    own: &mut ScreenScript,
    operands: &[u8],
    operands_place: u32,
    state: &mut ScreenJumpState<'_>,
) {
    if variable(state, operand(operands, 0)) == 0 {
        screen_go_back(own, operands_place, u32::from(operand(operands, 1)));
    }
}

/// `BattleGfxScreenJump`: goes on at a place.
pub fn battle_gfx_screen_jump(own: &mut ScreenScript, operands: &[u8]) {
    own.place = place_at(operands);
}

/// `BattleGfxScreenJumpIfSpecialEnemy`: goes on at a place if the battle
/// has a special enemy whose colours lie among the place's.
pub fn battle_gfx_screen_jump_if_special_enemy(
    own: &mut ScreenScript,
    operands: &[u8],
    state: &mut ScreenJumpState<'_>,
) {
    const COLOURS_AMONG_THE_PLACE: u8 = 1;
    if state.special_enemy.kind == COLOURS_AMONG_THE_PLACE {
        battle_gfx_screen_jump(own, operands);
    }
}

fn battle_gfx_screen_jump_from_list(own: &mut ScreenScript, operands: &[u8], entry: usize) {
    own.place = place_at_offset(operands, 1 + 2 * entry);
}

/// `BattleGfxScreenJumpByLowNibble`: goes on at one of a list of places, by
/// the lower half of a shared variable.
pub fn battle_gfx_screen_jump_by_low_nibble(
    own: &mut ScreenScript,
    operands: &[u8],
    state: &mut ScreenJumpState<'_>,
) {
    let entry = usize::from(variable(state, operand(operands, 0)) & 0x0F);
    battle_gfx_screen_jump_from_list(own, operands, entry);
}

/// `BattleGfxScreenJumpByHighNibble`: the same by the upper half.
pub fn battle_gfx_screen_jump_by_high_nibble(
    own: &mut ScreenScript,
    operands: &[u8],
    state: &mut ScreenJumpState<'_>,
) {
    let entry = usize::from(variable(state, operand(operands, 0)) >> 4);
    battle_gfx_screen_jump_from_list(own, operands, entry);
}

/// `BattleGfxScreenLoopStart`: begins a loop that is done once more than
/// the operand says.
pub fn battle_gfx_screen_loop_start(own: &mut ScreenScript, operands: &[u8]) {
    own.loop_count = operand(operands, 0).wrapping_add(1);
    own.loop_start = own.place;
}

fn loop_goes_on(own: &mut ScreenScript) -> bool {
    own.loop_count = own.loop_count.wrapping_sub(1);
    if own.loop_count == 0 {
        return false;
    }
    own.place = own.loop_start;
    true
}

/// `BattleGfxScreenLoopEnd`: goes back to a loop's beginning while rounds
/// are left.
pub fn battle_gfx_screen_loop_end(own: &mut ScreenScript, _operands: &[u8]) {
    let _ = loop_goes_on(own);
}

/// `BattleGfxScreenFrameLoopStart`: begins a loop that shows the next
/// effect picture in each round.
pub fn battle_gfx_screen_frame_loop_start(own: &mut ScreenScript, operands: &[u8]) {
    battle_gfx_screen_loop_start(own, operands);
    own.frame_offset = 0;
}

/// `BattleGfxScreenFrameLoopEnd`: the end of such a loop.
pub fn battle_gfx_screen_frame_loop_end(own: &mut ScreenScript, _operands: &[u8]) {
    let goes_on = loop_goes_on(own);
    own.frame_offset = if goes_on {
        own.frame_offset.wrapping_add(1)
    } else {
        0
    };
}

/// `BattleGfxScreenCall`: does a piece that scripts share.
pub fn battle_gfx_screen_call(own: &mut ScreenScript, operands: &[u8]) {
    own.return_place = own.place;
    own.place = place_at(operands);
}

/// `BattleGfxScreenReturn`: goes back behind the last call.
pub fn battle_gfx_screen_return(own: &mut ScreenScript, _operands: &[u8]) {
    own.place = own.return_place;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::SpecialEnemy;
    use crate::btlgfx::scripts::ScriptState;

    #[test]
    fn jumps_loops_calls_and_waits_move_the_script_place() {
        let mut script = ScriptState::default();
        let mut effect = EffectState::default();
        let mut living_scene = LivingScene::default();
        let circles = [ScreenCircle::default(); 2];
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        let special_enemy = SpecialEnemy::default();
        let mut own = ScreenScript {
            place: 0x100,
            ..ScreenScript::default()
        };
        battle_gfx_screen_jump(&mut own, &[0x34, 0x12]);
        assert_eq!(own.place, 0x1234);
        own.place = 0x200;
        battle_gfx_screen_call(&mut own, &[0x78, 0x56]);
        assert_eq!(own.place, 0x5678);
        assert_eq!(own.return_place, 0x200);
        battle_gfx_screen_return(&mut own, &[]);
        assert_eq!(own.place, 0x200);
        battle_gfx_screen_loop_start(&mut own, &[2]);
        assert_eq!(own.loop_count, 3);
        assert_eq!(own.loop_start, 0x200);
        own.place = 0x220;
        battle_gfx_screen_loop_end(&mut own, &[]);
        assert_eq!(own.place, 0x200);
        battle_gfx_screen_loop_end(&mut own, &[]);
        assert_eq!(own.loop_count, 1);
        battle_gfx_screen_loop_end(&mut own, &[]);
        assert_eq!(own.loop_count, 0);
        battle_gfx_screen_frame_loop_start(&mut own, &[1]);
        assert_eq!(own.frame_offset, 0);
        own.place = 0x230;
        battle_gfx_screen_frame_loop_end(&mut own, &[]);
        assert_eq!(own.frame_offset, 1);
        assert_eq!(own.place, 0x200);
        battle_gfx_screen_frame_loop_end(&mut own, &[]);
        assert_eq!(own.frame_offset, 0);

        own.place = 0x300;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            state.effect.signal = true;
            battle_gfx_screen_back_until_signal(&mut own, &[4], 0x330, &mut state);
            assert_eq!(own.place, 0x300);
            assert!(!state.effect.signal);
            battle_gfx_screen_back_until_signal(&mut own, &[4], 0x330, &mut state);
            assert_eq!(own.place, 0x330 - 4 + 1);
        }
        living_scene.asked = true;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_while_loading(&mut own, &[5], 0x330, &mut state);
            assert_eq!(own.place, 0x330 - 5 + 1);
        }
        script.script.variables[3] = 0;
        own.place = 0x400;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_until_variable(&mut own, &[3, 6], 0x430, &mut state);
            assert_eq!(own.place, 0x430 - 6 + 1);
        }
        script.script.variables[3] = 1;
        let saved = own.place;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_until_variable(&mut own, &[3, 6], 0x430, &mut state);
            assert_eq!(own.place, saved);
        }
        moving[9].kind = ColourMove::Lighten as u8;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_while_colours(&mut own, &[7], 0x430, &mut state);
            assert_eq!(own.place, 0x430 - 7 + 1);
        }
    }

    #[test]
    fn circle_and_list_jumps_choose_places() {
        let mut script = ScriptState::default();
        script.script.variables[0] = 0x21;
        script.script.variables[14] = 4;
        let mut effect = EffectState::default();
        let living_scene = LivingScene::default();
        let mut circles = [ScreenCircle::default(); 2];
        circles[1].radius = 4;
        let moving = [MovingColours::default(); MOVING_COLOURS];
        let special_enemy = SpecialEnemy {
            kind: 1,
            ends: false,
            first_colour: 0,
        };
        let mut own = ScreenScript {
            place: 0x10,
            ..ScreenScript::default()
        };
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_until_wide(&mut own, &[1, 4], 0x20, &mut state);
            assert_eq!(own.place, 0x10);
        }
        circles[1].radius = 1;
        {
            let mut state = ScreenJumpState {
                script: &script,
                effect: &mut effect,
                living_scene: &living_scene,
                circles: &circles,
                moving_colours: &moving,
                special_enemy: &special_enemy,
            };
            battle_gfx_screen_back_until_wide(&mut own, &[1, 4], 0x20, &mut state);
            assert_eq!(own.place, 0x20 - 4 + 1);
            battle_gfx_screen_back_until_gone(&mut own, &[1, 5], 0x20, &mut state);
            assert_eq!(own.place, 0x20 - 5 + 1);
            own.place = 0x30;
            battle_gfx_screen_jump_if_special_enemy(&mut own, &[0x55, 0x00], &mut state);
            assert_eq!(own.place, 0x55);
            own.place = 0x40;
            battle_gfx_screen_jump_by_low_nibble(&mut own, &[0, 0x11, 0x00, 0x22, 0x00], &mut state);
            assert_eq!(own.place, 0x22);
            own.place = 0x40;
            battle_gfx_screen_jump_by_high_nibble(
                &mut own,
                &[0, 0x11, 0x00, 0x22, 0x00, 0x33, 0x00],
                &mut state,
            );
            assert_eq!(own.place, 0x33);
        }
    }
}
