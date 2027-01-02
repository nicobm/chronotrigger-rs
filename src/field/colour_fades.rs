//! `colour_fades.c`: runs of colours that fade toward black or white, to a
//! level that they then keep, or up and down without end.

use crate::field::colour_parts::{
    colour_darken, colour_lighten, colour_parts_dark, colour_parts_light,
};
use crate::field::sprite_palettes::{field_colours_change, COLOURS_REST};
use crate::field::{FieldState, MovingColours};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passed {
    OnTheWay,
    AtTheEnd,
    PastTop,
    PastBottom,
}

fn move_level(move_: &mut MovingColours) -> Passed {
    if move_.level_fixed {
        return Passed::OnTheWay;
    }
    let mut level = i32::from(move_.level);
    let end = i32::from(move_.end_level);
    let step = i32::from(move_.step);
    if level < end {
        level += step;
        if level > 255 {
            return Passed::PastTop;
        }
        if level < end {
            move_.level = level as u8;
            return Passed::OnTheWay;
        }
    } else {
        level -= step;
        if level < 0 {
            return Passed::PastBottom;
        }
        if level >= end {
            move_.level = level as u8;
            return Passed::OnTheWay;
        }
    }
    move_.level = end as u8;
    Passed::AtTheEnd
}

fn show_plain(meant: &[u16], shown: &mut [u16], count: usize, _move: &MovingColours, _first: usize) {
    if let (Some(source), Some(dest)) = (meant.get(..count), shown.get_mut(..count)) {
        dest.copy_from_slice(source);
    }
}

fn show_darkened(
    meant: &[u16],
    shown: &mut [u16],
    count: usize,
    move_: &MovingColours,
    _first: usize,
) {
    let parts = colour_parts_dark(move_.parts);
    for n in 0..count {
        if let (Some(&value), Some(slot)) = (meant.get(n), shown.get_mut(n)) {
            *slot = colour_darken(value, parts, move_.level);
        }
    }
}

fn show_lightened(
    meant: &[u16],
    shown: &mut [u16],
    count: usize,
    move_: &MovingColours,
    _first: usize,
) {
    let parts = colour_parts_light(move_.parts);
    for n in 0..count {
        if let (Some(&value), Some(slot)) = (meant.get(n), shown.get_mut(n)) {
            *slot = colour_lighten(value, parts, move_.level);
        }
    }
}

fn fade(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &mut MovingColours,
    plain: Passed,
    darken: bool,
) {
    let passed = move_level(move_);
    if passed == plain {
        field_colours_change(
            state,
            screen_colours,
            shown_colours,
            move_,
            &mut show_plain,
        );
    } else {
        if passed != Passed::OnTheWay {
            move_.level = move_.end_level;
        }
        if darken {
            field_colours_change(
                state,
                screen_colours,
                shown_colours,
                move_,
                &mut show_darkened,
            );
        } else {
            field_colours_change(
                state,
                screen_colours,
                shown_colours,
                move_,
                &mut show_lightened,
            );
        }
    }
    if passed != Passed::OnTheWay {
        move_.kind = COLOURS_REST;
    }
}

/// `FieldDarkToLevel`: fades a run toward black until a level is reached.
pub fn field_dark_to_level(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &mut MovingColours,
) {
    fade(
        state,
        screen_colours,
        shown_colours,
        move_,
        Passed::PastTop,
        true,
    );
}

/// `FieldLightToLevel`: fades a run toward white until a level is reached.
pub fn field_light_to_level(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &mut MovingColours,
) {
    fade(
        state,
        screen_colours,
        shown_colours,
        move_,
        Passed::PastBottom,
        false,
    );
}

fn wave_strength(move_: &mut MovingColours) -> u8 {
    move_.level = move_.level.wrapping_add(move_.step);
    let level = if move_.level & 0x80 != 0 {
        move_.level.wrapping_neg()
    } else {
        move_.level
    };
    // The original multiplies by `(u8)(level << 1)`, so level 0x80 wraps to 0.
    let scaled = level.wrapping_shl(1);
    ((u32::from(scaled) * u32::from(move_.end_level)) >> 8) as u8
}

/// `FieldDarkWave`: darkens and lightens again without end.
pub fn field_dark_wave(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &mut MovingColours,
) {
    let strength = wave_strength(move_);
    let mut now = *move_;
    now.level = strength.wrapping_neg();
    field_colours_change(
        state,
        screen_colours,
        shown_colours,
        &now,
        &mut show_darkened,
    );
}

/// `FieldLightWave`: lightens and darkens again without end.
pub fn field_light_wave(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &mut MovingColours,
) {
    let strength = wave_strength(move_);
    let mut now = *move_;
    now.level = strength;
    field_colours_change(
        state,
        screen_colours,
        shown_colours,
        &now,
        &mut show_lightened,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::sprite_palettes::COLOURS_DARKEN;
    use crate::field::FieldState;

    #[test]
    fn dark_and_light_fades_and_waves_move_colours() {
        let mut state = FieldState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        screen[10] = 0x7FFF;
        let mut move_ = MovingColours {
            kind: COLOURS_DARKEN,
            first: 10,
            count: 1,
            step: 64,
            level: 0,
            end_level: 128,
            ..MovingColours::default()
        };
        field_dark_to_level(&mut state, &mut screen, &mut shown, &mut move_);
        assert_eq!(move_.level, 64);
        assert_eq!(shown[10], crate::field::colour_parts::colour_darken(0x7FFF, 7, 64));
        field_dark_to_level(&mut state, &mut screen, &mut shown, &mut move_);
        assert_eq!(move_.level, 128);
        assert_eq!(shown[10], crate::field::colour_parts::colour_darken(0x7FFF, 7, 128));
        field_dark_to_level(&mut state, &mut screen, &mut shown, &mut move_);
        assert_eq!(move_.kind, COLOURS_REST);
        assert_eq!(
            shown[10],
            crate::field::colour_parts::colour_darken(0x7FFF, 7, 128)
        );
        screen[10] = 0x3DEF;

        let mut light = MovingColours {
            kind: crate::field::sprite_palettes::COLOURS_LIGHTEN,
            first: 10,
            count: 1,
            step: 32,
            level: 0,
            end_level: 32,
            ..MovingColours::default()
        };
        field_light_to_level(&mut state, &mut screen, &mut shown, &mut light);
        assert_eq!(light.level, 32);
        assert_ne!(shown[10], 0x7FFF);
        field_light_wave(&mut state, &mut screen, &mut shown, &mut light);
        assert_eq!(light.level, 64);

        // A dark wave at strength 0 darkens to black rather than showing plain.
        screen[10] = 0x7FFF;
        shown[10] = 0x1234;
        let mut dark = MovingColours {
            kind: COLOURS_DARKEN,
            first: 10,
            count: 1,
            step: 0,
            level: 0,
            end_level: 128,
            ..MovingColours::default()
        };
        field_dark_wave(&mut state, &mut screen, &mut shown, &mut dark);
        assert_eq!(shown[10], 0);

        // A peak level of 0x80 scales to 0 strength in both waves.
        let mut peak = MovingColours {
            first: 10,
            count: 1,
            step: 1,
            level: 0x7F,
            end_level: 200,
            ..MovingColours::default()
        };
        assert_eq!(wave_strength(&mut peak), 0);
        assert_eq!(peak.level, 0x80);
        screen[10] = 0x7FFF;
        shown[10] = 0x1234;
        let mut peak_dark = MovingColours {
            first: 10,
            count: 1,
            step: 0,
            level: 0x80,
            end_level: 200,
            ..MovingColours::default()
        };
        peak_dark.kind = COLOURS_DARKEN;
        field_dark_wave(&mut state, &mut screen, &mut shown, &mut peak_dark);
        assert_eq!(shown[10], 0);
        let mut peak_light = MovingColours {
            first: 10,
            count: 1,
            step: 0,
            level: 0x80,
            end_level: 200,
            ..MovingColours::default()
        };
        peak_light.kind = crate::field::sprite_palettes::COLOURS_LIGHTEN;
        field_light_wave(&mut state, &mut screen, &mut shown, &mut peak_light);
        assert_eq!(shown[10], 0x7FFF);
    }
}
