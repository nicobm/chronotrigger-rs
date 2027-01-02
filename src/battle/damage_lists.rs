//! `damage_lists.c`: the results of an attack, for the battle and for the numbers shown.

use crate::btlgfx::battle_state::{
    ROW_AILMENTS, ROW_FALLEN, STATE_ASLEEP, STATE_FALLEN, WHO_NONE,
};
use crate::btlgfx::figures::{FIGHTERS, FIRST_ENEMY, MEMBERS};
use crate::btlgfx::script_numbers::ShownPoints;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    Attack, BattleState, MOST_DAMAGE, MOVE_NONE, PART_NONE, POINTS_HP_GAIN, POINTS_HP_LOSS,
    POINTS_MP_GAIN, POINTS_MISS, POINTS_NONE, ROW_BARRIERS, ROW_HELP,
    STATE_BARRIER, STATE_CONFUSED, STATE_SHIELD, TIMER_TURN, is_enemy,
};
use crate::data::tables::items::{EnemyLoot, STEPS};
use crate::system::game::Game;

impl BattleState {
    /// `BattleEnterResult`.
    pub fn battle_enter_result(&mut self, part: u8, fighter: u8, loss: i32, of_magic: bool) {
        let part = usize::from(part);
        let fighter = usize::from(fighter);
        if let Some(row) = self.point_changes.get_mut(part)
            && let Some(change) = row.get_mut(fighter)
        {
            change.loss = loss;
            change.of_magic = of_magic;
        }
    }

    /// `BattleShowPoints`.
    pub fn battle_show_points(&mut self, page: u8, fighter: u8, points: u32, kind: u8) {
        let page = usize::from(page);
        let fighter = usize::from(fighter);
        if let Some(row) = self.shown_points.get_mut(page)
            && let Some(shown) = row.get_mut(fighter)
        {
            *shown = ShownPoints {
                points: if points < MOST_DAMAGE { points as u16 } else { MOST_DAMAGE as u16 },
                kind,
            };
        }
    }

    fn lessen_by_barrier(&mut self, attack: &mut Attack) {
        if self.barriers_passed {
            return;
        }
        let barriers = self
            .fighters
            .fighters
            .get(usize::from(attack.target))
            .map_or(0, |who| who.states_of(ROW_BARRIERS));
        if (!attack.step.past_barrier && barriers & STATE_BARRIER != 0)
            || (!attack.step.past_shield && barriers & STATE_SHIELD != 0)
        {
            attack.points = attack.points / 10 * 7;
        }
    }

    fn strike_down(&mut self, fighter: u8) {
        let index = usize::from(fighter);
        if let Some(clock) = self.clocks[TIMER_TURN].get_mut(index) {
            clock.runs = false;
        }
        if is_enemy(fighter) {
            self.fighters.any_enemy_falls = true;
            if let Some(slot) = self
                .fighters
                .enemy_falls
                .get_mut(usize::from(fighter - FIRST_ENEMY as u8))
            {
                *slot = true;
            }
            if let Some(move_slot) = self.fighters.fighter_wanted_moves.get_mut(index) {
                *move_slot = MOVE_NONE;
            }
            return;
        }
        for enemy in 0..self.fighters.enemy_aims.len() {
            if self.fighters.enemy_aims[enemy] == fighter
                && let Some(turn) = self.enemy_turns.get_mut(enemy)
            {
                turn.part_begun = PART_NONE;
            }
        }
    }

    /// `BattleDamageTarget`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_damage_target(
        &mut self,
        attack: &mut Attack,
        strength: u32,
        spread: u32,
        defence: u32,
        game: &Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let target = usize::from(attack.target);
        if let Some(who) = self.fighters.fighters.get_mut(target) {
            who.states[ROW_AILMENTS] &= !(STATE_ASLEEP | STATE_CONFUSED);
        }
        // Original bug: a product that came to a round multiple of 65536 had
        // its low word 0, which BattleDivide took as a zero dividend.
        let product = (256u64.saturating_sub(u64::from(defence))) * u64::from(strength);
        let base = if product.is_multiple_of(65_536) {
            0
        } else {
            (product / 256) as u32
        };
        attack.points = base.saturating_add(spread);
        if attack.points == 0 {
            attack.points = 1;
        }
        attack.does_good = false;
        self.battle_added_effects(
            attack,
            game,
            tables.added_effects,
            draw.setup,
            draw.numbers,
        );
        self.lessen_by_barrier(attack);
        if attack.points > MOST_DAMAGE {
            attack.points = MOST_DAMAGE;
        }
        if attack.does_good {
            self.battle_enter_result(
                attack.part,
                attack.target,
                -(attack.points as i32),
                false,
            );
            self.battle_show_points(
                attack.page,
                attack.target,
                attack.points,
                POINTS_HP_GAIN,
            );
            attack.whole = attack.whole.saturating_add(attack.points);
            return;
        }
        let hp = self
            .fighters
            .fighters
            .get(target)
            .map_or(0, |who| u32::from(who.hp));
        if hp == 0 {
            return;
        }
        if hp <= attack.points {
            self.strike_down(attack.target);
        }
        self.battle_enter_result(attack.part, attack.target, attack.points as i32, false);
        self.battle_show_points(
            attack.page,
            attack.target,
            attack.points,
            POINTS_HP_LOSS,
        );
        attack.whole = attack.whole.saturating_add(attack.points);
    }

    /// `BattleEnterMiss`.
    pub fn battle_enter_miss(&mut self, attack: &mut Attack, spared: bool) {
        self.battle_show_points(attack.page, attack.target, 0, POINTS_MISS);
        self.battle_enter_result(attack.part, attack.target, 0, false);
        if let Some(row) = self.point_changes.get_mut(usize::from(attack.part))
            && let Some(change) = row.get_mut(usize::from(attack.target))
        {
            change.without_effect = true;
        }
        if if spared {
            attack.step.second_look_spared
        } else {
            attack.step.second_look_miss
        } {
            self.battle_action.second_look = true;
        }
        attack.misses = true;
    }

    fn add_up(&self, fighter: u8, more: u8) -> ShownPoints {
        let last = usize::from(more).min(self.shown_points.len().saturating_sub(1));
        let mut total = 0u16;
        let mut kind = POINTS_NONE;
        for page in 0..=last {
            let Some(shown) = self
                .shown_points
                .get(page)
                .and_then(|row| row.get(usize::from(fighter)))
                .copied()
            else {
                continue;
            };
            let value = match shown.kind {
                POINTS_NONE => continue,
                POINTS_HP_GAIN | POINTS_MP_GAIN => 0u16.wrapping_sub(shown.points),
                _ => shown.points,
            };
            total = total.wrapping_add(value);
            if shown.kind == POINTS_MISS {
                kind = POINTS_MISS;
            } else if kind != POINTS_MISS {
                kind = shown.kind;
            }
        }
        let points = if total >= MOST_DAMAGE as u16 {
            MOST_DAMAGE as u16
        } else {
            total
        };
        ShownPoints { points, kind }
    }

    /// `BattleAddUpResults`.
    pub fn battle_add_up_results(&mut self, more: u8) {
        // Original bug: only the enemies were added up (fighters 3..10), and
        // a gain was added as its wrapped 16-bit value rather than against
        // losses, so it could be held to 9999.
        for fighter in FIRST_ENEMY..FIGHTERS {
            self.shown_points[0][fighter] = self.add_up(fighter as u8, more);
        }
    }

    fn drop_misses(&mut self) {
        for fighter in 0..FIGHTERS {
            let without_effect = self
                .point_changes
                .iter()
                .take(STEPS)
                .any(|row| row[fighter].without_effect);
            if !without_effect {
                continue;
            }
            for row in self.point_changes.iter_mut().take(STEPS) {
                row[fighter].loss = 0;
            }
            if is_enemy(fighter as u8) {
                let enemy = fighter - FIRST_ENEMY;
                if let Some(slot) = self.fighters.enemy_falls.get_mut(enemy) {
                    *slot = false;
                }
                if let Some(slot) = self.enemy_gone.get_mut(enemy) {
                    *slot = false;
                }
                // Original bug: the common fall mark was cleared outright, so
                // the falls of the other enemies were no longer shown.
                self.fighters.any_enemy_falls = false;
            }
        }
    }

    fn points_left(&self, fighter: u8, of_magic: bool, points: u16, most: u16) -> u16 {
        let mut left = i32::from(points);
        for row in self.point_changes.iter().take(STEPS) {
            let change = row[usize::from(fighter)];
            if change.of_magic == of_magic {
                left -= change.loss;
            }
        }
        if left < 0 {
            0
        } else if left < i32::from(most) {
            left as u16
        } else {
            most
        }
    }

    fn fall(&mut self, fighter: u8, enemy_loot: &[EnemyLoot], draw: BattleDraw<'_>) {
        let index = usize::from(fighter);
        let Some(who) = self.fighters.fighters.get(index) else {
            return;
        };
        if who.states[ROW_FALLEN] & STATE_FALLEN != 0
            || self.who_stands.get(index).copied() == Some(WHO_NONE)
        {
            return;
        }
        if is_enemy(fighter) {
            self.battle_collect_spoils(fighter, enemy_loot, draw);
        }
        if let Some(who) = self.fighters.fighters.get_mut(index) {
            who.states[ROW_FALLEN] |= STATE_FALLEN;
        }
    }

    /// `BattleEnterPoints`.
    pub fn battle_enter_points(
        &mut self,
        enemy_loot: &[EnemyLoot],
        draw: BattleDraw<'_>,
    ) {
        self.drop_misses();
        for fighter in 0..FIGHTERS {
            let index = fighter;
            if !self.point_changes[0][index].of_magic {
                let hp = self.fighters.fighters[index].hp;
                let most = self.fighters.fighters[index].hp_most;
                let left = self.points_left(fighter as u8, false, hp, most);
                self.fighters.fighters[index].hp = left;
                if left == 0 {
                    self.fall(fighter as u8, enemy_loot, draw);
                    continue;
                }
            }
            let mp = self.fighters.fighters[index].mp;
            let most = self.fighters.fighters[index].mp_most;
            self.fighters.fighters[index].mp =
                self.points_left(fighter as u8, true, mp, most);
        }
        self.clear_results();
    }
}

const _: () = {
    let _ = (MEMBERS, ROW_HELP, ROW_BARRIERS);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::rules_tables::{BattleDraw, BattleTables};
    use crate::battle::state::{BattleState, FIELD_ACCURACY, FIELD_EVASION};
    use crate::data::tables::items::{ADDED_EFFECTS, AddedEffect, AttackStep, EnemyLoot};
    use crate::system::game::Game;

    #[test]
    fn damage_enters_points_and_enter_points_applies_them() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].hp = 100;
        state.fighters.fighters[0].hp_most = 100;
        state.fighters.fighters[0].mp = 10;
        state.fighters.fighters[0].mp_most = 10;
        state.fighters.fighters[FIRST_ENEMY].hp = 30;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 30;
        state.who_takes_part[FIRST_ENEMY] = 1;
        state.who_stands[FIRST_ENEMY] = 1;
        state.fighters.fighters[FIRST_ENEMY].states[ROW_AILMENTS] = STATE_CONFUSED;
        let mut attack = Attack {
            actor: 0,
            target: FIRST_ENEMY as u8,
            part: 0,
            page: 0,
            step: AttackStep {
                accuracy_field: FIELD_ACCURACY,
                evasion_field: FIELD_EVASION,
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
        let game = Game::default();
        state.battle_damage_target(&mut attack, 300, 0, 0, &game, &tables, draw);
        assert_eq!(attack.points, 300);
        assert_eq!(state.point_changes[0][FIRST_ENEMY].loss, 300);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].states[ROW_AILMENTS], 0);
        state.battle_enter_points(&loot, draw);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].hp, 0);
        assert_ne!(state.fighters.fighters[FIRST_ENEMY].states[ROW_FALLEN] & STATE_FALLEN, 0);
        assert!(state.fighters.any_enemy_falls);

        let mut miss = Attack {
            actor: 0,
            target: 0,
            part: 0,
            page: 0,
            step: AttackStep {
                second_look_miss: true,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        state.battle_enter_miss(&mut miss, false);
        assert!(miss.misses);
        assert!(state.battle_action.second_look);
        assert_eq!(state.shown_points[0][0].kind, POINTS_MISS);
        state.battle_add_up_results(1);
        assert_eq!(state.shown_points[0][0].kind, POINTS_MISS);
        let _ = ROW_BARRIERS;
        let _ = STATE_SHIELD;
    }

    #[test]
    fn damage_round_multiple_of_65536_counts_as_zero() {
        let mut state = BattleState::default();
        state.fighters.fighters[FIRST_ENEMY].hp = 100;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 100;
        let mut attack = Attack {
            actor: 0,
            target: FIRST_ENEMY as u8,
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
        state.battle_damage_target(&mut attack, 256, 0, 0, &Game::default(), &tables, draw);
        assert_eq!(attack.points, 1);
    }

    #[test]
    fn add_up_runs_for_enemies_only_and_gain_wraps_to_9999() {
        let mut state = BattleState::default();
        state.shown_points[0][0] = ShownPoints {
            points: 10,
            kind: POINTS_HP_LOSS,
        };
        state.shown_points[1][0] = ShownPoints {
            points: 5,
            kind: POINTS_HP_LOSS,
        };
        state.shown_points[0][FIRST_ENEMY] = ShownPoints {
            points: 10,
            kind: POINTS_HP_LOSS,
        };
        state.shown_points[1][FIRST_ENEMY] = ShownPoints {
            points: 5,
            kind: POINTS_HP_LOSS,
        };
        state.battle_add_up_results(1);
        assert_eq!(state.shown_points[0][0].points, 10);
        assert_eq!(state.shown_points[0][FIRST_ENEMY].points, 15);

        state.shown_points[0][FIRST_ENEMY] = ShownPoints {
            points: 10,
            kind: POINTS_HP_LOSS,
        };
        state.shown_points[1][FIRST_ENEMY] = ShownPoints {
            points: 20,
            kind: POINTS_HP_GAIN,
        };
        state.battle_add_up_results(1);
        assert_eq!(state.shown_points[0][FIRST_ENEMY].points, MOST_DAMAGE as u16);
        assert_eq!(state.shown_points[0][FIRST_ENEMY].kind, POINTS_HP_GAIN);
    }

    #[test]
    fn barrier_mark_stays_off_for_the_battle() {
        let mut state = BattleState::default();
        state.barriers_passed = true;
        state.fighters.fighters[1].states[ROW_BARRIERS] = STATE_SHIELD;
        let mut attack = Attack {
            actor: 0,
            target: 1,
            step: AttackStep::default(),
            ..Attack::default()
        };
        attack.points = 100;
        state.lessen_by_barrier(&mut attack);
        assert_eq!(attack.points, 100);
    }

    #[test]
    fn one_missed_enemy_clears_the_common_fall_mark() {
        let mut state = BattleState::default();
        state.fighters_struck.fighters[0] = FIRST_ENEMY as u8;
        state.fighters.enemy_falls[0] = true;
        state.fighters.enemy_falls[1] = true;
        state.fighters.any_enemy_falls = true;
        state.point_changes[0][FIRST_ENEMY].without_effect = true;
        state.battle_enter_points(&[], BattleDraw::default());
        assert!(!state.fighters.enemy_falls[0]);
        assert!(state.fighters.enemy_falls[1]);
        assert!(!state.fighters.any_enemy_falls);
    }
}
