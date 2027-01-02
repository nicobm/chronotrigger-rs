//! `pad_cursor.c`: the menus' hand: its sprite, reading the pad into buttons
//! and directions, and moving from place to place by a table; and lists that
//! are longer than their window.

use crate::input::pads::{
    PadButtons, WORK_CANCEL, WORK_CONFIRM, WORK_PAGE_DOWN, WORK_PAGE_UP,
};
use crate::input::{BUTTON_START, Buttons};
use crate::menu::{
    menu_cell, MenuState, GOES_DOWN, GOES_LEFT, GOES_NOWHERE, GOES_RIGHT, GOES_UP, HAND_EDGE,
    LOOK_HFLIP, LOOK_IN_FRONT, MENU_CONFIRM, MENU_CANCEL, MENU_HANDS, MENU_PAGE_DOWN,
    MENU_PAGE_UP, MENU_SPRITES, PRESSED_DOWN, PRESSED_EDGE, PRESSED_LEFT, PRESSED_RIGHT,
    PRESSED_UP, SPRITES_CLEARED, SPRITE_HAND, SPRITE_TILE_HAND,
};
use crate::system::flow::{flow_wait, Flow};
use crate::video::picture::{Picture, Sprite};

/// The menu hand, its buttons, directions and long-list state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CursorState {
    pub menu_cursor: u8,
    /// The second byte of the cursor word (`menu_cursor + 1`). The original
    /// keeps the previous place here when the hand moves.
    pub menu_cursor_high: u8,
    pub cursor_before: u8,
    /// The byte after `cursor_before` (`$7E:0082`, battle scratch in the
    /// original, which the menus never touch).
    pub cursor_before_high: u8,
    pub cursor_stays: bool,
    pub cursor_hidden: bool,
    pub cursor_mirrored: bool,
    pub menu_buttons: u8,
    pub pressed_directions: u8,
    pub direction_number: u8,
    pub buttons_asked: bool,
    pub list_top: u8,
    pub list_rows_shown: u8,
    pub list_last_top: u8,
    pub list_first_cursor: u8,
    pub list_last_cursor: u8,
    pub list_can_scroll: bool,
    pub step_before: u8,
}

/// `MenuSpriteShow`: one 16-dot sprite, with the look's palette, priority and
/// flips.
pub fn menu_sprite_show(
    picture: &mut Picture,
    sprite: usize,
    x: i32,
    y: i32,
    tile: u16,
    look: u8,
) {
    const FRONT: u8 = 3;
    const BEHIND_LETTERS: u8 = 2;
    let as_cell = menu_cell(tile, look);
    if let Some(slot) = picture.sprites.get_mut(sprite) {
        *slot = Sprite {
            x: x as i16,
            y: y as i16,
            tile,
            palette: as_cell.palette,
            priority: if as_cell.priority != 0 {
                FRONT
            } else {
                BEHIND_LETTERS
            },
            hflip: as_cell.hflip != 0,
            vflip: as_cell.vflip != 0,
            large: true,
            shown: true,
            ..Sprite::default()
        };
    }
}

fn hide_from(picture: &mut Picture, first: usize) {
    for n in first..MENU_SPRITES {
        if let Some(sprite) = picture.sprites.get_mut(n) {
            sprite.shown = false;
        }
    }
}

/// `MenuHideSprites`: takes all the menus' sprites off the screen.
pub fn menu_hide_sprites(picture: &mut Picture) {
    hide_from(picture, 0);
}

/// `MenuCursorDraw`: draws the hand at its place, unless it is to be left out
/// for this once.
fn menu_cursor_draw(state: &mut MenuState, picture: &mut Picture) {
    let place = state
        .hand_places
        .get(usize::from(state.cursor.menu_cursor) % MENU_HANDS)
        .copied()
        .unwrap_or_default();
    let hidden = state.cursor.cursor_hidden;
    state.cursor.cursor_hidden = false;
    if !hidden {
        menu_sprite_show(
            picture,
            usize::from(SPRITE_HAND),
            i32::from(place.x),
            i32::from(place.y),
            SPRITE_TILE_HAND,
            LOOK_IN_FRONT | if state.cursor.cursor_mirrored { LOOK_HFLIP } else { 0 },
        );
    }
}

/// `MenuSpriteTask`, `MenuSpritesClear`: task: takes away, in each frame, the
/// sprites that are shown anew in each, and draws the hand.
pub fn menu_sprite_task(state: &mut MenuState, picture: &mut Picture) -> Flow {
    hide_from(picture, usize::from(SPRITES_CLEARED));
    menu_cursor_draw(state, picture);
    flow_wait()
}

/// `MenuCursorShow`: draws the hand at once, and no other sprite.
pub fn menu_cursor_show(state: &mut MenuState, picture: &mut Picture) {
    menu_hide_sprites(picture);
    state.cursor.cursor_mirrored = false;
    menu_cursor_draw(state, picture);
}

fn way_from(place: &crate::data::tables::menus::HandPlace, direction: u8) -> u8 {
    if direction == GOES_UP {
        place.up
    } else if direction == GOES_DOWN {
        place.down
    } else if direction == GOES_LEFT {
        place.left
    } else {
        place.right
    }
}

/// `MenuCursorMove`, `MenuCursorSet`: moves the hand when a direction is
/// pressed, unless a screen keeps it where it is for this once.
fn menu_cursor_move(state: &mut MenuState, pad_again: Buttons) {
    const DIRECTIONS_SHIFT: u32 = 8;
    const DIRECTIONS: u8 = PRESSED_RIGHT | PRESSED_LEFT | PRESSED_DOWN | PRESSED_UP;
    state.cursor.pressed_directions =
        ((u32::from(pad_again) >> DIRECTIONS_SHIFT) as u8) & DIRECTIONS;
    if state.cursor.pressed_directions == 0 {
        return;
    }
    state.cursor.direction_number = GOES_RIGHT;
    while (state.cursor.pressed_directions >> state.cursor.direction_number) & 1 == 0 {
        state.cursor.direction_number = state.cursor.direction_number.wrapping_add(1);
        if state.cursor.direction_number >= GOES_NOWHERE {
            break;
        }
    }
    if !state.cursor.cursor_stays {
        let place = state
            .hand_places
            .get(usize::from(state.cursor.menu_cursor) % MENU_HANDS)
            .copied()
            .unwrap_or_default();
        let to = way_from(&place, state.cursor.direction_number);
        state.cursor.menu_cursor_high = state.cursor.menu_cursor;
        state.cursor.menu_cursor = to & !HAND_EDGE;
        if to & HAND_EDGE != 0 {
            state.cursor.pressed_directions |= PRESSED_EDGE;
        }
    }
}

/// `MenuReadButtons`: reads the player's wishes for a menu screen: moves the
/// hand and says which buttons were pressed. A finger on the picture counts
/// before the pad; `touch_command` says whether it did.
pub fn menu_read_buttons(
    state: &mut MenuState,
    menu_step: u8,
    buttons: &PadButtons,
    pad_again: Buttons,
    leave_button_held: bool,
    touch_command: bool,
) {
    let new_step = menu_step != state.cursor.step_before;
    state.cursor.step_before = menu_step;
    state.cursor.buttons_asked = true;
    state.cursor.cursor_before = state.cursor.menu_cursor;
    state.cursor.menu_buttons = 0;
    state.cursor.pressed_directions = 0;
    state.cursor.direction_number = GOES_NOWHERE;

    if new_step || !touch_command {
        menu_cursor_move(state, pad_again);
        if !new_step {
            let mut pressed = 0u8;
            if buttons.pressed & WORK_CONFIRM != 0 {
                pressed |= MENU_CONFIRM;
            }
            if buttons.pressed & WORK_CANCEL != 0 {
                pressed |= MENU_CANCEL;
            }
            if buttons.repeating & WORK_PAGE_UP != 0 {
                pressed |= MENU_PAGE_UP;
            }
            if buttons.repeating & WORK_PAGE_DOWN != 0 {
                pressed |= MENU_PAGE_DOWN;
            }
            state.cursor.menu_buttons = pressed;
        }
    }
    state.cursor.cursor_stays = false;
    if leave_button_held {
        state.cursor.menu_buttons |= MENU_CANCEL;
    }
}

/// `MenuListEdge`: says whether a list has to go on because the hand was
/// pushed against its edge.
pub fn menu_list_edge(state: &mut MenuState, pad_now: Buttons, repeat_afresh: &mut bool) -> bool {
    if state.cursor.list_can_scroll {
        if pad_now & BUTTON_START != 0 {
            *repeat_afresh = true;
        }
        return state.cursor.pressed_directions & PRESSED_EDGE != 0;
    }
    if state.cursor.pressed_directions & PRESSED_EDGE != 0 {
        state.cursor.menu_cursor = if state.cursor.pressed_directions & PRESSED_DOWN != 0 {
            state.cursor.list_first_cursor
        } else {
            state.cursor.list_last_cursor
        };
    }
    if state.cursor.menu_cursor > state.cursor.list_last_cursor {
        state.cursor.menu_cursor = state.cursor.list_first_cursor;
    }
    false
}

/// `MenuListSize`: sets a list up by its length: how far it can scroll, where
/// the hand's last place is, and how far the arrows beside it move for a row.
pub fn menu_list_size(state: &mut MenuState, rows_shown: u8, length: u16, bar_lines: u16) {
    let more = if length > u16::from(rows_shown) {
        length - u16::from(rows_shown)
    } else {
        0
    };
    let seen = if more != 0 { rows_shown } else { length as u8 };
    state.cursor.list_rows_shown = rows_shown;
    state.cursor.list_last_cursor = state
        .cursor
        .list_first_cursor
        .wrapping_add(seen.saturating_sub(1));
    state.cursor.list_can_scroll = more != 0;
    state.cursor.list_last_top = more as u8;
    state.second_hand.scroll_bar_end = more as u8;
    state.second_hand.scroll_bar_step = bar_lines.checked_div(more).unwrap_or(0);
}

const _: () = {
    let _ = std::mem::size_of::<CursorState>();
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::HandPlace;
    use crate::video::picture::VideoResources;

    #[test]
    fn sprite_show_cursor_draw_and_read_directions() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        state.hand_places[0] = HandPlace {
            x: 10,
            y: 20,
            up: 1,
            down: 2,
            left: HAND_EDGE | 3,
            right: 4,
        };
        state.hand_places[1] = HandPlace {
            x: 30,
            y: 40,
            ..HandPlace::default()
        };
        state.cursor.menu_cursor = 0;
        menu_cursor_show(&mut state, &mut picture);
        assert!(picture.sprites[usize::from(SPRITE_HAND)].shown);
        assert_eq!(picture.sprites[usize::from(SPRITE_HAND)].x, 10);
        assert_eq!(picture.sprites[usize::from(SPRITE_HAND)].priority, 3);
        assert!(picture.sprites[usize::from(SPRITE_HAND)].large);

        let buttons = PadButtons::default();
        menu_read_buttons(&mut state, 1, &buttons, 0x0100, false, false);
        assert_eq!(state.cursor.menu_cursor, 4);
        assert_eq!(state.cursor.direction_number, GOES_RIGHT);
        assert!(state.cursor.buttons_asked);
        let buttons = PadButtons {
            pressed: WORK_CONFIRM | WORK_CANCEL,
            repeating: WORK_PAGE_UP | WORK_PAGE_DOWN,
            ..PadButtons::default()
        };
        menu_read_buttons(&mut state, 1, &buttons, 0, true, false);
        assert_eq!(
            state.cursor.menu_buttons,
            MENU_CONFIRM | MENU_CANCEL | MENU_PAGE_UP | MENU_PAGE_DOWN
        );
        state.hand_places[4] = HandPlace {
            left: HAND_EDGE | 3,
            ..HandPlace::default()
        };
        menu_read_buttons(&mut state, 1, &PadButtons::default(), 0x0200, false, false);
        assert_eq!(state.cursor.menu_cursor, 3);
        assert_eq!(state.cursor.pressed_directions & PRESSED_EDGE, PRESSED_EDGE);
    }

    #[test]
    fn list_size_and_edge_handle_long_and_short_lists() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        state.cursor.list_first_cursor = 1;
        menu_list_size(&mut state, 10, 25, 240);
        assert!(state.cursor.list_can_scroll);
        assert_eq!(state.cursor.list_last_cursor, 10);
        assert_eq!(state.cursor.list_last_top, 15);
        assert_eq!(state.second_hand.scroll_bar_end, 15);
        assert_eq!(state.second_hand.scroll_bar_step, 16);
        let mut repeat = false;
        state.cursor.pressed_directions = PRESSED_EDGE;
        assert!(menu_list_edge(&mut state, BUTTON_START, &mut repeat));
        assert!(repeat);
        menu_list_size(&mut state, 10, 4, 240);
        assert!(!state.cursor.list_can_scroll);
        assert_eq!(state.cursor.list_last_cursor, 4);
        state.cursor.menu_cursor = 7;
        state.cursor.pressed_directions = PRESSED_EDGE | PRESSED_DOWN;
        assert!(!menu_list_edge(&mut state, 0, &mut repeat));
        assert_eq!(state.cursor.menu_cursor, 1);
        let mut picture = Picture::new();
        menu_sprite_task(&mut state, &mut picture);
        assert!(picture.sprites[usize::from(SPRITE_HAND)].shown);
        let _ = (menu_hide_sprites, flow_wait);
    }
}
