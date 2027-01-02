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
    /// What the last `ShopDivide` left in the original's quotient bytes. It
    /// is kept when `ShopSellMost` skips dividing because the purse is full.
    pub quotient: u32,
}

impl Default for ShopSumState {
    fn default() -> Self {
        Self {
            prices: vec![0; ITEMS_COUNT],
            pieces_most: 0,
            piece_price: 0,
            quotient: 0,
        }
    }
}

/// `ShopMultiplyWord`: the byte-at-a-time product of `ShopMakePrices`. Each
/// 16-bit store drops a carry out of its top, which is the original's result.
fn shop_multiply_word(value: u16, factor: u16) -> u32 {
    let value = value.to_le_bytes();
    let factor = factor.to_le_bytes();
    let mut product = [0u8; 4];
    let add_product = |product: &mut [u8; 4], place: usize, addend: u16| {
        let lo = product.get(place).copied().unwrap_or(0);
        let hi = product.get(place + 1).copied().unwrap_or(0);
        let sum = u16::from_le_bytes([lo, hi]).wrapping_add(addend);
        let bytes = sum.to_le_bytes();
        if let Some(slot) = product.get_mut(place) {
            *slot = bytes[0];
        }
        if let Some(slot) = product.get_mut(place + 1) {
            *slot = bytes[1];
        }
    };
    for (n, &factor_byte) in factor.iter().enumerate() {
        let addend = u16::from(value[0]) * u16::from(factor_byte);
        add_product(&mut product, n, addend);
    }
    for (n, &factor_byte) in factor.iter().enumerate() {
        let addend = u16::from(value[1]) * u16::from(factor_byte);
        add_product(&mut product, 1 + n, addend);
    }
    u32::from_le_bytes(product)
}

/// `ShopMakePrices`, `ShopPriceOf`: what the shop asks for an item: its value
/// times the number that the story gives the shops. Rounding 65535 up wraps
/// to 0 and is then made 1, as in the original.
pub fn shop_price_of(game: &Game, item_facts: &[ItemFacts], item: u8) -> u16 {
    const TOO_HIGH: u16 = 65000;
    let value = item_facts
        .get(usize::from(item))
        .map_or(0, |facts| facts.value);
    let factor = game.story_word(story_byte::SHOP_PRICES);
    let product = shop_multiply_word(value, factor);
    if ((product >> 24) & 0xFF) != 0 {
        return TOO_HIGH;
    }
    let mut price = ((product >> 8) & 0xFFFF) as u16;
    if (product & 0xFF) != 0 {
        price = price.wrapping_add(1);
    }
    if price == 0 {
        1
    } else {
        price
    }
}

/// `ShopPaysFor`: what the shop pays for an item.
pub fn shop_pays_for(item_facts: &[ItemFacts], item: u8) -> u16 {
    let value = item_facts
        .get(usize::from(item))
        .map_or(0, |facts| u32::from(facts.value));
    value.div_ceil(2) as u16
}

fn begin_trade(text: &mut MenuTextState, price: u16) {
    text.text_pieces = 1;
    text.text_trade_sum = u32::from(price);
}

/// `ShopBuyMost`: gets ready to choose how many pieces to buy.
pub fn shop_buy_most(
    game: &Game,
    text: &mut MenuTextState,
    sums: &mut ShopSumState,
    item: u8,
) {
    let price = sums.prices.get(usize::from(item)).copied().unwrap_or(0);
    begin_trade(text, price);
    sums.piece_price = u32::from(price);
    if price == 0 {
        sums.pieces_most = MOST_OF_ONE;
        return;
    }
    let quotient = game.money / u32::from(price);
    sums.quotient = quotient & 0x00FF_FFFF;
    sums.pieces_most = quotient.min(u32::from(MOST_OF_ONE)) as u8;
}

/// `ShopSellMost`: gets ready to choose how many pieces to sell. When the
/// purse is already over its limit the original skips the division, so the
/// quotient left by the trade before decides how many can be sold.
pub fn shop_sell_most(
    game: &Game,
    text: &mut MenuTextState,
    sums: &mut ShopSumState,
    item_facts: &[ItemFacts],
    item: u8,
) {
    let price = shop_pays_for(item_facts, item);
    begin_trade(text, price);
    sums.piece_price = u32::from(price);
    if price == 0 {
        sums.pieces_most = MOST_OF_ONE;
        return;
    }
    let quotient = if game.money <= MOST_MONEY {
        let room = MOST_MONEY - game.money;
        let quotient = room / u32::from(price);
        sums.quotient = quotient & 0x00FF_FFFF;
        quotient
    } else {
        sums.quotient
    };
    sums.pieces_most = if quotient == 0 {
        0
    } else {
        quotient.min(u32::from(MOST_OF_ONE)) as u8
    };
}

/// `ShopMoneyAdd`: puts what the shop pays into the purse.
pub fn shop_money_add(game: &mut Game, text: &MenuTextState) {
    let money = game.money.wrapping_add(text.text_trade_sum);
    game.money = money.min(MOST_MONEY);
}

/// `ShopMoneyTake`: takes the sum of a purchase from the purse. The original
/// sets the high byte of the greatest amount on a borrow, which
/// `ShopMoneyLimit` then clamps to 9999999.
pub fn shop_money_take(game: &mut Game, text: &MenuTextState) {
    const MOST_MONEY_LOW: u16 = 0x967F;
    const MOST_MONEY_HIGH: u8 = 0x98;
    let money = game.money;
    let sum = text.text_trade_sum;
    let (low, borrow) = (money as u16).overflowing_sub(sum as u16);
    let high = ((money >> 16) & 0xFF) as u8;
    let sum_high = ((sum >> 16) & 0xFF) as u8;
    let high_diff =
        i32::from(high) - i32::from(sum_high) - i32::from(borrow);
    let mut result_high = high_diff as u8;
    if high_diff < 0 {
        result_high = MOST_MONEY_HIGH;
    }
    let mut result = (u32::from(result_high) << 16) | u32::from(low);
    if result_high > MOST_MONEY_HIGH
        || (result_high == MOST_MONEY_HIGH && low >= MOST_MONEY_LOW)
    {
        result = MOST_MONEY;
    }
    game.money = result;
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
        assert_eq!(game.money, MOST_MONEY);
        shop_sell_most(&game, &mut text, &mut sums, &facts, 5);
        assert_eq!(text.text_trade_sum, 50);
    }

    #[test]
    fn original_price_rounding_and_purse_and_quotient_quirks() {
        let mut game = Game::default();
        let mut facts = vec![ItemFacts::default(); 242];
        // 65027 * 258 = 0x00FFFF06: rounding 65535 up wraps to 0 and becomes 1.
        facts[5].value = 65027;
        game.story[story_byte::SHOP_PRICES] = 0x02;
        game.story[story_byte::SHOP_PRICES + 1] = 0x01;
        assert_eq!(shop_price_of(&game, &facts, 5), 1);

        game.story[story_byte::SHOP_PRICES] = 0x2C;
        game.story[story_byte::SHOP_PRICES + 1] = 0x01;
        assert_eq!(shop_price_of(&game, &facts, 5), 65000);

        let mut text = MenuTextState::default();
        game.money = 0;
        text.text_trade_sum = 50;
        shop_money_take(&mut game, &text);
        assert_eq!(game.money, MOST_MONEY);

        facts[6].value = 10;
        let mut sums = ShopSumState::default();
        sums.prices[5] = 20;
        game.money = 100;
        shop_buy_most(&game, &mut text, &mut sums, 5);
        assert_eq!(sums.quotient, 5);
        assert_eq!(sums.pieces_most, 5);
        game.money = MOST_MONEY + 1;
        shop_sell_most(&game, &mut text, &mut sums, &facts, 6);
        // The trade before left a quotient of 5, so the sale still has that
        // many as its limit.
        assert_eq!(sums.pieces_most, 5);
        assert_eq!(sums.piece_price, 5);
        assert_eq!(text.text_trade_sum, 5);

        let mut fresh = ShopSumState::default();
        shop_sell_most(&game, &mut text, &mut fresh, &facts, 6);
        assert_eq!(fresh.pieces_most, 0);
        game.money = MOST_MONEY - 10;
        shop_sell_most(&game, &mut text, &mut fresh, &facts, 6);
        assert_eq!(fresh.quotient, 2);
        assert_eq!(fresh.pieces_most, 2);
    }
}
