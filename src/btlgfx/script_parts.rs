//! `script_parts.c`: the animation scripts of a battle: how their sixteen
//! parts are run, and the commands that end a part, wait, and call one piece
//! of a script from another.

use crate::btlgfx::action_actors::BattleAction;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE};
use crate::btlgfx::scripts::{
    PART_ACTOR, PART_SPRITES, PART_TARGETS, SCRIPT_PARTS, ScriptState,
};
use crate::data::tables::battle_gfx::SCRIPT_NO_PART;

const FIRST_FRAME_END: u8 = 0xDB;

/// What a non-built-in script command asks of the command modules.
pub trait ScriptPartsHost {
    fn run_command(
        &mut self,
        state: &mut ScriptPartState<'_>,
        code: u8,
        part: usize,
        command: &[u8],
    ) -> u8;
}

/// The script state that part commands read and change.
pub struct ScriptPartState<'a> {
    pub script: &'a mut ScriptState,
    pub battle_action: &'a BattleAction,
    pub action_scripts: &'a [u8],
    pub script_common_pieces: &'a [u32],
}

/// The state and host that running script parts needs.
pub struct ScriptPartsContext<'a> {
    pub state: ScriptPartState<'a>,
    pub host: &'a mut dyn ScriptPartsHost,
}

fn is_known_command(code: u8) -> bool {
    matches!(
        code,
        0x00..=0x2E
            | 0x30..=0x3C
            | 0x3D..=0x49
            | 0x4A
            | 0x4D..=0x55
            | 0x5D..=0x6E
            | 0x6F..=0x79
            | 0x7A..=0x7D
            | 0x80..=0x85
            | 0x98..=0x9D
            | 0xA2
            | 0xA4
            | 0xA5
            | 0xA8
            | 0xA9
            | 0xC0..=0xC5
            | 0xD0..=0xDA
    )
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

/// `BattleGfxScriptEndPart`: ends this part.
pub fn battle_gfx_script_end_part(state: &mut ScriptPartState<'_>, part: usize, _command: &[u8]) -> u8 {
    if let Some(part) = state.script.script.parts.get_mut(part) {
        part.active = false;
    }
    0
}

/// `BattleGfxScriptEndAction`: ends the whole animation, once the numbers
/// over the fighters are gone.
pub fn battle_gfx_script_end_action(
    state: &mut ScriptPartState<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    if !state.script.action_show.numbers_shown {
        state.script.action_show.ended = true;
    }
    0
}

/// `BattleGfxScriptCall`: runs a piece of script that is kept for all.
pub fn battle_gfx_script_call(state: &mut ScriptPartState<'_>, part: usize, command: &[u8]) -> u8 {
    const LENGTH: u32 = 2;
    let Some(entry) = state.script.script.parts.get(part).copied() else {
        return 0;
    };
    let piece = usize::from(operand(command, 1));
    let target = state
        .script_common_pieces
        .get(piece)
        .copied()
        .unwrap_or(SCRIPT_NO_PART);
    if let Some(slot) = state.script.script.parts.get_mut(part) {
        slot.return_place = entry.place.wrapping_add(LENGTH);
        slot.place = target;
    }
    state.script.script.run_on = true;
    0
}

/// `BattleGfxScriptReturn`: goes back to behind the call of a common piece.
pub fn battle_gfx_script_return(
    state: &mut ScriptPartState<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    if let Some(slot) = state.script.script.parts.get(part) {
        let target = slot.return_place;
        if let Some(slot) = state.script.script.parts.get_mut(part) {
            slot.place = target;
        }
    }
    state.script.script.run_on = true;
    0
}

/// `BattleGfxScriptWait`: waits as many frames as the operand says.
pub fn battle_gfx_script_wait(state: &mut ScriptPartState<'_>, part: usize, command: &[u8]) -> u8 {
    if let Some(slot) = state.script.script.parts.get_mut(part) {
        slot.wait = operand(command, 1);
    }
    2
}

/// `BattleGfxScriptReturnIfZero`: goes back from a common piece if the fourth
/// number is 0; else the next command has its turn in the next frame.
pub fn battle_gfx_script_return_if_zero(
    state: &mut ScriptPartState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    if state.script.script.mark_y == 0 {
        battle_gfx_script_return(state, part, command)
    } else {
        1
    }
}

fn wait_until(state: &mut ScriptPartState<'_>, come: bool, length: u8) -> u8 {
    if !come {
        return 0;
    }
    state.script.script.run_on = true;
    length
}

/// `BattleGfxScriptWaitVariable`: waits until a shared variable has the given
/// value.
pub fn battle_gfx_script_wait_variable(
    state: &mut ScriptPartState<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let variable = usize::from(operand(command, 1));
    let value = state.script.script_number(variable, false) as u8;
    let length = 3;
    wait_until(state, value == operand(command, 2), length)
}

/// `BattleGfxScriptWaitFirst`: waits until the first number has the value.
pub fn battle_gfx_script_wait_first(
    state: &mut ScriptPartState<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let come = state.script.script.first == operand(command, 1);
    wait_until(state, come, 2)
}

/// `BattleGfxScriptWaitSecond`: waits until the second number has the value.
pub fn battle_gfx_script_wait_second(
    state: &mut ScriptPartState<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let come = state.script.script.second == operand(command, 1);
    wait_until(state, come, 2)
}

/// `BattleGfxScriptEndIfNoTarget`: ends this part if there are not so many
/// targets behind the first as the operand asks for.
pub fn battle_gfx_script_end_if_no_target(
    state: &mut ScriptPartState<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let target = PART_TARGETS + usize::from(operand(command, 1));
    if state.script.script_actor(target) == FIGHTER_NONE {
        return battle_gfx_script_end_part(state, part, command);
    }
    state.script.script.run_on = true;
    2
}

/// `BattleGfxScriptSkipByte`: does nothing for a frame and passes over an
/// operand.
pub fn battle_gfx_script_skip_byte(
    _state: &mut ScriptPartState<'_>,
    _part: usize,
    _command: &[u8],
) -> u8 {
    2
}

fn dispatch(
    context: &mut ScriptPartsContext<'_>,
    part: usize,
    code: u8,
    command: &[u8],
) -> u8 {
    match code {
        0x00 => battle_gfx_script_end_part(&mut context.state, part, command),
        0x01 => battle_gfx_script_end_action(&mut context.state, part, command),
        0x1E => battle_gfx_script_call(&mut context.state, part, command),
        0x1F => battle_gfx_script_return(&mut context.state, part, command),
        0x20 => battle_gfx_script_wait(&mut context.state, part, command),
        0x21 => battle_gfx_script_return_if_zero(&mut context.state, part, command),
        0x22 => battle_gfx_script_wait_variable(&mut context.state, part, command),
        0x23 => battle_gfx_script_wait_first(&mut context.state, part, command),
        0x24 => battle_gfx_script_wait_second(&mut context.state, part, command),
        0x25 => battle_gfx_script_end_if_no_target(&mut context.state, part, command),
        0x5F => battle_gfx_script_skip_byte(&mut context.state, part, command),
        _ if is_known_command(code) => context
            .host
            .run_command(&mut context.state, code, part, command),
        _ => battle_gfx_script_end_action(&mut context.state, part, command),
    }
}

/// `BattleGfxRunScriptPart`, `BattleGfxScriptAdvance`: runs one part of a
/// script until a command says that it is enough for this frame.
fn battle_gfx_run_script_part(context: &mut ScriptPartsContext<'_>, number: usize) {
    let Some(part) = context.state.script.script.parts.get(number).copied() else {
        return;
    };
    if part.wait != 0 {
        if let Some(slot) = context.state.script.script.parts.get_mut(number) {
            slot.wait -= 1;
        }
        return;
    }
    loop {
        let place = context
            .state
            .script
            .script
            .parts
            .get(number)
            .map_or(0, |slot| slot.place);
        let Some(bytes) = context.state.action_scripts.get(place as usize..) else {
            return;
        };
        let command: Vec<u8> = bytes.iter().copied().take(4).collect();
        let code = command.first().copied().unwrap_or(0);
        context.state.script.script.run_on = false;
        if code >= FIRST_FRAME_END {
            return;
        }
        let length = dispatch(context, number, code, &command);
        let after = context
            .state
            .script
            .script
            .parts
            .get(number)
            .map_or(place, |slot| slot.place);
        if let Some(slot) = context.state.script.script.parts.get_mut(number) {
            slot.place = after.wrapping_add(u32::from(length));
        }
        if !context.state.script.script.run_on {
            return;
        }
    }
}

fn others_are_hit(state: &ScriptPartState<'_>) -> bool {
    state.battle_action.other_targets.iter().take(FIGHTERS).any(|&hit| hit)
}

/// `BattleGfxRunScriptParts`: gives every active part of the action's script
/// its turn in this frame.
pub fn battle_gfx_run_script_parts(context: &mut ScriptPartsContext<'_>) {
    for part in PART_ACTOR..=PART_TARGETS {
        let active = context
            .state
            .script
            .script
            .parts
            .get(part)
            .is_some_and(|slot| slot.active);
        if active && (part != PART_TARGETS || others_are_hit(&context.state)) {
            battle_gfx_run_script_part(context, part);
        }
    }
    if context.state.script.action_show.numbers_shown {
        return;
    }
    for part in PART_SPRITES..SCRIPT_PARTS {
        let active = context
            .state
            .script
            .script
            .parts
            .get(part)
            .is_some_and(|slot| slot.active);
        if active {
            battle_gfx_run_script_part(context, part);
        }
    }
}

/// Keep the script part count visible for callers.
pub const SCRIPT_PART_COUNT: usize = SCRIPT_PARTS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::action_actors::BattleAction;
    use crate::btlgfx::scripts::ScriptState;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        commands: Vec<(u8, usize, Vec<u8>)>,
        continue_running: bool,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScriptPartsHost for SharedHost {
        fn run_command(
            &mut self,
            state: &mut ScriptPartState<'_>,
            code: u8,
            part: usize,
            command: &[u8],
        ) -> u8 {
            self.0
                .borrow_mut()
                .commands
                .push((code, part, command.to_vec()));
            if self.0.borrow().continue_running {
                state.script.script.run_on = true;
            }
            1
        }
    }

    #[test]
    fn script_parts_wait_call_skip_and_host_commands_work() {
        let mut script = ScriptState::default();
        script.script.parts[0].place = 0;
        script.script.parts[0].active = true;
        let action = BattleAction::default();
        let common = [4u32, 7];
        let scripts = vec![
            0x1E, 0x00, 0x5F, 0x00, 0x1F, 0x00, 0xFF, 0xFF, 0x20, 0x03, 0x00, 0xFF,
        ];
        let shared = Rc::new(RefCell::new(Host {
            continue_running: false,
            ..Host::default()
        }));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = ScriptPartsContext {
            state: ScriptPartState {
                script: &mut script,
                battle_action: &action,
                action_scripts: &scripts,
                script_common_pieces: &common,
            },
            host: &mut host,
        };
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.state.script.script.parts[0].place, 4);
        assert_eq!(context.state.script.script.parts[0].return_place, 2);
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.state.script.script.parts[0].place, 4);
        assert_eq!(context.state.script.script.parts[0].wait, 0);
        context.state.script.script.parts[0].place = 8;
        context.state.script.script.parts[0].wait = 0;
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.state.script.script.parts[0].wait, 3);
        assert_eq!(context.state.script.script.parts[0].place, 10);
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.state.script.script.parts[0].wait, 2);
        context.state.script.script.parts[0].place = 0;
        context.state.script.script.parts[0].wait = 0;
        context.state.script.script.parts[2].active = true;
        context.state.script.script.parts[2].place = 8;
        context.state.script.script.parts[2].wait = 0;
        shared.borrow_mut().continue_running = true;
        {
            let mut state = ScriptPartState {
                script: &mut script,
                battle_action: &action,
                action_scripts: &scripts,
                script_common_pieces: &common,
            };
            let _ = battle_gfx_script_end_if_no_target(&mut state, 0, &[0, 0]);
            let _ = battle_gfx_script_wait_variable(&mut state, 0, &[0, 0, 0]);
            let _ = battle_gfx_script_wait_first(&mut state, 0, &[0, 0]);
            let _ = battle_gfx_script_wait_second(&mut state, 0, &[0, 0]);
            let _ = battle_gfx_script_skip_byte(&mut state, 0, &[0, 0]);
            let _ = battle_gfx_script_return_if_zero(&mut state, 0, &[0]);
        }
        let mut script2 = ScriptState::default();
        script2.script.parts[0].active = true;
        script2.script.parts[0].place = 0;
        script2.action_show.ended = false;
        let scripts2 = vec![0x5D, 0xFF];
        let shared2 = Rc::new(RefCell::new(Host {
            continue_running: true,
            ..Host::default()
        }));
        let mut host2 = SharedHost(Rc::clone(&shared2));
        let mut context2 = ScriptPartsContext {
            state: ScriptPartState {
                script: &mut script2,
                battle_action: &action,
                action_scripts: &scripts2,
                script_common_pieces: &common,
            },
            host: &mut host2,
        };
        battle_gfx_run_script_parts(&mut context2);
        assert_eq!(context2.state.script.script.parts[0].place, 1);
        assert!(!shared2.borrow().commands.is_empty());
        assert_eq!(SCRIPT_PART_COUNT, SCRIPT_PARTS);
        let _ = (PART_ACTOR, PART_SPRITES, PART_TARGETS);
    }
}
