//! `field_jobs.c`: the small jobs the field has done by the menus' program:
//! who is in the party, healing, equipment, the bag. Each is a routine that
//! the field calls by its name.

use crate::data::tables::items::{
    ACCESSORY_HALF_MORE_LIFE, ACCESSORY_QUARTER_MORE_LIFE,
};
use crate::menu::bag_items::{
    menu_bag_find, menu_item_class, menu_put_on, nothing_worn, worn_item_mut, ItemClass,
    NOT_IN_BAG, WORN_PLACES,
};
use crate::menu::memory_setup::{
    menu_clear_event_memory, menu_new_game_memory,
};
use crate::menu::text_codes::MenuTextState;
use crate::system::game::story_byte;
use crate::system::game::{
    member_there, Character, Game, CHARACTERS, MARCHERS, NAME_LETTERS, NAMES, NOBODY,
};
use crate::system::types::LanguageState;

const AYLA: u8 = 5;
const PARTY: usize = 3;
const SAVED_GAMES: u8 = 2;

/// What the field jobs ask of the save and party modules.
pub trait FieldJobsHost {
    fn menu_save_check(&mut self, text: &mut MenuTextState, place: u8) -> u8;
    fn saved_common_write(&mut self, text: &MenuTextState);
    fn menu_update_party(
        &mut self,
        game: &mut Game,
        text: &mut MenuTextState,
        screen_colours: &mut [u16; 256],
    );
}

fn menu_find_in_order(game: &Game, character: u8, places: usize) -> usize {
    let mut place = 0;
    while place < places
        && game.march.get(place).copied().unwrap_or(NOBODY) != character
    {
        place += 1;
    }
    place
}

/// `MenuIsInParty`: tells whether a character is one of the active three.
pub fn menu_is_in_party(game: &Game, character: u8) -> bool {
    menu_find_in_order(game, character, PARTY) < PARTY
}

/// `MenuIsWithUs`: tells whether a character is with the party, active or
/// waiting.
pub fn menu_is_with_us(game: &Game, character: u8) -> bool {
    menu_find_in_order(game, character, MARCHERS) < MARCHERS
}

fn menu_take_place(game: &mut Game, character: u8, place: usize) {
    const FIRST_BIT: u8 = 0x80;
    game.joined |= FIRST_BIT >> character;
    if let Some(slot) = game.march.get_mut(place) {
        *slot = character;
    }
}

fn leave_place(game: &mut Game, character: u8) {
    let place = menu_find_in_order(game, character, MARCHERS);
    if place < MARCHERS
        && let Some(slot) = game.march.get_mut(place)
    {
        *slot |= NOBODY;
    }
}

fn put_with_waiting(game: &mut Game, mut character: u8) {
    let mut place = PARTY;
    while place < MARCHERS && character & NOBODY == 0 {
        let before = game.march.get(place).copied().unwrap_or(NOBODY);
        if let Some(slot) = game.march.get_mut(place) {
            *slot = character;
        }
        character = before;
        place += 1;
    }
}

/// `MenuPutInParty`: puts a character among the active three.
pub fn menu_put_in_party(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    leave_place(game, character);
    let mut place = 0;
    while place < PARTY && member_there(game, place) {
        place += 1;
    }
    if place < PARTY {
        menu_take_place(game, character, place);
    } else {
        let replaced = game.march[PARTY - 1];
        game.march[PARTY - 1] = character;
        put_with_waiting(game, replaced);
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuTakeFromParty`: takes a character out of the active three, to those
/// who wait. Those behind him move up.
pub fn menu_take_from_party(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    let place = menu_find_in_order(game, character, PARTY);
    if place < PARTY {
        for at in place..PARTY - 1 {
            if let Some(next) = game.march.get(at + 1).copied() {
                game.march[at] = next;
            }
        }
        game.march[PARTY - 1] |= NOBODY;
        put_with_waiting(game, character);
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuPutWithWaiting`: puts a character before all who wait.
pub fn menu_put_with_waiting(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    put_with_waiting(game, character);
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuJoin`: lets a character join, on the first free place among those who
/// wait.
pub fn menu_join(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    if !menu_is_with_us(game, character) {
        let mut place = PARTY;
        while place < MARCHERS && member_there(game, place) {
            place += 1;
        }
        if place < MARCHERS {
            menu_take_place(game, character, place);
        }
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuGoAway`: has a character go away.
pub fn menu_go_away(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    leave_place(game, character);
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuFillHitPointsOne`: fills one character's hit points: his own most,
/// with a half or a quarter more by his accessory, and never above 999.
pub fn menu_fill_hit_points_one(of: &mut Character) {
    const MOST: u32 = 999;
    let mut points = u32::from(of.hp_most);
    if of.accessory == ACCESSORY_HALF_MORE_LIFE {
        points += u32::from(of.hp_most) / 2;
    } else if of.accessory == ACCESSORY_QUARTER_MORE_LIFE {
        points += u32::from(of.hp_most) / 4;
    }
    of.hp = points.min(MOST) as u16;
}

/// `MenuFillHitPoints`: fills everybody's hit points.
pub fn menu_fill_hit_points(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldJobsHost,
) {
    for character in &mut game.characters {
        menu_fill_hit_points_one(character);
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuFillMagicPoints`: fills everybody's magic points.
pub fn menu_fill_magic_points(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    host: &mut dyn FieldJobsHost,
) {
    for character in &mut game.characters {
        character.mp = character.mp_most;
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuSetSavedMark`: notes beside the saved games that a game was finished.
pub fn menu_set_saved_mark(text: &mut MenuTextState, host: &mut dyn FieldJobsHost) {
    text.saved_new_game_plus = true;
    host.saved_common_write(text);
}

/// `MenuLookForSavedGames`: finds out at the start whether there is a saved
/// game, and makes the game's memory ready for the choice, or for a new game
/// when there is none.
#[allow(clippy::too_many_arguments)]
pub fn menu_look_for_saved_games(
    game: &mut Game,
    text: &mut MenuTextState,
    language: &mut LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    start_characters: &[Character],
    menu_first_techniques: &[u8],
    host: &mut dyn FieldJobsHost,
) {
    let mut any = false;
    for place in 0..crate::system::game::SAVED_PLACES {
        any = host.menu_save_check(text, place as u8) == 0 || any;
    }
    text.last_saved_place = text.saved_last_place;
    if any {
        menu_clear_event_memory(game);
    } else {
        menu_new_game_memory(
            game,
            language,
            first_names,
            start_characters,
            menu_first_techniques,
        );
    }
    game.story[story_byte::GAME] = if any { SAVED_GAMES } else { 0 };
}

/// `MenuEquipForField`: puts an item on a character and what he wore there
/// into the bag; or, for item 0, takes everything off him, which is lost.
pub fn menu_equip_for_field(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    item: u8,
    character: u8,
    host: &mut dyn FieldJobsHost,
) {
    let who_index = usize::from(character);
    if who_index >= CHARACTERS {
        return;
    }
    if item == 0 {
        let first = if character == AYLA {
            ItemClass::Armour
        } else {
            ItemClass::Weapon
        } as u8;
        for class_index in first..WORN_PLACES {
            let class = ItemClass::from_u8(class_index);
            let empty = nothing_worn(class);
            if let Some(who) = game.characters.get_mut(who_index)
                && let Some(worn) = worn_item_mut(who, class)
            {
                *worn = empty;
            }
        }
        if let Some(who) = game.characters.get_mut(who_index) {
            menu_fill_hit_points_one(who);
        }
    } else if menu_item_class(item) < ItemClass::Other {
        let class = menu_item_class(item);
        // Put the thing on first, then fill the points, as the reference does.
        let mut who = game.characters[who_index].clone();
        menu_put_on(game, &mut who, class, item);
        menu_fill_hit_points_one(&mut who);
        game.characters[who_index] = who;
    }
    host.menu_update_party(game, text, screen_colours);
}

/// `MenuCountItem`: tells how many of an item are in the bag.
#[must_use]
pub fn menu_count_item(game: &Game, item: u8) -> u8 {
    let place = menu_bag_find(game, item);
    if place == NOT_IN_BAG {
        0
    } else {
        game.bag_counts
            .get(place as usize)
            .copied()
            .unwrap_or(0)
    }
}

const _: () = {
    let _ = ItemClass::Other as u8;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::{Character, Game};

    struct Host {
        updates: usize,
        writes: usize,
    }
    impl FieldJobsHost for Host {
        fn menu_save_check(&mut self, _text: &mut MenuTextState, place: u8) -> u8 {
            if place == 1 { 0 } else { 1 }
        }
        fn saved_common_write(&mut self, _text: &MenuTextState) {
            self.writes += 1;
        }
        fn menu_update_party(
            &mut self,
            game: &mut Game,
            _text: &mut MenuTextState,
            screen_colours: &mut [u16; 256],
        ) {
            self.updates += 1;
            game.accessories_worn[0] = 0x80;
            screen_colours[0] = 0x1234;
        }
    }

    #[test]
    fn party_jobs_healing_and_equipment_work() {
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let mut screen = [0u16; 256];
        let mut host = Host {
            updates: 0,
            writes: 0,
        };
        game.march = [NOBODY; MARCHERS];
        game.characters[0].hp_most = 800;
        game.characters[0].accessory = ACCESSORY_HALF_MORE_LIFE;
        menu_put_in_party(&mut game, &mut text, &mut screen, 0, &mut host);
        assert!(menu_is_in_party(&game, 0));
        menu_put_in_party(&mut game, &mut text, &mut screen, 1, &mut host);
        menu_put_in_party(&mut game, &mut text, &mut screen, 2, &mut host);
        menu_put_in_party(&mut game, &mut text, &mut screen, 3, &mut host);
        assert_eq!(game.march[0], 0);
        assert_eq!(game.march[1], 1);
        assert_eq!(game.march[2], 3);
        assert_eq!(game.march[3], 2);
        assert!(menu_is_with_us(&game, 2));
        menu_take_from_party(&mut game, &mut text, &mut screen, 1, &mut host);
        assert_eq!(game.march[0], 0);
        assert_eq!(game.march[1], 3);
        assert!(!menu_is_in_party(&game, 1));
        menu_join(&mut game, &mut text, &mut screen, 1, &mut host);
        menu_go_away(&mut game, &mut text, &mut screen, 3, &mut host);
        assert!(!menu_is_with_us(&game, 3));
        menu_fill_hit_points(&mut game, &mut text, &mut screen, &mut host);
        assert_eq!(game.characters[0].hp, 999);
        game.characters[0].mp_most = 12;
        menu_fill_magic_points(&mut game, &mut text, &mut screen, &mut host);
        assert_eq!(game.characters[0].mp, 12);

        game.bag_items[0] = 2;
        game.bag_counts[0] = 1;
        game.characters[0].weapon = 1;
        menu_equip_for_field(&mut game, &mut text, &mut screen, 2, 0, &mut host);
        assert_eq!(game.bag_counts[0], 0);
        assert_eq!(menu_count_item(&game, 1), 1);
        assert_eq!(menu_count_item(&game, 2), 0);
        menu_equip_for_field(&mut game, &mut text, &mut screen, 0, 0, &mut host);
        assert_eq!(game.characters[0].weapon, 0);
        menu_set_saved_mark(&mut text, &mut host);
        assert!(text.saved_new_game_plus);
        assert_eq!(host.writes, 1);
        assert!(host.updates > 0);
        assert_eq!(game.accessories_worn[0], 0x80);
    }

    #[test]
    fn saved_games_choose_clear_memory_and_mark_story() {
        let mut game = Game::default();
        let mut text = MenuTextState {
            saved_last_place: 1,
            ..MenuTextState::default()
        };
        let mut language = LanguageState::default();
        let first_names = [[0x41; NAME_LETTERS]; NAMES];
        let start = vec![Character::default(); CHARACTERS];
        let first_tech = [1u8; CHARACTERS];
        let mut host = Host {
            updates: 0,
            writes: 0,
        };
        game.story[story_byte::PROGRESS] = 5;
        menu_look_for_saved_games(
            &mut game,
            &mut text,
            &mut language,
            &first_names,
            &start,
            &first_tech,
            &mut host,
        );
        assert_eq!(text.last_saved_place, 1);
        assert_eq!(game.story[story_byte::GAME], 2);
        let _ = (&mut game, &mut text, &mut language);
    }
}
