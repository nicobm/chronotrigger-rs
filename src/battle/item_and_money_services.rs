//! `item_and_money_services.c`: the party's bag and money, for the whole game.

use crate::system::game::{Game, BAG_PLACES};

pub const MOST_OF_ITEM: u8 = 99;

/// `bag_place_of`: the place an item is in, or `BAG_PLACES` when it is not.
#[must_use]
pub fn bag_place_of(game: &Game, item: u8) -> usize {
    let mut place = 0;
    while place < BAG_PLACES && game.bag_items[place] != item {
        place += 1;
    }
    place
}

/// `BattleHasItem`: says whether an item is in the bag.
#[must_use]
pub fn battle_has_item(game: &Game, item: u8) -> bool {
    item != 0 && bag_place_of(game, item) < BAG_PLACES
}

/// `BattleAddItem`: puts one of an item into the bag.
pub fn battle_add_item(game: &mut Game, item: u8) -> u8 {
    if item == 0 {
        return 0;
    }
    let found = bag_place_of(game, item);
    if found < BAG_PLACES {
        if game.bag_counts[found] >= MOST_OF_ITEM {
            return 0;
        }
        game.bag_counts[found] += 1;
        return game.bag_counts[found];
    }
    // Original bug: the empty place was never checked before writing, so in a
    // full bag the new item overwrote the first place.
    let place = bag_place_of(game, 0);
    let place = if place == BAG_PLACES { 0 } else { place };
    game.bag_items[place] = item;
    game.bag_counts[place] = game.bag_counts[place].wrapping_add(1);
    game.bag_counts[place]
}

/// `BattleTakeItem`: takes one of an item out of the bag.
pub fn battle_take_item(game: &mut Game, item: u8) -> bool {
    if item == 0 {
        return false;
    }
    let place = bag_place_of(game, item);
    if place == BAG_PLACES || game.bag_counts[place] == 0 {
        return false;
    }
    game.bag_counts[place] -= 1;
    if game.bag_counts[place] == 0 {
        game.bag_items[place] = 0;
    }
    true
}

/// `BattleCanPay`: says whether the party has so much money.
#[must_use]
pub fn battle_can_pay(game: &Game, amount: u32) -> bool {
    game.money >= amount
}

/// `BattleAddMoney`: adds an amount to the party's money, up to 9,999,999.
pub fn battle_add_money(game: &mut Game, amount: u32) -> bool {
    if amount == 0 {
        return true;
    }
    // Original bug: the 24-bit limit 0x98967F was held to byte by byte.
    let low_sum = (game.money & 0xFFFF) + (amount & 0xFFFF);
    let mut low = low_sum & 0xFFFF;
    let mut high = ((game.money >> 16) & 0xFF) + u32::from(low_sum > 0xFFFF);
    if high < 0x98 {
        game.money = ((high & 0xFF) << 16) | low;
        return true;
    }
    high = 0x98;
    if low < 0x9680 {
        game.money = ((high & 0xFF) << 16) | low;
        return true;
    }
    low = 0x967F;
    game.money = (high << 16) | low;
    false
}

/// `BattlePay`: takes an amount from the party's money if there is enough.
pub fn battle_pay(game: &mut Game, amount: u32) -> bool {
    if !battle_can_pay(game, amount) {
        return false;
    }
    game.money -= amount;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::{Game, BAG_PLACES};

    #[test]
    fn bag_items_and_money_services_follow_the_bag() {
        let mut game = Game::default();
        assert!(!battle_has_item(&game, 1));
        assert_eq!(battle_add_item(&mut game, 0), 0);
        assert_eq!(battle_add_item(&mut game, 5), 1);
        assert!(battle_has_item(&game, 5));
        assert_eq!(battle_add_item(&mut game, 5), 2);
        assert_eq!(game.bag_counts[0], 2);
        assert!(battle_take_item(&mut game, 5));
        assert!(battle_take_item(&mut game, 5));
        assert!(!battle_take_item(&mut game, 5));
        assert_eq!(game.bag_items[0], 0);
        game.bag_items[3] = 7;
        game.bag_counts[3] = MOST_OF_ITEM;
        assert_eq!(battle_add_item(&mut game, 7), 0);
        assert!(!battle_can_pay(&game, 100));
        assert!(battle_add_money(&mut game, 100));
        assert_eq!(game.money, 100);
        assert!(battle_can_pay(&game, 100));
        assert!(battle_pay(&mut game, 40));
        assert_eq!(game.money, 60);
        assert!(!battle_pay(&mut game, 100));
        game.money = 0x98967F;
        assert!(!battle_add_money(&mut game, 1));
        assert_eq!(game.money, 0x98967F);
        assert_eq!(bag_place_of(&game, 99), BAG_PLACES);
        assert_eq!(bag_place_of(&game, 0), 0);
    }

    #[test]
    fn full_bag_overwrites_first_place_and_money_limit_is_bytewise() {
        let mut game = Game::default();
        for place in 0..BAG_PLACES {
            game.bag_items[place] = 1 + (place as u8 % 200);
            game.bag_counts[place] = 1;
        }
        game.bag_items[0] = 7;
        game.bag_counts[0] = 0;
        assert_eq!(battle_add_item(&mut game, 250), 1);
        assert_eq!(game.bag_items[0], 250);
        assert_eq!(game.bag_counts[0], 1);

        game.money = 0x98 << 16 | 0x967E;
        assert!(!battle_add_money(&mut game, 2));
        assert_eq!(game.money, 0x98967F);
        game.money = 0x99 << 16;
        assert!(battle_add_money(&mut game, 0));
        assert_eq!(game.money, 0x990000);
    }
}
