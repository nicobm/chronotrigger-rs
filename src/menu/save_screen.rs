//! `save_screen.c`: the screen for saving the game: its steps, the question
//! before an old game is written over, the notice when it cannot be written,
//! and the mark at the place the hand is on.

use crate::data::format::BlockSet;
use crate::data::tables::enums::MenuList;
use crate::menu::main_screen::menu_draw_background;
use crate::menu::pad_cursor::{menu_cursor_show, menu_hide_sprites};
use crate::menu::save_files::{
    menu_save_write, SaveFileStore,
};
use crate::menu::save_slots::{
    menu_slot_chapter, menu_slot_party, menu_slot_window, menu_slots_draw, SaveSlotsHost,
    SaveSlotsTables,
};
use crate::menu::text_codes::{menu_text_show, menu_text_write, MenuTextState};
use crate::menu::tile_blocks::menu_fill_box;
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, HELP_TILES, LINE_VALUES,
    MATHS_DARKER, MATHS_HALF, MENU_CANCEL, MENU_CONFIRM, MENU_ROW, NO_LIMIT, SCROLL_TOP,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, NAME_LETTERS, NAMES, SAVED_PLACES};
use crate::system::types::LanguageState;
use crate::video::lines::Cell;
use crate::video::picture::{Picture, VideoResources, SHOW_2};

pub const STEP_PLACES: u8 = 1;
pub const STEP_QUESTION: u8 = 2;
pub const STEP_NOTICE: u8 = 3;
pub const ANSWER_YES: u8 = SAVED_PLACES as u8;
const STEP_CHOICES: u8 = 1;
const LINES_PLACES: u8 = 0x19;
const LINES_MARK: u8 = 0x40;
const LINES_QUESTION: u8 = 0x75;
const LINES_WITH_MARK: u8 = LINES_PLACES | LINES_MARK;
const SCREEN_MAIN: u8 = 0;
const QUESTION: u8 = 17;
const SOUND_SAVED: u8 = 0x8A;
const NO_SAVING: u8 = 0x40;

/// The tables and slot drawing the save screen uses.
pub struct SaveScreenTables<'a> {
    pub slots: &'a SaveSlotsTables<'a>,
    pub menu_texts: &'a BlockSet<'a>,
    pub choice_colours: &'a [[u16; 8]],
}

/// What the save screen asks of the window commands, buttons, sounds, slots
/// and leaving the menus.
pub trait SaveScreenHost: SaveSlotsHost {
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_start_fade_in(&mut self, state: &mut MenuState);
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8);
    fn menu_leave(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow;
}

/// `MenuSaveMarkSlot`: marks the place under the hand: the others are half as
/// bright.
pub fn menu_save_mark_slot(state: &mut MenuState) {
    const LINES: usize = 6;
    const HALF: usize = LINE_VALUES / 2;
    const UPPER: i16 = (MATHS_HALF | 0x07) as i16;
    const LOWER: i16 = (MATHS_DARKER | MATHS_HALF | 0x07) as i16;
    const PLAIN: i16 = SHOW_2 as i16;
    for (n, value) in state.line_values.iter_mut().enumerate() {
        *value = if n < HALF { UPPER } else { LOWER };
    }
    state.slide_table = state.slide_table_before;
    if let Some(run) = state
        .slide_table
        .run
        .get_mut(1 + usize::from(state.save_cursor))
    {
        run.each = false;
        run.value[0] = PLAIN;
    }
    if let Some(line) = state.lines.get_mut(LINES) {
        line.runs = state.slide_table;
    }
    state.lines_on |= LINES_MARK;
}

/// `MenuSaveShowPlace`: what save_place holds, in place of what was shown
/// before.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_show_place(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveSlotsTables<'_>,
    host: &mut dyn SaveSlotsHost,
) {
    const PARTY_ROW: usize = 16;
    const PARTY_ROWS: u8 = 9;
    const ERA_ROW: usize = 17;
    const ERA_ROWS: u8 = 2;
    let party_at = menu_at(0, 0, PARTY_ROW);
    menu_fill_box(
        state,
        party_at,
        MENU_ROW as u8,
        PARTY_ROWS,
        Cell::default(),
    );
    let column = if text.jp { 6 } else { 4 };
    let width = if text.jp { 7 } else { 9 };
    let era_at = menu_at(2, column, ERA_ROW);
    menu_fill_box(state, era_at, width, ERA_ROWS, Cell::default());
    menu_slot_party(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables,
        host,
    );
    menu_show(state, MenuPart::Layer2Top, text.jp);
    menu_show(state, MenuPart::Layer1Party, text.jp);
    menu_show(state, MenuPart::Layer3Slots, text.jp);
}

/// `MenuSaveShow`: shows what the place under the hand holds, when the hand
/// has come to another one.
#[allow(clippy::too_many_arguments)]
fn menu_save_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) {
    if state.cursor.menu_cursor == state.save_cursor {
        return;
    }
    state.save_place = state.cursor.menu_cursor;
    state.save_cursor = state.cursor.menu_cursor;
    host.menu_cursor_sound(state);
    menu_save_mark_slot(state);
    menu_save_show_place(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables.slots,
        host,
    );
}

/// `MenuSaveDraw`: draws the save screen: the three places with their
/// chapters, then the party of the one that was used last.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveSlotsHost,
) {
    const LOWER_ROW: usize = 8;
    const LOWER_ROWS: u8 = 24;
    const CHOICE_COLOURS: usize = 2 * 16;
    const OF_SAVING: usize = 5;
    host.menu_commands_run(state, text, MenuList::Slots as usize);
    menu_slots_draw(
        state,
        text,
        language,
        first_names,
        store,
        picture,
        tables.slots,
    );
    let lower_at = menu_at(0, 0, LOWER_ROW);
    menu_fill_box(
        state,
        lower_at,
        MENU_ROW as u8,
        LOWER_ROWS,
        Cell::default(),
    );
    let last = text.last_saved_place;
    let start = if usize::from(last) < SAVED_PLACES {
        last
    } else {
        0
    };
    state.save_place = start;
    state.save_cursor = start;
    menu_slot_party(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables.slots,
        host,
    );
    picture.layer[2].scroll_y = SCROLL_TOP;
    if let Some(colours) = tables.choice_colours.get(OF_SAVING) {
        menu_colours(picture, CHOICE_COLOURS, colours);
    }
    menu_hide_sprites(picture);
    state.lines_on = LINES_PLACES;
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

/// `MenuSaveClose`: takes the mark away when the first screen's choices get
/// the hand again.
pub fn menu_save_close(state: &mut MenuState) {
    state.lines_on = LINES_PLACES;
}

/// `MenuSaveOpen`: gives the hand to the save screen.
pub fn menu_save_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn SaveScreenHost,
    picture: &mut Picture,
) {
    state.cursor.menu_cursor = state.save_cursor;
    state.open.menu_question_open = false;
    host.menu_commands_run(state, text, MenuList::SaveChoose as usize);
    state.lines_on = LINES_PLACES;
    menu_save_mark_slot(state);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_cursor_show(state, picture);
}

/// `MenuSaveQuestionOpen`: shows the question whether the old game may be
/// written over, with the hand on yes.
fn menu_save_question_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn SaveScreenHost,
) {
    state.open.menu_question_open = true;
    state.cursor.menu_cursor = ANSWER_YES;
    host.menu_commands_run(state, text, MenuList::SaveQuestion as usize);
    state.lines_on = LINES_QUESTION;
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// The words of that window: the question's, or that the game could not be
/// saved, in the menus' own letters.
fn window_says(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &SaveScreenTables<'_>,
    not_saved: bool,
) {
    const WINDOW_COLUMN: usize = 22;
    const COLUMN: usize = 23;
    const ROW: usize = 2;
    const ROWS: u8 = 11;
    const COLUMNS: u8 = 8;
    static ENGLISH: [u8; 16] = [
        10, 0x20, 0xA2, 0xBA, 0xC7, 0xE7, 0xCD, 1, 0xCC, 0xBA, 0xCF, 0xBE, 0xDE, 10, 0, 0,
    ];
    static JAPANESE: [u8; 14] = [
        10, 0x20, 0x9A, 0xE5, 0x44, 1, 0x65, 0x8D, 0xBD, 0x9B, 0xC9, 10, 0, 0,
    ];
    let fill_at = menu_at(0, WINDOW_COLUMN, ROW - 1);
    menu_fill_box(state, fill_at, COLUMNS, ROWS, Cell::default());
    state.base = menu_at(0, 0, 0);
    if not_saved {
        let at = menu_at(0, COLUMN, ROW);
        let source: &[u8] = if text.jp { &JAPANESE } else { &ENGLISH };
        let _ = menu_text_write(state, text, at, source, NO_LIMIT);
    } else {
        menu_text_show(
            state,
            text,
            tables.menu_texts,
            QUESTION,
            COLUMN as u8,
            ROW as u8,
            NO_LIMIT,
        );
    }
    menu_show(state, MenuPart::Layer1Screen, text.jp);
    let _ = HELP_TILES;
}

/// `MenuSaveQuestionClose`: takes the question away and puts the hand back on
/// the place.
fn menu_save_question_close(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn SaveScreenHost,
) {
    host.menu_commands_run(state, text, MenuList::QuestionDone as usize);
    state.open.menu_question_open = false;
    state.lines_on = LINES_WITH_MARK;
    state.cursor.menu_cursor = state.save_cursor;
    state.menu_step = STEP_PLACES;
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuSaveDo`, `MenuSaveShowSlot`: saves the game, with its sound, and shows
/// the place as it is then.
#[allow(clippy::too_many_arguments)]
fn menu_save_do(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) {
    let place = state.save_place;
    if !menu_save_write(&mut state.save_files, text, game, store, place) {
        host.menu_sound_one(state);
        if !state.open.menu_question_open {
            menu_save_question_open(state, text, host);
        }
        window_says(state, text, tables, true);
        state.menu_step = STEP_NOTICE;
        return;
    }
    host.sound_request(
        crate::sound::SOUND_EFFECT_LOWER,
        SOUND_SAVED,
        crate::sound::SOUND_MIDDLE,
        0,
    );
    if let Some(used) = state.save_places_used.get_mut(usize::from(place)) {
        *used = true;
    }
    if state.open.menu_question_open {
        menu_save_question_close(state, text, host);
    }
    menu_slot_chapter(
        &mut state.save_files,
        text,
        place,
        language,
        first_names,
        store,
        resources,
        tables.slots,
        game,
    );
    menu_slot_window(
        state,
        text,
        language,
        first_names,
        store,
        picture,
        tables.slots,
    );
    menu_save_show_place(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables.slots,
        host,
    );
}

/// `MenuSaveChosen`: a place was chosen: an empty one is written at once, for
/// one with a game the question comes first.
#[allow(clippy::too_many_arguments)]
fn menu_save_chosen(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) {
    menu_save_show(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables,
        host,
    );
    let place = usize::from(state.save_place);
    if !state.save_places_used.get(place).copied().unwrap_or(false) {
        menu_save_do(
            state,
            text,
            language,
            first_names,
            store,
            game,
            picture,
            resources,
            tables,
            host,
        );
        return;
    }
    host.menu_cursor_sound(state);
    state.menu_step = STEP_QUESTION;
    menu_save_question_open(state, text, host);
}

/// `MenuSaveStart`: the save screen gets the hand, if the game can be saved
/// here. If not the sound for no is heard, and the first screen keeps it.
pub fn menu_save_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    let travel = &game.travel;
    if text.no_shelter_here
        || (travel.epoch_status | travel.other_craft_status | travel.dactyl_status) & NO_SAVING != 0
    {
        state.menu_screen = SCREEN_MAIN;
        state.menu_step = STEP_CHOICES;
        host.menu_sound_one(state);
        return flow_done();
    }
    host.menu_cursor_sound(state);
    state.menu_step = state.menu_step.wrapping_add(1);
    menu_save_open(state, text, host, picture);
    flow_done()
}

/// `MenuSaveSlotStep`, `MenuSaveLeave`: one of the three places is chosen.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_slot_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        menu_save_chosen(
            state,
            text,
            language,
            first_names,
            store,
            game,
            picture,
            resources,
            tables,
            host,
        );
    } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
        host.menu_back_to_main(state, text, game, picture);
    } else {
        menu_save_show(
            state,
            text,
            language,
            first_names,
            store,
            game,
            picture,
            resources,
            tables,
            host,
        );
    }
    flow_done()
}

/// `MenuSaveQuestionStep`, `MenuSaveQuestionBack`: the question whether the
/// old game may be written over.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_question_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0
        && state.cursor.menu_cursor == ANSWER_YES
    {
        menu_save_do(
            state,
            text,
            language,
            first_names,
            store,
            game,
            picture,
            resources,
            tables,
            host,
        );
    } else if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        host.menu_cursor_sound(state);
        menu_save_question_close(state, text, host);
    } else if state.cursor.menu_cursor != state.cursor.cursor_before {
        host.menu_cursor_sound(state);
    }
    flow_done()
}

/// `MenuSaveNoticeStep`: the notice that the game could not be saved, without
/// a hand.
pub fn menu_save_notice_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    state.cursor.cursor_hidden = true;
    state.cursor.cursor_stays = true;
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        host.menu_cursor_sound(state);
        window_says(state, text, tables, false);
        menu_save_question_close(state, text, host);
    }
    flow_done()
}

/// `MenuSaveAloneStart`: the save screen when the game opens it by itself,
/// without the menu.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_alone_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    menu_draw_background(state, picture, text.jp);
    menu_save_draw(
        state,
        text,
        language,
        first_names,
        store,
        game,
        picture,
        resources,
        tables,
        host,
    );
    menu_save_open(state, text, host, picture);
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_fade_in(state);
    flow_done()
}

/// `MenuSaveAloneStep`: the same as in the menu, but cancel goes back to the
/// game.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_alone_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &SaveScreenTables<'_>,
    host: &mut dyn SaveScreenHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const LEAVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            menu_save_chosen(
                state,
                text,
                language,
                first_names,
                store,
                game,
                picture,
                resources,
                tables,
                host,
            );
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CANCEL == 0 {
            menu_save_show(
                state,
                text,
                language,
                first_names,
                store,
                game,
                picture,
                resources,
                tables,
                host,
            );
            return chain.leave(at, keep, flow_done());
        }
        at = LEAVING;
    }
    if host.menu_leave(chain, state, text, game, picture) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    chain.leave(at, keep, flow_done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::menu::save_files::SavedState;
    use crate::menu::save_files::SaveFileStore;
    use crate::menu::save_slots::SaveSlotsTables;
    use crate::menu::{MenuState, MENU_FRONT_TILES};
    use crate::system::flow::FlowChain;
    use crate::system::game::SAVED_PLACES;
    use crate::video::picture::VideoResources;
    use crate::world::tables::TextData;

    #[derive(Default)]
    struct Store {
        files: std::collections::HashMap<String, Vec<u8>>,
        fail: bool,
    }
    impl SaveFileStore for Store {
        fn read(&mut self, _name: &str, _buffer: &mut [u8]) -> i32 {
            -1
        }
        fn write(&mut self, name: &str, data: &[u8]) -> bool {
            if self.fail {
                return false;
            }
            self.files.insert(name.to_string(), data.to_vec());
            true
        }
        fn delete(&mut self, _name: &str) {}
    }

    struct Host {
        buttons: u8,
        commands: usize,
        sounds: usize,
        leaves: usize,
    }
    impl SaveSlotsHost for Host {
        fn menu_commands_run(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _list: usize,
        ) {
            self.commands += 1;
        }
    }
    impl SaveScreenHost for Host {
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {
            self.sounds += 1;
        }
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn sound_request(&mut self, _command: u8, _effect: u8, _middle: u8, _fourth: u8) {
            self.sounds += 1;
        }
        fn menu_leave(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
        ) -> Flow {
            self.leaves += 1;
            flow_done()
        }
    }

    #[test]
    fn save_start_draw_open_and_slot_step_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut picture = Picture::new();
        let language = LanguageState::default();
        let first_names = [[0u8; NAME_LETTERS]; NAMES];
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let text_data = TextData::empty();
        let slots = SaveSlotsTables {
            front_tiles: front,
            setting_help: &empty,
            chapter_names: &empty,
            era_names: &empty,
            place_eras: &[],
            chapter_starts: &[],
            no_data_tiles: &[],
            window_colours: &[],
            small_picture_colours: &[],
            text_data: &text_data,
        };
        let tables = SaveScreenTables {
            slots: &slots,
            menu_texts: &empty,
            choice_colours: &[],
        };
        let mut store = Store::default();
        let mut host = Host {
            buttons: MENU_CONFIRM,
            commands: 0,
            sounds: 0,
            leaves: 0,
        };
        state.save_files.files_read = true;
        state.save_files.states = [SavedState::Never; SAVED_PLACES];
        state.save_places_used = [false; SAVED_PLACES];
        text.last_saved_place = 0;
        state.save_cursor = 0;
        host.buttons = 0;
        assert_eq!(
            menu_save_start(&mut state, &mut text, &game, &mut picture, &mut host),
            Flow::Done
        );
        assert_eq!(state.menu_step, STEP_PLACES);
        menu_save_draw(
            &mut state,
            &mut text,
            &language,
            &first_names,
            &mut store,
            &game,
            &mut picture,
            &mut resources,
            &tables,
            &mut host,
        );
        host.buttons = MENU_CONFIRM;
        assert_eq!(
            menu_save_slot_step(
                &mut state,
                &mut text,
                &language,
                &first_names,
                &mut store,
                &mut game,
                &mut picture,
                &mut resources,
                &tables,
                &mut host,
            ),
            Flow::Done
        );
        assert!(state.save_places_used[0]);
        assert_eq!(state.save_files.states[0], SavedState::Good);
        assert_eq!(game.times_saved, 1);
        assert!(host.sounds >= 1);
    }
}
