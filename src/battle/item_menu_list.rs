//! `item_menu_list.c`: the battle's own list of usable items and party weapons.

use crate::btlgfx::figures::{FIGHTERS, MEMBERS};
use crate::btlgfx::menus::{BATTLE_ITEMS, BattleItem};
use crate::battle::state::BattleState;
use crate::data::tables::items::{
    FIRST_USED_ITEM, ITEM_FOR_BATTLE, ITEMS, ItemFacts, ItemUse, USED_ITEMS,
};
use crate::system::game::{BAG_PLACES, Game};

/// `item_for_battle`: whether an item can be used in battle.
#[must_use]
pub fn item_for_battle(item: u8, item_facts: &[ItemFacts]) -> bool {
    let number = usize::from(item);
    (FIRST_USED_ITEM..ITEMS).contains(&number)
        && item_facts
            .get(number)
            .is_some_and(|facts| facts.flags & ITEM_FOR_BATTLE != 0)
}

/// `BattleListItem`: the entry of a usable item in the battle list.
#[must_use]
pub fn battle_item_of(item: u8, count: u8, item_uses: &[ItemUse]) -> BattleItem {
    let use_index = usize::from(item).saturating_sub(FIRST_USED_ITEM);
    let reach = item_uses
        .get(use_index.min(USED_ITEMS.saturating_sub(1)))
        .map_or(0, |of| of.reach);
    BattleItem {
        item,
        reach,
        count,
        ..BattleItem::default()
    }
}

/// `BattleListItems`: makes the battle's item list out of the bag.
pub fn battle_list_items(
    state: &mut BattleState,
    game: &Game,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
) {
    state.battle_items = [BattleItem::default(); BATTLE_ITEMS];
    let mut entry = 0usize;
    for place in 0..BAG_PLACES {
        let item = game.bag_items[place];
        if item == 0 {
            entry += 1;
        } else if item_for_battle(item, item_facts) {
            if let Some(slot) = state.battle_items.get_mut(entry) {
                *slot = battle_item_of(item, game.bag_counts[place], item_uses);
            }
            entry += 1;
        }
        if entry >= BATTLE_ITEMS {
            break;
        }
    }
}

fn weapon_user(state: &BattleState, weapon: u8, item_facts: &[ItemFacts]) -> u8 {
    let Some(facts) = item_facts.get(usize::from(weapon)) else {
        return 0;
    };
    for (character, &member) in state.member_place_of.iter().enumerate() {
        if facts.wearers & (0x80 >> character) != 0 {
            return if usize::from(member) < MEMBERS {
                0x80 >> member
            } else {
                0
            };
        }
    }
    0
}

/// `BattleListWeapons`: makes the short list of the party's weapons.
pub fn battle_list_weapons(state: &mut BattleState, item_facts: &[ItemFacts]) {
    state.party_weapons = [BattleItem::default(); MEMBERS];
    for member in 0..MEMBERS {
        let weapon = state.fighters.fighters[member].weapon;
        if weapon != 0 {
            let users = weapon_user(state, weapon, item_facts);
            state.party_weapons[member] = BattleItem {
                item: weapon,
                unusable: true,
                count: 1,
                users,
                ..BattleItem::default()
            };
        }
    }
}

const _: () = {
    let _ = FIGHTERS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::ItemFacts;

    fn facts() -> Vec<ItemFacts> {
        let mut facts = vec![ItemFacts::default(); ITEMS];
        facts[FIRST_USED_ITEM].flags = ITEM_FOR_BATTLE;
        facts[FIRST_USED_ITEM + 1].flags = ITEM_FOR_BATTLE;
        facts[0x30].wearers = 0x80;
        facts
    }

    fn uses() -> Vec<ItemUse> {
        let mut uses = vec![ItemUse::default(); USED_ITEMS];
        uses[0].reach = 7;
        uses
    }

    #[test]
    fn battle_items_list_bag_entries_and_count() {
        let facts = facts();
        let uses = uses();
        assert!(item_for_battle(FIRST_USED_ITEM as u8, &facts));
        assert!(!item_for_battle(0x10, &facts));
        let entry = battle_item_of(FIRST_USED_ITEM as u8, 3, &uses);
        assert_eq!(entry.reach, 7);
        assert_eq!(entry.count, 3);
        let mut game = Game::default();
        game.bag_items[0] = FIRST_USED_ITEM as u8;
        game.bag_counts[0] = 2;
        game.bag_items[1] = 0x10;
        game.bag_items[2] = (FIRST_USED_ITEM + 1) as u8;
        game.bag_counts[2] = 1;
        let mut state = BattleState::default();
        battle_list_items(&mut state, &game, &facts, &uses);
        assert_eq!(state.battle_items[0].item, FIRST_USED_ITEM as u8);
        assert_eq!(state.battle_items[0].count, 2);
        assert_eq!(state.battle_items[1].item, (FIRST_USED_ITEM + 1) as u8);
        assert_eq!(state.battle_items[2].item, 0);
    }

    #[test]
    fn party_weapons_mark_the_wearer() {
        let facts = facts();
        let mut state = BattleState::default();
        state.member_place_of[0] = 1;
        state.fighters.fighters[1].weapon = 0x30;
        state.fighters.fighters[2].weapon = 0x30;
        battle_list_weapons(&mut state, &facts);
        assert_eq!(state.party_weapons[0].item, 0);
        assert_eq!(state.party_weapons[1].item, 0x30);
        assert!(state.party_weapons[1].unusable);
        assert_eq!(state.party_weapons[1].users, 0x80 >> 1);
        assert_eq!(state.party_weapons[2].users, 0x80 >> 1);
    }
}
