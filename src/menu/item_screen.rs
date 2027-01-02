//! `item_screen.c`: the item screen: opening it, its steps, and putting the
//! bag in order.

use crate::video::picture::VideoResources;
use crate::data::format::BlockSet;
use crate::data::tables::items::{
    ItemFacts, ItemUse, FIRST_ACCESSORY, FIRST_ARMOUR, FIRST_HELMET, FIRST_USED_ITEM,
    ITEM_KEY, ITEMS, ITEMS as ITEMS_COUNT,
};
use crate::data::tables::text::NAME_ROW;
use crate::menu::bag_items::ItemClass;
use crate::menu::item_list::{
    bag_places_a_row, item_usable_here, menu_item_list_draw, menu_item_list_move,
    ItemListHost,
};
use crate::menu::member_values::{menu_hide_bag, menu_show_bag_again};
use crate::menu::pad_cursor::{
    menu_cursor_show, menu_hide_sprites, menu_list_size,
};
use crate::menu::picture_transfers::{menu_build_window_shading, menu_shifts_off};
use crate::menu::tile_blocks::{menu_fill, menu_fill_box};
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, BAG_PLACES, BAG_ROWS_IN_SIGHT,
    MENU_CANCEL, MENU_CONFIRM, MENU_ROW, SHIFTS_THIRD,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::lines::Cell;
use crate::video::picture::Picture;

const CHOOSE_ACTION: u8 = 1;
const CHOOSE_FIRST: u8 = 2;
const CHOOSE_SECOND: u8 = 3;
const SORT: u8 = 4;
const SHOW_FACTS: u8 = 5;
const LINES_OF_PANEL: u8 = (1 << 0) | (1 << 3) | (1 << 4);
const LINES_OF_SCREEN: u8 = LINES_OF_PANEL | (1 << 5);
const LINE_WINDOW: u8 = 1 << 2;
const LIST_ITEM_PANEL: usize = 28;
const LIST_ITEM_SCREEN: usize = 29;

/// What the item screen asks of the commands, buttons, tasks and item use.
pub trait ItemScreenHost: ItemListHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_start_bag_hand(&mut self, state: &mut MenuState);
    fn menu_task_stop(&mut self, slots: u16);
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
    fn menu_figure_colours(&mut self, state: &mut MenuState, picture: &mut Picture, game: &Game);
    fn menu_item_use(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
        resources: &mut VideoResources,
    ) -> Flow;
    fn menu_item_facts(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game);
}

use crate::menu::text_codes::MenuTextState;

fn use_place(text: &MenuTextState) -> u8 {
    if text.jp { 20 } else { 10 }
}

fn sort_place(text: &MenuTextState) -> u8 {
    if text.jp { 21 } else { 11 }
}

/// `MenuItemsShowPanel`: draws the panel of the items: the beginning of the
/// bag, unless the story keeps the party's things from them.
#[allow(clippy::too_many_arguments)]
pub fn menu_items_show_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    items_colours: &[u16],
    second_letter_colours: &[u16],
    host: &mut dyn ItemScreenHost,
) {
    const FIRST_COLOUR: usize = 80;
    const COLOURS: usize = 8;
    const USABLE_FIRST_COLOUR: usize = 32;
    const LETTER_COLOURS: usize = 4;
    const HELP_ROW: usize = 2;
    const HELP_ROWS: usize = 8;
    const FRONT_SCROLL: i16 = 1;
    host.menu_commands_run(state, text, LIST_ITEM_PANEL);
    text.letter_look = 0;
    text.help_text_anew = true;
    menu_colours(
        picture,
        FIRST_COLOUR,
        items_colours.get(..COLOURS).unwrap_or(&[]),
    );
    menu_colours(
        picture,
        USABLE_FIRST_COLOUR,
        second_letter_colours.get(..LETTER_COLOURS).unwrap_or(&[]),
    );
    menu_fill(
        state,
        menu_at(2, 0, HELP_ROW),
        (HELP_ROWS * MENU_ROW) as u16,
        Cell::default(),
    );
    if !text.bag_hidden {
        menu_item_list_draw(
            state,
            text,
            game,
            item_facts,
            item_uses,
            item_names,
            item_kinds,
        );
    }
    picture.layer[2].scroll_y = FRONT_SCROLL;
    state.lines_on = LINES_OF_PANEL;
    menu_build_window_shading(state);
    menu_hide_sprites(picture);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_show(state, MenuPart::Layer3Screen, text.jp);
}

/// `MenuItemsReturnToPanel`: makes the panel out of the item screen when that
/// is left. A bag that was hidden comes back.
pub fn menu_items_return_to_panel(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
) {
    menu_show_bag_again(game, text);
    state.lines_on = LINES_OF_PANEL;
}

/// `MenuItemsOpen`: opens the item screen out of its panel: the bag's list
/// with its arrows, and the hand where it was.
pub fn menu_items_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn ItemScreenHost,
) {
    const BAR_LINES: u16 = 0x6800;
    const BAR_COLUMN: u8 = 0xE8;
    const BAR_LINE: u8 = 0x50;
    menu_hide_bag(game, text);
    host.menu_commands_run(state, text, LIST_ITEM_SCREEN);
    menu_shifts_off(state, SHIFTS_THIRD, false);
    menu_shifts_off(state, SHIFTS_THIRD, true);
    text.letter_look = 0;
    state.cursor.list_first_cursor = 0;
    let places = u16::from(bag_places_a_row(text)).max(1);
    menu_list_size(
        state,
        BAG_ROWS_IN_SIGHT,
        (ITEMS_COUNT as u16).div_ceil(places),
        BAR_LINES,
    );
    state.cursor.list_last_cursor =
        (BAG_ROWS_IN_SIGHT - 1).wrapping_mul(bag_places_a_row(text));
    state.second_hand.scroll_bar_column = BAR_COLUMN;
    state.second_hand.scroll_bar_line = BAR_LINE;
    state.second_hand.scroll_bar_position = text.bag_scroll;
    host.menu_start_scroll_bar(state);
    state.cursor.menu_cursor = text.bag_cursor;
    host.menu_figure_colours(state, picture, game);
    state.lines_on = LINES_OF_SCREEN;
    menu_show(state, MenuPart::Layer2, text.jp);
    menu_cursor_show(state, picture);
}

/// `MenuItemsBegin`: step 0 of the item screen: opens it with the hand in the
/// bag.
pub fn menu_items_begin(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn ItemScreenHost,
) -> Flow {
    host.menu_cursor_sound(state);
    state.menu_step = CHOOSE_FIRST;
    menu_items_open(state, text, game, picture, host);
    flow_done()
}

/// `MenuItemsChooseAction`: step 1: the player chooses between using things
/// and putting the bag in order, or goes back to the first screen.
pub fn menu_items_choose_action(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn ItemScreenHost,
) -> Flow {
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
        host.menu_cursor_sound(state);
        if state.cursor.menu_cursor == use_place(text) {
            state.second_hand.scroll_bar_off = false;
            state.cursor.menu_cursor = text.bag_cursor;
            text.help_text_anew = true;
            state.menu_step = CHOOSE_FIRST;
        } else if state.cursor.menu_cursor == sort_place(text) {
            state.menu_step = SORT;
        }
    } else if state.cursor.menu_buttons & MENU_CANCEL != 0 {
        host.menu_back_to_main(state, text, game, picture);
    } else if state.cursor.menu_cursor != state.cursor.cursor_before {
        host.menu_cursor_sound(state);
    }
    flow_done()
}

/// `MenuItemsChooseFirst`: step 2: the player goes along the bag and chooses
/// a thing.
#[allow(clippy::too_many_arguments)]
pub fn menu_items_choose_first(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    host: &mut dyn ItemScreenHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & MENU_CONFIRM != 0 {
            host.menu_cursor_sound(state);
            text.first_place = text.item_place;
            state.second_hand.second_hand_row = text.bag_cursor;
            state.second_hand.second_hand_scroll = text.bag_scroll;
            host.menu_start_bag_hand(state);
            state.menu_step = CHOOSE_SECOND;
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            host.menu_cursor_sound(state);
            state.menu_step = CHOOSE_ACTION;
            state.second_hand.scroll_bar_off = true;
            state.cursor.menu_cursor = use_place(text);
            text.help_text_anew = true;
            host.menu_help_show(state, text, game, resources, 0);
            return chain.leave(at, keep, flow_done());
        }
        at = MOVING;
    }
    let flow = if at == MOVING {
        menu_item_list_move(
            chain,
            state,
            text,
            game,
            resources,
            item_facts,
            item_uses,
            item_names,
            item_kinds,
            host,
        )
    } else {
        flow_done()
    };
    if flow == Flow::Waits {
        chain.leave(at, keep, flow_wait())
    } else {
        chain.leave(at, keep, flow_done())
    }
}

fn swap(game: &mut Game, one: u8, other: u8) {
    let a = usize::from(one);
    let b = usize::from(other);
    if a >= BAG_PLACES || b >= BAG_PLACES {
        return;
    }
    game.bag_items.swap(a, b);
    game.bag_counts.swap(a, b);
}

fn back_to_first(state: &mut MenuState, host: &mut dyn ItemScreenHost) {
    state.menu_step = CHOOSE_FIRST;
    host.menu_task_stop(1u16 << crate::menu::SLOT_SECOND_HAND);
}

/// `MenuItemsChooseSecond`: step 3: the player chooses where the thing goes,
/// or uses it by confirming at the same place again.
#[allow(clippy::too_many_arguments)]
pub fn menu_items_choose_second(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    host: &mut dyn ItemScreenHost,
) -> Flow {
    const CHOOSING: u16 = 0;
    const MOVING: u16 = 1;
    const USING: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    let mut waits = false;
    let mut active = true;
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) == 0 {
            at = MOVING;
        } else if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            back_to_first(state, host);
            active = false;
        } else {
            host.menu_cursor_sound(state);
            text.item_chosen = game.bag_items[usize::from(text.first_place)];
            if text.item_place != text.first_place {
                swap(game, text.first_place, text.item_place);
                menu_item_list_draw(
                    state,
                    text,
                    game,
                    item_facts,
                    item_uses,
                    item_names,
                    item_kinds,
                );
                back_to_first(state, host);
                active = false;
            } else if !item_usable_here(text, item_facts, item_uses, text.item_chosen) {
                back_to_first(state, host);
                if text.item_chosen != 0
                    && usize::from(text.item_chosen) < FIRST_USED_ITEM
                {
                    state.second_hand.scroll_bar_off = true;
                    state.menu_step = SHOW_FACTS;
                    host.menu_item_facts(state, text, game);
                }
                active = false;
            } else {
                at = USING;
            }
        }
    }
    if active && at == MOVING {
        let flow = menu_item_list_move(
            chain,
            state,
            text,
            game,
            resources,
            item_facts,
            item_uses,
            item_names,
            item_kinds,
            host,
        );
        if flow == Flow::Waits {
            waits = true;
        } else {
            active = false;
        }
    }
    if active && at == USING {
        if host.menu_item_use(chain, state, text, game, picture, resources) == Flow::Waits {
            waits = true;
        } else {
            back_to_first(state, host);
        }
    }
    let flow = if waits { flow_wait() } else { flow_done() };
    chain.leave(at, keep, flow)
}

/// `MenuItemsShowFacts`: step 5: the facts of something to wear stay on the
/// screen until the player has read them.
pub fn menu_items_show_facts(state: &mut MenuState, host: &mut dyn ItemScreenHost) -> Flow {
    state.cursor.cursor_stays = true;
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        host.menu_cursor_sound(state);
        state.lines_on &= !LINE_WINDOW;
        state.menu_step = CHOOSE_FIRST;
        state.second_hand.scroll_bar_off = false;
    }
    flow_done()
}

#[derive(Clone)]
struct Sorting {
    counts: [u8; ITEMS_COUNT],
    place: usize,
}

impl Default for Sorting {
    fn default() -> Self {
        Self {
            counts: [0; ITEMS_COUNT],
            place: 0,
        }
    }
}

fn put_back(game: &mut Game, bag: &mut Sorting, item: usize) {
    let count = bag.counts.get(item).copied().unwrap_or(0);
    if count != 0 && bag.place < BAG_PLACES {
        game.bag_items[bag.place] = item as u8;
        game.bag_counts[bag.place] = count;
        bag.place += 1;
    }
}

fn is_key(item_facts: &[ItemFacts], item: usize) -> bool {
    item_facts
        .get(item)
        .is_some_and(|facts| facts.flags & ITEM_KEY != 0)
}

const CLASS_ENDS: [usize; 5] = [
    FIRST_ARMOUR,
    FIRST_HELMET,
    FIRST_ACCESSORY,
    FIRST_USED_ITEM,
    ITEMS_COUNT,
];

fn menu_sort_one_class(
    game: &mut Game,
    bag: &mut Sorting,
    item_facts: &[ItemFacts],
    class: ItemClass,
) {
    let class_index = class as usize;
    let start = if class == ItemClass::Weapon {
        0
    } else {
        CLASS_ENDS.get(class_index - 1).copied().unwrap_or(ITEMS_COUNT)
    };
    let end = CLASS_ENDS.get(class_index).copied().unwrap_or(ITEMS_COUNT);
    for item in start..end.min(ITEMS_COUNT) {
        if !is_key(item_facts, item) {
            put_back(game, bag, item);
        }
    }
}

/// `MenuSortBag`: puts the bag in order: first the things to use, then those
/// of the story, then weapons, armour, helmets and accessories.
pub fn menu_sort_bag(game: &mut Game, item_facts: &[ItemFacts]) {
    let mut bag = Sorting::default();
    for place in 0..BAG_PLACES {
        let item = game.bag_items[place];
        if item != 0 && usize::from(item) < ITEMS {
            let count = u32::from(bag.counts[usize::from(item)]) + u32::from(game.bag_counts[place]);
            bag.counts[usize::from(item)] = count.min(99) as u8;
        }
    }
    game.bag_items = [0; BAG_PLACES];
    game.bag_counts = [0; BAG_PLACES];
    menu_sort_one_class(game, &mut bag, item_facts, ItemClass::Other);
    for item in 0..ITEMS {
        if is_key(item_facts, item) {
            put_back(game, &mut bag, item);
        }
    }
    for class in [
        ItemClass::Weapon,
        ItemClass::Armour,
        ItemClass::Helmet,
        ItemClass::Accessory,
    ] {
        menu_sort_one_class(game, &mut bag, item_facts, class);
    }
}

/// `MenuItemsSort`: step 4: puts the bag in order and goes back to step 1.
#[allow(clippy::too_many_arguments)]
pub fn menu_items_sort(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
) -> Flow {
    menu_sort_bag(game, item_facts);
    menu_item_list_draw(
        state,
        text,
        game,
        item_facts,
        item_uses,
        item_names,
        item_kinds,
    );
    state.cursor.menu_cursor = use_place(text);
    state.menu_step = CHOOSE_ACTION;
    let _ = menu_fill_box;
    flow_done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        helps: Vec<u8>,
        commands: Vec<usize>,
    }
    impl ItemListHost for Host {
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, item: u8) {
            self.helps.push(item);
        }
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool {
            false
        }
    }
    impl ItemScreenHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = MENU_CONFIRM;
        }
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_start_bag_hand(&mut self, _state: &mut MenuState) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {}
        fn menu_item_use(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
            _resources: &mut VideoResources,
        ) -> Flow {
            flow_done()
        }
        fn menu_item_facts(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &Game,
        ) {
        }
    }

    #[test]
    fn item_screen_opens_sorts_and_runs_steps() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut game = Game::default();
        let mut picture = Picture::new();
        let item_facts = vec![ItemFacts::default(); ITEMS];
        let item_uses = vec![ItemUse::default(); ITEMS];
        let item_names = vec![[0u8; NAME_ROW]; ITEMS];
        let kinds = BlockSet::from_parts(vec![0, 0], &[]);
        let mut host = Host {
            helps: Vec::new(),
            commands: Vec::new(),
        };
        let flow = menu_items_begin(&mut state, &mut text, &mut game, &mut picture, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, CHOOSE_FIRST);
        assert!(host.commands.contains(&LIST_ITEM_SCREEN));
        // The original list stops at the 242nd of the bag's 256 places.
        assert_eq!(state.cursor.list_last_top, 232);
        assert_eq!(state.cursor.list_last_cursor, 9);
        let mut jp = text.clone();
        jp.jp = true;
        menu_items_open(&mut state, &mut jp, &mut game, &mut picture, &mut host);
        assert_eq!(state.cursor.list_last_top, 111);
        assert_eq!(state.cursor.list_last_cursor, 18);
        menu_items_show_panel(
            &mut state,
            &mut text,
            &game,
            &mut picture,
            &item_facts,
            &item_uses,
            &item_names,
            &kinds,
            &[1u16; 8],
            &[2u16; 4],
            &mut host,
        );
        assert_eq!(state.lines_on, LINES_OF_PANEL);
        assert_eq!(picture.colours[80], 1);
        assert_eq!(picture.colours[32], 2);

        let mut chain = FlowChain::new();
        let flow = menu_items_choose_first(
            &mut chain,
            &mut state,
            &mut text,
            &game,
            &mut resources,
            &item_facts,
            &item_uses,
            &item_names,
            &kinds,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, CHOOSE_SECOND);

        game.bag_items[0] = 0xBE;
        game.bag_counts[0] = 5;
        game.bag_items[1] = 5;
        game.bag_counts[1] = 3;
        game.bag_items[2] = 0xBE;
        game.bag_counts[2] = 99;
        game.bag_items[3] = 1;
        game.bag_counts[3] = 1;
        menu_sort_bag(&mut game, &item_facts);
        assert_eq!(game.bag_items[0], 0xBE);
        assert_eq!(game.bag_counts[0], 99);
        assert_eq!(game.bag_items[1], 1);
        assert_eq!(game.bag_counts[1], 1);
        assert_eq!(game.bag_items[2], 5);
        assert_eq!(game.bag_counts[2], 3);
        let flow = menu_items_sort(
            &mut state,
            &mut text,
            &mut game,
            &item_facts,
            &item_uses,
            &item_names,
            &kinds,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, CHOOSE_ACTION);
        let _ = (menu_items_choose_action, menu_items_choose_second, menu_items_show_facts, menu_items_return_to_panel);
    }
}
