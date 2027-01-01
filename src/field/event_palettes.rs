//! `event_palettes.c`: event commands that change colours: another palette
//! number for an object, and moving colour effects.

use crate::field::palette_animation::field_colour_move_start;
use crate::field::sprite_palettes::{
    field_colours_put, object_load_colours, COLOURS_DARKEN, COLOURS_LIGHTEN, COLOURS_REST,
    COLOURS_TURN_LEFT, COLOURS_TURN_RIGHT,
};
use crate::field::{
    event_byte, event_go_on, event_stop, event_word, EventNext, FieldColoursTables, FieldState,
    MovingColours, EVENT_COLOUR_MOVES, NO_COLOUR_EFFECT, NO_OBJECT, NO_PALETTE_NUMBER,
    SPRITE_COLOURS,
};

const SET_COLOURS: u8 = 8;
const FADE_STEP: u8 = 8;
const LEVEL_FIXED: u8 = 0x80;

/// `EventObjectPalette`: command $33.
#[allow(clippy::too_many_arguments)]
pub fn event_object_palette(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    at: u16,
) -> EventNext {
    state.palette_numbers_stay = true;
    let current = usize::from(state.current_object);
    let number = event_byte(state, at.wrapping_add(1)) & 7;
    if let Some(object) = state.field_objects.get_mut(current) {
        object.palette_number = number;
    }
    object_load_colours(state, screen_colours, shown_colours, tables, current);
    event_go_on(at.wrapping_add(2))
}

fn free_slot(state: &FieldState) -> Option<usize> {
    (0..EVENT_COLOUR_MOVES).find(|&slot| {
        state
            .moving_colours
            .get(slot)
            .is_some_and(|move_| move_.kind == COLOURS_REST)
    })
}

fn own_colour(state: &FieldState, colour: u8) -> u8 {
    let palette = state
        .field_objects
        .get(usize::from(state.current_object))
        .map_or(0, |object| {
            if object.palette_number == NO_PALETTE_NUMBER {
                0
            } else {
                object.palette_number
            }
        });
    u8::try_from(SPRITE_COLOURS)
        .unwrap_or(0)
        .wrapping_add(palette.wrapping_mul(16))
        .wrapping_add(colour)
}

#[allow(clippy::too_many_arguments)]
fn begin_fade(
    state: &mut FieldState,
    slot: usize,
    kind: u8,
    first: u8,
    count: u8,
    strengths: u8,
    frames: u8,
    object: u8,
) {
    let mut move_ = MovingColours {
        kind: kind >> 4,
        parts: kind & 15,
        first,
        count,
        step: FADE_STEP,
        frames,
        level: (strengths >> 4).wrapping_mul(0x11),
        end_level: (strengths & 15).wrapping_mul(0x11),
        object,
        ..MovingColours::default()
    };
    if frames & LEVEL_FIXED != 0 {
        move_.level_fixed = true;
        move_.level = frames;
    }
    field_colour_move_start(&mut move_);
    if let Some(place) = state.moving_colours.get_mut(slot) {
        *place = move_;
    }
}

#[allow(clippy::too_many_arguments)]
fn set_colours(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    at: u16,
    first: u8,
    object: u8,
) -> EventNext {
    let mut colours = [0u16; 256];
    let length = event_word(state, at);
    let count = if length < 2 {
        0
    } else {
        usize::from((length - 2) / 2).min(256)
    };
    for (n, colour) in colours.iter_mut().enumerate().take(count) {
        let place = at.wrapping_add(2).wrapping_add((n as u16) * 2);
        *colour = event_word(state, place);
    }
    field_colours_put(
        state,
        screen_colours,
        shown_colours,
        first,
        &colours[..count],
        count,
        object,
    );
    event_go_on(at.wrapping_add(length))
}

fn is_fade(kind: u8) -> bool {
    kind >> 4 == COLOURS_LIGHTEN || kind >> 4 == COLOURS_DARKEN
}

fn end_turn(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    let current = usize::from(state.current_object);
    let effect = state
        .field_objects
        .get(current)
        .map_or(NO_COLOUR_EFFECT, |object| object.colour_effect);
    if effect != NO_COLOUR_EFFECT {
        if let Ok(index) = usize::try_from(effect)
            && let Some(slot) = state.moving_colours.get_mut(index)
        {
            slot.kind = COLOURS_REST;
        }
        if let Some(object) = state.field_objects.get_mut(current) {
            object.colour_effect = NO_COLOUR_EFFECT;
        }
        object_load_colours(state, screen_colours, shown_colours, tables, current);
    }
}

/// `EventObjectPaletteEffect`: command $88.
#[allow(clippy::too_many_arguments)]
pub fn event_object_palette_effect(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    at: u16,
) -> EventNext {
    const STOP: u8 = 0x00;
    let turn_left = COLOURS_TURN_LEFT << 4;
    let turn_right = COLOURS_TURN_RIGHT << 4;
    let kind = event_byte(state, at.wrapping_add(1));
    let run = event_byte(state, at.wrapping_add(2));
    let first = own_colour(state, run >> 4);
    if kind == STOP {
        end_turn(state, screen_colours, shown_colours, tables);
    } else if kind == turn_left || kind == turn_right {
        let Some(slot) = free_slot(state) else {
            return event_stop(at.wrapping_add(4));
        };
        let current = state.current_object;
        let move_ = MovingColours {
            kind: kind >> 4,
            first,
            count: run & 15,
            frames: event_byte(state, at.wrapping_add(3)),
            object: current,
            ..MovingColours::default()
        };
        if let Some(place) = state.moving_colours.get_mut(slot) {
            *place = move_;
            field_colour_move_start(place);
        }
        if let Some(object) = state.field_objects.get_mut(usize::from(current)) {
            object.colour_effect = slot as i8;
        }
        return event_go_on(at.wrapping_add(4));
    } else if is_fade(kind) {
        let Some(slot) = free_slot(state) else {
            return event_stop(at.wrapping_add(5));
        };
        let current = state.current_object;
        begin_fade(
            state,
            slot,
            kind,
            first,
            run & 15,
            event_byte(state, at.wrapping_add(3)),
            event_byte(state, at.wrapping_add(4)),
            current,
        );
        return event_go_on(at.wrapping_add(5));
    } else if kind >> 4 == SET_COLOURS {
        let colour = own_colour(state, kind & 15);
        return set_colours(
            state,
            screen_colours,
            shown_colours,
            at.wrapping_add(2),
            colour,
            state.current_object,
        );
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventPaletteEffect`: command $2E.
#[allow(clippy::too_many_arguments)]
pub fn event_palette_effect(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    at: u16,
) -> EventNext {
    let kind = event_byte(state, at.wrapping_add(1));
    let first = event_byte(state, at.wrapping_add(2));
    if is_fade(kind) {
        let Some(slot) = free_slot(state) else {
            return event_stop(at.wrapping_add(6));
        };
        begin_fade(
            state,
            slot,
            kind,
            first,
            event_byte(state, at.wrapping_add(3)),
            event_byte(state, at.wrapping_add(4)),
            event_byte(state, at.wrapping_add(5)),
            NO_OBJECT,
        );
        return event_go_on(at.wrapping_add(6));
    }
    if kind >> 4 == SET_COLOURS {
        return set_colours(
            state,
            screen_colours,
            shown_colours,
            at.wrapping_add(3),
            first,
            NO_OBJECT,
        );
    }
    event_go_on(at.wrapping_add(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{PlaceColourMove, PLACE_COLOUR_MOVES};
    use crate::field::{FieldColoursTables, FieldObject, FieldState};

    fn tables<'a>(
        figures: &'a [[u16; 12]],
        places: &'a [[[u16; 15]; 7]],
        window: &'a [[u16; 8]],
        moves: &'a [[PlaceColourMove; PLACE_COLOUR_MOVES]],
    ) -> FieldColoursTables<'a> {
        FieldColoursTables {
            figure_colours: figures,
            place_colours: places,
            window_design_colours: window,
            moving_colours: moves,
            moving_colour_pictures: &[],
            moving_colour_lists: &[],
        }
    }

    #[test]
    fn palette_commands_load_numbers_start_turns_fades_and_set_colours() {
        let tables_vec = vec![[0u16; 12]];
        let places = vec![[[0u16; 15]; 7]];
        let window = vec![[0u16; 8]; 8];
        let moves = vec![[PlaceColourMove::default(); PLACE_COLOUR_MOVES]];
        let table = tables(&tables_vec, &places, &window, &moves);
        let mut state = FieldState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        state.current_object = 0;
        state.field_objects[0] = FieldObject {
            palette_number: 0,
            ..FieldObject::default()
        };
        state.script_data[1] = 2;
        let next = event_object_palette(&mut state, &mut screen, &mut shown, &table, 0);
        assert_eq!(next.at, 2);
        assert!(state.palette_numbers_stay);
        assert_eq!(state.field_objects[0].palette_number, 2);
        state.moving_colours[0].kind = COLOURS_LIGHTEN;
        state.field_objects[0].colour_effect = 0;
        state.script_data[11] = 0;
        state.script_data[12] = 0;
        let next = event_object_palette_effect(&mut state, &mut screen, &mut shown, &table, 10);
        assert_eq!(next.at, 12);
        assert_eq!(state.moving_colours[0].kind, COLOURS_REST);
        assert_eq!(state.field_objects[0].colour_effect, NO_COLOUR_EFFECT);
        state.script_data[21] = COLOURS_TURN_LEFT << 4;
        state.script_data[22] = 0x30 | 4;
        state.script_data[23] = 7;
        let next = event_object_palette_effect(&mut state, &mut screen, &mut shown, &table, 20);
        assert_eq!(next.at, 24);
        assert_eq!(state.moving_colours[0].kind, COLOURS_TURN_LEFT);
        assert_eq!(state.moving_colours[0].first, u8::try_from(SPRITE_COLOURS).unwrap_or(0) + 2 * 16 + 3);
        assert_eq!(state.moving_colours[0].count, 4);
        assert_eq!(state.moving_colours[0].frames, 7);
        assert_eq!(state.moving_colours[0].object, 0);
        assert_eq!(state.field_objects[0].colour_effect, 0);
        state.script_data[31] = 0x45;
        state.script_data[32] = 0;
        state.script_data[33] = 0x30;
        state.script_data[34] = 0x80 | 10;
        let next = event_object_palette_effect(&mut state, &mut screen, &mut shown, &table, 30);
        assert_eq!(next.at, 35);
        let fade = state.moving_colours[1];
        assert_eq!(fade.kind, COLOURS_LIGHTEN);
        assert_eq!(fade.parts, 5);
        assert_eq!(fade.end_level, 0);
        assert!(fade.level_fixed);
        assert_eq!(fade.level, 0x80 | 10);
        state.script_data[41] = 0x80 | 10;
        state.script_data[42] = 6;
        state.script_data[43] = 0;
        state.script_data[44] = 0x34;
        state.script_data[45] = 0x12;
        state.script_data[46] = 0x78;
        state.script_data[47] = 0x56;
        let next = event_object_palette_effect(&mut state, &mut screen, &mut shown, &table, 40);
        assert_eq!(next.at, 48);
        state.script_data[61] = 0x50;
        state.script_data[62] = 0x20;
        state.script_data[63] = 3;
        state.script_data[64] = 0x21;
        state.script_data[65] = 9;
        let next = event_palette_effect(&mut state, &mut screen, &mut shown, 60);
        assert_eq!(next.at, 66);
        let slot = state.moving_colours[2];
        assert_eq!(slot.kind, COLOURS_DARKEN);
        assert_eq!(slot.first, 0x20);
        assert_eq!(slot.count, 3);
        assert_eq!(slot.level, 0x22);
        assert_eq!(slot.end_level, 0x11);
        assert_eq!(slot.object, NO_OBJECT);
        state.script_data[71] = 0x80;
        state.script_data[72] = 0x20;
        state.script_data[73] = 4;
        state.script_data[74] = 0;
        state.script_data[75] = 0x34;
        state.script_data[76] = 0x12;
        let next = event_palette_effect(&mut state, &mut screen, &mut shown, 70);
        assert_eq!(next.at, 77);
        for slot in &mut state.moving_colours {
            slot.kind = COLOURS_LIGHTEN;
        }
        state.script_data[81] = COLOURS_TURN_LEFT << 4;
        assert!(!event_object_palette_effect(&mut state, &mut screen, &mut shown, &table, 80).more);
        for slot in &mut state.moving_colours {
            slot.kind = COLOURS_LIGHTEN;
        }
        state.script_data[91] = 0x45;
        assert!(!event_palette_effect(&mut state, &mut screen, &mut shown, 90).more);
    }
}
