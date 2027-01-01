//! `item_theft.c`: taking an item from an enemy in battle.

use crate::btlgfx::figures::FIRST_ENEMY;
use crate::battle::state::{
    Attack, BattleState, THEFT_ITEM, THEFT_MISSED, THEFT_NOTHING_LEFT, is_enemy,
};
use crate::data::tables::items::{
    ACCESSORY_THIEF, AddedEffect, EnemyLoot, ItemFacts, ItemUse,
};
use crate::system::game::Game;

impl BattleState {
    fn take_from(&mut self, enemy: usize, kind: u8, better: bool, enemy_loot: &[EnemyLoot]) -> u8 {
        let loot = enemy_loot.get(usize::from(kind)).copied().unwrap_or_default();
        if better && self.robbed_item_left.get(enemy).copied().unwrap_or(false) {
            if let Some(slot) = self.robbed_item_left.get_mut(enemy) {
                *slot = false;
            }
            return loot.robbed_item;
        }
        if self.dropped_item_left.get(enemy).copied().unwrap_or(false) {
            if let Some(slot) = self.dropped_item_left.get_mut(enemy) {
                *slot = false;
            }
            return loot.dropped_item;
        }
        0
    }

    /// `BattleStealItem`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_steal_item(
        &mut self,
        game: &mut Game,
        attack: &Attack,
        enemy_loot: &[EnemyLoot],
        added_effects: &[AddedEffect],
        item_facts: &[ItemFacts],
        item_uses: &[ItemUse],
        setup: u8,
        numbers: &[u8],
    ) {
        let mut chance = u32::from(attack.step.chance);
        if self
            .fighters
            .fighters
            .get(usize::from(attack.actor))
            .is_some_and(|who| who.accessory == ACCESSORY_THIEF)
        {
            chance *= 3;
        }
        if u32::from(self.battle_random_between(100, 0, setup, numbers)) > chance {
            self.theft_outcome = THEFT_MISSED;
            return;
        }
        let better = self.battle_effect_chance(attack, added_effects, setup, numbers);
        let item = if is_enemy(attack.target) {
            let enemy = usize::from(attack.target - FIRST_ENEMY as u8);
            let kind = self.who_takes_part[usize::from(attack.target)];
            self.take_from(enemy, kind, better, enemy_loot)
        } else {
            0
        };
        if item == 0 {
            self.theft_outcome = THEFT_NOTHING_LEFT;
            return;
        }
        self.stolen_item = item;
        self.theft_outcome = THEFT_ITEM;
        self.battle_win_item(game, item, item_facts, item_uses);
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FIRST_ENEMY;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        ADDED_EFFECTS, AttackStep, ITEMS, ItemUse, USED_ITEMS,
    };

    #[test]
    fn theft_takes_robbed_then_dropped_item_once() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.who_takes_part[FIRST_ENEMY] = 2;
        state.fighters.fighters[0].accessory = ACCESSORY_THIEF;
        state.robbed_item_left[0] = true;
        state.dropped_item_left[0] = true;
        let mut loot = vec![EnemyLoot::default(); 256];
        loot[2] = EnemyLoot {
            dropped_item: 0x20,
            robbed_item: 0x30,
            ..EnemyLoot::default()
        };
        let mut effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        effects[1] = AddedEffect {
            kind: 12,
            chance: 100,
            ..AddedEffect::default()
        };
        let facts = vec![ItemFacts::default(); ITEMS];
        let uses = vec![ItemUse::default(); USED_ITEMS];
        let attack = Attack {
            actor: 0,
            target: FIRST_ENEMY as u8,
            step: AttackStep {
                chance: 100,
                ..AttackStep::default()
            },
            effect: 1,
            ..Attack::default()
        };
        let numbers = vec![0u8; 256];
        let mut game = Game::default();
        state.battle_steal_item(
            &mut game,
            &attack,
            &loot,
            &effects,
            &facts,
            &uses,
            0,
            &numbers,
        );
        assert_eq!(state.theft_outcome, THEFT_ITEM);
        assert_eq!(state.stolen_item, 0x30);
        assert_eq!(game.bag_items[0], 0x30);
        state.battle_steal_item(
            &mut game,
            &attack,
            &loot,
            &effects,
            &facts,
            &uses,
            0,
            &numbers,
        );
        assert_eq!(state.stolen_item, 0x20);
        assert_eq!(game.bag_items[1], 0x20);
        state.battle_steal_item(
            &mut game,
            &attack,
            &loot,
            &effects,
            &facts,
            &uses,
            0,
            &numbers,
        );
        assert_eq!(state.theft_outcome, THEFT_NOTHING_LEFT);
    }
}
