//! `sprite_palettes.c`: the colours of a place and of those who are in it.

use crate::data::tables::field::{
    ColourMove, PlaceRecord, PLACE_PALETTES, PLACE_PALETTE_COLOURS,
};
use crate::field::{
    FieldColoursState, FieldColoursTables, FieldObject, ObjectPalette, FIELD_OBJECTS,
    NO_PALETTE_NUMBER, NO_POSE, OBJECT_ENEMY, OBJECT_ENEMY_STAYS, OBJECT_LEADER, OBJECT_SECOND,
    OBJECT_THIRD, SPRITE_COLOURS,
};

const FIGURE_FIRST: usize = 1;
const PALETTE_LEADER: u8 = 5;
const COLOURS_A_PALETTE: usize = 16;
const FIGURE_COLOURS: usize = 12;
const PLACE_WINDOW_GREYS: [u16; 3] = [0x0C63, 0x18C6, 0x739C];

pub const COLOURS_REST: u8 = ColourMove::Rest as u8;
pub const COLOURS_IN_ORDER: u8 = ColourMove::InOrder as u8;
pub const COLOURS_TURN_LEFT: u8 = ColourMove::TurnLeft as u8;
pub const COLOURS_TURN_RIGHT: u8 = ColourMove::TurnRight as u8;
pub const COLOURS_LIGHTEN: u8 = ColourMove::Lighten as u8;
pub const COLOURS_DARKEN: u8 = ColourMove::Darken as u8;
pub const COLOURS_LIGHT_WAVE: u8 = ColourMove::LightWave as u8;
pub const COLOURS_DARK_WAVE: u8 = ColourMove::DarkWave as u8;
pub const COLOURS_BY_LIST: u8 = ColourMove::ByList as u8;

/// `MapLoadColours`: fetches the colours of the place's ground: 15 of
/// each of the palettes 1 to 7.
pub fn map_load_colours(
    screen_colours: &mut [u16; 256],
    place: &PlaceRecord,
    tables: &FieldColoursTables<'_>,
) {
    let Some(colours) = tables.place_colours.get(usize::from(place.colours)) else {
        return;
    };
    for palette in 0..PLACE_PALETTES {
        let start = (palette + 1) * COLOURS_A_PALETTE + 1;
        if let (Some(dest), Some(source)) = (
            screen_colours.get_mut(start..start + PLACE_PALETTE_COLOURS),
            colours.get(palette),
        ) {
            dest.copy_from_slice(source);
        }
    }
}

/// `MapLoadWindowColours`: fetches the dialogue window's colours in the
/// chosen design, and has all colours shown as they are meant.
pub fn map_load_window_colours(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    window_design: u8,
    tables: &FieldColoursTables<'_>,
) {
    let design = usize::from(window_design & 7) % 8;
    let colours = tables.window_design_colours.get(design);
    let count = colours.map_or(0, |colours| colours.len());
    if let Some(colours) = colours
        && let Some(dest) = screen_colours.get_mut(1..1 + count)
    {
        dest.copy_from_slice(colours);
    }
    let greys = 1 + count;
    for (offset, value) in PLACE_WINDOW_GREYS.iter().enumerate() {
        if let Some(slot) = screen_colours.get_mut(greys + offset) {
            *slot = *value;
        }
    }
    shown_colours.copy_from_slice(screen_colours);
    for palette in &mut state.object_palettes {
        palette.shown = palette.meant;
    }
}

fn first_colour(palette: u8) -> usize {
    SPRITE_COLOURS + usize::from(palette) * COLOURS_A_PALETTE
}

fn load_own(
    state: &mut FieldColoursState,
    object_index: usize,
    object: &FieldObject,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    let Some(own) = state.object_palettes.get_mut(object_index) else {
        return;
    };
    if object.palette_number != NO_PALETTE_NUMBER {
        let first = first_colour(object.palette_number);
        if let (Some(meant), Some(shown)) = (
            screen_colours.get(first..first + COLOURS_A_PALETTE),
            shown_colours.get(first..first + COLOURS_A_PALETTE),
        ) {
            own.meant.copy_from_slice(meant);
            own.shown.copy_from_slice(shown);
        }
    }
    let Some(figure) = tables.figure_colours.get(usize::from(object.colours)) else {
        return;
    };
    if let Some(slot) = own.meant.get_mut(FIGURE_FIRST..FIGURE_FIRST + FIGURE_COLOURS) {
        slot.copy_from_slice(figure);
    }
    if let Some(slot) = own.shown.get_mut(FIGURE_FIRST..FIGURE_FIRST + FIGURE_COLOURS) {
        slot.copy_from_slice(figure);
    }
}

fn load_numbered(
    object: &FieldObject,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    if object.palette_number == NO_PALETTE_NUMBER {
        return;
    }
    let Some(figure) = tables.figure_colours.get(usize::from(object.colours)) else {
        return;
    };
    let first = first_colour(object.palette_number) + FIGURE_FIRST;
    if let Some(slot) = screen_colours.get_mut(first..first + FIGURE_COLOURS) {
        slot.copy_from_slice(figure);
    }
    if let Some(slot) = shown_colours.get_mut(first..first + FIGURE_COLOURS) {
        slot.copy_from_slice(figure);
    }
}

fn has_number(state: &FieldColoursState, n: usize, number: u8, sides: bool) -> bool {
    let Some(object) = state.field_objects.get(n) else {
        return false;
    };
    if object.palette_number != NO_PALETTE_NUMBER {
        return object.palette_number == number;
    }
    sides && object.in_picture && state.side_numbers.get(n).copied() == Some(number)
}

/// `ObjectLoadColours`: gives an object its figure's colours from the data,
/// and the palette of its number too.
pub fn object_load_colours(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    object_index: usize,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    let number = object.palette_number;
    if let Some(side) = state.side_numbers.get_mut(object_index) {
        *side = NO_PALETTE_NUMBER;
    }
    load_numbered(&object, screen_colours, shown_colours, tables);
    load_own(
        state,
        object_index,
        &object,
        screen_colours,
        shown_colours,
        tables,
    );
    if number == NO_PALETTE_NUMBER {
        return;
    }
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for n in 0..count {
        if n == object_index || !has_number(state, n, number, true) {
            continue;
        }
        let Some(other) = state.field_objects.get(n).cloned() else {
            continue;
        };
        if other.colours != object.colours {
            continue;
        }
        load_own(state, n, &other, screen_colours, shown_colours, tables);
    }
}

/// `ObjectPalettesFree`: takes all palette numbers away, unless a script has
/// given them.
pub fn object_palettes_free(state: &mut FieldColoursState) {
    state.side_numbers.fill(NO_PALETTE_NUMBER);
    if state.palette_numbers_stay {
        return;
    }
    for object in &mut state.field_objects {
        object.palette_number = NO_PALETTE_NUMBER;
    }
}

fn holder(
    state: &FieldColoursState,
    object_index: usize,
    palette: u8,
    sides: bool,
) -> Option<usize> {
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    (0..count).find(|&n| n != object_index && has_number(state, n, palette, sides))
}

fn numbers_for(object: &FieldObject) -> (u8, u8) {
    match object.object_type {
        OBJECT_LEADER | OBJECT_SECOND | OBJECT_THIRD => {
            let first = PALETTE_LEADER + object.object_type;
            (first, first + 1)
        }
        OBJECT_ENEMY | OBJECT_ENEMY_STAYS => (1, 4),
        _ => (0, PALETTE_LEADER),
    }
}

fn find_number(
    state: &FieldColoursState,
    object_index: usize,
    of: (u8, u8),
    sides: bool,
) -> u8 {
    let Some(object) = state.field_objects.get(object_index) else {
        return NO_PALETTE_NUMBER;
    };
    let mut found = NO_PALETTE_NUMBER;
    for palette in of.0..of.1 {
        let who = holder(state, object_index, palette, sides);
        if let Some(other) = who
            && state
                .field_objects
                .get(other)
                .is_some_and(|other| other.colours == object.colours)
        {
            return palette;
        }
        if who.is_none() && found == NO_PALETTE_NUMBER {
            found = palette;
        }
    }
    found
}

fn take_number(
    state: &mut FieldColoursState,
    object_index: usize,
    number: u8,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    let seen = object.pose != NO_POSE
        && number != NO_PALETTE_NUMBER
        && state.side_numbers.get(object_index).copied() == Some(number);
    if let Some(slot) = state.field_objects.get_mut(object_index) {
        slot.palette_number = number;
    }
    if let Some(side) = state.side_numbers.get_mut(object_index) {
        *side = NO_PALETTE_NUMBER;
    }
    let mut object = object;
    object.palette_number = number;
    load_numbered(&object, screen_colours, shown_colours, tables);
    if !seen {
        load_own(
            state,
            object_index,
            &object,
            screen_colours,
            shown_colours,
            tables,
        );
    }
}

/// `ObjectTakePalette`: gives an object that comes onto the screen its
/// colours and a palette number.
pub fn object_take_palette(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    object_index: usize,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if state.palette_numbers_stay || object.out_of_play {
        return;
    }
    let number = find_number(state, object_index, numbers_for(&object), false);
    take_number(
        state,
        object_index,
        number,
        screen_colours,
        shown_colours,
        tables,
    );
}

/// `ObjectFindEnemyPalette`: one of 1 to 3, for a battle.
pub fn object_find_enemy_palette(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    object_index: usize,
) {
    if state.field_objects.get(object_index).is_none() {
        return;
    }
    let number = find_number(state, object_index, (1, 4), false);
    take_number(
        state,
        object_index,
        number,
        screen_colours,
        shown_colours,
        tables,
    );
}

/// `ObjectReleasePalette`: takes the palette number of an object that is no
/// longer on the screen.
pub fn object_release_palette(state: &mut FieldColoursState, object_index: usize) {
    let Some(object) = state.field_objects.get(object_index) else {
        return;
    };
    if state.palette_numbers_stay || object.palette_number == NO_PALETTE_NUMBER {
        return;
    }
    let number = object.palette_number;
    if let Some(side) = state.side_numbers.get_mut(object_index) {
        *side = number;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.palette_number = NO_PALETTE_NUMBER;
    }
}

fn part_of(number: u8, first: usize, count: usize) -> Option<(usize, usize)> {
    if number == NO_PALETTE_NUMBER {
        return None;
    }
    let palette = first_colour(number);
    let from = first.max(palette);
    let end = first
        .saturating_add(count)
        .min(palette + COLOURS_A_PALETTE);
    (from < end).then_some((from, end))
}

fn is_fade(move_: &crate::field::MovingColours) -> bool {
    matches!(
        move_.kind,
        COLOURS_LIGHTEN | COLOURS_DARKEN | COLOURS_LIGHT_WAVE | COLOURS_DARK_WAVE
    )
}

fn number_reached(state: &mut FieldColoursState, object_index: usize, fade: bool) -> u8 {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return NO_PALETTE_NUMBER;
    };
    if object.palette_number != NO_PALETTE_NUMBER {
        return object.palette_number;
    }
    if !object.in_picture {
        return NO_PALETTE_NUMBER;
    }
    let mut side = state
        .side_numbers
        .get(object_index)
        .copied()
        .unwrap_or(NO_PALETTE_NUMBER);
    let who = if side == NO_PALETTE_NUMBER {
        None
    } else {
        holder(state, object_index, side, true)
    };
    if who.is_some_and(|n| {
        state
            .field_objects
            .get(n)
            .is_some_and(|other| other.colours != object.colours)
    }) {
        side = NO_PALETTE_NUMBER;
    }
    if side == NO_PALETTE_NUMBER && !state.palette_numbers_stay && !object.out_of_play {
        side = find_number(state, object_index, numbers_for(&object), true);
    }
    if side == NO_PALETTE_NUMBER && fade {
        numbers_for(&object).1.saturating_sub(1)
    } else {
        side
    }
}

fn part_reached(
    state: &mut FieldColoursState,
    object_index: usize,
    fade: bool,
    first: usize,
    count: usize,
) -> Option<(usize, usize)> {
    let number = number_reached(state, object_index, fade);
    part_of(number, first, count)
}

fn only_its_own(state: &FieldColoursState, object: u8) -> bool {
    usize::from(object) < FIELD_OBJECTS
        && state
            .field_objects
            .get(usize::from(object))
            .is_some_and(|object| object.palette_number == NO_PALETTE_NUMBER)
}

fn count_within(first: usize, count: usize, end: usize) -> usize {
    if first.saturating_add(count) > end {
        end.saturating_sub(first)
    } else {
        count
    }
}

/// `field_colours_change`: does a step of a colour move wherever its colours
/// are.
pub fn field_colours_change<F>(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &crate::field::MovingColours,
    work: &mut F,
) where
    F: FnMut(&[u16], &mut [u16], usize, &crate::field::MovingColours, usize),
{
    let first = usize::from(move_.first);
    let count = count_within(first, usize::from(move_.count), 256);
    if only_its_own(state, move_.object) {
        let object = usize::from(move_.object);
        let first_in = first % COLOURS_A_PALETTE;
        let count = count_within(first_in, count, COLOURS_A_PALETTE);
        if let Some(own) = state.object_palettes.get_mut(object) {
            let ObjectPalette { meant, shown } = own;
            if let (Some(meant), Some(shown)) = (
                meant.get(first_in..first_in + count),
                shown.get_mut(first_in..first_in + count),
            ) {
                work(meant, shown, count, move_, 0);
            }
        }
        return;
    }
    if let (Some(meant), Some(shown)) = (
        screen_colours.get(first..first + count),
        shown_colours.get_mut(first..first + count),
    ) {
        work(meant, shown, count, move_, 0);
    }
    let object_count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for object in 0..object_count {
        let Some((from, end)) = part_reached(state, object, is_fade(move_), first, count) else {
            continue;
        };
        let from_in = from % COLOURS_A_PALETTE;
        let count = end - from;
        if let Some(own) = state.object_palettes.get_mut(object) {
            let ObjectPalette { meant, shown } = own;
            if let (Some(meant), Some(shown)) = (
                meant.get(from_in..from_in + count),
                shown.get_mut(from_in..from_in + count),
            ) {
                work(meant, shown, count, move_, from - first);
            }
        }
    }
}

/// `field_colours_turn`: turns a run of colours one place on, or back.
pub fn field_colours_turn<F>(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    move_: &crate::field::MovingColours,
    turn: &mut F,
    back: bool,
) where
    F: FnMut(&mut [u16], usize, bool),
{
    let mut first = usize::from(move_.first);
    let mut count = usize::from(move_.count) + 1;
    if only_its_own(state, move_.object) {
        let object = usize::from(move_.object);
        first %= COLOURS_A_PALETTE;
        count = count_within(first, count, COLOURS_A_PALETTE);
        if let Some(own) = state.object_palettes.get_mut(object) {
            if let Some(slice) = own.meant.get_mut(first..first + count) {
                turn(slice, count, back);
            }
            if let Some(slice) = own.shown.get_mut(first..first + count) {
                turn(slice, count, back);
            }
        }
        return;
    }
    count = count_within(first, count, 256);
    if let Some(slice) = screen_colours.get_mut(first..first + count) {
        turn(slice, count, back);
    }
    if let Some(slice) = shown_colours.get_mut(first..first + count) {
        turn(slice, count, back);
    }
    let object_count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for object in 0..object_count {
        let Some((from, end)) = part_reached(state, object, false, first, count) else {
            continue;
        };
        let from_in = from % COLOURS_A_PALETTE;
        let count = end - from;
        if let Some(own) = state.object_palettes.get_mut(object) {
            if let Some(slice) = own.meant.get_mut(from_in..from_in + count) {
                turn(slice, count, back);
            }
            if let Some(slice) = own.shown.get_mut(from_in..from_in + count) {
                turn(slice, count, back);
            }
        }
    }
}

/// `field_colours_set`: puts colours wherever those numbers are: only the
/// meant ones, or only the shown ones.
pub fn field_colours_set(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    first: u8,
    colours: &[u16],
    count: usize,
    meant: bool,
) {
    let first_usize = usize::from(first);
    let count = count_within(first_usize, count, 256);
    if meant {
        if let (Some(dest), Some(source)) = (
            screen_colours.get_mut(first_usize..first_usize + count),
            colours.get(..count),
        ) {
            dest.copy_from_slice(source);
        }
    } else if let (Some(dest), Some(source)) = (
        shown_colours.get_mut(first_usize..first_usize + count),
        colours.get(..count),
    ) {
        dest.copy_from_slice(source);
    }
    let object_count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for object in 0..object_count {
        let Some((from, end)) = part_reached(state, object, false, first_usize, count) else {
            continue;
        };
        let from_in = from % COLOURS_A_PALETTE;
        let len = end - from;
        let Some(source) = colours.get(from - first_usize..from - first_usize + len) else {
            continue;
        };
        if let Some(own) = state.object_palettes.get_mut(object) {
            let target = if meant {
                own.meant.get_mut(from_in..from_in + len)
            } else {
                own.shown.get_mut(from_in..from_in + len)
            };
            if let Some(target) = target {
                target.copy_from_slice(source);
            }
        }
    }
}

/// `FieldColoursPut`: colours from a script or the data.
pub fn field_colours_put(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    first: u8,
    colours: &[u16],
    count: usize,
    object: u8,
) {
    if only_its_own(state, object) {
        let index = usize::from(object);
        let first_in = usize::from(first) % COLOURS_A_PALETTE;
        let count = count_within(first_in, count, COLOURS_A_PALETTE);
        if let Some(own) = state.object_palettes.get_mut(index)
            && let Some(source) = colours.get(..count)
        {
            if let Some(dest) = own.meant.get_mut(first_in..first_in + count) {
                dest.copy_from_slice(source);
            }
            if let Some(dest) = own.shown.get_mut(first_in..first_in + count) {
                dest.copy_from_slice(source);
            }
        }
        return;
    }
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        first,
        colours,
        count,
        true,
    );
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        first,
        colours,
        count,
        false,
    );
}

/// `FieldColourMeant`: one colour as it is meant.
#[must_use]
pub fn field_colour_meant(screen_colours: &[u16; 256], number: u8) -> u16 {
    screen_colours
        .get(usize::from(number))
        .copied()
        .unwrap_or(0)
}

/// `FieldColourSet`: one colour as it is meant, or as it is shown.
pub fn field_colour_set(
    state: &mut FieldColoursState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    number: u8,
    colour: u16,
    meant: bool,
) {
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        number,
        &[colour],
        1,
        meant,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::PlaceColourMove;
    use crate::field::{FieldColoursState, FieldColoursTables, FieldObject};
    use crate::field::colour_parts::colour_lighten;
    use crate::field::{MovingColours, NO_OBJECT};

    #[test]
    fn palette_numbers_colours_and_loads_work() {
        let mut state = FieldColoursState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let figures = vec![[0x1111u16; 12]; 4];
        let place_colours = vec![[[1u16; 15]; 7]; 2];
        let window_colours = vec![[2u16; 8]; 8];
        let moves = vec![[PlaceColourMove::default(); 6]; 2];
        let tables = FieldColoursTables {
            figure_colours: &figures,
            place_colours: &place_colours,
            window_design_colours: &window_colours,
            moving_colours: &moves,
            moving_colour_pictures: &[],
            moving_colour_lists: &[],
        };
        let place = PlaceRecord {
            colours: 1,
            ..PlaceRecord::default()
        };
        map_load_colours(&mut screen, &place, &tables);
        assert_eq!(screen[16 + 1], 1);
        assert_eq!(screen[7 * 16 + 15], 1);
        map_load_window_colours(&mut state, &mut screen, &mut shown, 2, &tables);
        assert_eq!(screen[1], 2);
        assert_eq!(screen[9], 0x0C63);
        assert_eq!(shown[1], 2);

        state.object_count = 2;
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_LEADER,
            colours: 0,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            object_type: crate::field::OBJECT_PERSON,
            colours: 0,
            ..FieldObject::default()
        };
        object_take_palette(&mut state, &mut screen, &mut shown, &tables, 0);
        assert_eq!(state.field_objects[0].palette_number, 5);
        object_take_palette(&mut state, &mut screen, &mut shown, &tables, 1);
        assert_eq!(state.field_objects[1].palette_number, 0);
        assert_eq!(state.object_palettes[0].meant[1], 0x1111);
        object_release_palette(&mut state, 0);
        assert_eq!(state.field_objects[0].palette_number, NO_PALETTE_NUMBER);
        assert_eq!(state.side_numbers[0], 5);
        object_palettes_free(&mut state);
        assert_eq!(state.side_numbers, [NO_PALETTE_NUMBER; FIELD_OBJECTS]);

        state.object_count = 1;
        state.field_objects[0].palette_number = 2;
        state.object_palettes[0].meant[1] = 7;
        let moved = MovingColours {
            kind: COLOURS_LIGHTEN,
            first: 128 + 2 * 16 + 1,
            count: 1,
            level: 0,
            object: NO_OBJECT,
            ..MovingColours::default()
        };
        field_colours_set(
            &mut state,
            &mut screen,
            &mut shown,
            128 + 2 * 16 + 1,
            &[9],
            1,
            true,
        );
        assert_eq!(state.object_palettes[0].meant[1], 9);
        let mut work = |m: &[u16], s: &mut [u16], c: usize, mv: &MovingColours, _f: usize| {
            for n in 0..c {
                s[n] = colour_lighten(m[n], 7, mv.level);
            }
        };
        field_colours_change(&mut state, &mut screen, &mut shown, &moved, &mut work);
        assert_eq!(field_colour_meant(&screen, 128 + 2 * 16 + 1), 9);
        let mut turn = |colours: &mut [u16], count: usize, back: bool| {
            if back && count > 1 {
                colours[..count].rotate_right(1);
            }
        };
        field_colours_turn(&mut state, &mut screen, &mut shown, &moved, &mut turn, true);
        assert_eq!(field_colour_meant(&screen, 128 + 2 * 16 + 1), 0);
        assert_eq!(state.object_palettes[0].meant[2], 9);
    }
}
