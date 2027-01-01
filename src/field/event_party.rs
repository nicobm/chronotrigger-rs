//! `event_party.c`: event commands for who is in the party.

use crate::field::sprite_palettes::{
    field_colours_set, object_take_palette,
};
use crate::field::{
    event_byte, event_go_on, event_if, event_stop, party_object, EventNext, FieldColoursTables,
    FieldState, MovingColours, ObjectPalette, FieldObject, NO_COLOUR_EFFECT, NO_OBJECT,
    NO_PALETTE_NUMBER, OBJECT_APART, OBJECT_LEADER, OBJECT_PERSON, OBJECT_SECOND, OBJECT_THIRD,
    SPRITE_COLOURS,
};
use crate::menu::field_jobs::{
    menu_is_in_party, menu_is_with_us,
};
use crate::menu::text_codes::MenuTextState;
use crate::system::game::{Game, CHARACTERS, NOBODY};
use crate::system::game::PARTY;

/// What the party event commands ask of the menu jobs and event runner.
pub trait FieldPartyHost {
    fn event_begin_function(
        &mut self,
        state: &mut FieldState,
        object: u8,
        level: u8,
        at: u16,
    );
    fn party_trail_restart(&mut self, state: &mut FieldState);
    fn menu_join(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    );
    fn menu_go_away(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    );
    fn menu_put_in_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    );
    fn menu_take_from_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        character: u8,
        screen_colours: &mut [u16; 256],
    );
    fn menu_equip_for_field(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        item: u8,
        character: u8,
        screen_colours: &mut [u16; 256],
    );
}

/// `EventIfAvailable`: goes on if a character is with the party.
#[must_use]
pub fn event_if_available(state: &FieldState, game: &Game, at: u16) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    event_if(
        state,
        menu_is_with_us(game, character),
        at.wrapping_add(2),
    )
}

/// `EventMakeAvailable`: a character comes to the party.
pub fn event_make_available(
    state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    host.menu_join(game, text, character, screen_colours);
    event_stop(at.wrapping_add(2))
}

/// `EventMakeUnavailable`: a character leaves the party.
pub fn event_make_unavailable(
    state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    host.menu_go_away(game, text, character, screen_colours);
    event_stop(at.wrapping_add(2))
}

/// `EventIfInParty`: goes on if a character is one of the active three.
#[must_use]
pub fn event_if_in_party(state: &FieldState, game: &Game, at: u16) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    event_if(state, menu_is_in_party(game, character), at.wrapping_add(2))
}

/// `EventJoinParty`: a character becomes active.
pub fn event_join_party(
    state: &mut FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    let object = if usize::from(character) < CHARACTERS {
        state
            .field_party
            .characters
            .get(usize::from(character))
            .copied()
            .unwrap_or(NO_OBJECT)
    } else {
        NO_OBJECT
    };
    host.menu_put_in_party(game, text, character, screen_colours);
    state.field_party.placed = 1;
    if object != NO_OBJECT {
        let place = if state.field_party.members[1] == NO_OBJECT {
            1
        } else {
            2
        };
        state.field_party.members[place] = object;
    }
    event_stop(at.wrapping_add(2))
}

fn change_number(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    object_index: usize,
) {
    let Some(own) = state.object_palettes.get(object_index).copied() else {
        return;
    };
    if state.palette_numbers_stay
        || state
            .field_objects
            .get(object_index)
            .is_none_or(|object| object.palette_number == NO_PALETTE_NUMBER)
    {
        return;
    }
    object_take_palette(state, screen_colours, shown_colours, tables, object_index);
    if let Some(slot) = state.object_palettes.get_mut(object_index) {
        *slot = own;
    }
    let Some(number) = state
        .field_objects
        .get(object_index)
        .map(|object| object.palette_number)
        .filter(|&number| number != NO_PALETTE_NUMBER)
    else {
        return;
    };
    let first = SPRITE_COLOURS + usize::from(number) * 16;
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        first as u8,
        &own.meant,
        16,
        true,
    );
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        first as u8,
        &own.shown,
        16,
        false,
    );
    let effect = state
        .field_objects
        .get(object_index)
        .map_or(NO_COLOUR_EFFECT, |object| object.colour_effect);
    if effect != NO_COLOUR_EFFECT
        && let Some(move_) = state.moving_colours.get_mut(usize::try_from(effect).unwrap_or(0))
    {
        move_.first = (first + usize::from(move_.first % 16)) as u8;
    }
}

fn change_type(
    state: &mut FieldState,
    object: usize,
    object_type: u8,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    if let Some(object) = state.field_objects.get_mut(object) {
        object.object_type = object_type;
        object.out_of_play = false;
    }
    change_number(state, screen_colours, shown_colours, tables, object);
}

fn move_up(
    state: &mut FieldState,
    mut place: usize,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) {
    const TYPES: [u8; PARTY] = [OBJECT_LEADER, OBJECT_SECOND, OBJECT_THIRD];
    while place < PARTY - 1 {
        if let Some(next) = state.field_party.members.get(place + 1).copied() {
            state.field_party.members[place] = next;
        }
        state.field_party.members[place + 1] = NO_OBJECT;
        if let Some(object) = party_object(state, place) {
            change_type(
                state,
                object,
                TYPES[place],
                screen_colours,
                shown_colours,
                tables,
            );
        }
        place += 1;
    }
}

fn place_of(state: &FieldState, character: u8) -> (usize, bool) {
    let mut goes_on = false;
    for place in 0..PARTY {
        let Some(object) = party_object(state, place) else {
            continue;
        };
        let Some(member) = state.field_objects.get(object) else {
            continue;
        };
        goes_on = member.kind >= character;
        if member.kind == character {
            return (place, goes_on);
        }
    }
    (PARTY, goes_on)
}

fn party_done(next: u16, goes_on: bool) -> EventNext {
    if goes_on {
        event_go_on(next)
    } else {
        event_stop(next)
    }
}

/// `EventLeaveParty`: a character is active no more, and those behind move up.
#[allow(clippy::too_many_arguments)]
pub fn event_leave_party(
    state: &mut FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let leaving = event_byte(state, at.wrapping_add(1));
    let (place, goes_on) = place_of(state, leaving);
    if place < PARTY {
        let object = party_object(state, place);
        state.field_party.members[place] = NO_OBJECT;
        if let Some(object) = object {
            change_type(
                state,
                object,
                OBJECT_APART,
                screen_colours,
                shown_colours,
                tables,
            );
        }
        move_up(state, place, screen_colours, shown_colours, tables);
    } else if state.field_party.members[1] == NO_OBJECT {
        move_up(state, 1, screen_colours, shown_colours, tables);
    }
    host.menu_take_from_party(game, text, leaving, screen_colours);
    party_done(at.wrapping_add(2), goes_on)
}

/// `EventDropFromParty`: a character is taken out of the party, nobody moves up.
pub fn event_drop_from_party(
    state: &mut FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let leaving = event_byte(state, at.wrapping_add(1));
    let (place, goes_on) = place_of(state, leaving);
    if place < PARTY {
        if let Some(object) = party_object(state, place)
            && let Some(object) = state.field_objects.get_mut(object)
        {
            object.object_type = OBJECT_APART;
        }
        state.field_party.members[place] = NO_OBJECT;
        if let Some(slot) = game.march.get_mut(place) {
            *slot = NOBODY;
        }
    }
    let _ = (text, host);
    party_done(at.wrapping_add(2), goes_on)
}

/// `EventEquip`: gives a character a piece of equipment to wear.
pub fn event_equip(
    state: &FieldState,
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let item = event_byte(state, at.wrapping_add(2));
    let character = event_byte(state, at.wrapping_add(1));
    host.menu_equip_for_field(game, text, item, character, screen_colours);
    event_stop(at.wrapping_add(3))
}

const _: () = {
    let _ = (MovingColours::default, ObjectPalette::default, FieldObject::default, OBJECT_PERSON);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;
    use crate::field::FieldColoursTables;
    use crate::system::game::Game;

    struct Host {
        joined: Vec<u8>,
        away: Vec<u8>,
        put: Vec<u8>,
        taken: Vec<u8>,
        equipped: Vec<(u8, u8)>,
        begun: usize,
        restarts: usize,
    }
    impl FieldPartyHost for Host {
        fn event_begin_function(&mut self, _s: &mut FieldState, _o: u8, _l: u8, _at: u16) {
            self.begun += 1;
        }
        fn party_trail_restart(&mut self, _s: &mut FieldState) {
            self.restarts += 1;
        }
        fn menu_join(
            &mut self,
            _g: &mut Game,
            _t: &mut MenuTextState,
            c: u8,
            _screen: &mut [u16; 256],
        ) {
            self.joined.push(c);
        }
        fn menu_go_away(
            &mut self,
            _g: &mut Game,
            _t: &mut MenuTextState,
            c: u8,
            _screen: &mut [u16; 256],
        ) {
            self.away.push(c);
        }
        fn menu_put_in_party(
            &mut self,
            _g: &mut Game,
            _t: &mut MenuTextState,
            c: u8,
            _screen: &mut [u16; 256],
        ) {
            self.put.push(c);
        }
        fn menu_take_from_party(
            &mut self,
            _g: &mut Game,
            _t: &mut MenuTextState,
            c: u8,
            _screen: &mut [u16; 256],
        ) {
            self.taken.push(c);
        }
        fn menu_equip_for_field(
            &mut self,
            _g: &mut Game,
            _t: &mut MenuTextState,
            i: u8,
            c: u8,
            _screen: &mut [u16; 256],
        ) {
            self.equipped.push((i, c));
        }
    }

    fn host() -> Host {
        Host {
            joined: Vec::new(),
            away: Vec::new(),
            put: Vec::new(),
            taken: Vec::new(),
            equipped: Vec::new(),
            begun: 0,
            restarts: 0,
        }
    }

    fn tables<'a>(figures: &'a [[u16; 12]], places: &'a [[[u16; 15]; 7]], window: &'a [[u16; 8]], moves: &'a [[crate::data::tables::field::PlaceColourMove; 6]]) -> FieldColoursTables<'a> {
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
    fn party_commands_join_leave_drop_equip_and_checks_work() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let mut screen = [0u16; 256];
        let mut host = host();
        state.field_party.members = [0, 1, NO_OBJECT];
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_LEADER,
            kind: 0,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            object_type: OBJECT_SECOND,
            kind: 1,
            ..FieldObject::default()
        };
        state.script_data[1] = 0;
        assert!(event_if_available(&state, &game, 0).more);
        state.script_data[1] = 1;
        assert!(event_if_in_party(&state, &game, 0).more);
        let _ = event_make_available(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        let _ = event_make_unavailable(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(host.joined, vec![1]);
        assert_eq!(host.away, vec![1]);
        state.script_data[1] = 2;
        let _ = event_join_party(&mut state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(host.put, vec![2]);
        assert_eq!(state.field_party.placed, 1);
        state.field_party.characters[2] = 5;
        let _ = event_join_party(&mut state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(state.field_party.members[2], 5);
        state.script_data[1] = 1;
        let _ = event_drop_from_party(&mut state, &mut game, &mut text, &mut host, 0);
        assert_eq!(state.field_objects[1].object_type, OBJECT_APART);
        assert_eq!(game.march[1], NOBODY);
        let _ = event_equip(&state, &mut game, &mut text, &mut screen, &mut host, 0);
        assert_eq!(host.equipped[0], (0, 1));

        let figures = vec![[0u16; 12]; 1];
        let places = vec![[[0u16; 15]; 7]; 1];
        let window = vec![[0u16; 8]; 8];
        let moves = vec![[crate::data::tables::field::PlaceColourMove::default(); 6]; 1];
        let table = tables(&figures, &places, &window, &moves);
        let mut shown = [0u16; 256];
        state.field_objects[0].palette_number = 5;
        state.field_objects[0].object_type = OBJECT_LEADER;
        state.field_objects[1].palette_number = 6;
        state.field_objects[1].object_type = OBJECT_SECOND;
        state.field_party.members = [0, 1, NO_OBJECT];
        state.script_data[1] = 0;
        let next = event_leave_party(
            &mut state,
            &mut game,
            &mut text,
            &mut screen,
            &mut shown,
            &table,
            &mut host,
            0,
        );
        assert_eq!(next.at, 2);
        assert_eq!(state.field_objects[0].object_type, OBJECT_APART);
        assert_eq!(state.field_party.members[0], 1);
        assert_eq!(host.taken, vec![0]);
    }
}
