//! `memory_setup.c`: what the menus fill in before anything is shown: a new
//! game's memory, the bag tidied, and what the story and the place allow.

use crate::data::tables::items::{FigureRaise, ItemFacts};
use crate::menu::bag_items::menu_copy_member;
use crate::menu::member_values::menu_update_member_values;
use crate::menu::text_codes::MenuTextState;
use crate::menu::FIRST_LAYOUT;
use crate::system::game::story_byte;
use crate::system::game::{
    Character, Game, BAG_PLACES, CHARACTERS, MARCHERS, NAMES, NAME_LETTERS, NOBODY,
};
use crate::system::language::language_names_begin;
use crate::system::types::LanguageState;

const FIRST_ARMOUR_U8: u8 = 0x5A;
const FIRST_HELMET_U8: u8 = 0x7B;
const FIRST_ACCESSORY_U8: u8 = 0x94;

/// `MenuClearEventMemory`: clears the event memory, the clock and the
/// settings, and gives the settings their first values.
pub fn menu_clear_event_memory(game: &mut Game) {
    const FIRST_BATTLE_SPEED: u8 = 4;
    const FIRST_MESSAGE_SPEED: u8 = 4;
    const FIRST_GAUGE: u8 = 1;
    game.story.fill(0);
    game.time = crate::system::game::PlayTime::default();
    game.settings = crate::system::game::Settings {
        battle_speed: FIRST_BATTLE_SPEED,
        message_speed: FIRST_MESSAGE_SPEED,
        gauge_form: FIRST_GAUGE,
        help_window: true,
        list_cursors_kept: true,
        buttons: FIRST_LAYOUT,
        own_layout: FIRST_LAYOUT,
        ..crate::system::game::Settings::default()
    };
}

/// `MenuNewGameMemory`: makes the memory as it is at the beginning of a new
/// game: an empty bag and no money, everybody as they begin, and Crono alone
/// in the party.
pub fn menu_new_game_memory(
    game: &mut Game,
    language: &mut LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    start_characters: &[Character],
    menu_first_techniques: &[u8],
) {
    const ALL_TECHNIQUES: u16 = 0xFF;
    const SET_BITS: u8 = 8;
    const FIRST_JOINED: u8 = 0x80;
    menu_clear_event_memory(game);
    game.bag_items = [0; BAG_PLACES];
    game.bag_counts = [0; BAG_PLACES];
    for (slot, start) in game.characters.iter_mut().zip(start_characters) {
        *slot = start.clone();
    }
    game.techniques = [0; crate::system::game::TECH_GROUPS];
    for n in 0..CHARACTERS {
        let known = menu_first_techniques.get(n).copied().unwrap_or(0);
        game.techniques_counted[n] = known;
        let mask = if known >= SET_BITS {
            0
        } else {
            (ALL_TECHNIQUES << (SET_BITS - known)) as u8
        };
        if let Some(slot) = game.techniques.get_mut(n) {
            *slot = mask;
        }
    }
    game.accessories_worn = [0; 5];
    game.march = [NOBODY; MARCHERS];
    game.march[0] = 0;
    game.joined = FIRST_JOINED;
    game.money = 0;
    game.times_saved = 0;
    game.rounds_finished = 0;
    game.begun = false;
    game.kept_cursors = crate::system::game::KeptCursors::default();
    language_names_begin(language, game, first_names);
}

/// `MenuTidyBag`: takes out of the bag what should not be there.
pub fn menu_tidy_bag(game: &mut Game) {
    for place in 0..BAG_PLACES {
        let item = game.bag_items[place];
        if game.bag_counts[place] == 0
            || item == 0
            || item == FIRST_ARMOUR_U8
            || item == FIRST_HELMET_U8
            || item == FIRST_ACCESSORY_U8
            || usize::from(item) >= crate::data::tables::items::ITEMS
        {
            game.bag_items[place] = 0;
            game.bag_counts[place] = 0;
        }
    }
}

/// What the story and the place allow.
pub fn look_at_story(game: &Game, text: &mut MenuTextState) {
    const THINGS_TAKEN: u8 = 0x01;
    const BAG_SHOWN_ANYWAY: u8 = 0x02;
    const REST_ALLOWED: u16 = 0x8000;
    let marks = game.story[story_byte::FIGHTER_FLAGS];
    text.things_taken_away = marks & THINGS_TAKEN != 0;
    text.bag_hidden = text.things_taken_away && marks & BAG_SHOWN_ANYWAY == 0;
    text.not_on_world_map = game.arrival.place < crate::system::game::FIRST_WORLD;
    text.no_shelter_here = text.not_on_world_map
        && (game.story_word(story_byte::PLACE_MARKS) & REST_ALLOWED) == 0;
    text.active_members_only = true;
}

/// What building the menu item tables asks of the technique module.
pub trait MemorySetupHost {
    fn menu_tech_lists_make(&mut self, game: &Game, text: &mut MenuTextState);
}

/// `MenuBuildItemTables`: gets the bag, the techniques and the characters
/// ready for the screens, and the money for the counter on the screen.
pub fn menu_build_item_tables(
    game: &mut Game,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
    host: &mut dyn MemorySetupHost,
) {
    menu_tidy_bag(game);
    look_at_story(game, text);
    host.menu_tech_lists_make(game, text);
    menu_update_all_values(game, text, item_facts, figure_raises, bare_hand_attack);
    text.money_shown = game.money;
}

/// `MenuUpdateAllValues`: works out the values of all seven characters again.
pub fn menu_update_all_values(
    game: &mut Game,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    for character in 0..CHARACTERS {
        menu_copy_member(game, text, character as u8);
        menu_update_member_values(game, text, item_facts, figure_raises, bare_hand_attack);
    }
}

/// `MenuForgetCursors`: in the other language the lists have other rows, so
/// that the places where the hands were left in them mean nothing.
pub fn menu_forget_cursors(game: &mut Game, text: &mut MenuTextState) {
    text.bag_cursor = 0;
    text.bag_scroll = 0;
    game.kept_cursors.item_top = 0;
    game.kept_cursors.item_row = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::{FigureRaise, ITEMS};
    use crate::system::types::Language;

    struct Host;
    impl MemorySetupHost for Host {
        fn menu_tech_lists_make(&mut self, _game: &Game, _text: &mut MenuTextState) {}
    }

    #[test]
    fn clear_and_new_game_memory_fill_starting_state() {
        let mut game = Game::default();
        let mut language = LanguageState {
            now: Language::English,
            ..LanguageState::default()
        };
        let first_names = [[0x41; NAME_LETTERS]; NAMES];
        let start = vec![Character::default(); CHARACTERS];
        let first_tech = [1u8, 0, 2, 0, 0, 0, 0];
        menu_new_game_memory(&mut game, &mut language, &first_names, &start, &first_tech);
        assert_eq!(game.settings.buttons, FIRST_LAYOUT);
        assert_eq!(game.settings.battle_speed, 4);
        assert_eq!(game.settings.gauge_form, 1);
        assert_eq!(game.story, [0; crate::system::game::STORY_BYTES]);
        assert_eq!(game.march[0], 0);
        assert_eq!(game.march[1], NOBODY);
        assert_eq!(game.joined, 0x80);
        assert_eq!(game.techniques_counted[0], 1);
        assert_eq!(game.techniques[0], 0x80);
        assert_eq!(game.techniques_counted[2], 2);
        assert_eq!(game.techniques[2], 0xC0);
        assert_eq!(game.names[0], [0x41; NAME_LETTERS]);
        assert_eq!(game.bag_counts[0], 0);
    }

    #[test]
    fn tidy_bag_story_flags_values_and_forget_cursors_work() {
        let mut game = Game::default();
        game.bag_items[0] = FIRST_ARMOUR_U8;
        game.bag_counts[0] = 1;
        game.bag_items[1] = 5;
        game.bag_counts[1] = 0;
        game.bag_items[2] = 5;
        game.bag_counts[2] = 1;
        game.bag_items[3] = 250;
        game.bag_counts[3] = 1;
        menu_tidy_bag(&mut game);
        assert_eq!(game.bag_items[2], 5);
        assert_eq!(game.bag_items[0], 0);
        assert_eq!(game.bag_items[1], 0);
        assert_eq!(game.bag_items[3], 0);

        let mut text = MenuTextState::default();
        game.story[story_byte::FIGHTER_FLAGS] = 0x01;
        game.arrival.place = crate::system::game::FIRST_WORLD;
        look_at_story(&game, &mut text);
        assert!(text.things_taken_away);
        assert!(text.bag_hidden);
        assert!(!text.not_on_world_map);
        assert!(text.active_members_only);

        let item_facts = vec![ItemFacts::default(); ITEMS];
        let raises = vec![FigureRaise::default(); 2];
        let bare = vec![10u16; 100];
        game.money = 321;
        let mut host = Host;
        menu_build_item_tables(&mut game, &mut text, &item_facts, &raises, &bare, &mut host);
        assert_eq!(text.money_shown, 321);
        game.kept_cursors.item_top = 5;
        text.bag_cursor = 3;
        text.bag_scroll = 2;
        menu_forget_cursors(&mut game, &mut text);
        assert_eq!(text.bag_cursor, 0);
        assert_eq!(game.kept_cursors.item_top, 0);
    }
}
