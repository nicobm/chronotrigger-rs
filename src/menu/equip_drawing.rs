//! `equip_drawing.c`: drawing the equipment screen: its panel, the
//! characters' windows, and the values of the one that is shown.

use crate::video::picture::VideoResources;
use crate::data::format::BlockSet;
use crate::data::tables::items::{FigureRaise, ItemFacts};
use crate::data::tables::menus::ElementPicture;
use crate::data::tables::text::NAME_ROW;
use crate::data::tables::CHARACTERS;
use crate::menu::bag_items::menu_copy_chosen_member;
use crate::menu::equip_choice::menu_draw_worn;
use crate::menu::member_values::{menu_hide_bag, menu_update_member_values};
use crate::menu::pad_cursor::menu_cursor_show;
use crate::menu::picture_transfers::{
    menu_build_window_shading, menu_shift_columns, menu_shifts_off,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::text_numbers::menu_time_write;
use crate::menu::tile_blocks::menu_fill;
use crate::menu::{
    half_as_bright, menu_at, menu_cell, menu_colours, menu_show, MenuPart, MenuState,
    HAND_EDGE, LOOK_FIRST_PALETTE, MENU_ROW, SCROLL_TOP, SHIFTS_SECOND, SHIFTS_THIRD, SLOT_BAR,
};
use crate::system::game::Game;
use crate::video::lines::Cell;
use crate::video::picture::{Picture, SHOW_1, SHOW_2};

pub const MEMBERS_IN_SIGHT: u8 = 3;
pub const MEMBER_ROWS: usize = 6;

const WINDOW_COLUMN: usize = 2;
const WINDOW_ROW: usize = 2;
const WINDOW_COLUMNS: u8 = 12;
const DULL_COLOURS: usize = 64;
const ALL_BUT_SHADING: u8 = 0x64;
const HELP_COLOURS: usize = 112;
const NUMBER_COLOURS: usize = 36;
const LETTER_COLOURS: usize = 4;
const HALVE_COLOURS: usize = 24;
const MEMBER_WINDOW_COLOURS: usize = 8;

/// The data tables the equipment screen reads.
pub struct EquipTables<'a> {
    pub item_facts: &'a [ItemFacts],
    pub figure_raises: &'a [FigureRaise],
    pub bare_hand_attack: &'a [u16],
    pub item_names: &'a [[u8; NAME_ROW]],
    pub place_names: &'a BlockSet<'a>,
    pub element_pictures: &'a [ElementPicture],
    pub element_colours: &'a [u16],
}

/// What the equipment screen asks of the menus' commands, sounds, help,
/// scroll bar, faces and task loop.
pub trait EquipHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_sound_play(&mut self, state: &mut MenuState, effect: u8);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_task_stop(&mut self, slots: u16);
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
    fn menu_help_show(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game, resources: &mut VideoResources, item: u8);
    fn menu_show_face(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        at: u16,
        character: u8,
        palette: u8,
    );
}

fn time_write(state: &mut MenuState, text: &mut MenuTextState, game: &Game) {
    const COLUMN: usize = 8;
    const ROW: usize = 22;
    let at = menu_at(0, COLUMN, ROW);
    let _ = menu_time_write(state, text, at, &game.time);
}

/// `MenuEquipShowPanel`: draws the equipment's panel: up to three characters
/// and the values of the one under the hand.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_show_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    menu_letter_colours: &[u16],
    host: &mut dyn EquipHost,
) {
    state.member_last_scroll = text
        .members_shown_count
        .saturating_sub(MEMBERS_IN_SIGHT);
    if state.member_scroll > state.member_last_scroll {
        state.member_scroll = state.member_last_scroll;
    }
    if state.member_cursor >= text.party_count {
        state.member_cursor = if text.party_count != 0 {
            text.party_count - 1
        } else {
            0
        };
    }
    state.cursor.menu_cursor = state.member_cursor;

    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::EquipPanel as usize);
    menu_shifts_off(state, SHIFTS_SECOND, false);
    menu_shifts_off(state, SHIFTS_SECOND, true);
    menu_shifts_off(state, SHIFTS_THIRD, false);
    menu_shifts_off(state, SHIFTS_THIRD, true);
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        WINDOW_COLUMN as u8,
        WINDOW_COLUMNS,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    menu_shift_columns(
        state,
        SHIFTS_THIRD,
        false,
        WINDOW_COLUMN as u8,
        WINDOW_COLUMNS,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    menu_show(state, MenuPart::Layer3Bottom, text.jp);
    menu_draw_members(state, text, game, host);
    menu_build_window_shading(state);
    menu_show_member_values(state, text, game, picture, tables, host);
    state.lines_on = ALL_BUT_SHADING;
    menu_colours(
        picture,
        NUMBER_COLOURS,
        menu_letter_colours.get(..LETTER_COLOURS).unwrap_or(&[]),
    );
    menu_mark_member(state, text);
    menu_halve_colours(picture, DULL_COLOURS);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuHalveColours`: makes a copy of the first 24 colours at half brightness.
pub fn menu_halve_colours(picture: &mut Picture, first: usize) {
    for n in 0..HALVE_COLOURS {
        let colour = picture.colours.get(n).copied().unwrap_or(0);
        if let Some(slot) = picture.colours.get_mut(first + n) {
            *slot = half_as_bright(colour);
        }
    }
}

/// `MenuEquipReturnToPanel`: makes the equipment's panel out of its screen when
/// that is left.
pub fn menu_equip_return_to_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    menu_first_colours: &[u16],
) {
    let colours = menu_first_colours
        .get(HELP_COLOURS..HELP_COLOURS + MEMBER_WINDOW_COLOURS)
        .unwrap_or(&[]);
    menu_colours(picture, HELP_COLOURS, colours);
    crate::menu::member_values::menu_show_bag_again(game, text);
    state.lines_on = ALL_BUT_SHADING;
}

fn hand_on_members(state: &mut MenuState, text: &MenuTextState) {
    let count = text.members_shown_count.clamp(1, MEMBERS_IN_SIGHT);
    state.hand_place_count = count;
    let last = usize::from(count - 1);
    if let Some(place) = state.hand_places.get_mut(last) {
        place.down = (last as u8) | HAND_EDGE;
    }
}

/// `MenuEquipOpen`: opens the equipment screen out of its panel.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    menu_low_colours: &[u16],
    host: &mut dyn EquipHost,
) {
    const LOWER_ROW: usize = 32;
    const COLOURS: usize = 4;
    menu_hide_bag(game, text);
    menu_fill(
        state,
        menu_at(0, 0, LOWER_ROW),
        (LOWER_ROW * MENU_ROW) as u16,
        Cell::default(),
    );
    let low = menu_low_colours.get(..COLOURS).unwrap_or(&[]);
    menu_colours(picture, HELP_COLOURS, low);
    menu_colours(picture, HELP_COLOURS + COLOURS, low);
    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::EquipScreen as usize);
    hand_on_members(state, text);
    text.help_text_anew = true;
    state.cursor.menu_cursor = state.member_cursor;
    text.member_row = state.member_cursor.wrapping_add(state.member_scroll);
    menu_cursor_show(state, picture);
    menu_member_scroll_bar(state, host);
    state.lines_on = ALL_BUT_SHADING | 1;
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    let _ = tables;
}

/// `MenuEquipBackToMembers`: goes back from the four places to choosing a
/// character.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_back_to_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const WORN_ROW: usize = 10;
    state.cursor.menu_cursor = state.member_cursor;
    text.member_row = state.member_cursor.wrapping_add(state.member_scroll);
    let _ = menu_copy_chosen_member(game, text);
    let worn_at = menu_at(0, if text.jp { 20 } else { 17 }, WORN_ROW);
    menu_draw_worn(state, text, worn_at, tables.item_names);
    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::EquipBack as usize);
    hand_on_members(state, text);
    text.help_text_anew = true;
    menu_member_scroll_bar(state, host);
    if let Some(line) = state.lines.get_mut(6) {
        line.runs = state.slide_table;
    }
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        WINDOW_COLUMN as u8,
        WINDOW_COLUMNS,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    menu_mark_member(state, text);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

/// `MenuMemberScrollBar`: starts the arrows beside the characters if there are
/// more than three.
pub fn menu_member_scroll_bar(state: &mut MenuState, host: &mut dyn EquipHost) {
    const STEPS: u8 = 12;
    const BAR_LINES: u16 = 0x7400;
    const BAR_COLUMN: u8 = 0x68;
    const BAR_LINE: u8 = 0x12;
    if state.member_last_scroll == 0 {
        host.menu_task_stop(1u16 << SLOT_BAR);
        return;
    }
    let end = state.member_last_scroll.wrapping_mul(STEPS);
    state.second_hand.scroll_bar_end = end;
    state.second_hand.scroll_bar_step = BAR_LINES / u16::from(end);
    state.second_hand.scroll_bar_column = BAR_COLUMN;
    state.second_hand.scroll_bar_line = BAR_LINE;
    state.second_hand.scroll_bar_position = state.member_scroll.wrapping_mul(STEPS);
    host.menu_start_scroll_bar(state);
}

/// `MenuDrawMembers`, `MenuDrawEmptyWindow`: writes into the windows of the
/// characters on the screen, from the first one the list shows.
pub fn menu_draw_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn EquipHost,
) {
    for n in 0..usize::from(MEMBERS_IN_SIGHT) {
        let at = menu_at(0, 0, n * MEMBER_ROWS);
        text.member_row = state
            .member_scroll
            .wrapping_add(u8::try_from(n).unwrap_or(u8::MAX));
        if n != 0 && text.member_row >= text.members_shown_count {
            return;
        }
        if menu_copy_chosen_member(game, text) {
            menu_draw_member_window(state, text, at, host);
        } else {
            state.base = at;
            host.menu_commands_run(
                state,
                text,
                crate::data::tables::enums::MenuList::EmptyWindow as usize,
            );
        }
    }
}

/// `MenuNameAndColour`: chooses the sign of a character's weapon, and the
/// colour of his hit points.
pub fn menu_name_and_colour(text: &mut MenuTextState) {
    const FEW: u8 = LOOK_FIRST_PALETTE;
    const FIRST_WEAPON: u16 = 0x20;
    let index = usize::from(text.member_copy.number % CHARACTERS as u8);
    text.text_sign = menu_cell(FIRST_WEAPON + index as u16, 0);
    let low = text.low_hit_points.get(index).copied().unwrap_or(0);
    text.hit_points_look = if low >= text.member_copy.hp { FEW } else { 0 };
}

/// `MenuDrawMemberWindow`: writes a character's name and points into a window.
pub fn menu_draw_member_window(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    host: &mut dyn EquipHost,
) {
    menu_name_and_colour(text);
    state.base = at;
    host.menu_commands_run(
        state,
        text,
        crate::data::tables::enums::MenuList::MemberWindow as usize,
    );
}

/// `MenuShowMember`: shows another character on the equipment screen.
#[allow(clippy::too_many_arguments)]
pub fn menu_show_member(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    menu_show_member_values(state, text, game, picture, tables, host);
    let at = menu_at(0, 0, 0);
    menu_draw_member_window(state, text, at, host);
}

/// `MenuDrawElement`: draws the picture of a character's kind of magic beside
/// his face.
fn menu_draw_element(
    state: &mut MenuState,
    text: &MenuTextState,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
) {
    const COLUMN: usize = 22;
    const ROW: usize = 3;
    const ROWS: u8 = 2;
    const NONE: u8 = 0xFF;
    const PICTURES: [u8; CHARACTERS] = [0, 2, 3, NONE, 2, NONE, 1];
    let at = menu_at(0, COLUMN, ROW);
    let columns = if text.jp { 2u8 } else { 6u8 };
    let colours = if text.jp { 8usize } else { 16usize };
    let which = PICTURES[usize::from(text.member_copy.number % CHARACTERS as u8)];
    if which == NONE {
        crate::menu::tile_blocks::menu_fill_box(state, at, columns, ROWS, Cell::default());
        return;
    }
    let Some(shown) = tables.element_pictures.get(usize::from(which)).copied() else {
        return;
    };
    let count = usize::from(columns) * usize::from(ROWS);
    for n in 0..count {
        let index = at.wrapping_add(
            ((n / usize::from(columns)) * MENU_ROW + n % usize::from(columns)) as u16,
        );
        if let Some(cell) = state.cell_mut(index) {
            *cell = menu_cell(shown.tile.wrapping_add(n as u16), shown.look);
        }
    }
    let first = if text.jp { 40usize } else { 96usize };
    let start = usize::from(which) * colours;
    menu_colours(
        picture,
        first,
        tables
            .element_colours
            .get(start..start + colours)
            .unwrap_or(&[]),
    );
}

/// `MenuShowMemberValues`: shows the values of the character under the hand,
/// what he wears, his face and his kind of magic.
#[allow(clippy::too_many_arguments)]
pub fn menu_show_member_values(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const FACE_COLUMN: usize = 15;
    const FACE_ROW: usize = 3;
    const FACE_PALETTE: u8 = 3;
    const WORN_ROW: usize = 10;
    time_write(state, text, game);
    text.member_row = state.member_cursor.wrapping_add(state.member_scroll);
    let _ = menu_copy_chosen_member(game, text);
    menu_update_member_values(
        game,
        text,
        tables.item_facts,
        tables.figure_raises,
        tables.bare_hand_attack,
    );
    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::EquipValues as usize);
    let worn_at = menu_at(0, if text.jp { 20 } else { 17 }, WORN_ROW);
    menu_draw_worn(state, text, worn_at, tables.item_names);
    let face_at = menu_at(0, FACE_COLUMN, FACE_ROW);
    let character = text.member_copy.number;
    host.menu_show_face(state, picture, face_at, character, FACE_PALETTE);
    menu_draw_element(state, text, picture, tables);
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuMarkMember`, `MenuColourWindow`: shows the chosen one of the three
/// windows bright and the others dull, frames and letters alike.
pub fn menu_mark_member(state: &mut MenuState, text: &MenuTextState) {
    const DULL: u8 = 4 * LOOK_FIRST_PALETTE;
    for n in 0..usize::from(MEMBERS_IN_SIGHT) {
        let row = WINDOW_ROW + n * MEMBER_ROWS;
        let look = if n == usize::from(state.member_cursor) {
            0
        } else {
            DULL
        };
        crate::menu::tile_blocks::menu_text_rows_colour(
            state,
            menu_at(0, WINDOW_COLUMN, row),
            WINDOW_COLUMNS,
            MEMBER_ROWS as u8,
            look,
        );
        crate::menu::tile_blocks::menu_text_rows_colour(
            state,
            menu_at(1, WINDOW_COLUMN, row),
            WINDOW_COLUMNS,
            MEMBER_ROWS as u8,
            look,
        );
    }
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::items::ItemFacts;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: usize,
        faces: usize,
    }
    impl EquipHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {
            self.commands += 1;
        }
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &Game,
            _resources: &mut VideoResources,
            _item: u8,
        ) {
        }
        fn menu_show_face(
            &mut self,
            _state: &mut MenuState,
            _picture: &mut Picture,
            _at: u16,
            _character: u8,
            _palette: u8,
        ) {
            self.faces += 1;
        }
    }

    #[test]
    fn panel_values_colours_and_drawing_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            members_shown_count: 2,
            party_count: 2,
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        let mut picture = Picture::new();
        picture.colours[0] = 0x7FFF;
        menu_halve_colours(&mut picture, DULL_COLOURS);
        assert_eq!(picture.colours[DULL_COLOURS], half_as_bright(0x7FFF));
        state.member_cursor = 5;
        state.member_scroll = 3;
        let facts = vec![ItemFacts::default(); 242];
        let names = vec![[0u8; NAME_ROW]; 242];
        let blocks = BlockSet::from_parts(vec![0, 0], &[]);
        let tables = EquipTables {
            item_facts: &facts,
            figure_raises: &[],
            bare_hand_attack: &[],
            item_names: &names,
            place_names: &blocks,
            element_pictures: &[],
            element_colours: &[],
        };
        let mut host = Host {
            commands: 0,
            faces: 0,
        };
        menu_equip_show_panel(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &tables,
            &[1, 2, 3, 4],
            &mut host,
        );
        assert_eq!(state.member_cursor, 1);
        assert_eq!(state.member_scroll, 0);
        assert_eq!(state.cursor.menu_cursor, 1);
        assert_eq!(state.lines_on, ALL_BUT_SHADING);
        assert_eq!(host.faces, 1);
        assert!(host.commands >= 2);
        assert_eq!(picture.colours[NUMBER_COLOURS], 1);
        menu_show_member(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &tables,
            &mut host,
        );
        assert_eq!(host.faces, 2);
        menu_equip_return_to_panel(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &vec![7u16; 256],
        );
        assert_eq!(picture.colours[HELP_COLOURS], 7);
    }
}
