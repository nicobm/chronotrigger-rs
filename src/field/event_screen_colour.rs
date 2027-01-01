//! `event_screen_colour.c`: event commands that change the whole picture:
//! its brightness, a colour mixed into it, and its shaking.

use crate::field::colour_parts::{PART_BLUE, PART_GREEN, PART_RED};
use crate::field::{
    event_byte, event_go_on, event_stop, ColourMixing, EventNext, FieldMap, FieldState, ScreenFade,
    Tint,
};

const MIXED_LAYERS: u8 = 0x3F;
const MIXED_HALF: u8 = 0x40;
const MIXED_SUBTRACTS: u8 = 0x80;

fn mixing_of(setting: u8) -> ColourMixing {
    ColourMixing {
        layers: setting & MIXED_LAYERS,
        subtract: setting & MIXED_SUBTRACTS != 0,
        half: setting & MIXED_HALF != 0,
    }
}

/// `EventScreenBrightness`: command $F0.
#[must_use]
pub fn event_screen_brightness(state: &mut FieldState, at: u16) -> EventNext {
    let value = event_byte(state, at.wrapping_add(1));
    let goal = value >> 4;
    let frames = value & 15;
    if frames == 0 {
        state.field_screen.brightness = goal;
    } else {
        state.brightness_fade = ScreenFade {
            goes_on: true,
            goal,
            frames,
            left: frames,
        };
    }
    event_stop(at.wrapping_add(2))
}

/// `EventWaitBrightness`: command $F2.
#[must_use]
pub fn event_wait_brightness(state: &FieldState, at: u16) -> EventNext {
    event_stop(if state.brightness_fade.goes_on {
        at
    } else {
        at.wrapping_add(1)
    })
}

/// `EventTintScreen`: command $F1.
#[must_use]
pub fn event_tint_screen(
    state: &mut FieldState,
    field_map: &FieldMap,
    at: u16,
) -> EventNext {
    const STRENGTH: u8 = 31;
    const PARTS_AT: u8 = 5;
    const ALL_PARTS: u8 = PART_RED | PART_GREEN | PART_BLUE;
    const DARKENS: u8 = 0x80;
    const MIX_ADD: u8 = 0x17;
    const MIX_SUBTRACT: u8 = 0x97;
    let colour = event_byte(state, at.wrapping_add(1));
    let how = event_byte(state, at.wrapping_add(2));
    let goal = colour & STRENGTH;
    let frames = how & !DARKENS;
    if colour == 0 {
        state.tint_fade.goal = 0;
        state.field_screen.tint = Tint {
            parts: ALL_PARTS,
            strength: 0,
        };
        state.field_screen.mixing = field_map.mixing;
        return event_go_on(at.wrapping_add(2));
    }
    state.tint_fade.goal = goal;
    state.field_screen.tint.parts = colour >> PARTS_AT;
    state.field_screen.mixing = mixing_of(if how & DARKENS != 0 {
        MIX_SUBTRACT
    } else {
        MIX_ADD
    });
    if frames == 0 {
        state.field_screen.tint.strength = goal;
        return event_go_on(at.wrapping_add(3));
    }
    state.tint_fade = ScreenFade {
        goes_on: true,
        goal,
        frames,
        left: frames,
    };
    event_stop(at.wrapping_add(3))
}

/// `EventWaitTint`: command $F3.
#[must_use]
pub fn event_wait_tint(state: &FieldState, at: u16) -> EventNext {
    event_stop(if state.tint_fade.goes_on {
        at
    } else {
        at.wrapping_add(1)
    })
}

/// `EventShakeScreen`: command $F4.
#[must_use]
pub fn event_shake_screen(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    at: u16,
) -> EventNext {
    field_map.shakes = event_byte(state, at.wrapping_add(1)) != 0;
    if !field_map.shakes {
        state.field_screen.shake_x = 0;
        state.field_screen.shake_y = 0;
    }
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldState};

    #[test]
    fn screen_colour_commands_change_brightness_tint_and_shake() {
        let mut state = FieldState::default();
        let mut map = FieldMap {
            mixing: ColourMixing {
                layers: 3,
                subtract: false,
                half: true,
            },
            ..FieldMap::default()
        };
        state.script_data[1] = 0xA3;
        let next = event_screen_brightness(&mut state, 0);
        assert_eq!(next.at, 2);
        assert!(!next.more);
        assert!(state.brightness_fade.goes_on);
        assert_eq!(state.brightness_fade.goal, 10);
        assert_eq!(state.brightness_fade.frames, 3);
        assert_eq!(state.brightness_fade.left, 3);
        assert_eq!(event_wait_brightness(&state, 10).at, 10);
        state.brightness_fade.goes_on = false;
        assert_eq!(event_wait_brightness(&state, 10).at, 11);
        state.script_data[21] = 0x50;
        let next = event_screen_brightness(&mut state, 20);
        assert_eq!(next.at, 22);
        assert_eq!(state.field_screen.brightness, 5);
        state.script_data[31] = 0x97;
        state.script_data[32] = 0x80 | 4;
        let next = event_tint_screen(&mut state, &map, 30);
        assert_eq!(next.at, 33);
        assert!(!next.more);
        assert_eq!(state.tint_fade.goal, 0x17);
        assert_eq!(state.tint_fade.frames, 4);
        assert_eq!(state.field_screen.tint.parts, 4);
        assert_eq!(state.field_screen.tint.strength, 0);
        assert!(state.field_screen.mixing.subtract);
        assert_eq!(state.field_screen.mixing.layers, 0x17 & 0x3F);
        assert_eq!(event_wait_tint(&state, 40).at, 40);
        state.tint_fade.goes_on = false;
        assert_eq!(event_wait_tint(&state, 40).at, 41);
        state.script_data[51] = 0;
        let next = event_tint_screen(&mut state, &map, 50);
        assert_eq!(next.at, 52);
        assert!(next.more);
        assert_eq!(state.field_screen.tint.parts, 7);
        assert_eq!(state.field_screen.tint.strength, 0);
        assert_eq!(state.field_screen.mixing, map.mixing);
        state.script_data[61] = 0x50;
        state.script_data[62] = 0;
        let next = event_tint_screen(&mut state, &map, 60);
        assert_eq!(next.at, 63);
        assert!(next.more);
        assert_eq!(state.field_screen.tint.strength, 0x10);
        state.field_screen.shake_x = 4;
        state.field_screen.shake_y = -2;
        state.script_data[71] = 1;
        let next = event_shake_screen(&mut state, &mut map, 70);
        assert_eq!(next.at, 72);
        assert!(map.shakes);
        state.script_data[71] = 0;
        let _ = event_shake_screen(&mut state, &mut map, 70);
        assert!(!map.shakes);
        assert_eq!(state.field_screen.shake_x, 0);
        assert_eq!(state.field_screen.shake_y, 0);
    }
}
