//! `event_party.c`: event commands for who is in the party.

use crate::field::sprite_palettes::field_colours_set;
use crate::field::{
    event_byte, event_go_on, event_if, event_stop, party_object, EventNext, FieldColoursTables,
    FieldState, NO_OBJECT, OBJECT_APART, OBJECT_LEADER, OBJECT_SECOND, SPRITE_COLOURS,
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

fn set_type(state: &mut FieldState, object: u8, object_type: u8) {
    if let Some(of) = state.field_objects.get_mut(usize::from(object)) {
        of.object_type = object_type;
        of.out_of_play = false;
    }
}

fn copy_palette_meant(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    from: u8,
    to: u8,
) {
    const COLOURS: usize = 16;
    let source = SPRITE_COLOURS + usize::from(from) * COLOURS;
    let mut colours = [0u16; COLOURS];
    if let Some(src) = screen_colours.get(source..source + COLOURS) {
        colours.copy_from_slice(src);
    }
    let target = SPRITE_COLOURS + usize::from(to) * COLOURS;
    field_colours_set(
        state,
        screen_colours,
        shown_colours,
        target as u8,
        &colours,
        COLOURS,
        true,
    );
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
    _tables: &FieldColoursTables<'_>,
    host: &mut dyn FieldPartyHost,
    at: u16,
) -> EventNext {
    let leaving = event_byte(state, at.wrapping_add(1));
    let mut goes_on = false;
    let leader = state.field_party.members[0];
    let mut found = false;
    if leader != NO_OBJECT
        && let Some(object) = state.field_objects.get(usize::from(leader))
    {
        goes_on = object.kind >= leaving;
        found = object.kind == leaving;
    }
    if found {
        set_type(state, leader, OBJECT_APART);
        let second = state.field_party.members[1];
        let third = state.field_party.members[2];
        if second != NO_OBJECT {
            set_type(state, second, OBJECT_LEADER);
            if third != NO_OBJECT {
                set_type(state, third, OBJECT_SECOND);
            }
        }
        state.field_party.members[0] = second;
        state.field_party.members[1] = third;
        state.field_party.members[2] = NO_OBJECT;
        copy_palette_meant(state, screen_colours, shown_colours, 6, 5);
        copy_palette_meant(state, screen_colours, shown_colours, 7, 6);
    } else {
        let second = state.field_party.members[1];
        // The original sets found unconditionally here, so an empty second
        // place still moves the third up without changing its type.
        found = true;
        if second != NO_OBJECT
            && let Some(object) = state.field_objects.get(usize::from(second))
        {
            goes_on = object.kind >= leaving;
            found = object.kind == leaving;
            if found {
                set_type(state, second, OBJECT_APART);
                let third = state.field_party.members[2];
                if third != NO_OBJECT {
                    set_type(state, third, OBJECT_SECOND);
                }
            }
        }
        if found {
            state.field_party.members[1] = state.field_party.members[2];
            state.field_party.members[2] = NO_OBJECT;
            copy_palette_meant(state, screen_colours, shown_colours, 7, 6);
        } else {
            let third = state.field_party.members[2];
            if third != NO_OBJECT
                && let Some(object) = state.field_objects.get(usize::from(third))
            {
                goes_on = object.kind >= leaving;
                if object.kind == leaving {
                    set_type(state, third, OBJECT_APART);
                    state.field_party.members[2] = NO_OBJECT;
                }
            }
        }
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



#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldState;
    use crate::field::FieldColoursTables;
    use crate::field::{FieldObject, OBJECT_PERSON, OBJECT_THIRD};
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
        assert_eq!(state.field_objects[1].object_type, OBJECT_LEADER);
        assert_eq!(state.field_party.members[0], 1);
        assert_eq!(host.taken, vec![0]);
    }

    #[test]
    fn leave_party_moves_meant_palettes_and_keeps_the_original_second_empty_bug() {
        let figures = vec![[0u16; 12]; 1];
        let places = vec![[[0u16; 15]; 7]; 1];
        let window = vec![[0u16; 8]; 8];
        let moves = vec![[crate::data::tables::field::PlaceColourMove::default(); 6]; 1];
        let table = tables(&figures, &places, &window, &moves);
        let mut state = FieldState {
            object_count: 3,
            ..FieldState::default()
        };
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut host = host();
        state.field_party.members = [0, 1, 2];
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_LEADER,
            kind: 0,
            palette_number: 5,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            object_type: OBJECT_SECOND,
            kind: 1,
            palette_number: 6,
            ..FieldObject::default()
        };
        state.field_objects[2] = FieldObject {
            object_type: OBJECT_THIRD,
            kind: 2,
            palette_number: 7,
            ..FieldObject::default()
        };
        let mut old6 = [0u16; 16];
        let mut old7 = [0u16; 16];
        for n in 0..16 {
            screen[SPRITE_COLOURS + 5 * 16 + n] = 0x500 + n as u16;
            old6[n] = 0x600 + n as u16;
            old7[n] = 0x700 + n as u16;
            screen[SPRITE_COLOURS + 6 * 16 + n] = old6[n];
            screen[SPRITE_COLOURS + 7 * 16 + n] = old7[n];
            state.object_palettes[2].meant[n] = 0x777;
        }
        state.script_data[1] = 0;
        let _ = event_leave_party(
            &mut state,
            &mut game,
            &mut text,
            &mut screen,
            &mut shown,
            &table,
            &mut host,
            0,
        );
        assert_eq!(state.field_objects[0].object_type, OBJECT_APART);
        assert_eq!(state.field_objects[1].object_type, OBJECT_LEADER);
        assert_eq!(state.field_objects[2].object_type, OBJECT_SECOND);
        assert_eq!(state.field_party.members, [1, 2, NO_OBJECT]);
        assert_eq!(state.field_objects[0].palette_number, 5);
        assert_eq!(state.field_objects[1].palette_number, 6);
        assert_eq!(state.field_objects[2].palette_number, 7);
        assert_eq!(&screen[SPRITE_COLOURS + 5 * 16..SPRITE_COLOURS + 6 * 16], &old6);
        assert_eq!(&screen[SPRITE_COLOURS + 6 * 16..SPRITE_COLOURS + 7 * 16], &old7);
        assert_eq!(state.object_palettes[0].meant, old6);
        assert_eq!(state.object_palettes[1].meant, old7);
        assert_eq!(state.object_palettes[2].meant, [0x777; 16]);

        // Empty second place: third moves up without its type changing and
        // even a leaving character there is not marked apart.
        let mut state = FieldState {
            object_count: 3,
            ..FieldState::default()
        };
        state.field_party.members = [NO_OBJECT, NO_OBJECT, 2];
        state.field_objects[2] = FieldObject {
            object_type: OBJECT_THIRD,
            kind: 2,
            palette_number: 7,
            ..FieldObject::default()
        };
        state.script_data[1] = 2;
        let mut host2 = self::host();
        let _ = event_leave_party(
            &mut state,
            &mut game,
            &mut text,
            &mut screen,
            &mut shown,
            &table,
            &mut host2,
            0,
        );
        assert_eq!(state.field_party.members, [NO_OBJECT, 2, NO_OBJECT]);
        assert_eq!(state.field_objects[2].object_type, OBJECT_THIRD);
        assert_eq!(host2.taken, vec![2]);
        let _ = OBJECT_PERSON;
    }
}
