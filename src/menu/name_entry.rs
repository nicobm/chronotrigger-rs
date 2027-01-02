//! `name_entry.c`: entering a character's name: the letters on the screen and
//! the hand among them, the name as it grows, and the test of the finished
//! one. A name can be typed too.

use crate::data::tables::menus::{
    NAME_COLUMNS_ENGLISH, NAME_COLUMNS_JAPANESE, NAME_LETTER_ROWS,
};
use crate::data::tables::{NAME_LETTERS, NAMES};
use crate::input::typing::{TypingState, TYPED_DONE, TYPED_ERASE};
use crate::input::BUTTON_START;
use crate::menu::pad_cursor::menu_sprite_show;
use crate::menu::picture_transfers::{menu_build_window_shading, menu_lines_put, menu_shift_columns};
use crate::menu::text_codes::{menu_letter_write, MenuTextState};
use crate::menu::{
    menu_at, menu_show, MenuPart, MenuState, GOES_DOWN, GOES_LEFT, GOES_RIGHT, GOES_UP,
    LETTER_BLANK, LOOK_FIRST_PALETTE, LOOK_IN_FRONT, LOOK_VFLIP, MENU_ROW, SCROLL_TOP,
    SHIFTS_THIRD, SPRITE_TILE_ARROW, SPRITE_TILE_HAND,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::system::language::language_name_given;
use crate::video::picture::{Picture, SCREEN_COLUMNS, SHOW_1, SHOW_2, SHOW_SPRITES};

pub const NAME_LETTER_DOTS: i32 = 16;
pub const LETTERS_MOST: usize = NAME_LETTERS - 1;
pub const STEP_LETTERS: u8 = 1;
pub const STEP_MODE: u8 = 2;
const MARK_ABOVE: usize = 0;
const MARK_BELOW: usize = 1;
const HAND_BEHIND_NOTICE: usize = 2;
const LINES_OF_LETTERS: u8 = 0x1D;
const LINES_NOTICE_PLACE: u8 = 5;
const LINES_NOTICE_LAYERS: u8 = 6;
const LINES_WITH_NOTICE: u8 =
    LINES_OF_LETTERS | (1 << LINES_NOTICE_PLACE) | (1 << LINES_NOTICE_LAYERS);
const PAGE_LINES: i16 = 128;
const PAGE_FRAMES: u8 = 32;
const SCREEN_LEAVE: u8 = 15;

/// The name-entry screen's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuNameState {
    pub name_letter_column: u8,
    pub name_letter_row: u8,
    pub name_letter_page: u8,
    pub name_length: u8,
}

/// What entering a name asks of the buttons, cursor, text and picture.
pub trait NameHost {
    fn menu_commands_run(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        list: usize,
    );
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool;
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
    fn menu_start_fade_in(&mut self, state: &mut MenuState);
    fn menu_mode_draw(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &Game,
        picture: &mut Picture,
    );
    fn menu_write_notice(
        &mut self,
        state: &mut MenuState,
        text: &MenuTextState,
        game: &Game,
    );
    fn menu_show_face(
        &mut self,
        state: &mut MenuState,
        picture: &mut Picture,
        at: u16,
        character: u8,
        palette: u8,
    );
}

pub const fn name_letter_columns(jp: bool) -> u8 {
    if jp {
        NAME_COLUMNS_JAPANESE as u8
    } else {
        NAME_COLUMNS_ENGLISH as u8
    }
}

pub fn name_letter_x(column: u8, jp: bool) -> i32 {
    (if jp { 0x14 } else { 0x24 }) + i32::from(column) * NAME_LETTER_DOTS
}

pub fn name_letter_y(row: u8, jp: bool) -> i32 {
    (if jp { 0x57 } else { 0x53 }) + i32::from(row) * NAME_LETTER_DOTS
}

fn show_page(state: &mut MenuState, text: &MenuTextState, picture: &mut Picture) {
    const ENGLISH_SCROLL: i16 = 3;
    picture.layer[0].scroll_y = if text.jp {
        SCROLL_TOP + i16::from(state.name.name_letter_page) * PAGE_LINES
    } else {
        ENGLISH_SCROLL
    };
}

fn hand_on_letter(state: &mut MenuState, text: &MenuTextState) {
    if let Some(place) = state.hand_places.first_mut() {
        place.x = name_letter_x(state.name.name_letter_column, text.jp) as u8;
        place.y = name_letter_y(state.name.name_letter_row, text.jp) as u8;
    }
}

fn move_row(state: &mut MenuState, text: &MenuTextState, way: i32) -> bool {
    let row = i32::from(state.name.name_letter_row) + way;
    if row >= 0 && row < NAME_LETTER_ROWS as i32 {
        state.name.name_letter_row = row as u8;
        return false;
    }
    if !text.jp {
        state.name.name_letter_row = if way < 0 {
            (NAME_LETTER_ROWS - 1) as u8
        } else {
            0
        };
        return false;
    }
    let page = u8::from(way > 0);
    if state.name.name_letter_page == page {
        return false;
    }
    state.name.name_letter_page = page;
    state.name.name_letter_row = if way > 0 {
        0
    } else {
        (NAME_LETTER_ROWS - 1) as u8
    };
    true
}

fn move_column(state: &mut MenuState, text: &MenuTextState, way: i32) {
    let columns = i32::from(name_letter_columns(text.jp));
    let column = i32::from(state.name.name_letter_column);
    state.name.name_letter_column = (column + columns + way).rem_euclid(columns) as u8;
}

fn turn_page(state: &mut MenuState, text: &mut MenuTextState, picture: &mut Picture, host: &mut dyn NameHost) -> bool {
    if !text.jp {
        return false;
    }
    state.cursor.list_top = state.second_hand.scroll_bar_position;
    if !host.menu_page_list(state) {
        return false;
    }
    state.name.name_letter_page = u8::from(state.cursor.list_top != 0);
    show_page(state, text, picture);
    true
}

fn menu_name_move(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    host: &mut dyn NameHost,
) -> bool {
    let column = state.name.name_letter_column;
    let row = state.name.name_letter_row;
    let mut other_page = false;
    if turn_page(state, text, picture, host) {
        host.menu_cursor_sound(state);
        return false;
    }
    match state.cursor.direction_number {
        GOES_LEFT => move_column(state, text, -1),
        GOES_RIGHT => move_column(state, text, 1),
        GOES_UP => other_page = move_row(state, text, -1),
        GOES_DOWN => other_page = move_row(state, text, 1),
        _ => {}
    }
    if column != state.name.name_letter_column
        || row != state.name.name_letter_row
        || other_page
    {
        host.menu_cursor_sound(state);
    }
    other_page
}

#[derive(Clone, Copy, Debug, Default)]
struct NameScrollKeep {
    left: u8,
}

/// `MenuNameScroll`: glides the Japanese letters from one page to the other, four
/// lines a frame.
fn menu_name_scroll(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &MenuTextState,
    picture: &mut Picture,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const LINES_A_FRAME: i16 = PAGE_LINES / PAGE_FRAMES as i16;
    const HAND_LINES: i32 = (NAME_LETTER_ROWS as i32 - 1) * NAME_LETTER_DOTS;
    let (mut at, mut keep) = chain.enter::<NameScrollKeep>();
    let way = if state.name.name_letter_page != 0 { 1 } else { -1 };
    if at == BEGIN {
        keep.left = PAGE_FRAMES;
        at = GLIDING;
    }
    if at == GLIDING {
        keep.left = keep.left.wrapping_sub(1);
        state.second_hand.scroll_bar_position = state
            .second_hand
            .scroll_bar_position
            .wrapping_add(way as u8);
        show_page(state, text, picture);
        picture.layer[0].scroll_y = picture
            .layer[0]
            .scroll_y
            .wrapping_sub(way * i16::from(keep.left) * LINES_A_FRAME);
        if let Some(place) = state.hand_places.first_mut() {
            place.y = (name_letter_y(state.name.name_letter_row, text.jp)
                + i32::from(way) * i32::from(keep.left) * HAND_LINES / i32::from(PAGE_FRAMES))
                as u8;
        }
    }
    let flow = if keep.left != 0 { flow_wait() } else { flow_done() };
    chain.leave(at, keep, flow)
}

/// `MenuNameMark`: shows the name, and two marks above and below where its
/// next letter goes.
fn menu_name_mark(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    host: &mut dyn NameHost,
) {
    const X: i32 = 0x9C;
    const ABOVE_Y: i32 = 0x16;
    const BELOW_Y: i32 = 0x2E;
    const LETTER_DOTS: i32 = 8;
    let at = if state.name.name_length < LETTERS_MOST as u8 {
        i32::from(state.name.name_length)
    } else {
        (LETTERS_MOST - 1) as i32
    };
    host.menu_commands_run(state, text, 59);
    menu_sprite_show(
        picture,
        MARK_ABOVE,
        X + at * LETTER_DOTS,
        ABOVE_Y,
        SPRITE_TILE_ARROW,
        LOOK_VFLIP,
    );
    menu_sprite_show(
        picture,
        MARK_BELOW,
        X + at * LETTER_DOTS,
        BELOW_Y,
        SPRITE_TILE_ARROW,
        0,
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuNameEnter`: puts a letter behind the name.
fn menu_name_enter(state: &mut MenuState, text: &mut MenuTextState, letter: u8) {
    if state.name.name_length >= LETTERS_MOST as u8 {
        state.name.name_length = (LETTERS_MOST - 1) as u8;
    }
    let at = usize::from(state.name.name_length);
    if let Some(slot) = text.text_entered_name.get_mut(at) {
        *slot = letter;
    }
    state.name.name_length = state.name.name_length.wrapping_add(1);
}

fn letter_under_hand(
    state: &MenuState,
    text: &MenuTextState,
    menu_name_letters: &[u8],
) -> u8 {
    let columns = usize::from(name_letter_columns(text.jp));
    let index = (usize::from(state.name.name_letter_page) * NAME_LETTER_ROWS
        + usize::from(state.name.name_letter_row))
        * columns
        + usize::from(state.name.name_letter_column);
    menu_name_letters.get(index).copied().unwrap_or(LETTER_BLANK)
}

fn take_letter_away(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn NameHost,
) {
    if state.name.name_length != 0 {
        state.name.name_length = state.name.name_length.wrapping_sub(1);
        let at = usize::from(state.name.name_length);
        if let Some(slot) = text.text_entered_name.get_mut(at) {
            *slot = LETTER_BLANK;
        }
        host.menu_cursor_sound(state);
    }
}

/// `MenuNameButtons`: enters the letter under the hand, or takes the last
/// one away.
fn menu_name_buttons(
    state: &mut MenuState,
    text: &mut MenuTextState,
    menu_name_letters: &[u8],
    host: &mut dyn NameHost,
) {
    if state.cursor.menu_buttons & crate::menu::MENU_CONFIRM != 0 {
        let letter = letter_under_hand(state, text, menu_name_letters);
        menu_name_enter(state, text, letter);
        host.menu_cursor_sound(state);
    } else if state.cursor.menu_buttons & crate::menu::MENU_CANCEL != 0 {
        take_letter_away(state, text, host);
    }
}

/// `letter_typed`: the number of a letter or sign that was typed; LETTER_BLANK
/// when no name can have it.
#[must_use]
pub fn letter_typed(typed: char) -> u8 {
    const CAPITALS: u8 = 0xA0;
    const SMALL: u8 = 0xBA;
    const FIGURES: u8 = 0xD4;
    const SIGNS: [(char, u8); 14] = [
        ('!', 0xDE),
        ('?', 0xDF),
        ('/', 0xE0),
        (':', 0xE3),
        ('&', 0xE4),
        ('(', 0xE5),
        (')', 0xE6),
        ('\'', 0xE7),
        ('.', 0xE8),
        (',', 0xE9),
        ('=', 0xEA),
        ('-', 0xEB),
        ('+', 0xEC),
        ('%', 0xED),
    ];
    if typed.is_ascii_uppercase() {
        return CAPITALS + (typed as u8 - b'A');
    }
    if typed.is_ascii_lowercase() {
        return SMALL + (typed as u8 - b'a');
    }
    if typed.is_ascii_digit() {
        return FIGURES + (typed as u8 - b'0');
    }
    for (sign, letter) in SIGNS {
        if sign == typed {
            return letter;
        }
    }
    LETTER_BLANK
}

fn take_typing(
    state: &mut MenuState,
    text: &mut MenuTextState,
    typing: &mut TypingState,
    host: &mut dyn NameHost,
) -> bool {
    loop {
        let typed = typing.next_letter();
        if typed == '\0' {
            return false;
        }
        if typed == TYPED_DONE {
            return true;
        }
        let letter = letter_typed(typed);
        if typed == TYPED_ERASE {
            take_letter_away(state, text, host);
        } else if letter != LETTER_BLANK && !text.jp {
            if state.name.name_length == 0 {
                for slot in text.text_entered_name.iter_mut().take(LETTERS_MOST) {
                    *slot = LETTER_BLANK;
                }
            }
            menu_name_enter(state, text, letter);
            host.menu_cursor_sound(state);
        }
    }
}

fn anything_typed(typing: &mut TypingState) -> bool {
    let mut any = false;
    loop {
        let typed = typing.next_letter();
        if typed == '\0' {
            return any;
        }
        any = true;
    }
}

/// `MenuNameTrim`: copies the name without the blanks at its beginning and
/// end; those inside stay. Only the game's own blank letter is trimmed: a
/// letter taken away is written as `0xFF` and in English stays as an ordinary
/// letter at the end.
pub fn menu_name_trim(_state: &MenuState, text: &MenuTextState, jp: bool) -> [u8; NAME_LETTERS] {
    const BLANK_EN: u8 = 0xEF;
    const BLANK_JP: u8 = 0xFF;
    let blank = if jp { BLANK_JP } else { BLANK_EN };
    let mut buffer = text.text_entered_name;
    for at in (0..NAME_LETTERS).rev() {
        let letter = buffer.get(at).copied().unwrap_or(0);
        if letter != 0 {
            if letter != blank {
                break;
            }
            if let Some(slot) = buffer.get_mut(at) {
                *slot = 0;
            }
        }
    }
    let mut name = [0u8; NAME_LETTERS];
    let mut length = 0usize;
    let mut skip = blank;
    let mut at = 0usize;
    while at < LETTERS_MOST {
        let letter = buffer.get(at).copied().unwrap_or(0);
        if letter == 0 {
            break;
        }
        if letter != skip {
            if let Some(slot) = name.get_mut(length) {
                *slot = letter;
            }
            length += 1;
            if jp {
                skip = skip.wrapping_add(1);
            } else {
                skip = 0;
            }
        }
        at += 1;
    }
    name
}

/// `MenuNameTaken`: says whether any of the eight names is the same. The
/// character's old name was emptied first by the original, so the old name
/// itself does not count.
#[must_use]
pub fn menu_name_taken(game: &Game, name: &[u8; NAME_LETTERS], _member_row: u8) -> bool {
    for existing in game.names.iter().take(NAMES) {
        let mut n = 0usize;
        while n < LETTERS_MOST && name[n] == existing[n] && name[n] != 0 {
            n += 1;
        }
        if n == LETTERS_MOST || name[n] == existing[n] {
            return true;
        }
    }
    false
}

fn menu_name_finish(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    host: &mut dyn NameHost,
) {
    let member_row = text.member_row;
    // The original empties the old name before testing the new one, so a
    // refused name has already lost the character's old one.
    if let Some(slot) = game.names.get_mut(usize::from(member_row))
        && let Some(first) = slot.get_mut(0)
    {
        *first = 0;
    }
    let name = menu_name_trim(state, text, text.jp);
    if menu_name_taken(game, &name, member_row) {
        host.menu_sound_one(state);
        return;
    }
    if name[0] == 0 {
        return;
    }
    if let Some(slot) = game.names.get_mut(usize::from(member_row)) {
        *slot = name;
    }
    language_name_given(game, usize::from(member_row));
    state.menu_screen = SCREEN_LEAVE;
    state.menu_step = 0;
}

/// `MenuNameMakeTable`, `MenuNameMakePage`: writes the letters that a name
/// can have, each two columns and two rows from the next.
fn write_letters(
    state: &mut MenuState,
    text: &mut MenuTextState,
    menu_name_letters: &[u8],
) {
    const FIRST_ROW: usize = 11;
    const APART: usize = 2;
    let rows = (if text.jp { 2 } else { 1 }) * NAME_LETTER_ROWS;
    let column = if text.jp { 4 } else { 6 };
    let columns = usize::from(name_letter_columns(text.jp));
    text.letter_look = 0;
    let mut index = 0usize;
    for row in 0..rows {
        let mut at = menu_at(0, column, FIRST_ROW + row * APART);
        for _ in 0..columns {
            let letter = menu_name_letters.get(index).copied().unwrap_or(LETTER_BLANK);
            index += 1;
            at = menu_letter_write(state, text, at, letter, 0);
            at = menu_letter_write(state, text, at, LETTER_BLANK, 0);
        }
    }
}

fn start_arrows(state: &mut MenuState, text: &MenuTextState, host: &mut dyn NameHost) {
    const COLUMN: u8 = 0xDD;
    const LINE: u8 = 0x48;
    const STEP: u16 = 0x03C0;
    if !text.jp {
        return;
    }
    state.cursor.list_top = 0;
    state.cursor.list_rows_shown = PAGE_FRAMES;
    state.cursor.list_last_top = PAGE_FRAMES;
    state.cursor.list_first_cursor = 0;
    state.cursor.list_last_cursor = 0;
    state.second_hand.scroll_bar_position = 0;
    state.second_hand.scroll_bar_end = PAGE_FRAMES;
    state.second_hand.scroll_bar_step = STEP;
    state.second_hand.scroll_bar_column = COLUMN;
    state.second_hand.scroll_bar_line = LINE;
    host.menu_start_scroll_bar(state);
}

fn layers_below_notice(state: &mut MenuState) {
    const ABOVE_AND_NOTICE: u8 = 2;
    const LETTER_LINES: u8 = 64;
    const LAST_LINES: u8 = 16;
    let mut below = crate::data::tables::menus::RunList {
        count: 2,
        ..crate::data::tables::menus::RunList::default()
    };
    below.run[0] = crate::data::tables::menus::LineRun {
        lines: LETTER_LINES,
        each: false,
        value: [i16::from(SHOW_1 | SHOW_2 | SHOW_SPRITES), 0, 0, 0],
    };
    below.run[1] = crate::data::tables::menus::LineRun {
        lines: LAST_LINES,
        each: false,
        value: [i16::from(SHOW_2 | SHOW_SPRITES), 0, 0, 0],
    };
    menu_lines_put(
        state,
        LINES_NOTICE_LAYERS,
        ABOVE_AND_NOTICE,
        &below,
        below.count,
    );
}

fn hand_behind_notice(state: &mut MenuState, text: &MenuTextState, picture: &mut Picture) {
    state.cursor.cursor_hidden = true;
    let place = state.hand_places.first().copied().unwrap_or_default();
    let _ = text;
    menu_sprite_show(
        picture,
        HAND_BEHIND_NOTICE,
        i32::from(place.x),
        i32::from(place.y),
        SPRITE_TILE_HAND,
        0,
    );
}

/// `MenuNameDraw`: draws the screen for a name: the letters, the character's
/// face, the name as it is, and the marks where the next letter goes.
#[allow(clippy::too_many_arguments)]
pub fn menu_name_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    menu_name_letters: &[u8],
    host: &mut dyn NameHost,
) {
    const FACE_COLUMN: usize = 11;
    const FACE_ROW: usize = 2;
    const FACE_PALETTE: u8 = 5;
    const STANDS_STILL: i16 = 0x1F0;
    state.cursor.menu_cursor = 0;
    state.name.name_length = 0;
    state.name.name_letter_column = 0;
    state.name.name_letter_row = 0;
    state.name.name_letter_page = 0;
    host.menu_commands_run(state, text, 58);
    layers_below_notice(state);
    write_letters(state, text, menu_name_letters);
    show_page(state, text, picture);
    hand_on_letter(state, text);
    picture.layer[2].scroll_y = STANDS_STILL;
    menu_shift_columns(
        state,
        SHIFTS_THIRD,
        false,
        0,
        SCREEN_COLUMNS as u8,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    let face_at = menu_at(0, FACE_COLUMN, FACE_ROW);
    let member = text.member_row;
    host.menu_show_face(state, picture, face_at, member, FACE_PALETTE);
    start_arrows(state, text, host);
    let entered = game
        .names
        .get(usize::from(text.member_row))
        .copied()
        .unwrap_or([0; NAME_LETTERS]);
    text.text_entered_name = entered;
    menu_build_window_shading(state);
    host.menu_write_notice(state, text, game);
    menu_show(state, MenuPart::Layer1, text.jp);
    menu_show(state, MenuPart::Layer2, text.jp);
    menu_show(state, MenuPart::Layer3Title, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    menu_name_mark(state, text, picture, host);
    state.lines_on = LINES_OF_LETTERS;
    if !game.begun {
        state.second_hand.scroll_bar_off = true;
        state.lines_on = LINES_WITH_NOTICE;
        hand_behind_notice(state, text, picture);
    }
    game.begun = true;
    let _ = (LOOK_FIRST_PALETTE, LOOK_IN_FRONT, MENU_ROW);
}

/// `MenuNameShow`: draws the screen for a name and has it come up out of the
/// dark.
#[allow(clippy::too_many_arguments)]
pub fn menu_name_show(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    menu_name_letters: &[u8],
    host: &mut dyn NameHost,
) -> Flow {
    menu_name_draw(state, text, game, picture, menu_name_letters, host);
    state.menu_step = state.menu_step.wrapping_add(1);
    host.menu_start_fade_in(state);
    flow_done()
}

/// `MenuNameStart`: step 0 of the screen for a name.
#[allow(clippy::too_many_arguments)]
pub fn menu_name_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    menu_name_letters: &[u8],
    host: &mut dyn NameHost,
) -> Flow {
    if !game.begun && text.member_row == 0 {
        host.menu_mode_draw(state, text, game, picture);
        state.menu_step = STEP_MODE;
        host.menu_start_fade_in(state);
        return flow_done();
    }
    game.begun = true;
    menu_name_show(state, text, game, picture, menu_name_letters, host)
}

/// `MenuNameNoticeStep`: the step in which the notice is read.
#[allow(clippy::too_many_arguments)]
pub fn menu_name_notice_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    typing: &mut TypingState,
    host: &mut dyn NameHost,
) -> Flow {
    let typed = anything_typed(typing);
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons == 0 && state.pad_new == 0 && !typed {
        hand_behind_notice(state, text, picture);
        return flow_done();
    }
    host.menu_cursor_sound(state);
    if let Some(sprite) = picture.sprites.get_mut(HAND_BEHIND_NOTICE) {
        sprite.shown = false;
    }
    state.lines_on = LINES_OF_LETTERS;
    state.second_hand.scroll_bar_off = false;
    state.menu_step = STEP_LETTERS;
    flow_done()
}

/// `MenuNameStep`: the step in which the name is entered, letter by letter or
/// typed.
#[allow(clippy::too_many_arguments)]
pub fn menu_name_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    menu_name_letters: &[u8],
    typing: &mut TypingState,
    host: &mut dyn NameHost,
) -> Flow {
    const ASK: u16 = 0;
    const OTHER_PAGE: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let mut scrolled = at == OTHER_PAGE;
    if at == ASK {
        host.menu_read_buttons(state);
        if menu_name_move(state, text, picture, host) {
            at = OTHER_PAGE;
            scrolled = true;
        }
        hand_on_letter(state, text);
    }
    if at == OTHER_PAGE && menu_name_scroll(chain, state, text, picture) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    // In the frame the Japanese letters change page the original leaves A
    // wide, so confirm and cancel are not seen.
    if !scrolled {
        menu_name_buttons(state, text, menu_name_letters, host);
    }
    let finished = take_typing(state, text, typing, host) || state.pad_new & BUTTON_START != 0;
    menu_name_mark(state, text, picture, host);
    if finished {
        menu_name_finish(state, text, game, host);
    }
    chain.leave(at, keep, flow_done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        mode_drawn: bool,
        notices: usize,
        faces: usize,
        buttons: u8,
        direction: u8,
        cancel_on_leave: bool,
    }
    impl NameHost for Host {
        fn menu_commands_run(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            list: usize,
        ) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
            state.cursor.direction_number = self.direction;
            if self.cancel_on_leave && state.leave_button_held {
                state.cursor.menu_buttons |= crate::menu::MENU_CANCEL;
            }
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool {
            false
        }
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_start_fade_in(&mut self, _state: &mut MenuState) {}
        fn menu_mode_draw(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &Game,
            _picture: &mut Picture,
        ) {
            self.mode_drawn = true;
        }
        fn menu_write_notice(
            &mut self,
            _state: &mut MenuState,
            _text: &MenuTextState,
            _game: &Game,
        ) {
            self.notices += 1;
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
    fn name_entry_letters_trim_taken_and_step_work() {
        assert_eq!(letter_typed('A'), 0xA0);
        assert_eq!(letter_typed('a'), 0xBA);
        assert_eq!(letter_typed('0'), 0xD4);
        assert_eq!(letter_typed('!'), 0xDE);
        assert_eq!(letter_typed(' '), LETTER_BLANK);
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = Game::default();
        let mut text = MenuTextState {
            member_row: 0,
            ..MenuTextState::default()
        };
        let letters = vec![0x41u8; 8 * 10];
        let mut host = Host {
            commands: Vec::new(),
            mode_drawn: false,
            notices: 0,
            faces: 0,
            buttons: crate::menu::MENU_CONFIRM,
            direction: 0,
            cancel_on_leave: false,
        };
        game.begun = true;
        let flow = menu_name_start(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &letters,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.faces, 1);
        assert_eq!(host.notices, 1);
        menu_name_enter(&mut state, &mut text, 0x41);
        menu_name_enter(&mut state, &mut text, 0x42);
        let name = menu_name_trim(&state, &text, false);
        assert_eq!(&name[..3], &[0x41, 0x42, 0]);
        text.text_entered_name = [0x41, 0, 0, 0, 0, 0];
        game.names[1] = [0x41, 0x42, 0, 0, 0, 0];
        assert!(menu_name_taken(&game, &name, 0));
        let mut typing = TypingState::default();
        state.pad_new = BUTTON_START;
        let mut chain = FlowChain::new();
        let flow = menu_name_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &letters,
            &mut typing,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_screen, SCREEN_LEAVE);
    }

    #[test]
    fn original_english_cancel_blank_and_refused_old_name() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut picture = Picture::new();
        let letters = vec![0x41u8; 80];
        let mut typing = TypingState::default();
        let mut host = Host {
            commands: Vec::new(),
            mode_drawn: false,
            notices: 0,
            faces: 0,
            buttons: 0,
            direction: crate::menu::GOES_NOWHERE,
            cancel_on_leave: false,
        };

        menu_name_enter(&mut state, &mut text, 0x41);
        menu_name_enter(&mut state, &mut text, 0x42);
        take_letter_away(&mut state, &mut text, &mut host);
        assert_eq!(state.name.name_length, 1);
        assert_eq!(text.text_entered_name[1], 0xFF);
        let trimmed = menu_name_trim(&state, &text, false);
        // The taken-away letter stays as 0xFF at the end in English.
        assert_eq!(&trimmed[..3], &[0x41, 0xFF, 0]);

        state.name.name_length = 1;
        text.text_entered_name = [0x41, 0, 0, 0, 0, 0];
        take_letter_away(&mut state, &mut text, &mut host);
        let trimmed = menu_name_trim(&state, &text, false);
        assert_eq!(trimmed[0], 0xFF);
        game.names[0] = [0x50, 0x51, 0, 0, 0, 0];
        text.text_entered_name = [0xFF, 0, 0, 0, 0, 0];
        menu_name_finish(&mut state, &text, &mut game, &mut host);
        assert_eq!(game.names[0][0], 0xFF);

        // A refused duplicate has already emptied the old name.
        game.names[0] = [0x41, 0x42, 0, 0, 0, 0];
        game.names[1] = [0x41, 0x42, 0, 0, 0, 0];
        text.text_entered_name = [0x41, 0x42, 0, 0, 0, 0];
        state.menu_screen = 0;
        menu_name_finish(&mut state, &text, &mut game, &mut host);
        assert_eq!(game.names[0][0], 0);
        assert_ne!(state.menu_screen, SCREEN_LEAVE);
        let _ = (&mut typing, &letters, &mut picture);
    }

    #[test]
    fn original_japanese_page_scroll_skips_confirm_and_start_cancel_deletes() {
        let mut resources = VideoResources::new();
        let letters = vec![0x41u8; 8 * 12 * 2];

        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            jp: true,
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut typing = TypingState::default();
        let mut host = Host {
            commands: Vec::new(),
            mode_drawn: false,
            notices: 0,
            faces: 0,
            buttons: crate::menu::MENU_CONFIRM,
            direction: GOES_DOWN,
            cancel_on_leave: false,
        };
        state.name.name_letter_row = 7;
        let mut chain = FlowChain::new();
        let mut flow = Flow::Waits;
        for _ in 0..50 {
            flow = menu_name_step(
                &mut chain,
                &mut state,
                &mut text,
                &mut game,
                &mut picture,
                &letters,
                &mut typing,
                &mut host,
            );
            if flow == Flow::Done {
                break;
            }
        }
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.name.name_letter_page, 1);
        assert_eq!(state.name.name_length, 0);
        assert_eq!(text.text_entered_name[0], 0);

        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            jp: true,
            ..MenuTextState::default()
        };
        host.direction = crate::menu::GOES_NOWHERE;
        let mut chain = FlowChain::new();
        menu_name_step(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &letters,
            &mut typing,
            &mut host,
        );
        assert_eq!(state.name.name_length, 1);

        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            text_entered_name: [0x41, 0x42, 0, 0, 0, 0],
            ..MenuTextState::default()
        };
        state.name.name_length = 2;
        state.leave_button_held = true;
        let mut host = Host {
            commands: Vec::new(),
            mode_drawn: false,
            notices: 0,
            faces: 0,
            buttons: 0,
            direction: crate::menu::GOES_NOWHERE,
            cancel_on_leave: true,
        };
        for _ in 0..2 {
            let mut chain = FlowChain::new();
            menu_name_step(
                &mut chain,
                &mut state,
                &mut text,
                &mut game,
                &mut picture,
                &letters,
                &mut typing,
                &mut host,
            );
        }
        assert_eq!(state.name.name_length, 0);
        assert_eq!(text.text_entered_name[0], LETTER_BLANK);
    }
}
