//! `choose_file.c`: the screen at the start of the game: choosing a saved
//! game or a new one, a new game with a finished game's things, and deleting a
//! saved game.

use crate::data::format::BlockSet;
use crate::data::tables::enums::MenuList;
use crate::data::tables::items::ItemFacts;
use crate::data::tables::menus::MenuNotice;
use crate::input::{BUTTON_L, BUTTON_R};
use crate::menu::field_jobs::FieldJobsHost;
use crate::menu::help_text::{menu_text_draw, menu_text_tiles_place};
use crate::menu::memory_setup::menu_new_game_memory;
use crate::menu::save_files::{
    menu_save_delete, menu_save_read, menu_save_read_new_game, saved_common_write,
    SaveFileStore,
};
use crate::menu::save_screen::menu_save_mark_slot;
use crate::menu::save_screen::menu_save_show_place;
use crate::menu::save_slots::{
    menu_slot_chapter, menu_slot_window, menu_slots_draw, SaveSlotsHost, SaveSlotsTables,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::{menu_fill, menu_fill_box};
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, FRONT_NOTICE, HELP_TILES,
    LOOK_FIRST_PALETTE, LOOK_IN_FRONT, MENU_CANCEL, MENU_CONFIRM, MENU_ROW, PRESSED_LEFT,
    PRESSED_RIGHT, PRESSED_UP,
};
use crate::sound::SOUND_MONO;
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::story_byte;
use crate::system::game::{
    Character, Game, NAME_LETTERS, NAMES, SAVED_PLACES,
};
use crate::system::types::LanguageState;
use crate::video::lines::Cell;
use crate::video::picture::{Picture, VideoResources};

pub const FILES_NEW_GAME: u8 = 3;
pub const FILES_YES: u8 = 4;
pub const FILES_NO: u8 = 5;
pub const STEP_CHOOSE: u8 = 1;
pub const STEP_FINISHED: u8 = 2;
pub const STEP_DELETE: u8 = 3;
const CHOICES_DOWN: u8 = FILES_NEW_GAME + 1;
const LINES_OPEN: u8 = 0x1B;
const LINES_CHOOSE: u8 = 0x5B;
const LINES_QUESTION: u8 = 0x7F;
const NEW_GAME_X: u8 = 0x08;
const NEW_GAME_PLUS_X: u8 = 0x78;
const GAME_BEGUN: u8 = 1;

/// The tables the choice of files reads while drawing.
pub struct ChooseFileTables<'a> {
    pub slots: &'a SaveSlotsTables<'a>,
    pub choice_colours: &'a [[u16; 8]],
    pub files_colours: &'a [u16],
    pub menu_notices: &'a BlockSet<'a>,
    pub start_characters: &'a [Character],
    pub menu_first_techniques: &'a [u8],
    pub item_facts: &'a [ItemFacts],
}

/// What the choice of files asks of the window commands, buttons, sounds,
/// frame count, leaving and the field jobs of a new game.
pub trait ChooseFileHost: SaveSlotsHost + FieldJobsHost {
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_start_fade_in(&mut self, state: &mut MenuState);
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8);
    fn menu_frame_count(&self, state: &MenuState) -> u8;
    fn menu_leave_to_game(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow;
}

fn game_there(state: &MenuState) -> bool {
    state
        .save_places_used
        .get(..SAVED_PLACES)
        .is_some_and(|used| used.iter().any(|&there| there))
}

fn new_game_plus_there(_state: &MenuState, text: &MenuTextState) -> bool {
    text.saved_new_game_plus
}

fn can_be_chosen(state: &MenuState, place: u8) -> bool {
    if usize::from(place) < SAVED_PLACES {
        state
            .save_places_used
            .get(usize::from(place))
            .copied()
            .unwrap_or(false)
    } else {
        place == FILES_NEW_GAME && state.new_game_allowed
    }
}

/// The hand has gone to something: if that cannot be chosen it goes on the
/// same way, to the next that can.
fn go_on_to_choice(state: &mut MenuState) {
    let step = if state.cursor.pressed_directions & PRESSED_UP != 0 {
        CHOICES_DOWN - 1
    } else {
        1
    };
    for _ in 0..CHOICES_DOWN {
        if can_be_chosen(state, state.cursor.menu_cursor) {
            break;
        }
        state.cursor.menu_cursor = state
            .cursor
            .menu_cursor
            .wrapping_add(step)
            % CHOICES_DOWN;
    }
}

fn means_new_game_plus(state: &MenuState, text: &MenuTextState) -> bool {
    new_game_plus_there(state, text)
        && state
            .hand_places
            .get(usize::from(FILES_NEW_GAME))
            .is_some_and(|place| place.x == NEW_GAME_PLUS_X)
}

fn change_new_game(state: &mut MenuState, text: &MenuTextState) -> bool {
    if !new_game_plus_there(state, text)
        || state.cursor.cursor_before != FILES_NEW_GAME
        || state.cursor.menu_cursor != FILES_NEW_GAME
        || state.cursor.pressed_directions & (PRESSED_LEFT | PRESSED_RIGHT) == 0
    {
        return false;
    }
    let plus = means_new_game_plus(state, text);
    if let Some(place) = state.hand_places.get_mut(usize::from(FILES_NEW_GAME)) {
        place.x = if plus { NEW_GAME_X } else { NEW_GAME_PLUS_X };
    }
    true
}

/// What the choice under the hand holds, and the mark at it.
#[allow(clippy::too_many_arguments)]
fn show_choice(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    slots: &SaveSlotsTables<'_>,
    host: &mut dyn ChooseFileHost,
) {
    state.save_place = if state.cursor.menu_cursor < SAVED_PLACES as u8 {
        state.cursor.menu_cursor
    } else {
        SAVED_PLACES as u8
    };
    state.save_cursor = state
        .save_place
        .wrapping_add(1)
        % CHOICES_DOWN;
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
        slots,
        host,
    );
}

/// `MenuFileShow`: keeps the hand on what can be chosen, and shows what that
/// holds when the hand has come to another one.
#[allow(clippy::too_many_arguments)]
fn menu_file_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) {
    go_on_to_choice(state);
    if state.cursor.menu_cursor != state.cursor.cursor_before {
        host.menu_cursor_sound(state);
        show_choice(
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
    } else if change_new_game(state, text) {
        host.menu_cursor_sound(state);
    }
}

fn draw_new_game(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn ChooseFileHost) {
    host.menu_commands_run(state, text, MenuList::Files as usize);
    if new_game_plus_there(state, text) {
        host.menu_commands_run(state, text, MenuList::FilesFinished as usize);
    }
}

/// `MenuFileDraw`: draws the screen for choosing a game.
#[allow(clippy::too_many_arguments)]
pub fn menu_file_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) {
    const CHOICE_COLOURS: usize = 2 * 16;
    const OF_SAVING: usize = 5;
    const COLOURS: usize = 8;
    const FILES_COLOURS: usize = 7 * 16;
    const ALL_COLOURS: usize = 16;
    text.letter_look = 0;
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
    draw_new_game(state, text, host);
    state.lines_on = LINES_OPEN;
    if let Some(colours) = tables.choice_colours.get(OF_SAVING) {
        menu_colours(picture, CHOICE_COLOURS, colours);
    }
    menu_colours(
        picture,
        FILES_COLOURS,
        tables.files_colours.get(..ALL_COLOURS).unwrap_or(&[]),
    );
    state.cursor.menu_cursor = if !game_there(state) {
        FILES_NEW_GAME
    } else if usize::from(text.last_saved_place) < SAVED_PLACES {
        text.last_saved_place
    } else {
        0
    };
    state.cursor.pressed_directions = 0;
    go_on_to_choice(state);
    show_choice(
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
    menu_show(state, MenuPart::Layer1, text.jp);
    menu_show(state, MenuPart::Layer2, text.jp);
    menu_show(state, MenuPart::Layer3, text.jp);
    let _ = COLOURS;
}

/// `MenuFileStart`: the choice of a game opens.
#[allow(clippy::too_many_arguments)]
pub fn menu_file_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) -> Flow {
    menu_file_draw(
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
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_fade_in(state);
    flow_done()
}

/// `MenuFileBegin`: gets the game going that was loaded or made.
fn menu_file_begin(game: &mut Game, state: &MenuState, host: &mut dyn ChooseFileHost) {
    host.sound_request(SOUND_MONO, u8::from(game.settings.mono), 0, 0);
    game.number_begun = host.menu_frame_count(state);
}

/// `MenuFileBeginNew`: begins a new game at the first place without a game.
fn menu_file_begin_new(
    state: &MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    host: &mut dyn ChooseFileHost,
) {
    let mut last = 0u8;
    for place in (0..SAVED_PLACES).rev() {
        if !state
            .save_places_used
            .get(place)
            .copied()
            .unwrap_or(false)
        {
            last = place as u8;
        }
    }
    text.last_saved_place = last;
    menu_file_begin(game, state, host);
}

/// `MenuFileAskFinished`: writes the question with which game's things the new
/// game is to begin.
#[allow(clippy::too_many_arguments)]
fn menu_file_ask_finished(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    game: &Game,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) {
    const COLUMN: usize = 4;
    const ROW: usize = 19;
    const LINES: u8 = 2;
    const FIRST_LINE_TILES: u8 = 8;
    const SECOND_LINE_TILES: u8 = 9;
    let look = LOOK_IN_FRONT | (4 * LOOK_FIRST_PALETTE);
    state.finished_game_asked = true;
    if text.jp {
        host.menu_commands_run(state, text, MenuList::FilesWhich as usize);
    } else {
        let _ = menu_text_draw(
            tables.slots.front_tiles,
            FRONT_NOTICE,
            LINES,
            resources,
            tables.menu_notices,
            MenuNotice::WhichFile as u8,
            tables.slots.text_data,
            game,
            *language,
        );
        let first_at = menu_at(2, COLUMN, ROW);
        let _ = menu_text_tiles_place(
            state,
            first_at,
            FRONT_NOTICE,
            FIRST_LINE_TILES,
            look,
        );
        let second_at = menu_at(2, COLUMN, ROW + usize::from(LINES));
        let _ = menu_text_tiles_place(
            state,
            second_at,
            FRONT_NOTICE + HELP_TILES as u16 + 1,
            SECOND_LINE_TILES,
            look,
        );
    }
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

fn take_question_away(state: &mut MenuState, text: &MenuTextState) {
    const ROW: usize = 19;
    const ROWS: u8 = 4;
    state.finished_game_asked = false;
    let at = menu_at(2, 0, ROW);
    menu_fill_box(state, at, MENU_ROW as u8, ROWS, Cell::default());
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

/// `MenuFileDeleteAsk`: shows the question whether the saved game under the
/// hand is to be deleted.
fn menu_file_delete_ask(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn ChooseFileHost,
) {
    host.menu_cursor_sound(state);
    state.open.menu_question_open = true;
    state.menu_step = STEP_DELETE;
    state.cursor.menu_cursor = FILES_YES;
    state.lines_on = LINES_QUESTION;
    host.menu_commands_run(state, text, MenuList::FileDelete as usize);
    menu_show(state, MenuPart::Layer1Lower, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuFileDelete`: deletes a saved game.
#[allow(clippy::too_many_arguments)]
fn menu_file_delete(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) {
    const TITLE_CELLS: u16 = (2 * MENU_ROW) as u16;
    let place = state.save_place;
    menu_save_delete(&mut state.save_files, text, store, place);
    if let Some(used) = state.save_places_used.get_mut(usize::from(place)) {
        *used = false;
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
    if !game_there(state) && text.saved_new_game_plus {
        text.saved_new_game_plus = false;
        saved_common_write(&mut state.save_files, text, store);
        menu_fill(
            state,
            menu_at(2, 0, 0),
            TITLE_CELLS,
            Cell::default(),
        );
        draw_new_game(state, text, host);
        menu_show(state, MenuPart::Layer2Lower, text.jp);
    }
}

/// Both shoulder buttons together, on a saved game.
fn wants_to_delete(state: &MenuState) -> bool {
    let shoulders = BUTTON_L | BUTTON_R;
    let place = usize::from(state.cursor.menu_cursor);
    place < SAVED_PLACES
        && state
            .save_places_used
            .get(place)
            .copied()
            .unwrap_or(false)
        && (state.pad_now & shoulders) == shoulders
        && (state.pad_new & shoulders) != 0
}

/// A choice was confirmed. True: a game begins; false: it is still to be said
/// with which finished game.
#[allow(clippy::too_many_arguments)]
fn begin_chosen(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &mut LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) -> bool {
    let place = state.cursor.menu_cursor;
    host.menu_cursor_sound(state);
    if usize::from(place) < SAVED_PLACES {
        menu_save_read(
            &mut state.save_files,
            text,
            game,
            language,
            first_names,
            store,
            place,
        );
        menu_file_begin(game, state, host);
        return true;
    }
    menu_new_game_memory(
        game,
        language,
        first_names,
        tables.start_characters,
        tables.menu_first_techniques,
    );
    game.story[story_byte::GAME] = GAME_BEGUN;
    game.rounds_finished = text.saved_rounds;
    if !means_new_game_plus(state, text) {
        menu_file_begin_new(state, text, game, host);
        return true;
    }
    state.new_game_allowed = false;
    menu_file_ask_finished(
        state,
        text,
        language,
        game,
        resources,
        tables,
        host,
    );
    state.menu_step = STEP_FINISHED;
    go_on_to_choice(state);
    show_choice(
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
    false
}

/// `MenuFileStep`: a game is chosen.
#[allow(clippy::too_many_arguments)]
pub fn menu_file_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &mut LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const LEAVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if wants_to_delete(state) {
            menu_file_delete_ask(state, text, host);
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            menu_file_show(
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
        // The original does not skip an unchosen place on the frame that
        // confirms: the hand only goes on to a game when confirm is not down.
        if !begin_chosen(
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
        ) {
            return chain.leave(at, keep, flow_done());
        }
        at = LEAVING;
    }
    let flow = if host.menu_leave_to_game(chain, state, text, game, picture) == Flow::Waits {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuFileFinishedStep`: a finished game is chosen, for a new game with its
/// things.
#[allow(clippy::too_many_arguments)]
pub fn menu_file_finished_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &mut LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const LEAVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            host.menu_cursor_sound(state);
            let place = state.cursor.menu_cursor;
            if usize::from(place) >= SAVED_PLACES {
                menu_file_begin_new(state, text, game, host);
                at = LEAVING;
            } else {
                // The original loads the place under the hand even if the
                // hand arrived there on the confirming frame.
                menu_save_read_new_game(
                    &mut state.save_files,
                    text,
                    &mut picture.colours,
                    game,
                    language,
                    first_names,
                    tables.start_characters,
                    tables.item_facts,
                    host,
                    store,
                    place,
                );
                text.last_saved_place = place;
                menu_file_begin(game, state, host);
                at = LEAVING;
            }
        } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            host.menu_cursor_sound(state);
            state.menu_step = STEP_CHOOSE;
            state.new_game_allowed = true;
            state.cursor.menu_cursor = FILES_NEW_GAME;
            take_question_away(state, text);
            show_choice(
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
            return chain.leave(at, keep, flow_done());
        } else {
            menu_file_show(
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
    }
    let flow = if host.menu_leave_to_game(chain, state, text, game, picture) == Flow::Waits {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuFileDeleteStep`: the question whether a saved game is to be deleted.
#[allow(clippy::too_many_arguments)]
pub fn menu_file_delete_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &ChooseFileTables<'_>,
    host: &mut dyn ChooseFileHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) == 0 {
        if state.cursor.menu_cursor != state.cursor.cursor_before {
            host.menu_cursor_sound(state);
        }
        return flow_wait();
    }
    let yes = state.cursor.menu_buttons & MENU_CONFIRM != 0
        && state.cursor.menu_cursor == FILES_YES;
    host.menu_commands_run(state, text, MenuList::QuestionDone as usize);
    state.open.menu_question_open = false;
    if yes {
        menu_file_delete(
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
    state.lines_on = LINES_CHOOSE;
    state.cursor.menu_cursor = state.save_place;
    state.cursor.pressed_directions = 0;
    go_on_to_choice(state);
    show_choice(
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
    state.menu_step = STEP_CHOOSE;
    host.menu_cursor_sound(state);
    menu_show(state, MenuPart::Layer1Screen, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    flow_done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::menu::save_files::SaveFileStore;
    use crate::menu::save_slots::SaveSlotsTables;
    use crate::menu::{MenuState, MENU_FRONT_TILES};
    use crate::system::game::SAVED_PLACES;
    use crate::video::picture::VideoResources;
    use crate::world::tables::TextData;

    struct Store;
    impl SaveFileStore for Store {
        fn read(&mut self, _name: &str, _buffer: &mut [u8]) -> i32 {
            -1
        }
        fn write(&mut self, _name: &str, _data: &[u8]) -> bool {
            true
        }
        fn delete(&mut self, _name: &str) {}
    }

    struct Host {
        buttons: u8,
        sounds: usize,
        frames: u8,
        leave_to_game: usize,
    }
    impl SaveSlotsHost for Host {
        fn menu_commands_run(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _list: usize,
        ) {}
    }
    impl FieldJobsHost for Host {
        fn menu_save_check(&mut self, _text: &mut MenuTextState, _place: u8) -> u8 {
            1
        }
        fn saved_common_write(&mut self, _text: &MenuTextState) {}
        fn menu_update_party(
            &mut self,
            _game: &mut Game,
            _text: &mut MenuTextState,
            _screen: &mut [u16; 256],
        ) {}
    }
    impl ChooseFileHost for Host {
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn sound_request(&mut self, _command: u8, _effect: u8, _middle: u8, _fourth: u8) {
            self.sounds += 1;
        }
        fn menu_frame_count(&self, _state: &MenuState) -> u8 {
            self.frames
        }
        fn menu_leave_to_game(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
        ) -> Flow {
            self.leave_to_game += 1;
            flow_done()
        }
    }

    #[test]
    fn draw_and_new_game_step_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut language = LanguageState::default();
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
        let start = vec![Character::default(); 7];
        let tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &[],
            files_colours: &[],
            menu_notices: &empty,
            start_characters: &start,
            menu_first_techniques: &[],
            item_facts: &[],
        };
        let mut store = Store;
        let mut host = Host {
            buttons: 0,
            sounds: 0,
            frames: 9,
            leave_to_game: 0,
        };
        state.save_files.files_read = true;
        state.save_places_used = [false; SAVED_PLACES];
        state.new_game_allowed = true;
        text.last_saved_place = 0xFF;
        menu_file_draw(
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
        assert_eq!(state.cursor.menu_cursor, FILES_NEW_GAME);
        assert_eq!(state.save_place, SAVED_PLACES as u8);
        assert_eq!(state.lines_on, LINES_CHOOSE);

        host.buttons = MENU_CONFIRM;
        let mut chain = FlowChain::new();
        let flow = menu_file_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut language,
            &first_names,
            &mut store,
            &mut game,
            &mut picture,
            &mut resources,
            &tables,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(game.story[story_byte::GAME], GAME_BEGUN);
        assert_eq!(game.number_begun, 9);
        assert_eq!(text.last_saved_place, 0);
        assert_eq!(host.sounds, 1);
    }

    #[test]
    fn original_new_game_plus_shows_without_a_game_and_confirm_loads_unskipped_place() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        state.save_places_used = [false; SAVED_PLACES];
        state.new_game_allowed = true;
        text.saved_new_game_plus = true;
        // New Game + is offered by its flag alone, even with no saved game.
        assert!(new_game_plus_there(&state, &text));
        state.cursor.cursor_before = FILES_NEW_GAME;
        state.cursor.menu_cursor = FILES_NEW_GAME;
        state.cursor.pressed_directions = PRESSED_LEFT;
        state.hand_places[usize::from(FILES_NEW_GAME)].x = NEW_GAME_X;
        assert!(change_new_game(&mut state, &text));
        assert_eq!(
            state.hand_places[usize::from(FILES_NEW_GAME)].x,
            NEW_GAME_PLUS_X
        );

        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut language = LanguageState::default();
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
        let start = vec![Character::default(); 7];
        let tables = ChooseFileTables {
            slots: &slots,
            choice_colours: &[],
            files_colours: &[],
            menu_notices: &empty,
            start_characters: &start,
            menu_first_techniques: &[],
            item_facts: &[],
        };
        let mut store = Store;
        let mut host = Host {
            buttons: MENU_CONFIRM,
            sounds: 0,
            frames: 0,
            leave_to_game: 0,
        };
        state = MenuState::new(&mut resources);
        state.save_files.files_read = true;
        state.save_places_used[0] = false;
        state.save_places_used[1] = true;
        state.save_places_used[2] = false;
        state.new_game_allowed = true;
        state.cursor.menu_cursor = 0;
        text = MenuTextState {
            last_saved_place: 0xFF,
            ..MenuTextState::default()
        };
        let mut chain = FlowChain::new();
        let flow = menu_file_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut language,
            &first_names,
            &mut store,
            &mut game,
            &mut picture,
            &mut resources,
            &tables,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        // Confirm on the same frame as moving to empty place 0 loads it
        // instead of first going on to place 1.
        assert_eq!(text.last_saved_place, 0);
        assert_eq!(host.leave_to_game, 1);
    }
}
