//! `palette_animation.c`: the colours that move by themselves: each slot
//! counts frames, and when its clock comes round its routine makes a step.

use crate::data::tables::field::PlaceRecord;
use crate::field::colour_fades::{
    field_dark_to_level, field_dark_wave, field_light_to_level, field_light_wave,
};
use crate::field::sprite_palettes::{
    field_colours_change, field_colours_turn, COLOURS_BY_LIST, COLOURS_DARK_WAVE, COLOURS_DARKEN,
    COLOURS_IN_ORDER, COLOURS_LIGHT_WAVE, COLOURS_LIGHTEN, COLOURS_REST, COLOURS_TURN_LEFT,
    COLOURS_TURN_RIGHT,
};
use crate::field::{
    FieldColoursState, FieldColoursTables, MovingColours, NO_OBJECT,
};
use crate::data::tables::field::PLACE_COLOUR_MOVES;

/// `FieldClearMovingColours`: stops all moving colours.
pub fn field_clear_moving_colours(state: &mut FieldColoursState) {
    for slot in &mut state.moving_colours {
        slot.kind = COLOURS_REST;
    }
}

/// `FieldLoadPaletteAnimations`: gets the moving colours of the place that
/// was just entered ready.
pub fn field_load_palette_animations(
    state: &mut FieldColoursState,
    place: &PlaceRecord,
    tables: &FieldColoursTables<'_>,
) {
    let own = tables.moving_colours.get(usize::from(place.colours));
    let mut moves = state.moving_colours;
    for (slot, slot_move) in moves.iter_mut().enumerate() {
        let mut move_ = MovingColours {
            kind: COLOURS_REST,
            object: NO_OBJECT,
            ..MovingColours::default()
        };
        if slot < PLACE_COLOUR_MOVES
            && let Some(own) = own.and_then(|own| own.get(slot))
        {
            move_.kind = own.kind;
            move_.steps = own.steps;
            move_.first = own.first;
            move_.count = own.count;
            move_.frames = own.frames;
            move_.pictures = own.pictures;
            move_.list = own.list;
            move_.object = NO_OBJECT;
        }
        *slot_move = move_;
    }
    state.moving_colours = moves;
}

/// `FieldColourMoveStart`: its first step comes after its full number of frames.
pub fn field_colour_move_start(move_: &mut MovingColours) {
    move_.clock = 0;
}

fn show_picture(
    _meant: &[u16],
    shown: &mut [u16],
    count: usize,
    move_: &MovingColours,
    first: usize,
    tables: &FieldColoursTables<'_>,
) {
    let picture = if move_.kind == COLOURS_IN_ORDER {
        usize::from(move_.step)
    } else {
        tables
            .moving_colour_lists
            .get(usize::from(move_.list) + usize::from(move_.step))
            .copied()
            .map(usize::from)
            .unwrap_or(0)
    };
    let start = usize::from(move_.pictures)
        + picture.saturating_mul(usize::from(move_.count))
        + first;
    let Some(source) = tables.moving_colour_pictures.get(start..start + count) else {
        return;
    };
    if let Some(dest) = shown.get_mut(..count) {
        dest.copy_from_slice(source);
    }
}

fn turn(colours: &mut [u16], count: usize, back: bool) {
    if count <= 1 || colours.len() < count {
        return;
    }
    if back {
        colours[..count].rotate_right(1);
    } else {
        colours[..count].rotate_left(1);
    }
}

fn next_step(move_: &mut MovingColours) {
    if move_.kind == COLOURS_IN_ORDER || move_.kind == COLOURS_BY_LIST {
        move_.step = move_.step.wrapping_add(1);
        if move_.step == move_.steps {
            move_.step = 0;
        }
    }
}

/// `FieldMoveColours`: moves all colours that move, once a frame.
pub fn field_move_colours(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    let mut moves = state.moving_colours;
    for slot_move in &mut moves {
        let mut move_ = *slot_move;
        move_.clock = move_.clock.wrapping_add(1);
        if move_.clock != move_.frames {
            *slot_move = move_;
            continue;
        }
        move_.clock = 0;
        next_step(&mut move_);
        match move_.kind {
            COLOURS_REST => {}
            COLOURS_TURN_LEFT => {
                field_colours_turn(
                    state,
                    screen_colours,
                    shown_colours,
                    &move_,
                    &mut turn,
                    true,
                );
            }
            COLOURS_TURN_RIGHT => {
                field_colours_turn(
                    state,
                    screen_colours,
                    shown_colours,
                    &move_,
                    &mut turn,
                    false,
                );
            }
            COLOURS_LIGHTEN => {
                field_light_to_level(state, screen_colours, shown_colours, &mut move_);
            }
            COLOURS_DARKEN => {
                field_dark_to_level(state, screen_colours, shown_colours, &mut move_);
            }
            COLOURS_LIGHT_WAVE => {
                field_light_wave(state, screen_colours, shown_colours, &mut move_);
            }
            COLOURS_DARK_WAVE => {
                field_dark_wave(state, screen_colours, shown_colours, &mut move_);
            }
            _ => {
                let mut work = |meant: &[u16], shown: &mut [u16], count: usize, mv: &MovingColours, first: usize| {
                    show_picture(meant, shown, count, mv, first, tables);
                };
                field_colours_change(
                    state,
                    screen_colours,
                    shown_colours,
                    &move_,
                    &mut work,
                );
            }
        }
        *slot_move = move_;
    }
    state.moving_colours = moves;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::PlaceColourMove;

    #[test]
    fn palette_slots_load_and_step_through_pictures_and_turns() {
        let mut state = FieldColoursState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let moves = vec![[
            PlaceColourMove {
                kind: COLOURS_IN_ORDER,
                steps: 2,
                first: 10,
                count: 2,
                frames: 2,
                pictures: 0,
                list: 0,
                ..PlaceColourMove::default()
            },
            PlaceColourMove {
                kind: COLOURS_TURN_RIGHT,
                steps: 1,
                first: 20,
                count: 1,
                frames: 1,
                ..PlaceColourMove::default()
            },
            PlaceColourMove::default(),
            PlaceColourMove::default(),
            PlaceColourMove::default(),
            PlaceColourMove::default(),
        ]];
        let pictures = vec![1, 2, 3, 4];
        let tables = FieldColoursTables {
            figure_colours: &[],
            place_colours: &[],
            window_design_colours: &[],
            moving_colours: &moves,
            moving_colour_pictures: &pictures,
            moving_colour_lists: &[],
        };
        let place = PlaceRecord::default();
        field_load_palette_animations(&mut state, &place, &tables);
        assert_eq!(state.moving_colours[0].kind, COLOURS_IN_ORDER);
        assert_eq!(state.moving_colours[0].object, NO_OBJECT);
        screen[20] = 5;
        screen[21] = 6;
        shown[20] = 5;
        shown[21] = 6;
        field_move_colours(&mut state, &mut screen, &mut shown, &tables);
        assert_eq!(state.moving_colours[0].clock, 1);
        assert_eq!(shown[10], 0);
        assert_eq!(shown[20], 6);
        assert_eq!(shown[21], 5);
        field_move_colours(&mut state, &mut screen, &mut shown, &tables);
        assert_eq!(shown[10], 3);
        assert_eq!(shown[11], 4);
        assert_eq!(state.moving_colours[0].step, 1);
        assert_eq!(shown[20], 5);
        assert_eq!(shown[21], 6);
        field_move_colours(&mut state, &mut screen, &mut shown, &tables);
        assert_eq!(state.moving_colours[0].clock, 1);
        field_clear_moving_colours(&mut state);
        assert!(state.moving_colours.iter().all(|m| m.kind == COLOURS_REST));
    }
}
