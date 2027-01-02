//! `items_and_records_back.c`: what a battle hands back to the game.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTERS, MEMBERS};
use crate::btlgfx::menus::BATTLE_ITEMS;
use crate::battle::item_and_money_services::bag_place_of;
use crate::battle::state::{BattleState, ORDER_ITEM, ORDER_NONE};
use crate::system::game::{member_there, Game, BAG_PLACES};

fn abilities_of(abilities: crate::data::tables::items::Abilities) -> crate::system::game::Abilities {
    crate::system::game::Abilities {
        power: abilities.power,
        stamina: abilities.stamina,
        speed: abilities.speed,
        magic: abilities.magic,
        accuracy: abilities.accuracy,
        evasion: abilities.evasion,
        magic_defence: abilities.magic_defence,
    }
}

impl BattleState {
    /// `BattleKeepPartyRecords`: writes fighters back to their characters.
    pub fn battle_keep_party_records(&self, game: &mut Game) {
        for (member, fighter) in self.fighters.fighters.iter().take(MEMBERS).enumerate() {
            if !member_there(game, member) {
                continue;
            }
            let Some(number) = game.march.get(member).copied() else {
                continue;
            };
            let character_index = usize::from(number & 7);
            let fighter = *fighter;
            let Some(character) = game.characters.get_mut(character_index) else {
                continue;
            };
            character.marks = fighter.marks;
            character.hp = fighter.hp;
            character.hp_most = fighter.hp_most;
            character.mp = fighter.mp;
            character.mp_most = fighter.mp_most;
            character.abilities = abilities_of(fighter.plain);
            character.level = fighter.level;
            character.experience = fighter.experience;
            character.technique_points = fighter.technique_points;
            character.kind_bits = fighter.kind_bits;
            character.enemy_kind = fighter.enemy_kind;
            character.own_attack = fighter.own_attack;
            character.states = fighter.states;
            character.guards = fighter.guards;
            character.gear_states = fighter.gear_states;
            character.helmet = fighter.helmet;
            character.armour = fighter.armour;
            character.weapon = fighter.weapon;
            character.accessory = fighter.accessory;
            character.experience_wanted = fighter.experience_wanted;
            character.points_wanted = fighter.points_wanted;
            character.raised = abilities_of(fighter.first);
            character.with_gear = abilities_of(fighter.now);
            character.attack = fighter.attack;
            character.defence = fighter.defence;
        }
    }

    /// `BattleGiveBackChosenItem`: counts an item again that was chosen but not used.
    pub fn battle_give_back_chosen_item(&mut self, member: u8) {
        let index = usize::from(member);
        let Some(order) = self.fighters.member_orders.get_mut(index) else {
            return;
        };
        if order.kind != ORDER_ITEM {
            return;
        }
        order.kind = ORDER_NONE;
        let number = order.number;
        for entry in &mut self.battle_items[..BATTLE_ITEMS] {
            if entry.item == number {
                entry.count = entry.count.wrapping_add(1);
                return;
            }
        }
    }

    /// `BattleKeepItems`: puts the battle item list back into the bag.
    pub fn battle_keep_items(&mut self, game: &mut Game) {
        for member in 0..MEMBERS {
            self.battle_give_back_chosen_item(member as u8);
            self.battle_list_won_item(member as u8);
        }
        for entry in &self.battle_items[..BATTLE_ITEMS] {
            if entry.item == 0 {
                continue;
            }
            let place = bag_place_of(game, entry.item);
            if place == BAG_PLACES {
                // Original bug: with the bag full the first new item ended the
                // way back, and the rest of the battle's list was dropped.
                let empty = bag_place_of(game, 0);
                if empty == BAG_PLACES {
                    break;
                }
                game.bag_items[empty] = entry.item;
                game.bag_counts[empty] = entry.count;
                continue;
            }
            game.bag_items[place] = if entry.count == 0 { 0 } else { entry.item };
            game.bag_counts[place] = entry.count;
        }
    }
}

const _: () = {
    let _ = (FIGHTERS, WHO_NONE);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::btlgfx::menus::BattleItem;
    use crate::btlgfx::battle_state::MemberOrder;

    #[test]
    fn keep_party_and_items_write_back_fields_and_bag() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        game.march[0] = 2;
        state.fighters.fighters[0].hp = 44;
        state.fighters.fighters[0].mp = 7;
        state.fighters.fighters[0].level = 9;
        state.fighters.fighters[0].states[1] = 0x40;
        state.fighters.fighters[0].first.power = 5;
        state.fighters.fighters[0].now.power = 8;
        state.battle_keep_party_records(&mut game);
        assert_eq!(game.characters[2].hp, 44);
        assert_eq!(game.characters[2].mp, 7);
        assert_eq!(game.characters[2].level, 9);
        assert_eq!(game.characters[2].states[1], 0x40);
        assert_eq!(game.characters[2].raised.power, 5);
        assert_eq!(game.characters[2].with_gear.power, 8);

        game.bag_items[0] = 0xBD;
        game.bag_counts[0] = 1;
        state.fighters.member_orders[0] = MemberOrder {
            kind: ORDER_ITEM,
            number: 0xBD,
            ..MemberOrder::default()
        };
        state.battle_items[0] = BattleItem {
            item: 0xBD,
            count: 1,
            ..BattleItem::default()
        };
        state.battle_give_back_chosen_item(0);
        assert_eq!(state.battle_items[0].count, 2);
        state.fighters.member_orders[0].kind = ORDER_NONE;
        state.battle_keep_items(&mut game);
        assert_eq!(game.bag_items[0], 0xBD);
        assert_eq!(game.bag_counts[0], 2);
    }

    #[test]
    fn full_bag_stops_the_battle_item_list_at_the_first_new_item() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        for place in 0..BAG_PLACES {
            game.bag_items[place] = 1 + (place as u8 % 200);
            game.bag_counts[place] = 1;
        }
        state.battle_items[0] = BattleItem {
            item: 250,
            count: 3,
            ..BattleItem::default()
        };
        state.battle_items[1] = BattleItem {
            item: 251,
            count: 4,
            ..BattleItem::default()
        };
        state.battle_keep_items(&mut game);
        assert_eq!(game.bag_items[0], 1);
        assert_eq!(game.bag_counts[0], 1);
        assert!(!game.bag_items.contains(&250));
        assert!(!game.bag_items.contains(&251));
    }
}
