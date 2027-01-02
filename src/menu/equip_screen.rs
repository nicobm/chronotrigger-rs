//! `equip_screen.c`: the steps of the equipment screen: choosing a character,
//! a place to wear something, and the thing to wear.

use crate::menu::bag_items::{
    menu_copy_chosen_member, menu_list_equipment, menu_put_on, worn_item, ItemClass,
};
use crate::menu::equip_choice::{
    class_in_row, menu_equip_draw_list, menu_equip_draw_row, menu_equip_mark_place,
    menu_equip_open_list, menu_equip_open_places, menu_equip_place_name,
    menu_equip_preview_list, menu_equip_try_item, EQUIPMENT_PLACES, EQUIPMENT_ROWS,
};
use crate::menu::equip_drawing::{
    menu_draw_member_window, menu_equip_back_to_members, menu_equip_open, menu_mark_member,
    menu_show_member, menu_show_member_values, EquipHost, EquipTables, MEMBERS_IN_SIGHT,
    MEMBER_ROWS,
};
use crate::menu::equip_opening::{
    menu_equip_close_list, menu_equip_member_down, menu_equip_member_up,
};
use crate::menu::pad_cursor::menu_list_edge;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::{menu_copy, menu_text_rows_colour};
use crate::menu::{
    menu_at, menu_show, MenuPart, MenuState, MENU_CANCEL, MENU_CONFIRM, MENU_PAGE_DOWN,
    MENU_PAGE_UP, NO_ROW, PRESSED_DOWN, PRESSED_EDGE, PRESSED_LEFT, PRESSED_RIGHT, SCROLL_TOP,
    SHIFTS_SECOND, SLOT_BAR,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{story_byte, Game};
use crate::video::picture::{Picture, SHOW_1, SHOW_2, VideoResources};

pub const STEP_MEMBERS: u8 = 1;
pub const STEP_PLACES: u8 = 2;
const DULL: u8 = 4 * crate::menu::LOOK_FIRST_PALETTE;

/// `MenuPageList`: goes a whole page up or down in a list when one of the two
/// page buttons is pressed. True: the list has moved, and has to be drawn again.
pub fn menu_page_list(state: &mut MenuState) -> bool {
    let mut top = u16::from(state.cursor.list_top);
    if state.cursor.menu_buttons & (MENU_PAGE_UP | MENU_PAGE_DOWN) == 0 {
        return false;
    }
    if state.cursor.menu_buttons & MENU_PAGE_UP != 0 {
        let rows = u16::from(state.cursor.list_rows_shown);
        if top >= rows {
            top -= rows;
        } else {
            top = 0;
            state.cursor.menu_cursor = state.cursor.list_first_cursor;
        }
    } else {
        top = top.wrapping_add(u16::from(state.cursor.list_rows_shown));
        let last_top = u16::from(state.cursor.list_last_top);
        if top >= last_top {
            top = last_top;
            state.cursor.menu_cursor = state.cursor.list_last_cursor;
        }
    }
    if top == u16::from(state.cursor.list_top) {
        return false;
    }
    state.cursor.list_top = top as u8;
    state.second_hand.scroll_bar_position = state.cursor.list_top;
    state.cursor.cursor_before = NO_ROW;
    true
}

/// `MenuEquipBegin`: step 0 of the equipment screen: opens it.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_begin(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    menu_low_colours: &[u16],
    host: &mut dyn EquipHost,
) -> Flow {
    host.menu_cursor_sound(state);
    state.menu_step = STEP_MEMBERS;
    menu_equip_open(state, text, game, picture, tables, menu_low_colours, host);
    state.member_before = text.member_row;
    flow_done()
}

#[derive(Clone, Copy, Debug, Default)]
struct MemberScrollKeep {
    scroll: i16,
    steps: u8,
    down: bool,
}

/// `MenuEquipScrollMembers`, `MenuEquipGlideMembers`: scrolls the characters
/// by one, up or down, if there is one more that way.
fn menu_equip_scroll_members(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const STEPS: u8 = 12;
    const STEP_LINES: i16 = 4;
    const COLUMN: usize = 2;
    const COLUMNS: u8 = 12;
    const ROW: usize = 2;
    const ROWS: usize = 18;
    const UPPER_ROW: usize = 32;
    const LOWER_ROW: usize = UPPER_ROW + MEMBER_ROWS;
    const UPPER_SCROLL: i16 = 239;
    const LOWER_SCROLL: i16 = 287;
    let (mut at, mut keep) = chain.enter::<MemberScrollKeep>();
    if at == BEGIN {
        keep.down = state.cursor.pressed_directions & PRESSED_DOWN != 0;
        let end = if keep.down {
            state.member_last_scroll
        } else {
            0
        };
        if state.member_scroll == end {
            return chain.leave(at, keep, flow_done());
        }
        state.member_scroll = if keep.down {
            state.member_scroll.wrapping_add(1)
        } else {
            state.member_scroll.wrapping_sub(1)
        };
        text.member_row = state.cursor.menu_cursor.wrapping_add(state.member_scroll);
        let _ = menu_copy_chosen_member(game, text);
        let new_row = if keep.down {
            UPPER_ROW + ROWS
        } else {
            UPPER_ROW
        };
        let at_new = menu_at(0, 0, new_row - ROW);
        menu_draw_member_window(state, text, at_new, host);
        for layer in 0..=1 {
            menu_text_rows_colour(
                state,
                menu_at(layer, COLUMN, new_row),
                COLUMNS,
                MEMBER_ROWS as u8,
                DULL,
            );
            let to = menu_at(
                layer,
                COLUMN,
                if keep.down { UPPER_ROW } else { LOWER_ROW },
            );
            let from = menu_at(layer, COLUMN, ROW);
            menu_copy(state, to, from, COLUMNS, ROWS as u8);
        }
        menu_show(state, MenuPart::Layer1Lower, text.jp);
        menu_show(state, MenuPart::Layer2Lower, text.jp);
        keep.scroll = if keep.down {
            UPPER_SCROLL
        } else {
            LOWER_SCROLL
        };
        at = GLIDING;
    }
    keep.scroll = keep.scroll.wrapping_add(if keep.down {
        STEP_LINES
    } else {
        -STEP_LINES
    });
    state.second_hand.scroll_bar_position = if keep.down {
        state.second_hand.scroll_bar_position.wrapping_add(1)
    } else {
        state.second_hand.scroll_bar_position.wrapping_sub(1)
    };
    keep.steps = keep.steps.wrapping_add(1);
    if keep.steps < STEPS {
        menu_shift_columns(
            state,
            SHIFTS_SECOND,
            false,
            COLUMN as u8,
            COLUMNS,
            SHOW_1 | SHOW_2,
            keep.scroll,
        );
        return chain.leave(at, keep, flow_wait());
    }
    for layer in 0..=1 {
        let to = menu_at(layer, COLUMN, ROW);
        let from = menu_at(
            layer,
            COLUMN,
            if keep.down { LOWER_ROW } else { UPPER_ROW },
        );
        menu_copy(state, to, from, COLUMNS, ROWS as u8);
    }
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        COLUMN as u8,
        COLUMNS,
        SHOW_1 | SHOW_2,
        SCROLL_TOP,
    );
    state.repeat_afresh = true;
    chain.leave(at, keep, flow_done())
}

fn go_round(state: &mut MenuState, text: &MenuTextState) {
    if state.cursor.menu_cursor >= text.members_shown_count {
        state.cursor.menu_cursor = 0;
    } else if state.cursor.pressed_directions & PRESSED_EDGE != 0 {
        state.cursor.menu_cursor = if state.cursor.menu_cursor == 0 {
            text.members_shown_count.saturating_sub(1)
        } else {
            0
        };
    }
}

/// `MenuEquipMoveMember`: moves the hand along the characters and shows the
/// one it comes to.
#[allow(clippy::too_many_arguments)]
fn menu_equip_move_member(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const MOVE: u16 = 0;
    const SCROLLING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == MOVE {
        if state.member_last_scroll == 0 {
            go_round(state, text);
        } else if state.cursor.pressed_directions & PRESSED_EDGE != 0 {
            at = SCROLLING;
        }
    }
    if at == SCROLLING
        && menu_equip_scroll_members(chain, state, text, game, host) == Flow::Waits
    {
        return chain.leave(at, keep, flow_wait());
    }
    state.member_cursor = state.cursor.menu_cursor;
    menu_mark_member(state, text);
    menu_show_member_values(state, text, game, picture, tables, host);
    if text.member_row != state.member_before {
        host.menu_cursor_sound(state);
    }
    state.member_before = text.member_row;
    chain.leave(at, keep, flow_done())
}

/// `MenuEquipChooseMember`: step 1: the player goes along the characters.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_choose_member(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const CHOOSE: u16 = 0;
    const MOVING: u16 = 1;
    const OPENING: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSE {
        host.menu_read_buttons(state);
        if state.cursor.pressed_directions & PRESSED_RIGHT != 0
            || state.cursor.menu_buttons & MENU_CONFIRM != 0
        {
            text.place_and_member_before = NO_ROW;
            state.equipment_place_before = 0;
            state.menu_step = STEP_PLACES;
            host.menu_cursor_sound(state);
            at = OPENING;
        } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            host.menu_back_to_main(state, text, game, picture);
            return chain.leave(at, keep, flow_done());
        } else {
            at = MOVING;
        }
    }
    if at == MOVING {
        let flow = menu_equip_move_member(chain, state, text, game, picture, tables, host);
        let flow = if flow == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        };
        return chain.leave(at, keep, flow);
    }
    if menu_equip_member_up(chain, state, text, host) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    menu_equip_open_places(state, text, game, tables, host);
    host.menu_cursor_sound(state);
    menu_list_equipment(game, text, tables.item_facts);
    text.wearable_scroll = 0;
    menu_equip_draw_list(state, text, tables);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
    chain.leave(at, keep, flow_done())
}

/// `MenuEquipNextMember`: goes to the next or the previous character with the
/// page buttons, round from the last to the first.
#[allow(clippy::too_many_arguments)]
fn menu_equip_next_member(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const LAST_ROW: u8 = MEMBERS_IN_SIGHT - 1;
    let mut member = state.member_cursor.wrapping_add(state.member_scroll);
    if state.cursor.menu_buttons & (MENU_PAGE_UP | MENU_PAGE_DOWN) == 0
        || text.members_shown_count < 2
    {
        return;
    }
    if state.cursor.menu_buttons & MENU_PAGE_UP != 0 {
        member = if member + 1 < text.members_shown_count {
            member + 1
        } else {
            0
        };
    } else {
        member = if member != 0 {
            member - 1
        } else {
            text.members_shown_count - 1
        };
    }
    state.member_scroll = member.saturating_sub(LAST_ROW);
    state.member_cursor = member - state.member_scroll;
    state.member_before = member;
    host.menu_cursor_sound(state);
    menu_show_member(state, text, game, picture, tables, host);
}

/// `MenuEquipMovePlace`: moves the hand along the four places, and shows what
/// could be worn there.
#[allow(clippy::too_many_arguments)]
fn menu_equip_move_place(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const LINES_OPEN: u8 = 0x4D;
    menu_equip_place_name(state, text, tables);
    menu_equip_next_member(state, text, game, picture, tables, host);
    if state.cursor.menu_cursor != state.equipment_place_before {
        host.menu_cursor_sound(state);
    }
    state.equipment_place_before = state.cursor.menu_cursor;
    menu_equip_mark_place(state, text);
    state.lines_on = LINES_OPEN;
    menu_show(state, MenuPart::Layer1Text, text.jp);
    // The original adds the place and the member's row, so different pairs
    // with the same sum do not make the preview list again.
    let now = text
        .equipment_place
        .wrapping_add(text.member_row);
    if now != text.place_and_member_before {
        menu_equip_preview_list(state, text, game, tables, host);
    }
    text.place_and_member_before = now;
}

/// `MenuEquipChoosePlace`: step 2: the player goes along the four places where
/// something can be worn.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_choose_place(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const CHOOSE: u16 = 0;
    const OPENING: u16 = 1;
    const GOING_BACK: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSE {
        host.menu_read_buttons(state);
        if state.cursor.pressed_directions & PRESSED_LEFT != 0
            || state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) == MENU_CANCEL
        {
            state.menu_step = STEP_MEMBERS;
            host.menu_cursor_sound(state);
            at = GOING_BACK;
        } else if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            menu_equip_move_place(state, text, game, picture, tables, host);
            return chain.leave(at, keep, flow_done());
        } else {
            state.cursor.menu_cursor = class_in_row(text.equipment_place) as u8;
            if text.wearable_count == 0 {
                host.menu_sound_one(state);
                return chain.leave(at, keep, flow_done());
            }
            host.menu_cursor_sound(state);
            state.menu_step = state.menu_step.wrapping_add(1);
            at = OPENING;
        }
    }
    if at == OPENING {
        let flow = menu_equip_open_list(chain, state, text, game, picture, resources, tables, host);
        let flow = if flow == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        };
        return chain.leave(at, keep, flow);
    }
    if menu_equip_member_down(chain, state, text, game, host) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    menu_equip_back_to_members(state, text, game, tables, host);
    chain.leave(at, keep, flow_done())
}

/// `MenuEquipScrollItems`: pages and scrolls the list of things to wear.
pub fn menu_equip_scroll_items(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const FIRST_PLACE: u32 = EQUIPMENT_PLACES as u32;
    const POSITIONS: u8 = 4;
    const COLUMN: usize = 3;
    const ROW_BEHIND: usize = 23;
    const LINES: u8 = 6;
    const FIRST_RUN: u8 = 1;
    const ROWS: u8 = EQUIPMENT_ROWS;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            BEGIN => {
                state.cursor.list_top = text.wearable_scroll;
                if menu_page_list(state) {
                    text.wearable_scroll = state.cursor.list_top;
                    state.second_hand.scroll_bar_position =
                        text.wearable_scroll.wrapping_mul(POSITIONS);
                    menu_equip_draw_list(state, text, tables);
                    menu_show(state, MenuPart::Layer3Screen, text.jp);
                    host.menu_cursor_sound(state);
                    break flow_done();
                }
                let pad = state.pad_now;
                let mut repeat = state.repeat_afresh;
                let edge = menu_list_edge(state, pad, &mut repeat);
                state.repeat_afresh = repeat;
                if !edge {
                    break flow_done();
                }
                let mut row = u32::from(state.cursor.menu_cursor)
                    .wrapping_sub(FIRST_PLACE)
                    .wrapping_add(u32::from(text.wearable_scroll));
                if row == 0 || row + 1 >= u32::from(text.wearable_count) {
                    break flow_done();
                }
                state.list_slide.lines = LINES;
                state.list_slide.first_run = FIRST_RUN;
                state.list_slide.rows = ROWS;
                let pressed = state.cursor.pressed_directions;
                let mut wait = state.button_repeat_wait;
                crate::menu::list_slide::menu_list_slide_start(state, pressed, &mut wait);
                state.button_repeat_wait = wait;
                if pressed & PRESSED_DOWN != 0 {
                    text.wearable_scroll = text.wearable_scroll.wrapping_add(1);
                    row = row.wrapping_add(1);
                } else {
                    text.wearable_scroll = text.wearable_scroll.wrapping_sub(1);
                    row = row.wrapping_sub(1);
                }
                let at_row = menu_at(2, COLUMN, ROW_BEHIND);
                let item = text.wearable_items.get(row as usize).copied().unwrap_or(0);
                let count = text.wearable_counts.get(row as usize).copied().unwrap_or(0);
                menu_equip_draw_row(state, text, at_row, item, count, tables.item_names);
                menu_show(state, MenuPart::Layer3Screen, text.jp);
                host.menu_cursor_sound(state);
                if state.repeat_afresh {
                    state.list_slide.frames = 0;
                }
                at = GLIDING;
            }
            GLIDING => {
                if state.list_slide.frames > 1 {
                    state.list_slide.frames -= 1;
                    state.list_slide.distance = state
                        .list_slide
                        .distance
                        .wrapping_add(state.list_slide.step);
                    if state.list_slide.step > 0 {
                        state.second_hand.scroll_bar_position = state
                            .second_hand
                            .scroll_bar_position
                            .wrapping_add(1);
                    } else {
                        state.second_hand.scroll_bar_position = state
                            .second_hand
                            .scroll_bar_position
                            .wrapping_sub(1);
                    }
                    crate::menu::list_slide::menu_list_slide_show(state);
                    break flow_wait();
                }
                crate::menu::list_slide::menu_list_slide_end(state);
                state.cursor.list_top = text.wearable_scroll;
                state.second_hand.scroll_bar_position =
                    text.wearable_scroll.wrapping_mul(POSITIONS);
                menu_equip_draw_list(state, text, tables);
                menu_show(state, MenuPart::Layer3Screen, text.jp);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

/// `MenuWeaponChanged`: notes for the story that a character has another
/// weapon now. Magus's mark stays as it is. The original looks up the member
/// by the on-screen cursor row rather than the actual character, so a
/// scrolled list notes the wrong member.
fn menu_weapon_changed(state: &MenuState, game: &mut Game, text: &MenuTextState) {
    const MAGUS: u8 = 6;
    let member = text
        .member_list
        .get(usize::from(state.member_cursor))
        .copied()
        .unwrap_or(0xFF);
    if text.equipment_place == ItemClass::Weapon as u8
        && member < MAGUS
        && let Some(mark) = game
            .story
            .get_mut(story_byte::FIGHTER_MARKS + usize::from(member))
    {
        *mark = 0;
    }
}

/// `MenuEquipChooseItem`: step 3: the player goes along the things that can be
/// worn in the chosen place, and puts one on.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_choose_item(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const CHOOSE: u16 = 0;
    const MOVING: u16 = 1;
    const CLOSING: u16 = 2;
    const EFFECT_PUT_ON: u8 = 0xB5;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSE {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) == 0 {
            at = MOVING;
        } else {
            if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
                let class = ItemClass::from_u8(text.equipment_place);
                let item = worn_item(&text.member_copy, class);
                let member_shown = usize::from(text.member_shown);
                if let Some(who) = game.characters.get(member_shown).cloned() {
                    let mut who = who;
                    menu_put_on(game, &mut who, class, item);
                    if let Some(slot) = game.characters.get_mut(member_shown) {
                        *slot = who;
                    }
                }
                host.menu_sound_play(state, EFFECT_PUT_ON);
                menu_weapon_changed(state, game, text);
            }
            host.menu_cursor_sound(state);
            state.cursor.menu_cursor = state.equipment_place_before;
            at = CLOSING;
        }
    }
    if at == MOVING {
        if menu_equip_scroll_items(chain, state, text, tables, host) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        menu_equip_try_item(state, text, game, picture, resources, tables, host);
        if state.cursor.cursor_before != state.cursor.menu_cursor {
            host.menu_cursor_sound(state);
        }
        return chain.leave(at, keep, flow_done());
    }
    if menu_equip_close_list(chain, state, text, game, picture, tables, host) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    text.place_and_member_before = NO_ROW;
    state.menu_step = STEP_PLACES;
    host.menu_task_stop(1u16 << SLOT_BAR);
    chain.leave(at, keep, flow_done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        sounds: usize,
    }
    impl EquipHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {
            self.sounds += 1;
        }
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
        }
    }

    #[test]
    fn page_list_and_begin_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        state.cursor.menu_buttons = MENU_PAGE_DOWN;
        state.cursor.list_rows_shown = 8;
        state.cursor.list_top = 0;
        state.cursor.list_last_top = 16;
        state.cursor.list_last_cursor = 7;
        assert!(menu_page_list(&mut state));
        assert_eq!(state.cursor.list_top, 8);
        state.cursor.menu_buttons = MENU_PAGE_UP;
        assert!(menu_page_list(&mut state));
        assert_eq!(state.cursor.list_top, 0);
        state.cursor.menu_buttons = 0;
        assert!(!menu_page_list(&mut state));

        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut picture = Picture::new();
        let blocks = BlockSet::from_parts(vec![0, 0], &[]);
        let tables = EquipTables {
            item_facts: &[],
            figure_raises: &[],
            bare_hand_attack: &[],
            item_names: &[],
            place_names: &blocks,
            element_pictures: &[],
            element_colours: &[],
        };
        let mut host = Host { sounds: 0 };
        let flow = menu_equip_begin(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &tables,
            &[1, 2, 3, 4],
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, STEP_MEMBERS);
    }

    #[test]
    fn weapon_changed_uses_cursor_row_not_member_shown() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            member_list: [0; crate::system::game::MARCHERS + 1],
            member_shown: 1,
            equipment_place: ItemClass::Weapon as u8,
            ..MenuTextState::default()
        };
        text.member_list[0] = 0;
        text.member_list[1] = 1;
        state.member_cursor = 0;
        let mut game = Game::default();
        game.story[story_byte::FIGHTER_MARKS] = 0xAA;
        game.story[story_byte::FIGHTER_MARKS + 1] = 0xBB;
        menu_weapon_changed(&state, &mut game, &text);
        assert_eq!(game.story[story_byte::FIGHTER_MARKS], 0);
        assert_eq!(game.story[story_byte::FIGHTER_MARKS + 1], 0xBB);
    }

    #[test]
    fn move_place_uses_the_sum_of_place_and_member_row() {
        struct SumHost {
            scroll_starts: usize,
        }
        impl EquipHost for SumHost {
            fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
            fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
            fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
            fn menu_sound_one(&mut self, _state: &mut MenuState) {}
            fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
            fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
            fn menu_task_stop(&mut self, _slots: u16) {}
            fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {
                self.scroll_starts += 1;
            }
            fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, _item: u8) {}
            fn menu_show_face(&mut self, _state: &mut MenuState, _picture: &mut Picture, _at: u16, _character: u8, _palette: u8) {}
        }

        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            member_row: 1,
            place_and_member_before: 1,
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        let mut picture = Picture::new();
        let blocks = BlockSet::from_parts(vec![0, 0], &[]);
        let tables = EquipTables {
            item_facts: &[],
            figure_raises: &[],
            bare_hand_attack: &[],
            item_names: &[],
            place_names: &blocks,
            element_pictures: &[],
            element_colours: &[],
        };
        state.cursor.menu_cursor = 0;
        state.cursor.menu_buttons = 0;
        let mut host = SumHost { scroll_starts: 0 };
        menu_equip_move_place(
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &tables,
            &mut host,
        );
        // Place 0 plus member row 1 has the old sum 1, so the list was not
        // made again even though the pair is another one.
        assert_eq!(host.scroll_starts, 0);
        assert_eq!(text.place_and_member_before, 1);
    }

    #[test]
    fn choose_item_puts_the_tried_item_on() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        game.characters[0].weapon = 1;
        text.member_shown = 0;
        text.member_copy.weapon = 4;
        text.equipment_place = ItemClass::Weapon as u8;
        state.cursor.menu_buttons = MENU_CONFIRM;
        state.equipment_place_before = 2;
        state.slide_table.run[3].lines = 4;
        let mut picture = Picture::new();
        let blocks = BlockSet::from_parts(vec![0, 0], &[]);
        let tables = EquipTables {
            item_facts: &[],
            figure_raises: &[],
            bare_hand_attack: &[],
            item_names: &[],
            place_names: &blocks,
            element_pictures: &[],
            element_colours: &[],
        };
        let mut host = Host { sounds: 0 };
        let mut chain = FlowChain::new();
        let flow = menu_equip_choose_item(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut resources,
            &tables,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(game.characters[0].weapon, 4);
        assert_eq!(game.bag_items[0], 1);
        assert_eq!(game.bag_counts[0], 1);
        assert_eq!(host.sounds, 1);
        assert_eq!(state.menu_step, STEP_PLACES);
        assert_eq!(text.place_and_member_before, NO_ROW);
    }
}
