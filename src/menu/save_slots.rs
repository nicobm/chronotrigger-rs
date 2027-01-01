//! `save_slots.c`: what is shown of the saved games: the three places with
//! their numbers, chapters and windows, and what the chosen one holds: its
//! party, its era and its numbers.

use crate::data::format::BlockSet;
use crate::data::tables::menus::{
    CHAPTER_NAMES, CHAPTER_NO_DATA, HELP_FIRST_SLOT, PLACES_WITH_ERA,
};
use crate::menu::help_text::{menu_text_draw, menu_text_tiles_place};
use crate::menu::save_files::{
    menu_save_check, menu_saved_game, MenuSaveFilesState, SaveFileStore, SavedState,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::text_numbers::menu_time_write;
use crate::menu::window_commands::{
    menu_window, menu_window_design_colours, MENU_DESIGN_SET,
};
use crate::menu::{
    menu_at, menu_cell, menu_colours, FRONT_CHAPTERS, FRONT_ERA, FRONT_SLOT_NUMBERS,
    DESIGN_COLOURS, HELP_COLUMNS, HELP_TILES, LOOK_FIRST_PALETTE, LOOK_IN_FRONT, LOOK_PAGE,
    MENU_ROW, MenuState,
};
use crate::system::game::story_byte;
use crate::system::game::{
    Game, CHARACTERS, NAME_LETTERS, NAMES, PARTY, SAVED_PLACES,
};
use crate::system::types::LanguageState;
use crate::video::lines::Tile;
use crate::video::picture::{Picture, TileSetId, VideoResources};
use crate::world::tables::TextData;
use crate::world::text::{
    text_canvas_clear, text_start, text_step, TextCanvas, TextWriter, TEXT_MARGIN_NONE,
};

const FRONT_LOOK: u8 = LOOK_IN_FRONT | (4 * LOOK_FIRST_PALETTE);
const NUMBER_TILES: u8 = 2;
const SLOT_ROWS: usize = 4;
const MEMBER_ROW: usize = 16;
const MEMBER_ROWS: usize = 3;
const PICTURE_COLUMN: usize = 15;

/// The tables the saved-game slots read while drawing.
pub struct SaveSlotsTables<'a> {
    pub front_tiles: TileSetId,
    pub setting_help: &'a BlockSet<'a>,
    pub chapter_names: &'a BlockSet<'a>,
    pub era_names: &'a BlockSet<'a>,
    pub place_eras: &'a [u8],
    pub chapter_starts: &'a [u8],
    pub no_data_tiles: &'a [Tile],
    pub window_colours: &'a [[u16; DESIGN_COLOURS]],
    pub small_picture_colours: &'a [[u16; 16]],
    pub text_data: &'a TextData<'a>,
}

/// What drawing the saved-game slots asks of the window commands.
pub trait SaveSlotsHost {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        list: usize,
    );
}

fn number_tiles(place: u8) -> u16 {
    FRONT_SLOT_NUMBERS.wrapping_add(u16::from(place).wrapping_mul(HELP_TILES as u16))
}

fn chapter_tiles(place: u8) -> u16 {
    FRONT_CHAPTERS.wrapping_add(u16::from(place).wrapping_mul(HELP_TILES as u16))
}

/// `MenuSlotNumber`, `MenuSlotNumberDraw`, `MenuSlotNumberMove`: draws the
/// number of a place, in the middle of its two tiles.
fn menu_slot_number(
    text: &MenuTextState,
    tables: &SaveSlotsTables<'_>,
    resources: &mut VideoResources,
    game: &Game,
    language: LanguageState,
    place: u8,
) {
    const DOTS_BEFORE: [u8; SAVED_PLACES] = [6, 4, 4];
    let mut writer = TextWriter {
        canvas: TextCanvas {
            tiles: Some(tables.front_tiles),
            first: number_tiles(place),
            row_apart: HELP_COLUMNS as u16,
            columns: NUMBER_TILES,
        },
        margin: TEXT_MARGIN_NONE,
        letters_a_step: 1,
        ..TextWriter::default()
    };
    text_canvas_clear(&writer.canvas, resources);
    text_start(
        &mut writer,
        tables.setting_help,
        HELP_FIRST_SLOT as u16 + u16::from(place),
    );
    writer.dots = if text.jp {
        2
    } else {
        u16::from(DOTS_BEFORE.get(usize::from(place)).copied().unwrap_or(0))
    };
    text_step(&mut writer, tables.text_data, game, language, resources);
}

/// `MenuSlotNoData`: puts the words for a place without a game where its
/// chapter would stand.
fn menu_slot_no_data(
    text: &MenuTextState,
    tables: &SaveSlotsTables<'_>,
    resources: &mut VideoResources,
    game: &Game,
    language: LanguageState,
    place: u8,
) {
    const COLUMNS_BEFORE: u16 = 4;
    if text.jp {
        let first = chapter_tiles(place);
        resources.tiles_clear(tables.front_tiles, u32::from(first), HELP_TILES as u32);
        resources.tiles_write(
            tables.front_tiles,
            u32::from(first) + HELP_COLUMNS as u32 + u32::from(COLUMNS_BEFORE),
            tables.no_data_tiles,
        );
    } else {
        let _ = menu_text_draw(
            tables.front_tiles,
            chapter_tiles(place),
            1,
            resources,
            tables.chapter_names,
            CHAPTER_NO_DATA as u8,
            tables.text_data,
            game,
            language,
        );
    }
}

/// `MenuSlotChapter`, `MenuSlotChapterDraw`: finds how far a saved game has
/// come, and draws the name of that chapter.
#[allow(clippy::too_many_arguments)]
pub fn menu_slot_chapter(
    save_state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    place: u8,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    resources: &mut VideoResources,
    tables: &SaveSlotsTables<'_>,
    game: &Game,
) {
    let progress = menu_saved_game(save_state, text, language, first_names, store, place)
        .map(|saved| saved.story[story_byte::PROGRESS]);
    let Some(progress) = progress else {
        menu_slot_no_data(text, tables, resources, game, *language, place);
        return;
    };
    let mut chapter = CHAPTER_NAMES - 1;
    while chapter > 0
        && progress
            < tables
                .chapter_starts
                .get(chapter)
                .copied()
                .unwrap_or(u8::MAX)
    {
        chapter -= 1;
    }
    let _ = menu_text_draw(
        tables.front_tiles,
        chapter_tiles(place),
        1,
        resources,
        tables.chapter_names,
        chapter as u8,
        tables.text_data,
        game,
        *language,
    );
}

/// `MenuSlotsRead`: looks through the three saved games, and draws the letters
/// for each place.
#[allow(clippy::too_many_arguments)]
pub fn menu_slots_read(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    resources: &mut VideoResources,
    tables: &SaveSlotsTables<'_>,
    game: &Game,
) {
    state.new_game_allowed = true;
    state.finished_game_asked = false;
    for place in 0..SAVED_PLACES {
        state.save_place = place as u8;
        state.save_places_used[place] =
            menu_save_check(&mut state.save_files, text, store, place as u8) == SavedState::Good;
        menu_slot_chapter(
            &mut state.save_files,
            text,
            place as u8,
            language,
            first_names,
            store,
            resources,
            tables,
            game,
        );
        menu_slot_number(text, tables, resources, game, *language, place as u8);
    }
    state.save_place = 0;
}

/// `MenuSlotWindow`: draws the windows of a place, for the number and for the
/// chapter, in the design and the colours chosen in that game.
pub fn menu_slot_window(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    picture: &mut Picture,
    tables: &SaveSlotsTables<'_>,
) {
    const ROW: usize = 2;
    const NUMBER_COLUMN: usize = 2;
    const NUMBER_COLUMNS: u8 = 4;
    const CHAPTER_COLUMN: usize = 6;
    const CHAPTER_COLUMNS: u8 = 24;
    let place = state.save_place;
    let design = menu_saved_game(
        &mut state.save_files,
        text,
        language,
        first_names,
        store,
        place,
    )
    .map_or(0, |saved| saved.settings.window_design);
    let palette = place.wrapping_add(1);
    let look = LOOK_PAGE | (palette.wrapping_mul(LOOK_FIRST_PALETTE));
    let row = ROW + usize::from(place) * SLOT_ROWS;
    let chapter_at = menu_at(1, CHAPTER_COLUMN, row);
    menu_window(
        state,
        chapter_at,
        CHAPTER_COLUMNS,
        SLOT_ROWS as u8,
        MENU_DESIGN_SET | design,
        look,
        0,
    );
    let number_at = menu_at(1, NUMBER_COLUMN, row);
    menu_window(
        state,
        number_at,
        NUMBER_COLUMNS,
        SLOT_ROWS as u8,
        MENU_DESIGN_SET | design,
        look,
        0,
    );
    menu_window_design_colours(picture, tables.window_colours, design, palette);
}

/// `MenuSlotDraw`: draws one place: its number, the chapter behind it, and its
/// windows.
#[allow(clippy::too_many_arguments)]
fn menu_slot_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    picture: &mut Picture,
    tables: &SaveSlotsTables<'_>,
) {
    const ROW: usize = 3;
    const COLUMN: usize = 3;
    let place = state.save_place;
    let row = ROW + usize::from(place) * SLOT_ROWS;
    let number_at = menu_at(2, COLUMN, row);
    let _ = menu_text_tiles_place(
        state,
        number_at,
        number_tiles(place),
        NUMBER_TILES,
        FRONT_LOOK,
    );
    let column = if text.jp { 9 } else { 10 };
    let count = if text.jp { 15 } else { 16 };
    let chapter_at = menu_at(2, column, row);
    let _ = menu_text_tiles_place(state, chapter_at, chapter_tiles(place), count, FRONT_LOOK);
    menu_slot_window(state, text, language, first_names, store, picture, tables);
}

/// `MenuSlotsDraw`: draws the three places.
#[allow(clippy::too_many_arguments)]
pub fn menu_slots_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    picture: &mut Picture,
    tables: &SaveSlotsTables<'_>,
) {
    for place in 0..SAVED_PLACES {
        state.save_place = place as u8;
        menu_slot_draw(
            state,
            text,
            language,
            first_names,
            store,
            picture,
            tables,
        );
    }
    state.save_place = 0;
}

/// The era in which the game was saved, the time played, the money, and how
/// often it was saved.
#[allow(clippy::too_many_arguments)]
fn draw_numbers(
    state: &mut MenuState,
    text: &mut MenuTextState,
    saved: &Game,
    game: &Game,
    resources: &mut VideoResources,
    tables: &SaveSlotsTables<'_>,
    language: LanguageState,
    host: &mut dyn SaveSlotsHost,
) {
    const MOST_SAVES: u16 = 999;
    const MONEY_MARK_AT: usize = 0x190;
    const NO_MONEY: u8 = 0x80;
    const TIME_COLUMN: usize = 8;
    const TIME_ROW: usize = 20;
    const ERA_ROW: usize = 17;
    let era = tables
        .place_eras
        .get(usize::from(saved.arrival.place) % PLACES_WITH_ERA)
        .copied()
        .unwrap_or(0);
    text.text_slot_money = if saved.story[MONEY_MARK_AT] & NO_MONEY != 0 {
        0
    } else {
        saved.money
    };
    text.text_slot_saves = saved.times_saved.min(MOST_SAVES);
    host.menu_commands_run(
        state,
        text,
        crate::data::tables::enums::MenuList::SlotNumbers as usize,
    );
    let time_at = menu_at(0, TIME_COLUMN, TIME_ROW);
    let _ = menu_time_write(state, text, time_at, &saved.time);
    let column = if text.jp { 6 } else { 4 };
    let mut at = menu_at(2, column, ERA_ROW);
    if text.jp {
        at = menu_text_tiles_place(
            state,
            at,
            number_tiles(state.save_place),
            NUMBER_TILES,
            FRONT_LOOK,
        );
    }
    let width = menu_text_draw(
        tables.front_tiles,
        FRONT_ERA,
        1,
        resources,
        tables.era_names,
        era,
        tables.text_data,
        game,
        language,
    );
    let _ = menu_text_tiles_place(state, at, FRONT_ERA, width, FRONT_LOOK);
}

/// `MenuSlotMemberFace`: puts a member's small picture beside the name.
fn menu_slot_member_face(
    state: &mut MenuState,
    picture: &mut Picture,
    tables: &SaveSlotsTables<'_>,
    at: u16,
    member: u8,
    character: u8,
) {
    const FIRST_TILE: u16 = 0x1E0;
    const TILES: usize = 4;
    const SIDE: usize = 2;
    const FIRST_PALETTE: u8 = 4;
    const COLOURS: usize = 16;
    let palette = FIRST_PALETTE.wrapping_add(member);
    for n in 0..TILES {
        let place = at.wrapping_add(
            ((n / SIDE) * MENU_ROW + (n % SIDE)) as u16,
        );
        let tile = FIRST_TILE
            .wrapping_add(u16::from(character).wrapping_mul(TILES as u16))
            .wrapping_add(n as u16);
        if let Some(cell) = state.cell_mut(place) {
            *cell = menu_cell(tile, palette.wrapping_mul(LOOK_FIRST_PALETTE));
        }
    }
    if let Some(colours) = tables.small_picture_colours.get(usize::from(character)) {
        menu_colours(picture, usize::from(palette) * COLOURS, colours);
    }
}

/// `MenuSlotParty`: shows what a place holds: the game's numbers and era, and
/// the three members with name, level and points.
#[allow(clippy::too_many_arguments)]
pub fn menu_slot_party(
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
    const MEMBERS_IN_PARTY: usize = PARTY;
    let place = state.save_place;
    let saved = if usize::from(place) < SAVED_PLACES {
        menu_saved_game(
            &mut state.save_files,
            text,
            language,
            first_names,
            store,
            place,
        )
        .cloned()
    } else {
        None
    };
    text.hit_points_look = 0;
    let Some(saved) = saved else {
        return;
    };
    if !state.finished_game_asked {
        draw_numbers(
            state,
            text,
            &saved,
            game,
            resources,
            tables,
            *language,
            host,
        );
    }
    let mut row = MEMBER_ROW;
    for member in 0..MEMBERS_IN_PARTY {
        let character = saved.march.get(member).copied().unwrap_or(0x80);
        if usize::from(character) >= CHARACTERS {
            continue;
        }
        if let Some(who) = saved.characters.get(usize::from(character)) {
            text.member_copy = who.clone();
        }
        if let Some(name) = saved.names.get(usize::from(character)) {
            text.member_name = *name;
        }
        state.base = menu_at(0, 0, row);
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::SlotMember as usize,
        );
        let at = menu_at(0, PICTURE_COLUMN, row + 1);
        menu_slot_member_face(
            state,
            picture,
            tables,
            at,
            member as u8,
            character,
        );
        row += MEMBER_ROWS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::menu::save_files::SavedState;
    use crate::menu::{MenuState, MENU_FRONT_TILES};
    use crate::video::picture::VideoResources;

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
        commands: usize,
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

    #[test]
    fn slots_read_draw_and_party_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let mut text = MenuTextState::default();
        let game = Game::default();
        let language = LanguageState::default();
        let first_names = [[0u8; NAME_LETTERS]; NAMES];
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let text_data = TextData::empty();
        let tables = SaveSlotsTables {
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
        let mut store = Store;
        menu_slots_read(
            &mut state,
            &mut text,
            &language,
            &first_names,
            &mut store,
            &mut resources,
            &tables,
            &game,
        );
        assert!(state.new_game_allowed);
        assert!(!state.finished_game_asked);
        assert_eq!(state.save_places_used, [false; SAVED_PLACES]);
        let mut picture = Picture::new();
        menu_slots_draw(
            &mut state,
            &mut text,
            &language,
            &first_names,
            &mut store,
            &mut picture,
            &tables,
        );
        assert_eq!(state.save_place, 0);

        state.save_files.files_read = true;
        state.save_files.states[0] = SavedState::Good;
        state.save_files.saved[0] = Game {
            money: 100,
            times_saved: 5,
            arrival: crate::system::game::Arrival {
                place: 1,
                ..crate::system::game::Arrival::default()
            },
            march: [0, 1, 2, 3, 4, 5, 6, 7, 8],
            names: [[0x41; NAME_LETTERS]; NAMES],
            ..Game::default()
        };
        state.save_place = 0;
        let mut host = Host { commands: 0 };
        menu_slot_party(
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
        assert!(host.commands >= 4);
        assert_eq!(text.text_slot_money, 100);
        assert_eq!(text.text_slot_saves, 5);
    }
}
