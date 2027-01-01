//! `item_won.c`: an item taken from an enemy or won in a battle.

use crate::btlgfx::figures::MEMBERS;
use crate::btlgfx::menus::{BATTLE_ITEMS, BattleItem};
use crate::battle::item_and_money_services::{MOST_OF_ITEM, battle_add_item};
use crate::battle::item_menu_list::{battle_item_of, item_for_battle};
use crate::battle::state::BattleState;
use crate::data::tables::items::{ItemFacts, ItemUse};
use crate::system::game::Game;

impl BattleState {
    /// `BattleWinItem`: gives the party an item in the middle of a battle.
    pub fn battle_win_item(
        &mut self,
        game: &mut Game,
        item: u8,
        item_facts: &[ItemFacts],
        item_uses: &[ItemUse],
    ) {
        if !item_for_battle(item, item_facts) {
            let _ = battle_add_item(game, item);
            return;
        }
        let actor = usize::from(self.turn_actor);
        self.battle_list_won_item(self.turn_actor);
        if let Some(slot) = self.fighters.items_won.get_mut(actor) {
            *slot = battle_item_of(item, 1, item_uses);
        }
    }

    /// `BattleListWonItem`: puts a won item into the battle's item list.
    pub fn battle_list_won_item(&mut self, member: u8) {
        let index = usize::from(member);
        if index >= MEMBERS {
            return;
        }
        let winning = self.fighters.items_won[index];
        if !self.fighters.item_won_waits[index] || winning.item == 0 {
            return;
        }
        let mut place: Option<usize> = None;
        for (entry, slot) in self.battle_items.iter().enumerate().take(BATTLE_ITEMS) {
            if slot.item == winning.item {
                place = Some(entry);
                break;
            }
            if place.is_none() && slot.item == 0 {
                place = Some(entry);
            }
        }
        if let Some(entry) = place {
            if self.battle_items[entry].item == 0 {
                self.battle_items[entry] = winning;
            } else if self.battle_items[entry].count < MOST_OF_ITEM {
                self.battle_items[entry].count += 1;
            }
        }
        self.fighters.item_won_waits[index] = false;
        self.fighters.items_won[index] = BattleItem::default();
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        FIRST_USED_ITEM, ITEM_FOR_BATTLE, ITEMS, ItemFacts, ItemUse, USED_ITEMS,
    };

    #[test]
    fn winning_battle_item_waits_and_moves_into_list() {
        let mut facts = vec![ItemFacts::default(); ITEMS];
        facts[FIRST_USED_ITEM].flags = ITEM_FOR_BATTLE;
        let mut uses = vec![ItemUse::default(); USED_ITEMS];
        uses[0].reach = 7;
        let mut state = BattleState::default();
        state.turn_actor = 1;
        let mut game = Game::default();
        state.battle_win_item(&mut game, 0x10, &facts, &uses);
        assert_eq!(game.bag_items[0], 0x10);
        assert_eq!(game.bag_counts[0], 1);

        state.battle_win_item(&mut game, FIRST_USED_ITEM as u8, &facts, &uses);
        assert_eq!(state.fighters.items_won[1].item, FIRST_USED_ITEM as u8);
        state.fighters.item_won_waits[1] = true;
        state.battle_list_won_item(1);
        assert_eq!(state.battle_items[0].item, FIRST_USED_ITEM as u8);
        assert_eq!(state.battle_items[0].count, 1);
        assert!(state.fighters.items_won[1].item == 0);
        assert!(!state.fighters.item_won_waits[1]);

        state.battle_items[0].count = 1;
        state.fighters.items_won[1] = BattleItem {
            item: FIRST_USED_ITEM as u8,
            count: 1,
            ..BattleItem::default()
        };
        state.fighters.item_won_waits[1] = true;
        state.battle_list_won_item(1);
        assert_eq!(state.battle_items[0].count, 2);
    }
}
