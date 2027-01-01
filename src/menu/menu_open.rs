//! `menu_open.c`: opening the menus and leaving them, the first set-up, who
//! is with the party, and the menus in another language.

use crate::data::tables::items::TechniqueGroup;
use crate::data::tables::CHARACTERS;
use crate::input::typing::TypingState;
use crate::menu::bag_items::LIST_END_OF_MEMBERS;
use crate::menu::member_values::menu_show_bag_again;
use crate::menu::pad_cursor::menu_hide_sprites;
use crate::menu::tech_lists::{menu_triples_known, TRIPLES_WITH_STONES};
use crate::menu::text_codes::MenuTextState;
use crate::menu::MenuState;
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::types::LanguageState;
use crate::system::game::story_byte;
use crate::system::game::{
    member_of, member_there, Game, MARCHERS, PARTY,
};
use crate::video::picture::{Picture, VideoResources};

// MenuCode values
const MENU_START: u8 = 0;
const MENU_MAIN: u8 = 1;
const MENU_SHOP: u8 = 2;
const MENU_NAMING: u8 = 3;
const MENU_NEW_GAME_PLUS: u8 = 4;
const MENU_EXCHANGE: u8 = 5;
const MENU_SAVE: u8 = 6;
// MenuAnswer values
pub const MENU_CLOSED: u8 = 0;
pub const MENU_GAME_BEGINS: u8 = 1;
// Screen numbers
const SCREEN_MAIN: u8 = 0;
const SCREEN_SAVING: u8 = 6;
const SCREEN_EXCHANGE: u8 = 7;
const SCREEN_SAVE_ALONE: u8 = 0x0B;
const SCREEN_SHOP: u8 = 12;
const SCREEN_NAMING: u8 = 13;
const SCREEN_FILES: u8 = 14;
const SCREEN_LEAVE: u8 = 15;

/// The menu-open state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuOpenState {
    pub opened_for: u8,
    pub menu_closed: bool,
    pub closed_with: u8,
    pub menu_question_open: bool,
    pub callers_work: bool,
}

/// What opening and leaving the menus asks of the surrounding game loop.
pub trait MenuOpenHost {
    fn menu_sound_setup(&mut self, state: &mut MenuState);
    fn menu_transfers_reset(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    );
    fn menu_load_pictures(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        resources: &mut VideoResources,
        game: &Game,
    );
    fn menu_slots_read(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        language: &LanguageState,
        game: &Game,
        resources: &mut VideoResources,
    );
    fn menu_figures_start(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        game: &Game,
        resources: &mut VideoResources,
    );
    fn menu_build_item_tables(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
    );
    fn menu_language_change(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
    );
    fn language_may_change(&self, state: &MenuState) -> bool;
    fn menu_tasks_begin(&mut self, state: &mut MenuState);
    #[allow(clippy::too_many_arguments)]
    fn menu_tasks_turn(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
        typing: &mut TypingState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    );
    fn menu_tasks_stop(&mut self, state: &mut MenuState, slots: u8);
    fn menu_touch_open(&mut self, state: &mut MenuState, open: bool);
    fn menu_frame_work_enter(&mut self, state: &mut MenuState);
    fn menu_frame_work_leave(&mut self, state: &mut MenuState);
    fn menu_commit(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        resources: &mut VideoResources,
    );
    fn menu_fade_out(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        picture: &mut Picture,
    ) -> Flow;
    fn saved_common_write(&mut self, state: &mut MenuState, text: &MenuTextState);
    fn menu_new_game_memory(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        language: &mut LanguageState,
    );
    fn menu_frame_count(&self, state: &MenuState) -> u8;
    fn menu_update_party(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &mut Game,
    );
}

/// `MenuListMembers`: lists who is with the party, without gaps: the active
/// ones, then those who wait.
pub fn menu_list_members(game: &Game, text: &mut MenuTextState) {
    text.member_list.fill(LIST_END_OF_MEMBERS);
    text.party_count = 0;
    text.members_count = 0;
    for place in 0..MARCHERS {
        if member_there(game, place) {
            let at = usize::from(text.members_count);
            if at >= text.member_list.len() {
                break;
            }
            text.member_list[at] = game.march[place];
            if let Some(slot) = text.member_places.get_mut(at) {
                *slot = place as u8;
            }
            text.members_count += 1;
            if place < PARTY {
                text.party_count += 1;
            }
        }
    }
}

/// `MenuCountLowHitPoints`: works out for every character below how many hit
/// points the menus show them as few: a tenth of the most.
pub fn menu_count_low_hit_points(game: &Game, text: &mut MenuTextState) {
    const TENTH: u16 = 10;
    for (character, slot) in game
        .characters
        .iter()
        .zip(text.low_hit_points.iter_mut())
        .take(CHARACTERS)
    {
        *slot = character.hp_most_with_gear / TENTH;
    }
}

/// `MenuMarkWornAccessories`: notes for the battles which of the five
/// accessories somebody wears that bring a technique of three with them.
pub fn menu_mark_worn_accessories(
    game: &mut Game,
    text: &MenuTextState,
    triples_usable: &[bool; TRIPLES_WITH_STONES],
) {
    const FIRST_OF_THEM: u8 = 0xAE;
    const WORN: u8 = 0x80;
    game.accessories_worn = [0; 5];
    for n in 0..CHARACTERS {
        let accessory = game.characters[n].accessory;
        let which = accessory.checked_sub(FIRST_OF_THEM);
        if let Some(which) = which
            && usize::from(which) < TRIPLES_WITH_STONES
            && triples_usable.get(usize::from(which)).copied().unwrap_or(false)
        {
            game.accessories_worn[usize::from(which)] = WORN;
        }
    }
    let _ = text;
}

/// `MenuUpdateParty`: brings up to date what the rest of the game reads about
/// the party after it was changed.
pub fn menu_update_party(
    game: &mut Game,
    text: &mut MenuTextState,
    tech: &mut crate::menu::tech_lists::MenuTechState,
    technique_groups: &[TechniqueGroup],
    weapon_colours: &[[u16; 3]],
    screen_colours: &mut [u16],
) {
    const WEAPON_COLOURS: usize = 3;
    const FIRST_COLOUR: usize = 128 + 5 * 16 + 13;
    const PALETTE: usize = 16;
    let mut first = FIRST_COLOUR;
    for place in 0..PARTY {
        if member_there(game, place)
            && let Some(member) = member_of(game, place)
            && let Some(colours) = weapon_colours.get(usize::from(member.weapon))
        {
            for (n, &colour) in colours.iter().take(WEAPON_COLOURS).enumerate() {
                if let Some(slot) = screen_colours.get_mut(first + n) {
                    *slot = colour;
                }
            }
            first += PALETTE;
        }
    }
    menu_triples_known(game, tech, technique_groups);
    let triples = tech.triples_usable;
    menu_mark_worn_accessories(game, text, &triples);
}

/// `MenuSetUp`: gets everything ready that all menu screens share.
fn menu_set_up(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    language: &mut LanguageState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn MenuOpenHost,
) {
    host.menu_sound_setup(state);
    host.menu_transfers_reset(state, text, picture, resources);
    state.hand_places = [crate::data::tables::menus::HandPlace::default(); crate::menu::MENU_HANDS];
    state.hand_place_count = 0;
    state.cursor.menu_cursor = 0;
    state.cursor.cursor_mirrored = false;
    state.cursor.cursor_hidden = false;
    state.cursor.cursor_stays = false;
    text.letter_look = 0;
    text.help_text_shown = 0;
    text.help_text_anew = true;
    state.open.menu_question_open = false;
    state.leave_button_held = false;
    state.cursor.buttons_asked = false;
    host.menu_load_pictures(state, picture, resources, game);
    host.menu_slots_read(state, text, language, game, resources);
    menu_hide_sprites(picture);
    menu_list_members(game, text);
    host.menu_figures_start(state, picture, game, resources);
    menu_show_bag_again(game, text);
    host.menu_build_item_tables(state, text, game);
    menu_count_low_hit_points(game, text);
    text.member_row = state.open.opened_for;
}

fn in_other_language(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    language: &mut LanguageState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn MenuOpenHost,
) {
    host.menu_language_change(state, text, game, language);
    if state.menu_screen <= SCREEN_SAVING {
        state.menu_screen = SCREEN_MAIN;
    }
    menu_set_up(state, text, game, language, picture, resources, host);
    host.menu_tasks_begin(state);
}

#[allow(clippy::too_many_arguments)]
fn open_screen(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    language: &mut LanguageState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    code: u8,
    host: &mut dyn MenuOpenHost,
) {
    state.open.menu_closed = false;
    host.menu_frame_work_enter(state);
    state.menu_screen = match code {
        MENU_START => SCREEN_FILES,
        MENU_MAIN => SCREEN_MAIN,
        MENU_SHOP => SCREEN_SHOP,
        MENU_NAMING => SCREEN_NAMING,
        MENU_NEW_GAME_PLUS => SCREEN_LEAVE,
        MENU_EXCHANGE => SCREEN_EXCHANGE,
        MENU_SAVE => SCREEN_SAVE_ALONE,
        _ => SCREEN_MAIN,
    };
    menu_set_up(state, text, game, language, picture, resources, host);
    host.menu_touch_open(state, true);
    host.menu_tasks_begin(state);
}

fn begin_first_game(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    language: &mut LanguageState,
    host: &mut dyn MenuOpenHost,
) {
    const GAME_BEGUN: u8 = 1;
    host.menu_new_game_memory(state, text, game, language);
    game.story[story_byte::GAME] = GAME_BEGUN;
    text.saved_new_game_plus = false;
    text.saved_rounds = 0;
    host.saved_common_write(state, text);
    game.number_begun = host.menu_frame_count(state);
}

/// `MenuOpen`: opens the menus on the screen asked for, until they are closed;
/// or begins a new game where nothing has been saved yet.
#[allow(clippy::too_many_arguments)]
pub fn menu_open(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    typing: &mut TypingState,
    game: &mut Game,
    language: &mut LanguageState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    code: u8,
    argument: u8,
    answer: &mut u8,
    host: &mut dyn MenuOpenHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const OPEN: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == BEGIN {
        if code == MENU_START && game.story[story_byte::GAME] == 0 {
            begin_first_game(state, text, game, language, host);
            *answer = MENU_GAME_BEGINS;
            return chain.leave(at, keep, flow_done());
        }
        state.open.opened_for = argument;
        open_screen(state, text, game, language, picture, resources, code, host);
        at = OPEN;
    } else if state.cursor.buttons_asked
        && !state.open.menu_question_open
        && host.language_may_change(state)
    {
        in_other_language(state, text, game, language, picture, resources, host);
    }
    state.cursor.buttons_asked = false;
    host.menu_tasks_turn(state, text, game, language, typing, picture, resources);
    if state.open.menu_closed {
        *answer = state.open.closed_with;
        host.menu_touch_open(state, false);
        picture.reset();
        host.menu_frame_work_leave(state);
        return chain.leave(at, keep, flow_done());
    }
    host.menu_commit(state, picture, resources);
    chain.leave(at, keep, flow_wait())
}

/// `MenuLeave`, `MenuLeaveToGame`: leaves the menus and goes back to whoever
/// opened them.
fn leave_with(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    answer: u8,
    host: &mut dyn MenuOpenHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const FADING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == BEGIN {
        host.menu_tasks_stop(state, 0xFF);
        host.menu_update_party(state, text, game);
        at = FADING;
    }
    let flow = if at == FADING {
        if host.menu_fade_out(chain, state, picture) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        state.open.closed_with = answer;
        state.open.menu_closed = true;
        flow_done()
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuLeave`: leaves the menus with the closed answer.
pub fn menu_leave(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn MenuOpenHost,
) -> Flow {
    leave_with(chain, state, text, game, picture, MENU_CLOSED, host)
}

/// `MenuLeaveToGame`: leaves the menus with the game-begins answer.
pub fn menu_leave_to_game(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn MenuOpenHost,
) -> Flow {
    leave_with(chain, state, text, game, picture, MENU_GAME_BEGINS, host)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        tasks_begin: usize,
        tasks_turn: usize,
        tasks_stop: usize,
        touch: Vec<bool>,
    }
    impl MenuOpenHost for Host {
        fn menu_sound_setup(&mut self, _state: &mut MenuState) {}
        fn menu_transfers_reset(
            &mut self,
            _state: &mut MenuState,
            _text: &MenuTextState,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
        ) {}
        fn menu_load_pictures(
            &mut self,
            _state: &mut MenuState,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
            _game: &Game,
        ) {}
        fn menu_slots_read(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _language: &LanguageState,
            _game: &Game,
            _resources: &mut VideoResources,
        ) {}
        fn menu_figures_start(
            &mut self,
            _state: &mut MenuState,
            _picture: &mut Picture,
            _game: &Game,
            _resources: &mut VideoResources,
        ) {}
        fn menu_build_item_tables(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game) {}
        fn menu_language_change(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _language: &mut LanguageState,
        ) {}
        fn language_may_change(&self, _state: &MenuState) -> bool { false }
        fn menu_tasks_begin(&mut self, _state: &mut MenuState) { self.tasks_begin += 1; }
        #[allow(clippy::too_many_arguments)]
        fn menu_tasks_turn(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _language: &mut LanguageState,
            _typing: &mut TypingState,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
        ) {
            self.tasks_turn += 1;
        }
        fn menu_tasks_stop(&mut self, _state: &mut MenuState, _slots: u8) { self.tasks_stop += 1; }
        fn menu_touch_open(&mut self, _state: &mut MenuState, open: bool) { self.touch.push(open); }
        fn menu_frame_work_enter(&mut self, _state: &mut MenuState) {}
        fn menu_frame_work_leave(&mut self, _state: &mut MenuState) {}
        fn menu_commit(
            &mut self,
            _state: &mut MenuState,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
        ) {}
        fn menu_fade_out(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _picture: &mut Picture) -> Flow { Flow::Done }
        fn saved_common_write(&mut self, _state: &mut MenuState, _text: &MenuTextState) {}
        fn menu_new_game_memory(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _language: &mut LanguageState,
        ) {}
        fn menu_frame_count(&self, _state: &MenuState) -> u8 { 7 }
        fn menu_update_party(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &mut Game) {}
    }

    #[test]
    fn list_members_low_hp_party_and_open_first_game_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        game.march = [0, 1, 2, 3, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY];
        menu_list_members(&game, &mut text);
        assert_eq!(text.party_count, 3);
        assert_eq!(text.members_count, 4);
        menu_count_low_hit_points(&game, &mut text);
        assert_eq!(text.low_hit_points[0], 0);
        let mut tech = crate::menu::tech_lists::MenuTechState::default();
        let mut colours = vec![0u16; 256];
        menu_update_party(
            &mut game,
            &mut text,
            &mut tech,
            &[],
            &[[1, 2, 3]],
            &mut colours,
        );
        let mut picture = Picture::new();
        let mut resources = VideoResources::new();
        let mut language = LanguageState::default();
        let mut host = Host {
            tasks_begin: 0,
            tasks_turn: 0,
            tasks_stop: 0,
            touch: Vec::new(),
        };
        let mut answer = 0;
        let mut typing = TypingState::default();
        let mut chain = FlowChain::new();
        let flow = menu_open(
            &mut chain,
            &mut state,
            &mut text,
            &mut typing,
            &mut game,
            &mut language,
            &mut picture,
            &mut resources,
            MENU_START,
            0,
            &mut answer,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(answer, MENU_GAME_BEGINS);
        assert_eq!(game.story[story_byte::GAME], 1);
        assert_eq!(game.number_begun, 7);
    }
}
