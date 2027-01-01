//! `shop_sums.c`: the shop's sums: prices, how many can be bought or sold,
//! and the purse with its limit.

use crate::data::tables::items::ItemFacts;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{MOST_MONEY, MOST_OF_ONE};
use crate::system::game::story_byte;
use crate::system::game::Game;

pub const ITEMS_COUNT: usize = 242;
pub const SHOP_PRICES: usize = 242;

/// The shop's prices and the present trade state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopSumState {
    pub prices: Vec<u16>,
    pub pieces_most: u8,
    pub piece_price: u32,
}

impl Default for ShopSumState {
    fn default() -> Self {
        Self {
            prices: vec![0; ITEMS_COUNT],
            pieces_most: 0,
            piece_price: 0,
        }
    }
}

/// `ShopPriceOf`: what the shop asks for an item: its value times the number
/// that the story gives the shops.
pub fn shop_price_of(game: &Game, item_facts: &[ItemFacts], item: u8) -> u16 {
    const WHOLE: u32 = 256;
    const MOST: u32 = 0xFFFF;
    const TOO_HIGH: u16 = 65000;
    let value = item_facts
        .get(usize::from(item))
        .map_or(0, |facts| u32::from(facts.value));
    let price = (value * u32::from(game.story_word(story_byte::SHOP_PRICES))).div_ceil(WHOLE);
    if price == 0 {
        1
    } else if price > MOST {
        TOO_HIGH
    } else {
        price as u16
    }
}

/// `ShopPaysFor`: what the shop pays for an item.
pub fn shop_pays_for(item_facts: &[ItemFacts], item: u8) -> u16 {
    let value = item_facts
        .get(usize::from(item))
        .map_or(0, |facts| u32::from(facts.value));
    value.div_ceil(2) as u16
}

fn begin_trade(text: &mut MenuTextState, sums: &mut ShopSumState, price: u16, money: u32) {
    let most = if price != 0 {
        money / u32::from(price)
    } else {
        u32::from(MOST_OF_ONE)
    };
    text.text_pieces = 1;
    sums.piece_price = u32::from(price);
    text.text_trade_sum = u32::from(price);
    sums.pieces_most = most.min(u32::from(MOST_OF_ONE)) as u8;
}

/// `ShopBuyMost`: gets ready to choose how many pieces to buy.
pub fn shop_buy_most(
    game: &Game,
    text: &mut MenuTextState,
    sums: &mut ShopSumState,
    item: u8,
) {
    let price = sums.prices.get(usize::from(item)).copied().unwrap_or(0);
    begin_trade(text, sums, price, game.money);
}

/// `ShopSellMost`: gets ready to choose how many pieces to sell.
pub fn shop_sell_most(
    game: &Game,
    text: &mut MenuTextState,
    sums: &mut ShopSumState,
    item_facts: &[ItemFacts],
    item: u8,
) {
    let price = shop_pays_for(item_facts, item);
    let room = MOST_MONEY.saturating_sub(game.money);
    begin_trade(text, sums, price, room);
}

/// `ShopMoneyAdd`: puts what the shop pays into the purse.
pub fn shop_money_add(game: &mut Game, text: &MenuTextState) {
    let money = game.money.wrapping_add(text.text_trade_sum);
    game.money = money.min(MOST_MONEY);
}

/// `ShopMoneyTake`: takes the sum of a purchase from the purse.
pub fn shop_money_take(game: &mut Game, text: &MenuTextState) {
    let sum = text.text_trade_sum;
    game.money -= if sum < game.money { sum } else { game.money };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::ItemFacts;
    use crate::menu::text_codes::MenuTextState;
    use crate::system::game::Game;

    #[test]
    fn prices_trades_and_money_limits_work() {
        let mut game = Game::default();
        let mut facts = vec![ItemFacts::default(); 242];
        facts[5].value = 100;
        facts[6].value = 1;
        game.story[story_byte::SHOP_PRICES] = 128;
        assert_eq!(shop_price_of(&game, &facts, 5), 50);
        assert_eq!(shop_price_of(&game, &facts, 6), 1);
        assert_eq!(shop_pays_for(&facts, 5), 50);
        let mut text = MenuTextState::default();
        let mut sums = ShopSumState::default();
        sums.prices[5] = 50;
        game.money = 120;
        shop_buy_most(&game, &mut text, &mut sums, 5);
        assert_eq!(text.text_pieces, 1);
        assert_eq!(sums.pieces_most, 2);
        assert_eq!(sums.piece_price, 50);
        assert_eq!(text.text_trade_sum, 50);
        shop_money_take(&mut game, &text);
        assert_eq!(game.money, 70);
        text.text_trade_sum = 10;
        shop_money_add(&mut game, &text);
        assert_eq!(game.money, 80);
        game.money = MOST_MONEY - 5;
        text.text_trade_sum = 10;
        shop_money_add(&mut game, &text);
        assert_eq!(game.money, MOST_MONEY);
        game.money = 0;
        text.text_trade_sum = 50;
        shop_money_take(&mut game, &text);
        assert_eq!(game.money, 0);
        shop_sell_most(&game, &mut text, &mut sums, &facts, 5);
        assert_eq!(text.text_trade_sum, 50);
    }
}
