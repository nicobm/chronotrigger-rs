//! `shop_count.c`: how many of a ware: opening and closing that window, and
//! counting up and down with the sum that belongs to it.

use crate::video::picture::VideoResources;
use crate::data::tables::items::{ItemFacts, ITEMS};
use crate::data::tables::text::NAME_ROW;
use crate::menu::bag_items::menu_item_class;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::shop_sums::ShopSumState;
use crate::menu::text_codes::MenuTextState;
use crate::menu::text_numbers::{menu_item_name_write, menu_number_write};
use crate::menu::{
    menu_at, menu_show, number_digits, MenuPart, MenuState, GOES_DOWN, GOES_LEFT, GOES_RIGHT,
    GOES_UP, NO_ROW, SHIFTS_SECOND,
};
use crate::system::game::Game;
use crate::video::picture::{SHOW_1, SHOW_2};

const FACTS_COLUMN: u8 = 14;
const SHOP_COUNT: usize = 50;
const LIST_SHOP_FACTS: usize = 53;

/// What the count window asks of the cursor, command and help modules.
pub trait ShopCountHost {
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_help_show(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game, resources: &mut VideoResources, item: u8);
}

fn facts_columns(text: &MenuTextState) -> u8 {
    if text.jp { 15 } else { 16 }
}

/// `ShopCountWrite`: writes how many are chosen and what they cost.
fn shop_count_write(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn ShopCountHost) {
    host.menu_commands_run(state, text, SHOP_COUNT);
    menu_show(state, MenuPart::Layer1Lower, text.jp);
}

/// `ShopCountMove`, `ShopCountOneMore`, `ShopCountOneLess`, `ShopCountTenMore`,
/// `ShopCountTenLess`, `ShopSumLess`, `ShopSumMore`: changes how many are to
/// be bought or sold when a direction is pressed.
pub fn shop_count_move(
    state: &mut MenuState,
    text: &mut MenuTextState,
    sums: &ShopSumState,
    host: &mut dyn ShopCountHost,
) {
    const STEPS: [i32; 4] = [1, -1, -10, 10];
    let direction = usize::from(state.cursor.direction_number);
    let Some(step) = STEPS.get(direction).copied() else {
        return;
    };
    let mut pieces = i32::from(text.text_pieces) + step;
    pieces = pieces.clamp(1, i32::from(sums.pieces_most).max(1));
    if pieces != i32::from(text.text_pieces) {
        host.menu_cursor_sound(state);
    }
    text.text_pieces = pieces as u8;
    text.text_trade_sum = u32::from(text.text_pieces) * sums.piece_price;
    shop_count_write(state, text, host);
    let _ = (GOES_RIGHT, GOES_LEFT, GOES_DOWN, GOES_UP);
}

/// `ShopCountOpen`: opens the window in which it is chosen how many.
pub fn shop_count_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
    item_names: &[[u8; NAME_ROW]],
    host: &mut dyn ShopCountHost,
) {
    const NAME_COLUMN: usize = 15;
    const NAME_ROW: usize = 55;
    const FACTS_LINE: i16 = 0x16F;
    let ware = text.shop_ware;
    text.text_count = item_facts
        .get(usize::from(ware))
        .map_or(0, |facts| facts.strength);
    state.cursor.menu_cursor = SHOP_COUNT as u8;
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        FACTS_COLUMN,
        facts_columns(text),
        SHOW_1 | SHOW_2,
        FACTS_LINE,
    );
    let at = menu_at(0, NAME_COLUMN, NAME_ROW);
    let _ = menu_item_name_write(state, text, at, ware, item_names);
    shop_count_write(state, text, host);
    let class = menu_item_class(ware) as usize;
    host.menu_commands_run(state, text, LIST_SHOP_FACTS + class);
    let _ = (game, ITEMS);
}

/// `ShopCountClose`: closes that window, and writes the money as it is now.
pub fn shop_count_close(state: &mut MenuState, text: &mut MenuTextState, game: &Game) {
    const MONEY_COLUMN: usize = 3;
    const MONEY_ROW: usize = 9;
    const DIGITS: u8 = 7;
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        FACTS_COLUMN,
        facts_columns(text),
        0,
        0,
    );
    text.shop_row_shown = NO_ROW;
    let at = menu_at(0, MONEY_COLUMN, MONEY_ROW);
    let _ = menu_number_write(
        state,
        text,
        at,
        game.money,
        number_digits(DIGITS),
    );
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `ShopNoExplanation`: empties the line that explains an item.
pub fn shop_no_explanation(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    resources: &mut VideoResources,
    host: &mut dyn ShopCountHost,
) {
    host.menu_help_show(state, text, game, resources, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::shop_sums::ShopSumState;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        helps: Vec<u8>,
        sounds: usize,
    }
    impl ShopCountHost for Host {
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {
            self.sounds += 1;
        }
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, item: u8) {
            self.helps.push(item);
        }
    }

    #[test]
    fn count_open_move_close_and_no_explanation_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            shop_ware: 90,
            ..MenuTextState::default()
        };
        let game = Game::default();
        let facts = vec![ItemFacts::default(); ITEMS];
        let names = vec![[0u8; NAME_ROW]; ITEMS];
        let sums = ShopSumState {
            prices: vec![0; ITEMS],
            pieces_most: 5,
            piece_price: 30,
            quotient: 5,
        };
        let mut host = Host {
            commands: Vec::new(),
            helps: Vec::new(),
            sounds: 0,
        };
        shop_count_open(&mut state, &mut text, &game, &facts, &names, &mut host);
        assert_eq!(state.cursor.menu_cursor as usize, SHOP_COUNT);
        assert_eq!(host.commands[0], SHOP_COUNT);
        assert!(host.commands.contains(&(LIST_SHOP_FACTS + 1)));
        state.cursor.direction_number = GOES_RIGHT;
        text.text_pieces = 1;
        shop_count_move(&mut state, &mut text, &sums, &mut host);
        assert_eq!(text.text_pieces, 2);
        assert_eq!(text.text_trade_sum, 60);
        assert_eq!(host.sounds, 1);
        state.cursor.direction_number = GOES_UP;
        shop_count_move(&mut state, &mut text, &sums, &mut host);
        assert_eq!(text.text_pieces, 5);
        state.cursor.direction_number = GOES_RIGHT;
        shop_count_move(&mut state, &mut text, &sums, &mut host);
        assert_eq!(text.text_pieces, 5);
        shop_count_close(&mut state, &mut text, &game);
        assert_eq!(text.shop_row_shown, NO_ROW);
        shop_no_explanation(&mut state, &mut text, &game, &mut resources, &mut host);
        assert_eq!(host.helps, vec![0]);
        let _ = (SHIFTS_SECOND, GOES_DOWN, GOES_LEFT);
    }
}
