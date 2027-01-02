//! `script_parts.c`: the animation scripts of a battle: how their sixteen
//! parts are run, and the commands that end a part, wait, and call one piece
//! of a script from another.

use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE};
use crate::btlgfx::scripts::{
    PART_ACTOR, PART_SPRITES, PART_TARGETS, SCRIPT_PARTS, ScriptState,
};
use crate::data::tables::battle_gfx::SCRIPT_NO_PART;
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};

const FIRST_FRAME_END: u8 = 0xDB;

/// What a non-built-in script command asks of the command modules.
pub trait ScriptPartsHost {
    fn run_command(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        code: u8,
        part: usize,
        command: &[u8],
    ) -> u8;
}

/// The state and host that running script parts needs.
pub struct ScriptPartsContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub action_scripts: &'a [u8],
    pub script_common_pieces: &'a [u32],
    pub host: &'a mut dyn ScriptPartsHost,
}

impl Deref for ScriptPartsContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for ScriptPartsContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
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
pub fn battle_gfx_script_end_part(script: &mut ScriptState, part: usize, _command: &[u8]) -> u8 {
    if let Some(part) = script.script.parts.get_mut(part) {
        part.active = false;
    }
    0
}

/// `BattleGfxScriptEndAction`: ends the whole animation, once the numbers
/// over the fighters are gone.
pub fn battle_gfx_script_end_action(
    script: &mut ScriptState,
    _part: usize,
    _command: &[u8],
) -> u8 {
    if !script.action_show.numbers_shown {
        script.action_show.ended = true;
    }
    0
}

/// `BattleGfxScriptCall`: runs a piece of script that is kept for all.
pub fn battle_gfx_script_call(
    script: &mut ScriptState,
    script_common_pieces: &[u32],
    part: usize,
    command: &[u8],
) -> u8 {
    const LENGTH: u32 = 2;
    let Some(entry) = script.script.parts.get(part).copied() else {
        return 0;
    };
    let piece = usize::from(operand(command, 1));
    let target = script_common_pieces
        .get(piece)
        .copied()
        .unwrap_or(SCRIPT_NO_PART);
    if let Some(slot) = script.script.parts.get_mut(part) {
        slot.return_place = entry.place.wrapping_add(LENGTH);
        slot.place = target;
    }
    script.script.run_on = true;
    0
}

/// `BattleGfxScriptReturn`: goes back to behind the call of a common piece.
pub fn battle_gfx_script_return(
    script: &mut ScriptState,
    part: usize,
    _command: &[u8],
) -> u8 {
    if let Some(slot) = script.script.parts.get(part) {
        let target = slot.return_place;
        if let Some(slot) = script.script.parts.get_mut(part) {
            slot.place = target;
        }
    }
    script.script.run_on = true;
    0
}

/// `BattleGfxScriptWait`: waits as many frames as the operand says.
pub fn battle_gfx_script_wait(script: &mut ScriptState, part: usize, command: &[u8]) -> u8 {
    if let Some(slot) = script.script.parts.get_mut(part) {
        slot.wait = operand(command, 1);
    }
    2
}

/// `BattleGfxScriptReturnIfZero`: goes back from a common piece if the fourth
/// number is 0; else the next command has its turn in the next frame.
pub fn battle_gfx_script_return_if_zero(
    script: &mut ScriptState,
    part: usize,
    command: &[u8],
) -> u8 {
    if script.script.mark_y == 0 {
        battle_gfx_script_return(script, part, command)
    } else {
        1
    }
}

fn wait_until(script: &mut ScriptState, come: bool, length: u8) -> u8 {
    if !come {
        return 0;
    }
    script.script.run_on = true;
    length
}

/// `BattleGfxScriptWaitVariable`: waits until a shared variable has the given
/// value.
pub fn battle_gfx_script_wait_variable(
    script: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    let variable = usize::from(operand(command, 1));
    let value = script.script_number(variable, false) as u8;
    let length = 3;
    wait_until(script, value == operand(command, 2), length)
}

/// `BattleGfxScriptWaitFirst`: waits until the first number has the value.
pub fn battle_gfx_script_wait_first(
    script: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    let come = script.script.first == operand(command, 1);
    wait_until(script, come, 2)
}

/// `BattleGfxScriptWaitSecond`: waits until the second number has the value.
pub fn battle_gfx_script_wait_second(
    script: &mut ScriptState,
    _part: usize,
    command: &[u8],
) -> u8 {
    let come = script.script.second == operand(command, 1);
    wait_until(script, come, 2)
}

/// `BattleGfxScriptEndIfNoTarget`: ends this part if there are not so many
/// targets behind the first as the operand asks for.
pub fn battle_gfx_script_end_if_no_target(
    script: &mut ScriptState,
    part: usize,
    command: &[u8],
) -> u8 {
    let target = PART_TARGETS + usize::from(operand(command, 1));
    if script.script_actor(target) == FIGHTER_NONE {
        return battle_gfx_script_end_part(script, part, command);
    }
    script.script.run_on = true;
    2
}

/// `BattleGfxScriptSkipByte`: does nothing for a frame and passes over an
/// operand.
pub fn battle_gfx_script_skip_byte(
    _script: &mut ScriptState,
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
        0x00 => battle_gfx_script_end_part(&mut context.gfx.script, part, command),
        0x01 => battle_gfx_script_end_action(&mut context.gfx.script, part, command),
        0x1E => battle_gfx_script_call(
            &mut context.gfx.script,
            context.script_common_pieces,
            part,
            command,
        ),
        0x1F => battle_gfx_script_return(&mut context.gfx.script, part, command),
        0x20 => battle_gfx_script_wait(&mut context.gfx.script, part, command),
        0x21 => battle_gfx_script_return_if_zero(&mut context.gfx.script, part, command),
        0x22 => battle_gfx_script_wait_variable(&mut context.gfx.script, part, command),
        0x23 => battle_gfx_script_wait_first(&mut context.gfx.script, part, command),
        0x24 => battle_gfx_script_wait_second(&mut context.gfx.script, part, command),
        0x25 => battle_gfx_script_end_if_no_target(&mut context.gfx.script, part, command),
        0x5F => battle_gfx_script_skip_byte(&mut context.gfx.script, part, command),
        _ if is_known_command(code) => {
            context
                .host
                .run_command(context.gfx, context.battle, code, part, command)
        }
        _ => battle_gfx_script_end_action(&mut context.gfx.script, part, command),
    }
}

/// `BattleGfxRunScriptPart`, `BattleGfxScriptAdvance`: runs one part of a
/// script until a command says that it is enough for this frame.
fn battle_gfx_run_script_part(context: &mut ScriptPartsContext<'_>, number: usize) {
    let Some(part) = context.gfx.script.script.parts.get(number).copied() else {
        return;
    };
    if part.wait != 0 {
        if let Some(slot) = context.gfx.script.script.parts.get_mut(number) {
            slot.wait -= 1;
        }
        return;
    }
    loop {
        let place = context
            .gfx
            .script
            .script
            .parts
            .get(number)
            .map_or(0, |slot| slot.place);
        let Some(bytes) = context.action_scripts.get(place as usize..) else {
            return;
        };
        let command: Vec<u8> = bytes.iter().copied().take(4).collect();
        let code = command.first().copied().unwrap_or(0);
        context.gfx.script.script.run_on = false;
        if code >= FIRST_FRAME_END {
            return;
        }
        let length = dispatch(context, number, code, &command);
        let after = context
            .gfx
            .script
            .script
            .parts
            .get(number)
            .map_or(place, |slot| slot.place);
        if let Some(slot) = context.gfx.script.script.parts.get_mut(number) {
            slot.place = after.wrapping_add(u32::from(length));
        }
        if !context.gfx.script.script.run_on {
            return;
        }
    }
}

fn others_are_hit(context: &ScriptPartsContext<'_>) -> bool {
    context
        .battle
        .battle_action
        .other_targets
        .iter()
        .take(FIGHTERS)
        .any(|&hit| hit)
}

/// `BattleGfxRunScriptParts`: gives every active part of the action's script
/// its turn in this frame.
pub fn battle_gfx_run_script_parts(context: &mut ScriptPartsContext<'_>) {
    for part in PART_ACTOR..=PART_TARGETS {
        let active = context
            .gfx
            .script
            .script
            .parts
            .get(part)
            .is_some_and(|slot| slot.active);
        if active && (part != PART_TARGETS || others_are_hit(context)) {
            battle_gfx_run_script_part(context, part);
        }
    }
    if context.gfx.script.action_show.numbers_shown {
        return;
    }
    for part in PART_SPRITES..SCRIPT_PARTS {
        let active = context
            .gfx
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
            gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            code: u8,
            part: usize,
            command: &[u8],
        ) -> u8 {
            self.0
                .borrow_mut()
                .commands
                .push((code, part, command.to_vec()));
            if self.0.borrow().continue_running {
                gfx.script.script.run_on = true;
            }
            1
        }
    }

    #[test]
    fn script_parts_wait_call_skip_and_host_commands_work() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.script.script.parts[0].place = 0;
        gfx.script.script.parts[0].active = true;
        let mut battle = crate::battle::state::BattleState::default();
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
            gfx: &mut gfx,
            battle: &mut battle,
            action_scripts: &scripts,
            script_common_pieces: &common,
            host: &mut host,
        };
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.gfx.script.script.parts[0].place, 4);
        assert_eq!(context.gfx.script.script.parts[0].return_place, 2);
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.gfx.script.script.parts[0].place, 4);
        assert_eq!(context.gfx.script.script.parts[0].wait, 0);
        context.gfx.script.script.parts[0].place = 8;
        context.gfx.script.script.parts[0].wait = 0;
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.gfx.script.script.parts[0].wait, 3);
        assert_eq!(context.gfx.script.script.parts[0].place, 10);
        battle_gfx_run_script_parts(&mut context);
        assert_eq!(context.gfx.script.script.parts[0].wait, 2);
        context.gfx.script.script.parts[0].place = 0;
        context.gfx.script.script.parts[0].wait = 0;
        context.gfx.script.script.parts[2].active = true;
        context.gfx.script.script.parts[2].place = 8;
        context.gfx.script.script.parts[2].wait = 0;
        shared.borrow_mut().continue_running = true;
        {
            let mut script = ScriptState::default();
            let _ = battle_gfx_script_end_if_no_target(&mut script, 0, &[0, 0]);
            let _ = battle_gfx_script_wait_variable(&mut script, 0, &[0, 0, 0]);
            let _ = battle_gfx_script_wait_first(&mut script, 0, &[0, 0]);
            let _ = battle_gfx_script_wait_second(&mut script, 0, &[0, 0]);
            let _ = battle_gfx_script_skip_byte(&mut script, 0, &[0, 0]);
            let _ = battle_gfx_script_return_if_zero(&mut script, 0, &[0]);
        }
        let mut resources2 = crate::video::picture::VideoResources::new();
        let mut gfx2 = BattleGfxState::new(&mut resources2);
        gfx2.script.script.parts[0].active = true;
        gfx2.script.script.parts[0].place = 0;
        gfx2.script.action_show.ended = false;
        let mut battle2 = crate::battle::state::BattleState::default();
        let scripts2 = vec![0x5D, 0xFF];
        let shared2 = Rc::new(RefCell::new(Host {
            continue_running: true,
            ..Host::default()
        }));
        let mut host2 = SharedHost(Rc::clone(&shared2));
        let mut context2 = ScriptPartsContext {
            gfx: &mut gfx2,
            battle: &mut battle2,
            action_scripts: &scripts2,
            script_common_pieces: &common,
            host: &mut host2,
        };
        battle_gfx_run_script_parts(&mut context2);
        assert_eq!(context2.gfx.script.script.parts[0].place, 1);
        assert!(!shared2.borrow().commands.is_empty());
        assert_eq!(SCRIPT_PART_COUNT, SCRIPT_PARTS);
        let _ = (PART_ACTOR, PART_SPRITES, PART_TARGETS);
    }
}
