//! `equip_choice.c`: the equipment screen's second half: the four places, the
//! list of what can be worn there, and what it would change.

use crate::data::tables::menus::HandPlace;
use crate::menu::bag_items::{
    menu_copy_chosen_member, menu_list_equipment, worn_item_mut, ItemClass,
};
use crate::menu::equip_drawing::{
    EquipHost, EquipTables, MEMBERS_IN_SIGHT, MEMBER_ROWS,
};
use crate::menu::member_values::{menu_double_evasion, menu_work_out_values};
use crate::menu::pad_cursor::menu_list_size;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::text_codes::{menu_letter_write, menu_text_write, MenuTextState};
use crate::menu::text_numbers::{menu_item_name_write, menu_number_write};
use crate::menu::tile_blocks::{menu_copy, menu_text_line_attributes};
use crate::menu::{
    menu_at, menu_show, number_digits, MenuPart, MenuState, HAND_EDGE, LETTER_BLANK,
    LOOK_FIRST_PALETTE, LOOK_IN_FRONT, MENU_ROW, NO_LIMIT, SHIFTS_FIRST,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::picture::{Picture, SHOW_2, VideoResources};

pub const EQUIPMENT_PLACES: u8 = 4;
pub const EQUIPMENT_ROWS: u8 = 8;
const WINDOW_COLUMN: usize = 2;
const WINDOW_COLUMNS: u8 = 12;
const PLACES: usize = 4;
const ROWS: usize = 8;
const CHOICE_LINES: usize = 6;
const WINDOW_IN_PLACE: i16 = 255;
const LOOK_DARK: u8 = 7 * LOOK_FIRST_PALETTE;

/// The equipment choice screen's kept hand places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuEquipChoiceState {
    pub places_kept: [HandPlace; PLACES + ROWS],
}

impl Default for MenuEquipChoiceState {
    fn default() -> Self {
        Self {
            places_kept: [HandPlace::default(); PLACES + ROWS],
        }
    }
}

/// The four rows of what is worn stand in another order than the classes:
/// weapon, helmet, armour, accessory.
#[must_use]
pub fn class_in_row(row: u8) -> ItemClass {
    if row == 1 {
        ItemClass::Helmet
    } else if row == 2 {
        ItemClass::Armour
    } else {
        ItemClass::from_u8(row)
    }
}

fn leads_nowhere(state: &mut MenuState, place: u8) {
    if let Some(of) = state.hand_places.get_mut(usize::from(place)) {
        of.up = place;
        of.down = place;
        of.left = place;
        of.right = place;
    }
}

/// `MenuEquipHandPlaces`: the hand is on the four places, or on the rows of
/// the list.
pub fn menu_equip_hand_places(state: &mut MenuState, text: &MenuTextState, on_list: bool) {
    let rows = usize::from(text.wearable_count.min(ROWS as u8));
    let last = (PLACES + rows - 1) as u8;
    for n in 0..(PLACES + ROWS) as u8 {
        if let Some(slot) = state.hand_places.get_mut(usize::from(n)) {
            *slot = state
                .equip_choice
                .places_kept
                .get(usize::from(n))
                .copied()
                .unwrap_or_default();
        }
        if on_list != (n >= PLACES as u8) || (on_list && n > last) {
            leads_nowhere(state, n);
        }
    }
    if on_list {
        if let Some(place) = state.hand_places.get_mut(usize::from(last)) {
            place.down = last | HAND_EDGE;
        }
        state.hand_place_count = last.wrapping_add(1);
    } else {
        state.hand_place_count = PLACES as u8;
    }
}

/// `MenuEquipOpenPlaces`: opens the part of the equipment screen with the four
/// places of one character.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_open_places(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const LINES_OPEN: u8 = 0x45;
    host.menu_commands_run(state, text, crate::data::tables::enums::MenuList::EquipPlaces as usize);
    for n in 0..(PLACES + ROWS) {
        if let (Some(slot), Some(place)) = (
            state.equip_choice.places_kept.get_mut(n),
            state.hand_places.get(n).copied(),
        ) {
            *slot = place;
        }
    }
    menu_equip_hand_places(state, text, false);
    text.member_row = state.member_cursor.wrapping_add(state.member_scroll);
    let _ = menu_copy_chosen_member(game, text);
    let at = menu_at(0, 0, 0);
    crate::menu::equip_drawing::menu_draw_member_window(state, text, at, host);
    menu_shift_columns(
        state,
        SHIFTS_FIRST,
        false,
        WINDOW_COLUMN as u8,
        WINDOW_COLUMNS,
        SHOW_2,
        WINDOW_IN_PLACE,
    );
    if let Some(line) = state.lines.get_mut(CHOICE_LINES) {
        line.runs = state.slide_table;
    }
    state.cursor.menu_cursor = 0;
    menu_equip_place_name(state, text, tables);
    state.second_hand.scroll_bar_off = true;
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    state.lines_on = LINES_OPEN;
}

/// `MenuEquipPlaceName`: writes the name of the place the hand is at, over the
/// list, and again into the page's lower half.
pub fn menu_equip_place_name(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &EquipTables<'_>,
) {
    const COLUMN: usize = 3;
    const ROW: usize = 10;
    const LETTERS: u8 = 10;
    const LINE_ROWS: u8 = 2;
    const LOWER_HALF: usize = 32;
    let row = state.cursor.menu_cursor;
    text.equipment_place = class_in_row(row) as u8;
    text.letter_look = 0;
    let at = menu_at(0, COLUMN, ROW);
    let source = tables
        .place_names
        .get(usize::from(row))
        .unwrap_or(&[]);
    let _ = menu_text_write(state, text, at, source, LETTERS);
    let to = menu_at(0, 0, ROW - 1 + LOWER_HALF);
    let from = menu_at(0, 0, ROW - 1);
    menu_copy(state, to, from, crate::menu::MENU_ROW as u8, LINE_ROWS);
}

/// `MenuEquipMarkPlace`: shows the place the hand is at bright and the other
/// three dull.
pub fn menu_equip_mark_place(state: &mut MenuState, text: &MenuTextState) {
    const ROW: usize = 9;
    let at = menu_at(0, if text.jp { 20 } else { 17 }, ROW);
    menu_mark_place(state, text, at);
}

/// `MenuMarkPlace`: gives the four lines of equipment their colours, the chosen
/// one its own.
pub fn menu_mark_place(state: &mut MenuState, text: &MenuTextState, at: u16) {
    let chosen = class_in_row(text.equipment_place) as u8;
    let width = if text.jp { 9u8 } else { 11u8 };
    for row in 0..EQUIPMENT_PLACES {
        let at_row = at.wrapping_add(u16::from(row) * 2 * MENU_ROW as u16);
        let look = if row == chosen { 0 } else { LOOK_DARK };
        menu_text_line_attributes(state, at_row, width, look);
    }
}

/// `MenuDrawWorn`: writes the names of the four things the character wears, in
/// the order of the screen.
pub fn menu_draw_worn(
    state: &mut MenuState,
    text: &mut MenuTextState,
    at: u16,
    item_names: &[[u8; crate::data::tables::text::NAME_ROW]],
) {
    for row in 0..EQUIPMENT_PLACES {
        let item = crate::menu::bag_items::worn_item(&text.member_copy, class_in_row(row));
        let at_row = at.wrapping_add(u16::from(row) * 2 * MENU_ROW as u16);
        let _ = menu_item_name_write(state, text, at_row, item, item_names);
    }
}

/// `MenuEquipOpenList`: opens the list of things to wear, puts the hand on the
/// first, and says what that is.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_open_list(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    _picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const WINDOW_COMES: u16 = 0;
    const OPEN: u16 = 1;
    const BAR_COLUMN: u8 = 0x68;
    const BAR_LINE: u8 = 0x42;
    const LINES_OPEN: u8 = 0x5F;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            WINDOW_COMES => {
                if crate::menu::equip_opening::menu_equip_list_in(chain, state, text, host) == Flow::Waits {
                    return chain.leave(at, keep, flow_wait());
                }
                at = OPEN;
            }
            OPEN => {
                host.menu_commands_run(
                    state,
                    text,
                    crate::data::tables::enums::MenuList::EquipList as usize,
                );
                menu_show(state, MenuPart::Layer2Screen, text.jp);
                state.second_hand.scroll_bar_column = BAR_COLUMN;
                state.second_hand.scroll_bar_line = BAR_LINE;
                menu_equip_make_list(state, text, game, tables, host);
                if let Some(line) = state.lines.get_mut(CHOICE_LINES) {
                    line.runs = state.slide_table;
                }
                // The original's index is left over from earlier work and
                // reads 37 places beyond the first thing.
                let first = text.wearable_items.get(37).copied().unwrap_or(0);
                host.menu_help_show(state, text, game, resources, first);
                state.lines_on = LINES_OPEN;
                menu_equip_hand_places(state, text, true);
                state.cursor.menu_cursor = PLACES as u8;
                host.menu_cursor_sound(state);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

/// `MenuEquipPreviewList`: shows the list of things to wear below the name of
/// the place while the hand is still on the places.
pub fn menu_equip_preview_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const BAR_COLUMN: u8 = 0x68;
    const BAR_LINE: u8 = 0x62;
    state.second_hand.scroll_bar_column = BAR_COLUMN;
    state.second_hand.scroll_bar_line = BAR_LINE;
    menu_equip_make_list(state, text, game, tables, host);
}

/// `MenuEquipMakeList`: makes and draws the list of what can be worn in the
/// chosen place.
pub fn menu_equip_make_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    const BAR_LINES: u16 = 0x1500;
    const POSITIONS: u8 = 4;
    menu_list_equipment(game, text, tables.item_facts);
    text.wearable_scroll = 0;
    state.cursor.list_top = 0;
    state.cursor.list_first_cursor = PLACES as u8;
    menu_list_size(state, ROWS as u8, u16::from(text.wearable_count), BAR_LINES);
    state.second_hand.scroll_bar_end = state.second_hand.scroll_bar_end.wrapping_mul(POSITIONS);
    state.second_hand.scroll_bar_position = 0;
    host.menu_start_scroll_bar(state);
    menu_equip_draw_list(state, text, tables);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

/// `MenuEquipDrawList`: draws the eight rows of the list that are on the
/// screen. After the end of the list they stay empty.
pub fn menu_equip_draw_list(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tables: &EquipTables<'_>,
) {
    const COLUMN: usize = 3;
    const ROW: usize = 7;
    for n in 0..ROWS {
        let row = usize::from(text.wearable_scroll) + n;
        let there = row < usize::from(text.wearable_count);
        let (item, count) = if there {
            (
                text.wearable_items.get(row).copied().unwrap_or(0),
                text.wearable_counts.get(row).copied().unwrap_or(0),
            )
        } else {
            (0, 0)
        };
        let at = menu_at(2, COLUMN, ROW + 2 * n);
        menu_equip_draw_row(state, text, at, item, count, tables.item_names);
    }
}

/// `MenuEquipDrawRow`: writes one row of the list: the item's name without the
/// picture of its kind; in Japanese the count behind it.
pub fn menu_equip_draw_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    mut at: u16,
    item: u8,
    count: u8,
    item_names: &[[u8; crate::data::tables::text::NAME_ROW]],
) {
    const ROW_LETTERS: usize = 10;
    const WRITE_EN: u8 = 10;
    const WRITE_JP: u8 = 8;
    text.letter_look = LOOK_IN_FRONT;
    if item == 0 {
        for _ in 0..ROW_LETTERS {
            at = menu_letter_write(state, text, at, LETTER_BLANK, NO_LIMIT);
        }
    } else {
        let name = item_names
            .get(usize::from(item))
            .map_or(&[][..], <[u8; crate::data::tables::text::NAME_ROW]>::as_slice);
        let name = name.get(1..).unwrap_or(&[]);
        let how = if text.jp { WRITE_JP } else { WRITE_EN };
        at = menu_text_write(state, text, at, name, how);
        if text.jp {
            text.letter_look = LOOK_IN_FRONT;
            let _ = menu_number_write(state, text, at, u32::from(count), number_digits(2));
        }
    }
    text.letter_look = 0;
}

/// `MenuEquipTryItem`: shows what the thing under the hand would change, and
/// what it is.
pub fn menu_equip_try_item(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    let index = text
        .wearable_scroll
        .wrapping_add(state.cursor.menu_cursor)
        .wrapping_sub(PLACES as u8);
    let item = text.wearable_items.get(usize::from(index)).copied().unwrap_or(0);
    let class = ItemClass::from_u8(text.equipment_place);
    if let Some(worn) = worn_item_mut(&mut text.member_copy, class) {
        *worn = item;
    }
    menu_equip_compare(state, text, game, picture, tables, host);
    host.menu_help_show(state, text, game, resources, item);
}

fn look_of_change(now: u32, before: u32) -> u8 {
    const SAME: u8 = 0;
    const BETTER: u8 = 2 * LOOK_FIRST_PALETTE;
    const WORSE: u8 = 7 * LOOK_FIRST_PALETTE;
    if now == before {
        SAME
    } else if now > before {
        BETTER
    } else {
        WORSE
    }
}

/// `MenuEquipCompare`: works out the values with the thing that is tried on
/// and draws them, better ones and worse ones each in a colour of their own.
pub fn menu_equip_compare(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    _picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) {
    let before = text.member_copy.with_gear;
    menu_work_out_values(
        text,
        tables.item_facts,
        tables.figure_raises,
        tables.bare_hand_attack,
    );
    menu_double_evasion(text);
    let looks = [
        look_of_change(u32::from(text.new_attack), u32::from(text.member_copy.attack)),
        look_of_change(u32::from(text.new_defence), u32::from(text.member_copy.defence)),
        look_of_change(
            u32::from(text.new_abilities.power),
            u32::from(before.power),
        ),
        look_of_change(
            u32::from(text.new_abilities.speed),
            u32::from(before.speed),
        ),
        look_of_change(
            u32::from(text.new_abilities.evasion),
            u32::from(before.evasion),
        ),
        look_of_change(
            u32::from(text.new_abilities.magic),
            u32::from(before.magic),
        ),
        look_of_change(
            u32::from(text.new_abilities.stamina),
            u32::from(before.stamina),
        ),
        look_of_change(
            u32::from(text.new_abilities.accuracy),
            u32::from(before.accuracy),
        ),
        look_of_change(
            u32::from(text.new_abilities.magic_defence),
            u32::from(before.magic_defence),
        ),
    ];
    for (slot, look) in text.text_looks.iter_mut().zip(looks) {
        *slot = look;
    }
    text.hit_points_look = look_of_change(
        u32::from(text.new_most_hit_points),
        u32::from(text.member_copy.hp_most_with_gear),
    );
    host.menu_commands_run(
        state,
        text,
        crate::data::tables::enums::MenuList::EquipCompared as usize,
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
    let _ = (game, MEMBERS_IN_SIGHT, MEMBER_ROWS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::items::ItemFacts;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host;
    impl EquipHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, _item: u8) {}
        fn menu_show_face(&mut self, _state: &mut MenuState, _picture: &mut Picture, _at: u16, _character: u8, _palette: u8) {}
    }

    struct HelpHost {
        helped: Vec<u8>,
    }
    impl EquipHost for HelpHost {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, item: u8) {
            self.helped.push(item);
        }
        fn menu_show_face(&mut self, _state: &mut MenuState, _picture: &mut Picture, _at: u16, _character: u8, _palette: u8) {}
    }

    #[test]
    fn open_list_help_is_original_thing_thirty_seven_places_on() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            equipment_place: ItemClass::Weapon as u8,
            ..MenuTextState::default()
        };
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut facts = vec![ItemFacts::default(); 242];
        for fact in facts.iter_mut().take(39).skip(1) {
            fact.wearers = 0x80;
        }
        for place in 0..38usize {
            game.bag_items[place] = (place + 1) as u8;
            game.bag_counts[place] = 1;
        }
        let names = vec![[0u8; 11]; 242];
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
        let mut host = HelpHost { helped: Vec::new() };
        let mut chain = FlowChain::new();
        for _ in 0..40 {
            if menu_equip_open_list(
                &mut chain,
                &mut state,
                &mut text,
                &game,
                &mut picture,
                &mut resources,
                &tables,
                &mut host,
            ) == Flow::Done
            {
                break;
            }
        }
        assert_eq!(text.wearable_count, 38);
        assert_eq!(host.helped.first().copied(), Some(38));
    }

    #[test]
    fn hand_places_draw_rows_and_compare_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            wearable_count: 2,
            ..MenuTextState::default()
        };
        menu_equip_hand_places(&mut state, &text, false);
        assert_eq!(state.hand_place_count, 4);
        menu_equip_hand_places(&mut state, &text, true);
        assert_eq!(state.hand_place_count, 6);
        assert_eq!(state.hand_places[5].down, 5 | HAND_EDGE);
        assert_eq!(class_in_row(1), ItemClass::Helmet);
        assert_eq!(class_in_row(2), ItemClass::Armour);
        let mut host = Host;
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut facts = vec![ItemFacts::default(); 242];
        facts[1] = ItemFacts { wearers: 0x80, strength: 5, ..ItemFacts::default() };
        let names = vec![[0x20, 0x41, 0x42, 0, 0, 0, 0, 0, 0, 0, 0]; 242];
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
        text.wearable_items[0] = 1;
        text.wearable_counts[0] = 2;
        text.member_copy.weapon = 1;
        menu_equip_draw_list(&mut state, &mut text, &tables);
        assert_eq!(state.cell(menu_at(2, 3, 7)).tile, 0x41);
        text.member_copy.hp_most_with_gear = 10;
        text.new_most_hit_points = 20;
        menu_equip_compare(&mut state, &mut text, &mut game, &mut picture, &tables, &mut host);
        assert_eq!(text.hit_points_look, 7 * LOOK_FIRST_PALETTE);
    }
}
