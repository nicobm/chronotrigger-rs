//! `script_variables.c`: the animation scripts' commands that count and add.
//! The parts of a script share the variables and four numbers, of which the
//! third and the fourth are also the place that it has marked.

use crate::btlgfx::scripts::ScriptState;

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn go_on(state: &mut ScriptState, length: u8) -> u8 {
    state.script.run_on = true;
    length
}

/// `BattleGfxScriptSetVariable`: sets a variable to the second operand.
pub fn battle_gfx_script_set_variable(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    state.script_number_set(
        usize::from(operand(command, 1)),
        i32::from(operand(command, 2)),
        effect_running,
    );
    go_on(state, 3)
}

/// `BattleGfxScriptSetFirst`: sets the first number.
pub fn battle_gfx_script_set_first(
    state: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    state.script.first = operand(command, 1);
    go_on(state, 2)
}

/// `BattleGfxScriptSetSecond`: sets the second number.
pub fn battle_gfx_script_set_second(
    state: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    state.script.second = operand(command, 1);
    go_on(state, 2)
}

/// `BattleGfxScriptCopyVariable`: copies a variable to another.
pub fn battle_gfx_script_copy_variable(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let value = state.script_number(usize::from(operand(command, 1)), *effect_running);
    state.script_number_set(usize::from(operand(command, 2)), value, effect_running);
    go_on(state, 3)
}

/// `BattleGfxScriptKeepFirst`: copies the first number to a variable.
pub fn battle_gfx_script_keep_first(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let value = i32::from(state.script.first);
    state.script_number_set(usize::from(operand(command, 1)), value, effect_running);
    go_on(state, 2)
}

/// `BattleGfxScriptCountUpVariable`: adds 1 to a variable.
pub fn battle_gfx_script_count_up_variable(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let number = usize::from(operand(command, 1));
    let value = state.script_number(number, *effect_running) as u8;
    state.script_number_set(number, i32::from(value.wrapping_add(1)), effect_running);
    go_on(state, 2)
}

/// `BattleGfxScriptCountUpFirst`: adds 1 to the first number.
pub fn battle_gfx_script_count_up_first(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    state.script.first = state.script.first.wrapping_add(1);
    go_on(state, 1)
}

/// `BattleGfxScriptCountUpSecond`: adds 1 to the second number.
pub fn battle_gfx_script_count_up_second(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    state.script.second = state.script.second.wrapping_add(1);
    go_on(state, 1)
}

/// `BattleGfxScriptCountDownVariable`: takes 1 from a variable.
pub fn battle_gfx_script_count_down_variable(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let number = usize::from(operand(command, 1));
    let value = state.script_number(number, *effect_running) as u8;
    state.script_number_set(number, i32::from(value.wrapping_sub(1)), effect_running);
    go_on(state, 2)
}

/// `BattleGfxScriptCountDownFirst`: takes 1 from the first number.
pub fn battle_gfx_script_count_down_first(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    state.script.first = state.script.first.wrapping_sub(1);
    go_on(state, 1)
}

/// `BattleGfxScriptCountDownSecond`: takes 1 from the second number.
pub fn battle_gfx_script_count_down_second(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    state.script.second = state.script.second.wrapping_sub(1);
    go_on(state, 1)
}

/// `BattleGfxScriptAddToVariable`: adds the second operand to a variable.
pub fn battle_gfx_script_add_to_variable(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let number = usize::from(operand(command, 1));
    let value = state.script_number(number, *effect_running) as u8;
    let sum = i32::from(value.wrapping_add(operand(command, 2)));
    state.script_number_set(number, sum, effect_running);
    go_on(state, 3)
}

/// `BattleGfxScriptAddToFirst`: adds the operand to the first number.
pub fn battle_gfx_script_add_to_first(
    state: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    state.script.first = state.script.first.wrapping_add(operand(command, 1));
    go_on(state, 2)
}

/// `BattleGfxScriptAddVariableToFirst`: adds a variable to the first number.
pub fn battle_gfx_script_add_variable_to_first(
    state: &mut ScriptState,
    effect_running: &bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let value = state.script_number(usize::from(operand(command, 1)), *effect_running) as u8;
    state.script.first = state.script.first.wrapping_add(value);
    go_on(state, 2)
}

/// `BattleGfxScriptAddWithin`: adds a signed operand to a variable, held
/// between 0 and 255.
pub fn battle_gfx_script_add_within(
    state: &mut ScriptState,
    effect_running: &mut bool,
    _part: usize,
    command: &[u8],
) -> u8 {
    let number = usize::from(operand(command, 1));
    let sum = state.script_number(number, *effect_running)
        + i32::from(operand(command, 2) as i8);
    let clamped = sum.clamp(0, 255);
    state.script_number_set(number, clamped, effect_running);
    go_on(state, 3)
}

/// `BattleGfxScriptSwapSecond`: exchanges the first and the second number.
pub fn battle_gfx_script_swap_second(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    std::mem::swap(&mut state.script.first, &mut state.script.second);
    go_on(state, 1)
}

fn swap_first_with(first: &mut u8, other: &mut i16) {
    let old = *first;
    *first = *other as u8;
    *other = i16::from(old);
}

/// `BattleGfxScriptSwapThird`: exchanges the first number and the marked
/// place's across coordinate.
pub fn battle_gfx_script_swap_third(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    swap_first_with(&mut state.script.first, &mut state.script.mark_x);
    go_on(state, 1)
}

/// `BattleGfxScriptSwapFourth`: exchanges the first number and the marked
/// place's down coordinate.
pub fn battle_gfx_script_swap_fourth(
    state: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    swap_first_with(&mut state.script.first, &mut state.script.mark_y);
    go_on(state, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{SCRIPT_ACTION_POINTS, SCRIPT_EFFECT_RUNNING, SCRIPT_MARK_X};

    #[test]
    fn setting_copying_and_counting_variables_works() {
        let mut state = ScriptState::default();
        let mut running = false;
        assert_eq!(
            battle_gfx_script_set_variable(&mut state, &mut running, 0, &[0, 5, 42]),
            3
        );
        assert!(state.script.run_on);
        assert_eq!(state.script.variables[5], 42);
        state.script.variables[2] = 7;
        assert_eq!(
            battle_gfx_script_copy_variable(&mut state, &mut running, 0, &[0, 2, 6]),
            3
        );
        assert_eq!(state.script.variables[6], 7);
        battle_gfx_script_set_first(&mut state, 0, &[0, 9]);
        assert_eq!(state.script.first, 9);
        battle_gfx_script_keep_first(&mut state, &mut running, 0, &[0, 8]);
        assert_eq!(state.script.variables[8], 9);
        battle_gfx_script_set_second(&mut state, 0, &[0, 3]);
        assert_eq!(state.script.second, 3);
        battle_gfx_script_count_up_variable(&mut state, &mut running, 0, &[0, 5]);
        assert_eq!(state.script.variables[5], 43);
        battle_gfx_script_count_down_variable(&mut state, &mut running, 0, &[0, 5]);
        assert_eq!(state.script.variables[5], 42);
        battle_gfx_script_count_up_first(&mut state, 0, &[0]);
        assert_eq!(state.script.first, 10);
        battle_gfx_script_count_up_second(&mut state, 0, &[0]);
        assert_eq!(state.script.second, 4);
        battle_gfx_script_count_down_first(&mut state, 0, &[0]);
        battle_gfx_script_count_down_second(&mut state, 0, &[0]);
        assert_eq!((state.script.first, state.script.second), (9, 3));
        state.script.variables[5] = 250;
        battle_gfx_script_add_to_variable(&mut state, &mut running, 0, &[0, 5, 10]);
        assert_eq!(state.script.variables[5], 4);
        battle_gfx_script_add_to_first(&mut state, 0, &[0, 2]);
        assert_eq!(state.script.first, 11);
        state.script.variables[1] = 5;
        battle_gfx_script_add_variable_to_first(&mut state, &running, 0, &[0, 1]);
        assert_eq!(state.script.first, 16);
    }

    #[test]
    fn within_and_swaps_keep_their_bounds_and_specials() {
        let mut state = ScriptState::default();
        let mut running = false;
        state.script.variables[3] = 250;
        battle_gfx_script_add_within(&mut state, &mut running, 0, &[0, 3, 10]);
        assert_eq!(state.script.variables[3], 255);
        battle_gfx_script_add_within(&mut state, &mut running, 0, &[0, 3, 0xF0]);
        assert_eq!(state.script.variables[3], 239);
        state.script.variables[3] = 4;
        battle_gfx_script_add_within(&mut state, &mut running, 0, &[0, 3, 0xF0]);
        assert_eq!(state.script.variables[3], 0);
        state.script.first = 1;
        state.script.second = 2;
        battle_gfx_script_swap_second(&mut state, 0, &[0]);
        assert_eq!((state.script.first, state.script.second), (2, 1));
        state.script.first = 9;
        state.script.mark_x = 0x1234;
        battle_gfx_script_swap_third(&mut state, 0, &[0]);
        assert_eq!(state.script.first, 0x34);
        assert_eq!(state.script.mark_x, 9);
        state.script.first = 7;
        state.script.mark_y = -5;
        battle_gfx_script_swap_fourth(&mut state, 0, &[0]);
        assert_eq!(state.script.first, 0xFB);
        assert_eq!(state.script.mark_y, 7);
        running = true;
        state.script_number_set(SCRIPT_EFFECT_RUNNING, 0, &mut running);
        assert!(!running);
        state.script.variables[0] = 12;
        state.script_number_set(SCRIPT_ACTION_POINTS, 0x55, &mut running);
        assert_eq!(state.action_show.points[0].x, 0x55);
        state.script.mark_x = 0;
        state.script_number_set(SCRIPT_MARK_X, 77, &mut running);
        assert_eq!(state.script.mark_x, 77);
        assert_eq!(state.script.variables[0], 12);
    }
}
