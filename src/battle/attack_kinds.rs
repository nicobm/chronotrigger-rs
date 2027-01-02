//! `attack_kinds.c`: what a step of an attack can do: heal, cure, give a state, strike, drain, steal.

use crate::btlgfx::battle_state::{ROW_AILMENTS, STATE_FALLEN};
use crate::btlgfx::figures::{FIRST_ENEMY, MEMBERS};
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ATTACK, ACTION_TECHNIQUE, Attack, BattleState, POINTS_HP_LOSS, THEFT_MISSED,
};
use crate::system::game::Game;

const STEP_HEAL: u8 = 0;
const STEP_CURE: u8 = 1;
const STEP_GIVE_STATE: u8 = 2;
const STEP_STRIKE: u8 = 3;
const STEP_DRAIN: u8 = 5;
const STEP_STEAL: u8 = 6;
const STEP_HEAL_FOR_LIFE: u8 = 7;
const STEP_STRIKE_AGAIN: u8 = 8;

impl BattleState {
    fn next_target(&mut self, attack: &mut Attack, left: &mut u8) -> bool {
        if *left == 0 {
            return false;
        }
        *left -= 1;
        let index = usize::from(*left);
        attack.target = self
            .turn_targets
            .fighters
            .get(index)
            .copied()
            .unwrap_or(crate::btlgfx::figures::FIGHTER_NONE);
        true
    }

    fn note_last_attack(&mut self, attack: &Attack) {
        if let Some(note) = self.last_attack_notes.get_mut(usize::from(attack.target)) {
            *note = attack.note;
        }
    }

    fn heal_target(&mut self, attack: &Attack, draw: BattleDraw<'_>) {
        let figure = self
            .fighters
            .fighters
            .get(usize::from(attack.actor))
            .map_or(0, |who| who.now.magic);
        self.battle_give_back_points(attack, attack.step.heals, figure, attack.step.strength, draw);
    }

    fn kind_heal(&mut self, attack: &mut Attack, draw: BattleDraw<'_>) {
        let mut left = self.turn_targets.count;
        while self.next_target(attack, &mut left) {
            self.heal_target(attack, draw);
            self.note_last_attack(attack);
        }
        attack.misses = false;
    }

    fn kind_cure(&mut self, attack: &mut Attack, draw: BattleDraw<'_>) {
        let mut left = self.turn_targets.count;
        while self.next_target(attack, &mut left) {
            self.battle_clear_states(attack.target, attack.step.lifts_fallen);
            if attack.step.cures_and_heals {
                self.heal_target(attack, draw);
            }
            self.note_last_attack(attack);
        }
        attack.misses = false;
    }

    fn state_fails(&mut self, attack: &Attack, draw: BattleDraw<'_>) -> bool {
        let mut chance = u32::from(attack.step.chance);
        if attack.step.always_hits {
            return false;
        }
        if attack.step.magic_divisor != 0 {
            let magic = self
                .fighters
                .fighters
                .get(usize::from(attack.actor))
                .map_or(0, |who| who.now.magic);
            chance += u32::from(magic) / u32::from(attack.step.magic_divisor);
        }
        u32::from(self.battle_random_between(100, 0, draw.setup, draw.numbers)) > chance
    }

    fn kind_give_state(&mut self, attack: &mut Attack, draw: BattleDraw<'_>) {
        let mut left = self.turn_targets.count;
        while self.next_target(attack, &mut left) {
            attack.misses = false;
            if self.state_fails(attack, draw) {
                self.battle_enter_miss(attack, false);
            } else {
                self.battle_give_state(attack.target, attack.step.state_row, attack.step.state_bits);
            }
            self.note_last_attack(attack);
        }
    }

    fn strike(&mut self, attack: &mut Attack, game: &mut Game, tables: &BattleTables<'_>, draw: BattleDraw<'_>) {
        attack.misses = false;
        if self.battle_enemy_shrugs_off(attack) {
            self.battle_enter_miss(attack, true);
            return;
        }
        if !attack.step.always_hits && !self.battle_hit_roll(attack, draw.setup, draw.numbers) {
            self.battle_enter_miss(attack, false);
            return;
        }
        let (strength, spread) = self.battle_attack_strength_draw(attack, draw);
        let defence = self.battle_target_defence(attack);
        self.battle_damage_target(attack, strength, spread, defence, game, tables, draw);
        self.battle_weapon_state(attack, draw.setup, draw.numbers);
    }

    fn battle_attack_strength_draw(&mut self, attack: &Attack, draw: BattleDraw<'_>) -> (u32, u32) {
        self.battle_attack_strength(attack, draw.setup, draw.numbers)
    }

    fn kind_strike(&mut self, attack: &mut Attack, game: &mut Game, tables: &BattleTables<'_>, draw: BattleDraw<'_>) {
        let mut left = self.turn_targets.count;
        while self.next_target(attack, &mut left) {
            self.strike(attack, game, tables, draw);
            self.note_last_attack(attack);
        }
    }

    fn kind_drain(&mut self, attack: &mut Attack, draw: BattleDraw<'_>) {
        let mut left = self.turn_targets.count;
        while self.next_target(attack, &mut left) {
            let mut page = attack.page;
            if attack.step.heals & crate::data::tables::items::HEALS_HP != 0 {
                self.battle_drain(attack, false, page, draw);
                page = page.wrapping_add(1);
            }
            if attack.step.heals & crate::data::tables::items::HEALS_MP != 0 {
                self.battle_drain(attack, true, page, draw);
            }
            self.note_last_attack(attack);
        }
        attack.misses = false;
    }

    fn kind_steal(
        &mut self,
        attack: &mut Attack,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let mut left = self.turn_targets.count;
        if self.next_target(attack, &mut left) {
            self.battle_steal_item(
                game,
                attack,
                tables.enemy_loot,
                tables.added_effects,
                tables.item_facts,
                tables.item_uses,
                draw.setup,
                draw.numbers,
            );
            if self.theft_outcome == THEFT_MISSED {
                self.battle_enter_miss(attack, false);
            }
            self.note_last_attack(attack);
        }
        attack.misses = false;
    }

    fn kind_heal_for_life(&mut self, attack: &mut Attack, draw: BattleDraw<'_>) {
        let life = self
            .fighters
            .fighters
            .get(usize::from(attack.actor))
            .map_or(0, |who| who.hp);
        self.kind_heal(attack, draw);
        self.battle_enter_result(attack.part, attack.actor, i32::from(life), false);
        // Original bug: the cost was shown over the last healed target (the
        // page was reset to 0 as well), not over the one who gave his life.
        self.battle_show_points(0, attack.target, u32::from(life), POINTS_HP_LOSS);
    }

    fn kind_strike_again(
        &mut self,
        attack: &mut Attack,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        attack.whole = 0;
        attack.misses = true;
        for _ in 0..attack.step.times {
            if !attack.misses {
                attack.step.always_hits = true;
                attack.step.past_shield = false;
                attack.step.past_barrier = false;
                attack.step.strikes_every_kind = false;
            }
            self.kind_strike(attack, game, tables, draw);
            attack.page = attack.page.wrapping_add(1);
        }
        self.battle_enter_result(attack.part, attack.target, attack.whole as i32, false);
    }

    /// `BattleStepKind`: carries out one step on all of `turn_targets`.
    pub fn battle_step_kind(
        &mut self,
        attack: &mut Attack,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        if self.turn_targets.count == 0 {
            return;
        }
        match attack.step.kind {
            STEP_HEAL => self.kind_heal(attack, draw),
            STEP_CURE => self.kind_cure(attack, draw),
            STEP_GIVE_STATE => self.kind_give_state(attack, draw),
            STEP_STRIKE => self.kind_strike(attack, game, tables, draw),
            STEP_DRAIN => self.kind_drain(attack, draw),
            STEP_STEAL => self.kind_steal(attack, game, tables, draw),
            STEP_HEAL_FOR_LIFE => self.kind_heal_for_life(attack, draw),
            STEP_STRIKE_AGAIN => self.kind_strike_again(attack, game, tables, draw),
            _ => {}
        }
    }

    fn heal_by_item(&mut self, attack: &Attack, item: &crate::data::tables::items::ItemUse, draw: BattleDraw<'_>) {
        self.battle_give_back_points(attack, item.heals, item.strength, item.amount, draw);
    }

    /// `BattleItemHeal`.
    pub fn battle_item_heal(
        &mut self,
        item_uses: &[crate::data::tables::items::ItemUse],
        draw: BattleDraw<'_>,
    ) {
        let Some(item) = item_uses.get(usize::from(self.turn_action)).copied() else {
            return;
        };
        let mut attack = Attack {
            actor: self.turn_actor,
            ..Attack::default()
        };
        let mut left = self.turn_targets.count;
        while self.next_target(&mut attack, &mut left) {
            self.heal_by_item(&attack, &item, draw);
            self.note_last_attack(&attack);
        }
    }

    /// `BattleItemCure`.
    pub fn battle_item_cure(
        &mut self,
        item_uses: &[crate::data::tables::items::ItemUse],
        draw: BattleDraw<'_>,
    ) {
        let Some(item) = item_uses.get(usize::from(self.turn_action)).copied() else {
            return;
        };
        let mut attack = Attack {
            actor: self.turn_actor,
            ..Attack::default()
        };
        let mut left = self.turn_targets.count;
        while self.next_target(&mut attack, &mut left) {
            self.battle_clear_states(attack.target, item.lifts_fallen);
            if item.cures_and_heals {
                self.heal_by_item(&attack, &item, draw);
            }
            self.note_last_attack(&attack);
        }
    }

    /// `BattleItemState`.
    pub fn battle_item_state(&mut self, item_uses: &[crate::data::tables::items::ItemUse]) {
        let Some(item) = item_uses.get(usize::from(self.turn_action)).copied() else {
            return;
        };
        let mut attack = Attack {
            actor: self.turn_actor,
            ..Attack::default()
        };
        let mut left = self.turn_targets.count;
        while self.next_target(&mut attack, &mut left) {
            self.battle_give_state(attack.target, item.state_row, item.state_bits);
            self.note_last_attack(&attack);
        }
    }
}

const _: () = {
    let _ = (ROW_AILMENTS, STATE_FALLEN, FIRST_ENEMY, MEMBERS, ACTION_ATTACK, ACTION_TECHNIQUE);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{ADDED_EFFECTS, AddedEffect, AttackStep, EnemyLoot};

    #[test]
    fn strike_step_hits_and_enters_damage() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.fighters.fighters[0].now.power = 30;
        state.fighters.fighters[0].gear.weapon_power = 10;
        state.fighters.fighters[0].attack = 20;
        state.fighters.fighters[FIRST_ENEMY].hp = 100;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 100;
        state.who_stands[FIRST_ENEMY] = 1;
        state.turn_targets.fighters[0] = FIRST_ENEMY as u8;
        state.turn_targets.count = 1;
        let mut attack = Attack {
            actor: 0,
            target: FIRST_ENEMY as u8,
            step: AttackStep {
                kind: STEP_STRIKE,
                always_hits: true,
                strength_kind: 1,
                power: 2,
                defence_field: crate::battle::state::FIELD_STAMINA,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let tables = BattleTables {
            added_effects: &effects,
            enemy_loot: &loot,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        state.battle_step_kind(&mut attack, &mut game, &tables, draw);
        assert_eq!(state.point_changes[0][FIRST_ENEMY].loss, attack.points as i32);
        assert!(attack.points > 0);
    }

    #[test]
    fn heal_for_life_shows_its_cost_over_last_healed_target() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.who_stands[0] = 0;
        state.who_stands[1] = 1;
        state.fighters.fighters[0].hp = 30;
        state.fighters.fighters[0].hp_most = 50;
        state.fighters.fighters[0].now.magic = 10;
        state.fighters.fighters[1].hp = 10;
        state.fighters.fighters[1].hp_most = 50;
        state.turn_targets.fighters[0] = 1;
        state.turn_targets.count = 1;
        let mut attack = Attack {
            actor: 0,
            target: 1,
            step: AttackStep {
                kind: STEP_HEAL_FOR_LIFE,
                heals: crate::data::tables::items::HEALS_HP,
                strength: 15,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let tables = BattleTables {
            added_effects: &effects,
            enemy_loot: &loot,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        state.battle_step_kind(&mut attack, &mut game, &tables, draw);
        assert_eq!(state.shown_points[0][1].points, 30);
        assert_eq!(state.shown_points[0][1].kind, POINTS_HP_LOSS);
        assert_eq!(state.shown_points[0][0].kind, crate::battle::state::POINTS_NONE);
    }

    #[test]
    fn guarded_state_is_not_shown_and_is_not_a_miss() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.fighters.fighters[1].guards[ROW_AILMENTS] = crate::battle::state::STATE_POISONED;
        state.turn_targets.fighters[0] = 1;
        state.turn_targets.count = 1;
        let mut attack = Attack {
            actor: 0,
            target: 1,
            part: 0,
            page: 0,
            step: AttackStep {
                kind: STEP_GIVE_STATE,
                state_row: ROW_AILMENTS as u8,
                state_bits: crate::battle::state::STATE_POISONED,
                always_hits: true,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let tables = BattleTables {
            added_effects: &effects,
            enemy_loot: &loot,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        state.battle_step_kind(&mut attack, &mut game, &tables, draw);
        assert!(!attack.misses);
        assert_eq!(
            state.fighters.fighters[1].states[ROW_AILMENTS] & crate::battle::state::STATE_POISONED,
            0
        );
        assert_eq!(state.shown_points[0][1].kind, crate::battle::state::POINTS_NONE);
        assert!(!state.point_changes[0][1].without_effect);
    }
}
