//! `screen_script.c`: the effects that go over the whole screen, and how
//! their scripts run. Two of them go side by side, each with a pace of its
//! own.

use crate::btlgfx::screen::{EffectState, ScreenScript};
use crate::btlgfx::screen_script_scroll::{SCROLL_EFFECT, SCROLL_PLACE};
use crate::btlgfx::screen_effect_start::battle_gfx_effect_uses_layers;
use crate::btlgfx::scripts::{SCRIPT_VARIABLES, ScriptState};
use crate::runtime::battle::BattleGfxState;
use crate::video::picture::Picture;
use std::ops::{Deref, DerefMut};
use crate::data::tables::battle_gfx::EffectRecord;

const STEP_ENDS: u8 = 0x7F;
const OPCODES: u8 = 0x80;
const SCRIPT_ENDS: u8 = 0xFF;
const PACE_MASK: u8 = 0x0F;

/// What a screen-script opcode asks of the opcode modules.
pub trait ScreenScriptHost {
    fn opcode(
        &mut self,
        gfx: &mut BattleGfxState,
        picture: &mut Picture,
        operands_place: u32,
        opcode: usize,
        own_index: usize,
        operands: &[u8],
    );
}

/// The state and tables that running screen scripts needs.
pub struct ScreenScriptContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub effect_records: &'a [EffectRecord],
    pub screen_script_code: &'a [u8],
    pub screen_script_starts: &'a [u16],
    pub screen_opcode_operands: &'a [u8],
    pub picture: &'a mut Picture,
    pub host: &'a mut dyn ScreenScriptHost,
}

impl Deref for ScreenScriptContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for ScreenScriptContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleGfxScreenScriptOpcode`: does the opcode behind the script's place
/// and moves the place behind its operands.
fn battle_gfx_screen_script_opcode(
    context: &mut ScreenScriptContext<'_>,
    own_index: usize,
    opcode: usize,
) {
    let own = context.scripts.get(own_index).copied().unwrap_or_default();
    let operands_place = own.place as usize;
    let operands: Vec<u8> = context
        .screen_script_code
        .get(operands_place..)
        .unwrap_or(&[])
        .to_vec();
    let length = usize::from(
        context
            .screen_opcode_operands
            .get(opcode)
            .copied()
            .unwrap_or(0),
    );
    if let Some(slot) = context.scripts.get_mut(own_index) {
        slot.place = slot.place.wrapping_add(length as u32);
    }
    {
        let ScreenScriptContext {
            gfx,
            picture,
            host,
            ..
        } = context;
        host.opcode(
            gfx,
            picture,
            operands_place as u32,
            opcode,
            own_index,
            &operands[..length.min(operands.len())],
        );
    }
}

/// `BattleGfxScreenScriptStep`: runs a script up to the end of its step.
fn battle_gfx_screen_script_step(
    context: &mut ScreenScriptContext<'_>,
    own_index: usize,
) {
    loop {
        let Some(own) = context.scripts.get(own_index).copied() else {
            return;
        };
        let place = own.place as usize;
        let Some(&code) = context.screen_script_code.get(place) else {
            if let Some(slot) = context.scripts.get_mut(own_index) {
                slot.running = false;
            }
            return;
        };
        if code == SCRIPT_ENDS {
            if let Some(slot) = context.scripts.get_mut(own_index) {
                slot.running = false;
            }
            return;
        }
        if let Some(slot) = context.scripts.get_mut(own_index) {
            slot.place = slot.place.wrapping_add(1);
        }
        if code == STEP_ENDS {
            return;
        }
        if code < OPCODES {
            let frame_offset = context
                .scripts
                .get(own_index)
                .map_or(0, |script| script.frame_offset);
            context.effect.map = code.wrapping_add(frame_offset as u8);
            context.effect.map_waits = true;
            return;
        }
        battle_gfx_screen_script_opcode(context, own_index, usize::from(code - OPCODES));
    }
}

/// `BattleGfxStartScreenScript`: starts one of the two scripts of an effect.
pub fn battle_gfx_start_screen_script(
    screen_script_code: &[u8],
    screen_script_starts: &[u16],
    script_number: usize,
    record: &mut ScreenScript,
) {
    let start = usize::from(
        screen_script_starts
            .get(script_number)
            .copied()
            .unwrap_or(0),
    );
    record.step_frames = screen_script_code.get(start).copied().unwrap_or(0) & PACE_MASK;
    record.place = (start + 1) as u32;
    record.countdown = 1;
    record.running = true;
}

/// `BattleGfxShowEffectMap`: puts a picture into its quarter. The map
/// details are handled here for callers that run the scripts directly.
pub fn battle_gfx_show_effect_map(context: &mut ScreenScriptContext<'_>) {
    let maps = context
        .effect_records
        .get(usize::from(context.effect.number))
        .map_or(0, |record| record.maps);
    let there = u16::from(context.effect.map) < maps;
    let quarter = usize::from(context.effect.map_quarter) % 4;
    let map = if there { context.effect.map } else { 0xFF };
    if let Some(slot) = context.effect.shown_map.get_mut(quarter) {
        *slot = map;
    }
    context.effect.map_quarter = 0;
    context.effect.map_waits = false;
}

/// `BattleGfxRunScreenScripts`: gives each script whose time has come its
/// next step, and ends the effect when both have ended.
pub fn battle_gfx_run_screen_scripts(
    context: &mut ScreenScriptContext<'_>,
    waves_scroll_way: &mut u8,
) {
    let mut ended = 0u32;
    if context.effect.layers_to_restore || !context.effect.running {
        return;
    }
    *waves_scroll_way = if battle_gfx_effect_uses_layers(context.effect.number) {
        SCROLL_EFFECT
    } else {
        SCROLL_PLACE
    };
    for n in 0..2 {
        let Some(own) = context.scripts.get_mut(n) else {
            continue;
        };
        if !own.running {
            ended += 1;
        } else {
            own.countdown = own.countdown.wrapping_sub(1);
            if own.countdown == 0 {
                own.countdown = own.step_frames;
                battle_gfx_screen_script_step(context, n);
            }
        }
    }
    if context.effect.map_waits {
        battle_gfx_show_effect_map(context);
    }
    if ended == 2 {
        context.effect.running = false;
        context.effect.layers_to_restore = true;
    }
}

/// `BattleGfxScreenSetSpeed`: sets how many frames each step lasts.
pub fn battle_gfx_screen_set_speed(own: &mut ScreenScript, operands: &[u8]) {
    let step = operands.first().copied().unwrap_or(0);
    own.step_frames = step;
    own.countdown = step;
}

/// `BattleGfxScreenMapPlace`: chooses the quarter of the layer that the next
/// picture goes to.
pub fn battle_gfx_screen_map_place(
    effect: &mut EffectState,
    _own: &mut ScreenScript,
    operands: &[u8],
) {
    effect.map_quarter = operands.first().copied().unwrap_or(0);
}

fn add_to_variable(script: &mut ScriptState, variable: usize, number: u8) {
    let index = variable % SCRIPT_VARIABLES;
    let value = script.script.variables[index] as u8;
    script.script.variables[index] = i16::from(value.wrapping_add(number));
}

/// `BattleGfxScreenCountUp`: adds 1 to one of the shared variables.
pub fn battle_gfx_screen_count_up(
    script: &mut ScriptState,
    _own: &mut ScreenScript,
    operands: &[u8],
) {
    let variable = usize::from(operands.first().copied().unwrap_or(0));
    add_to_variable(script, variable, 1);
}

/// `BattleGfxScreenAddToVariable`: adds a number to a shared variable, or
/// clears it when the first operand has its top bit set.
pub fn battle_gfx_screen_add_to_variable(
    script: &mut ScriptState,
    _own: &mut ScreenScript,
    operands: &[u8],
) {
    const CLEARS: u8 = 0x80;
    let first = operands.first().copied().unwrap_or(0);
    let variable = usize::from(first) % SCRIPT_VARIABLES;
    if first & CLEARS != 0 {
        script.script.variables[variable] = 0;
    } else {
        add_to_variable(script, variable, operands.get(1).copied().unwrap_or(0));
    }
}

/// `BattleGfxScreenSetByte`: puts a byte in the battle graphics work
/// bytes. The original can write any work-RAM byte; the fields the battle
/// display keeps typed are updated here by their reference addresses.
pub fn battle_gfx_screen_set_byte(gfx: &mut BattleGfxState, operands: &[u8]) {
    let value = operands.first().copied().unwrap_or(0);
    let place = u16::from(operands.get(1).copied().unwrap_or(0))
        | (u16::from(operands.get(2).copied().unwrap_or(0)) << 8);
    match place {
        0xCA25 => gfx.screen.layout = value,
        0xCD29 => gfx.screen.effect_holds_figures = value != 0,
        0xCD2D => gfx.screen.effect_keeps_sprites = value != 0,
        0xCD2E => gfx.screen.effect_no_line_wait = value != 0,
        0xCE0E => gfx.living_scene.order = value,
        _ => {}
    }
}

/// `BattleGfxScreenCountLast`: adds 1 to variable 15.
pub fn battle_gfx_screen_count_last(
    script: &mut ScriptState,
    _own: &mut ScreenScript,
    _operands: &[u8],
) {
    const LAST: usize = 15;
    add_to_variable(script, LAST, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::battle_gfx::EffectRecord;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        opcodes: Vec<(usize, usize, Vec<u8>)>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScreenScriptHost for SharedHost {
        fn opcode(
            &mut self,
            _gfx: &mut BattleGfxState,
            _picture: &mut Picture,
            _operands_place: u32,
            opcode: usize,
            own_index: usize,
            operands: &[u8],
        ) {
            self.0
                .borrow_mut()
                .opcodes
                .push((opcode, own_index, operands.to_vec()));
        }
    }

    #[test]
    fn scripts_start_step_show_pictures_and_dispatch_opcodes() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let mut picture = crate::video::picture::Picture::new();
        gfx.effect.running = true;
        gfx.effect.number = 0;
        let mut code = vec![2, 0x01, 0x7F, 0xFF, 3, 0x80, 0x12, 0x7F, 0xFF];
        let code = std::mem::take(&mut code);
        let starts = vec![0u16, 4];
        let operands = vec![1u8; 0x80];
        let records = vec![EffectRecord {
            maps: 2,
            ..EffectRecord::default()
        }];
        battle_gfx_start_screen_script(&code, &starts, 0, &mut gfx.scripts[0]);
        battle_gfx_start_screen_script(&code, &starts, 1, &mut gfx.scripts[1]);
        assert_eq!(gfx.scripts[0].step_frames, 2);
        assert_eq!(gfx.scripts[0].place, 1);
        assert_eq!(gfx.scripts[1].step_frames, 3);
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = ScreenScriptContext {
            gfx: &mut gfx,
            effect_records: &records,
            screen_script_code: &code,
            screen_script_starts: &starts,
            screen_opcode_operands: &operands,
            picture: &mut picture,
            host: &mut host,
        };
        let mut way = 99u8;
        battle_gfx_run_screen_scripts(&mut context, &mut way);
        assert_eq!(way, SCROLL_EFFECT);
        assert_eq!(context.scripts[0].countdown, 2);
        assert_eq!(context.effect.map, 1);
        assert_eq!(context.effect.shown_map[0], 1);
        assert!(!context.effect.map_waits);
        for _ in 0..4 {
            battle_gfx_run_screen_scripts(&mut context, &mut way);
        }
        assert_eq!(shared.borrow().opcodes.len(), 1);
        assert_eq!(shared.borrow().opcodes[0].0, 0);
        assert_eq!(shared.borrow().opcodes[0].2, vec![0x12]);
        for _ in 0..20 {
            battle_gfx_run_screen_scripts(&mut context, &mut way);
        }
        assert!(!context.effect.running);
        assert!(context.effect.layers_to_restore);

        let mut own = ScreenScript::default();
        battle_gfx_screen_set_speed(&mut own, &[4]);
        assert_eq!((own.step_frames, own.countdown), (4, 4));
        battle_gfx_screen_map_place(&mut context.gfx.effect, &mut own, &[3]);
        assert_eq!(context.gfx.effect.map_quarter, 3);
        let mut script = ScriptState::default();
        battle_gfx_screen_count_up(&mut script, &mut own, &[2]);
        assert_eq!(script.script.variables[2], 1);
        battle_gfx_screen_add_to_variable(&mut script, &mut own, &[2, 5]);
        assert_eq!(script.script.variables[2], 6);
        battle_gfx_screen_add_to_variable(&mut script, &mut own, &[0x89, 1]);
        assert_eq!(script.script.variables[2], 0);
        battle_gfx_screen_count_last(&mut script, &mut own, &[]);
        assert_eq!(script.script.variables[15], 1);
        assert!(battle_gfx_effect_uses_layers(0));
    }
}
