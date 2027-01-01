//! `event_characters.c`: event commands that say who an object is: one of
//! the party's seven, a person or a thing, or an enemy.

use crate::data::tables::field::{FigureLook, FieldFiguresTables, CHARACTER_LOOKS};
use crate::field::{
    event_byte, event_go_on, object_to_tile, party_object, EventNext, FieldState, FACINGS,
    FACE_DOWN, LOOK_HUGE, NO_OBJECT, OBJECT_APART, OBJECT_ENEMY, OBJECT_ENEMY_STAYS, OBJECT_LEADER,
    OBJECT_PERSON, OBJECT_SECOND, OBJECT_THIRD,
};
use crate::system::game::{CharacterNumber, Game, PARTY};

const IN_FRONT: u8 = 2;
const HALF_LEFT: u8 = 0x04;
const HALF_UP: u8 = 0x08;
const STAYS: u8 = 0x80;
const BATTLE_PLACES: i32 = 8;

/// What the character commands ask of the colours and poses.
pub trait FieldCharacterHost {
    fn object_load_colours(
        &mut self,
        state: &mut FieldState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        object: usize,
    );
    fn object_pose_make(&mut self, state: &mut FieldState, object: usize);
}

fn make_object(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    host: &mut dyn FieldCharacterHost,
    object_type: u8,
    kind: u8,
    look: FigureLook,
) {
    let current = usize::from(state.current_object);
    if let Some(object) = state.field_objects.get_mut(current) {
        object.object_type = object_type;
        object.out_of_play = false;
        object.kind = kind;
        object.look = look;
        object.colours = u16::from(look.colours);
        object.upper_priority = IN_FRONT;
        object.lower_priority = IN_FRONT;
        object.animation = 0;
        object.animation_step = 0;
        object.facing = FACE_DOWN;
        object.solid = true;
    }
    host.object_load_colours(state, screen_colours, shown_colours, current);
}

fn put_at_entrance(state: &mut FieldState, game: &Game) {
    let current = usize::from(state.current_object);
    let facing = game.arrival.facing;
    let in_x = if facing & HALF_LEFT != 0 { 0 } else { 0x80 };
    let in_y = if facing & HALF_UP != 0 { 0x7F } else { 0xFF };
    if let Some(object) = state.field_objects.get_mut(current) {
        object_to_tile(object, game.arrival.x, game.arrival.y, in_x, in_y);
        object.facing = facing % FACINGS as u8;
    }
}

fn put_behind_leader(state: &mut FieldState, game: &Game) {
    let current = usize::from(state.current_object);
    let leader = party_object(state, 0).and_then(|index| {
        state
            .field_objects
            .get(index)
            .map(|leader| (leader.x, leader.y, leader.facing))
    });
    if state.field_party.placed != 0 {
        state.field_party.placed = 2;
        if let Some(object) = state.field_objects.get_mut(current) {
            object.pose_ticks = 0;
        }
    }
    for member in 0..PARTY {
        if let Some(place) = state.field_party.trail_places.get_mut(member) {
            *place = 0;
        }
    }
    let Some((x, y, facing)) = leader else {
        put_at_entrance(state, game);
        return;
    };
    if let Some(object) = state.field_objects.get_mut(current) {
        object.x = x;
        object.y = y;
        object.step_x = 0;
        object.step_y = 0;
        object.facing = facing;
    }
}

fn place_character(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    character: u8,
) {
    let current = state.current_object;
    if usize::from(character) < CHARACTER_LOOKS {
        state.field_party.characters[usize::from(character)] = current;
        for member in 0..PARTY {
            if game.march.get(member).copied().unwrap_or(NO_OBJECT) != character {
                continue;
            }
            let look = figures
                .character_looks
                .get(usize::from(character))
                .copied()
                .unwrap_or_default();
            let object_type = match member {
                0 => OBJECT_LEADER,
                1 => OBJECT_SECOND,
                _ => OBJECT_THIRD,
            };
            make_object(state, screen_colours, shown_colours, host, object_type, character, look);
            if let Some(object) = state.field_objects.get_mut(usize::from(current)) {
                object.keeps_off_closed = false;
                object.stops_for_objects = false;
                object.drawing_state = 1;
                object.script_delay = 1;
            }
            if let Some(slot) = state.field_party.members.get_mut(member) {
                *slot = current;
            }
            if member == 0 {
                put_at_entrance(state, game);
            } else {
                put_behind_leader(state, game);
            }
            return;
        }
    }
    if let Some(object) = state.field_objects.get_mut(usize::from(current)) {
        object.out_of_play = true;
        object.kind = character;
    }
}

#[allow(clippy::too_many_arguments)]
fn load_named_character(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    character: CharacterNumber,
    at: u16,
) -> EventNext {
    place_character(state, screen_colours, shown_colours, game, figures, host, character as u8);
    event_go_on(at.wrapping_add(1))
}

/// `EventLoadCharacter0`: event command $57 (Crono).
pub fn event_load_character0(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Crono, at)
}

/// `EventLoadCharacter1`: event command $5C (Marle).
pub fn event_load_character1(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Marle, at)
}

/// `EventLoadCharacter2`: event command $62 (Lucca).
pub fn event_load_character2(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Lucca, at)
}

/// `EventLoadCharacter3`: event command $6A (Robo).
pub fn event_load_character3(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Robo, at)
}

/// `EventLoadCharacter4`: event command $68 (Frog).
pub fn event_load_character4(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Frog, at)
}

/// `EventLoadCharacter5`: event command $6C (Ayla).
pub fn event_load_character5(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Ayla, at)
}

/// `EventLoadCharacter6`: event command $6D (Magus).
pub fn event_load_character6(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    load_named_character(state, screen_colours, shown_colours, game, figures, host, CharacterNumber::Magus, at)
}

/// `EventLoadCharacter`: event command $80.
pub fn event_load_character(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    game: &Game,
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    place_character(state, screen_colours, shown_colours, game, figures, host, character);
    event_go_on(at.wrapping_add(2))
}

/// `EventLoadCharacterApart`: event command $81.
pub fn event_load_character_apart(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    let character = event_byte(state, at.wrapping_add(1));
    if usize::from(character) < CHARACTER_LOOKS
        && let Some(look) = figures.character_looks.get(usize::from(character))
    {
        make_object(state, screen_colours, shown_colours, host, OBJECT_APART, character, *look);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventLoadPerson`: event command $82.
pub fn event_load_person(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    let person = event_byte(state, at.wrapping_add(1));
    if let Some(look) = figures.person_looks.get(usize::from(person)) {
        make_object(state, screen_colours, shown_colours, host, OBJECT_PERSON, person, *look);
    }
    event_go_on(at.wrapping_add(2))
}

/// `EventLoadEnemy`: event command $83.
pub fn event_load_enemy(
    state: &mut FieldState,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    figures: &FieldFiguresTables<'_>,
    host: &mut dyn FieldCharacterHost,
    at: u16,
) -> EventNext {
    let enemy = event_byte(state, at.wrapping_add(1));
    let what = event_byte(state, at.wrapping_add(2));
    let place = i32::from(what & (STAYS - 1)) - PARTY as i32;
    if let Some(look) = figures.enemy_looks.get(usize::from(enemy)) {
        let object_type = if what & STAYS != 0 {
            OBJECT_ENEMY_STAYS
        } else {
            OBJECT_ENEMY
        };
        make_object(state, screen_colours, shown_colours, host, object_type, enemy, *look);
        let current = usize::from(state.current_object);
        if let Some(object) = state.field_objects.get_mut(current) {
            object.battle_place = if (0..BATTLE_PLACES).contains(&place) {
                place as u8
            } else {
                NO_OBJECT
            };
            if look.size == LOOK_HUGE {
                state.field_party.large_object = state.current_object;
                host.object_pose_make(state, current);
            }
        }
    }
    event_go_on(at.wrapping_add(3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{FigureAnimations, FigureLook, FieldFiguresTables};
    use crate::field::{FieldObject, FieldState, FACE_DOWN, OBJECT_APART, OBJECT_ENEMY, OBJECT_ENEMY_STAYS, OBJECT_LEADER, OBJECT_PERSON, OBJECT_SECOND, LOOK_SMALL};
    use crate::system::game::Game;

    struct Host {
        loaded: Vec<usize>,
        posed: Vec<usize>,
    }
    impl FieldCharacterHost for Host {
        fn object_load_colours(
            &mut self,
            _state: &mut FieldState,
            _screen: &mut [u16; 256],
            _shown: &mut [u16; 256],
            object: usize,
        ) {
            self.loaded.push(object);
        }
        fn object_pose_make(&mut self, _state: &mut FieldState, object: usize) {
            self.posed.push(object);
        }
    }

    fn tables() -> FieldFiguresTables<'static> {
        FieldFiguresTables {
            figure_tiles: BlockSet::from_parts(vec![0], &[]),
            figure_poses: BlockSet::from_parts(vec![0], &[]),
            figure_animations: vec![FigureAnimations::default()],
            figure_animation_poses: vec![],
            figure_animation_times: vec![],
            figure_colours: vec![[0; 12]],
            character_looks: vec![
                FigureLook { figure: 1, colours: 1, ..FigureLook::default() },
                FigureLook { figure: 2, colours: 2, ..FigureLook::default() },
                FigureLook { figure: 3, colours: 3, ..FigureLook::default() },
                FigureLook::default(),
                FigureLook::default(),
                FigureLook::default(),
                FigureLook { figure: 7, colours: 7, ..FigureLook::default() },
            ],
            person_looks: vec![FigureLook { figure: 9, colours: 8, ..FigureLook::default() }],
            enemy_looks: vec![
                FigureLook { figure: 10, colours: 9, size: LOOK_SMALL, ..FigureLook::default() },
                FigureLook { figure: 11, colours: 10, size: LOOK_HUGE, ..FigureLook::default() },
            ],
            enemy_bodies: vec![],
        }
    }

    #[test]
    fn character_commands_place_party_person_and_enemy_objects() {
        let mut state = FieldState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut game = Game::default();
        let figures = tables();
        let mut host = Host {
            loaded: Vec::new(),
            posed: Vec::new(),
        };
        game.march[0] = CharacterNumber::Crono as u8;
        game.march[1] = CharacterNumber::Marle as u8;
        game.arrival.x = 2;
        game.arrival.y = 3;
        game.arrival.facing = 0x80 | 0x04 | 0x08 | 1;
        state.current_object = 0;
        let next = event_load_character0(&mut state, &mut screen, &mut shown, &game, &figures, &mut host, 0);
        assert_eq!(next.at, 1);
        assert_eq!(state.field_objects[0].object_type, OBJECT_LEADER);
        assert_eq!(state.field_objects[0].kind, 0);
        assert_eq!(state.field_objects[0].look.figure, 1);
        assert_eq!(state.field_objects[0].colours, 1);
        assert_eq!(state.field_objects[0].upper_priority, 2);
        assert_eq!(state.field_objects[0].lower_priority, 2);
        assert_eq!(state.field_objects[0].facing, FACE_DOWN);
        assert!(state.field_objects[0].solid);
        assert_eq!(state.field_objects[0].drawing_state, 1);
        assert_eq!(state.field_objects[0].script_delay, 1);
        assert_eq!(state.field_party.members[0], 0);
        assert_eq!(state.field_objects[0].x, 0x0200);
        assert_eq!(state.field_objects[0].y, 0x037F);
        assert_eq!(state.field_objects[0].facing, FACE_DOWN);
        assert_eq!(host.loaded, vec![0]);
        state.field_party.placed = 1;
        state.current_object = 1;
        state.field_objects[1].pose_ticks = 5;
        let next = event_load_character1(&mut state, &mut screen, &mut shown, &game, &figures, &mut host, 0);
        assert_eq!(next.at, 1);
        assert_eq!(state.field_objects[1].object_type, OBJECT_SECOND);
        assert_eq!(state.field_objects[1].kind, 1);
        assert_eq!(state.field_party.members[1], 1);
        assert_eq!(state.field_party.placed, 2);
        assert_eq!(state.field_objects[1].pose_ticks, 0);
        assert_eq!(state.field_objects[1].x, state.field_objects[0].x);
        assert_eq!(state.field_objects[1].y, state.field_objects[0].y);
        assert_eq!(state.field_objects[1].facing, FACE_DOWN);
        assert!(state.field_party.trail_places.iter().all(|&place| place == 0));
        state.current_object = 2;
        let next = event_load_character2(&mut state, &mut screen, &mut shown, &game, &figures, &mut host, 0);
        assert_eq!(next.at, 1);
        assert!(state.field_objects[2].out_of_play);
        assert_eq!(state.field_objects[2].kind, 2);
        state.current_object = 3;
        state.script_data[1] = 6;
        let next = event_load_character_apart(&mut state, &mut screen, &mut shown, &figures, &mut host, 0);
        assert_eq!(next.at, 2);
        assert_eq!(state.field_objects[3].object_type, OBJECT_APART);
        assert_eq!(state.field_objects[3].kind, 6);
        assert_eq!(state.field_objects[3].look.figure, 7);
        state.script_data[11] = 0;
        let next = event_load_person(&mut state, &mut screen, &mut shown, &figures, &mut host, 10);
        assert_eq!(next.at, 12);
        assert_eq!(state.field_objects[3].object_type, OBJECT_PERSON);
        assert_eq!(state.field_objects[3].look.figure, 9);
        state.script_data[21] = 0;
        state.script_data[22] = 5;
        let next = event_load_enemy(&mut state, &mut screen, &mut shown, &figures, &mut host, 20);
        assert_eq!(next.at, 23);
        assert_eq!(state.field_objects[3].object_type, OBJECT_ENEMY);
        assert_eq!(state.field_objects[3].battle_place, 2);
        assert_eq!(state.field_objects[3].look.figure, 10);
        state.script_data[31] = 1;
        state.script_data[32] = 0x80;
        let next = event_load_enemy(&mut state, &mut screen, &mut shown, &figures, &mut host, 30);
        assert_eq!(next.at, 33);
        assert_eq!(state.field_objects[3].object_type, OBJECT_ENEMY_STAYS);
        assert_eq!(state.field_objects[3].battle_place, NO_OBJECT);
        assert_eq!(state.field_party.large_object, 3);
        assert_eq!(host.posed, vec![3]);
        let _ = FieldObject::default;
    }
}
