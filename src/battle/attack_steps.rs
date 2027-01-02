//! `attack_steps.c`: a member's attack or technique, step by step.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ATTACK, ACTION_TECHNIQUE, Attack, AttackNote, BattleState, PLAIN_TECHNIQUES,
    STATE_FALLEN, STATE_LOCKED, is_enemy,
};
use crate::battle::target_lists::target_alone;
use crate::data::tables::items::{
    ACCESSORY_HALF_COST, ACCESSORY_QUARTER_COST, CHARACTER_NONE, STEP_NONE, STEPS,
    TechniqueRecord,
};
use crate::system::game::Game;

fn save_mp(accessory: u8, cost: u8) -> u8 {
    let mut cost = cost;
    if accessory == ACCESSORY_HALF_COST || accessory == ACCESSORY_QUARTER_COST {
        cost = cost.saturating_add(1) / 2;
    }
    if accessory == ACCESSORY_QUARTER_COST {
        cost = cost.saturating_add(1) / 2;
    }
    cost
}

impl BattleState {
    fn any_enemy_stands(&self) -> bool {
        self.who_stands
            .iter()
            .take(FIGHTERS)
            .skip(FIRST_ENEMY)
            .any(|&who| who != WHO_NONE)
    }

    /// `draw_who_stands`: one of those who stand, by chance; `FIGHTER_NONE` when none.
    pub fn draw_who_stands(&mut self, end: u8, low: u8, draw: BattleDraw<'_>) -> u8 {
        let mut fighter = low;
        while fighter < end
            && self
                .who_stands
                .get(usize::from(fighter))
                .copied()
                .unwrap_or(WHO_NONE)
                == WHO_NONE
        {
            fighter = fighter.wrapping_add(1);
        }
        if fighter == end {
            return FIGHTER_NONE;
        }
        if draw.setup & crate::btlgfx::battle_state::SETUP_SHOW != 0 {
            return fighter;
        }
        loop {
            let drawn = self.battle_random_between(u16::from(end), low, draw.setup, draw.numbers);
            if self
                .who_stands
                .get(usize::from(drawn))
                .copied()
                .unwrap_or(WHO_NONE)
                != WHO_NONE
            {
                return drawn;
            }
        }
    }

    /// `BattleStandInForTarget`.
    #[must_use]
    pub fn battle_stand_in_for_target(&self, target: u8) -> u8 {
        if target == FIGHTER_NONE
            || self
                .who_stands
                .get(usize::from(target))
                .copied()
                .unwrap_or(WHO_NONE)
                != WHO_NONE
        {
            return target;
        }
        self.fighter_stand_in
            .get(usize::from(target))
            .copied()
            .unwrap_or(FIGHTER_NONE)
    }

    fn settle_target(&mut self, draw: BattleDraw<'_>) -> bool {
        let first = self.chosen_targets.fighters[0];
        let mut target = self.battle_stand_in_for_target(first);
        if !self.any_enemy_stands() {
            return false;
        }
        if target == FIGHTER_NONE
            || self
                .who_stands
                .get(usize::from(target))
                .copied()
                .unwrap_or(WHO_NONE)
                == WHO_NONE
        {
            target = self.draw_who_stands(FIGHTERS as u8, FIRST_ENEMY as u8, draw);
        }
        let list = target_alone(target);
        self.chosen_targets = list;
        self.turn_targets = list;
        self.battle_order_main_target();
        true
    }

    fn cannot_use(&self, technique: &TechniqueRecord) -> bool {
        for part in 0..STEPS {
            let character = technique.characters[part];
            if character == CHARACTER_NONE {
                continue;
            }
            let member = self
                .member_place_of
                .get(usize::from(character))
                .copied()
                .unwrap_or(FIGHTER_NONE);
            if member == FIGHTER_NONE {
                return true;
            }
            let index = usize::from(member);
            let Some(who) = self.fighters.fighters.get(index) else {
                return true;
            };
            let locked = self
                .fighters
                .member_techs_locked
                .get(index)
                .copied()
                .unwrap_or(false);
            if locked {
                return true;
            }
            let saved = save_mp(who.accessory, technique.costs[part]);
            let mp = who.mp;
            let cost = u16::from(saved);
            // Original bug: with exactly the cost in MP, the technique's lock
            // state was not looked at.
            if cost != mp
                && (cost > mp || who.states[ROW_AILMENTS] & STATE_LOCKED != 0)
            {
                return true;
            }
        }
        false
    }

    fn place_of_part(&self, technique: &TechniqueRecord, part: usize) -> u8 {
        let character = technique.characters.get(part).copied().unwrap_or(CHARACTER_NONE);
        if character == CHARACTER_NONE {
            FIGHTER_NONE
        } else {
            self.member_place_of
                .get(usize::from(character))
                .copied()
                .unwrap_or(FIGHTER_NONE)
        }
    }

    fn attack_of_step(
        &self,
        technique: &TechniqueRecord,
        part: u8,
        page: u8,
        attack_steps: &[crate::data::tables::items::AttackStep],
    ) -> Attack {
        let index = usize::from(part);
        let actor = self.place_of_part(technique, index);
        let step_number = technique.steps.get(index).copied().unwrap_or(STEP_NONE);
        let mut step = attack_steps
            .get(usize::from(step_number))
            .copied()
            .unwrap_or_default();
        step.always_hits |= technique.cannot_miss;
        step.strikes_every_kind |= technique.strikes_every_kind;
        Attack {
            actor,
            target: FIGHTER_NONE,
            step,
            effect: technique.effects.get(index).copied().unwrap_or(0),
            note: AttackNote {
                attacker: actor,
                kind: if technique.plain { ACTION_ATTACK } else { ACTION_TECHNIQUE },
                number: if technique.plain { 0 } else { self.turn_action },
                elements: technique.elements,
                special: false,
            },
            part,
            page,
            ..Attack::default()
        }
    }

    fn run_steps(
        &mut self,
        technique: &TechniqueRecord,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let mut page = 0u8;
        for part in 0..STEPS {
            let step_number = technique.steps[part];
            if step_number == STEP_NONE {
                continue;
            }
            let mut attack =
                self.attack_of_step(technique, part as u8, page, tables.attack_steps);
            if attack.actor == FIGHTER_NONE {
                break;
            }
            self.battle_step_kind(&mut attack, game, tables, draw);
            page = page.wrapping_add(1);
            if technique.miss_ends && attack.misses {
                break;
            }
        }
    }

    /// `BattleMemberTechnique`.
    pub fn battle_member_technique(
        &mut self,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> bool {
        let Some(technique) = tables
            .techniques
            .get(usize::from(self.turn_action))
            .copied()
        else {
            return false;
        };
        self.clear_results();
        self.theft_outcome = crate::battle::state::THEFT_NONE;
        self.battle_action.second_look = false;
        if technique.plain {
            self.critical_struck = false;
        }
        if !technique.plain && self.cannot_use(&technique) {
            return false;
        }
        if technique.plain {
            if !self.settle_target(draw) {
                self.action_failed = true;
                return false;
            }
            let step_number = technique.steps[0];
            let strength_kind = tables
                .attack_steps
                .get(usize::from(step_number))
                .map_or(0, |step| step.strength_kind);
            self.battle_action.number = strength_kind.wrapping_sub(1);
        }
        self.fighters.any_enemy_falls = false;
        self.fighters.enemy_falls = [false; crate::btlgfx::figures::ENEMIES];
        self.battle_action.partners[0] = self.place_of_part(&technique, 1);
        self.battle_action.partners[1] = self.place_of_part(&technique, 2);
        self.run_steps(&technique, game, tables, draw);
        if technique.steps_added != 0 {
            self.battle_add_up_results(technique.steps_added);
        }
        true
    }
}

const _: () = {
    let _ = (
        ROW_FALLEN,
        STATE_FALLEN,
        is_enemy,
        MEMBERS,
        PLAIN_TECHNIQUES,
    );
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::rules_tables::{BattleDraw, BattleTables};
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        ADDED_EFFECTS, AddedEffect, AttackStep, EnemyLoot, TechniqueRecord,
    };

    #[test]
    fn plain_attack_settles_target_and_runs_steps() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.who_stands[0] = 0;
        state.member_place_of[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        state.who_takes_part[FIRST_ENEMY] = 1;
        state.fighters.fighters[0].now.power = 20;
        state.fighters.fighters[FIRST_ENEMY].hp = 100;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 100;
        state.chosen_targets = target_alone(FIRST_ENEMY as u8);
        state.chosen_target = FIRST_ENEMY as u8;
        let steps = vec![AttackStep::default(); 69];
        let mut techniques = vec![TechniqueRecord::default(); 124];
        techniques[PLAIN_TECHNIQUES as usize] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            steps: [0, STEP_NONE, STEP_NONE],
            plain: true,
            effects: [0, 0, 0],
            ..TechniqueRecord::default()
        };
        techniques[PLAIN_TECHNIQUES as usize].steps[0] = 0;
        let mut attack_steps_table = steps;
        attack_steps_table[0] = AttackStep {
            kind: 3,
            always_hits: true,
            strength_kind: 1,
            power: 2,
            accuracy_field: crate::battle::state::FIELD_ACCURACY,
            evasion_field: crate::battle::state::FIELD_EVASION,
            defence_field: crate::battle::state::FIELD_STAMINA,
            ..AttackStep::default()
        };
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let tables = BattleTables {
            attack_steps: &attack_steps_table,
            added_effects: &effects,
            enemy_loot: &loot,
            techniques: &techniques,
            ..BattleTables::default()
        };
        state.turn_action = PLAIN_TECHNIQUES;
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        assert!(state.battle_member_technique(&mut game, &tables, draw));
        assert_eq!(state.chosen_target, FIRST_ENEMY as u8);
        assert!(state.point_changes[0][FIRST_ENEMY].loss > 0);
        assert_eq!(state.battle_action.number, 0);
    }

    #[test]
    fn exact_mp_skips_locked_state_and_critical_mark_stays_for_techniques() {
        use crate::battle::state::STATE_LOCKED;
        let mut state = BattleState::default();
        state.member_place_of[0] = 0;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_LOCKED;
        state.fighters.fighters[0].mp = 5;
        let technique = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            costs: [5, 0, 0],
            steps: [STEP_NONE; 3],
            ..TechniqueRecord::default()
        };
        assert!(!state.cannot_use(&technique));
        state.fighters.fighters[0].mp = 6;
        assert!(state.cannot_use(&technique));

        state.fighters.fighters[0].states[ROW_AILMENTS] = 0;
        state.fighters.fighters[0].mp = 10;
        state.critical_struck = true;
        let mut techniques = vec![TechniqueRecord::default(); 124];
        techniques[1] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            costs: [1, 0, 0],
            steps: [STEP_NONE; 3],
            ..TechniqueRecord::default()
        };
        techniques[PLAIN_TECHNIQUES as usize] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            steps: [0, STEP_NONE, STEP_NONE],
            plain: true,
            ..TechniqueRecord::default()
        };
        let steps = vec![crate::data::tables::items::AttackStep::default(); 69];
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let tables = BattleTables {
            attack_steps: &steps,
            techniques: &techniques,
            added_effects: &effects,
            enemy_loot: &loot,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        state.turn_action = 1;
        assert!(state.battle_member_technique(&mut game, &tables, draw));
        assert!(state.critical_struck);
        state.turn_action = PLAIN_TECHNIQUES;
        state.who_stands[FIRST_ENEMY] = 1;
        state.who_takes_part[FIRST_ENEMY] = 1;
        state.fighters.fighters[FIRST_ENEMY].hp = 50;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 50;
        state.chosen_targets = target_alone(FIRST_ENEMY as u8);
        assert!(state.battle_member_technique(&mut game, &tables, draw));
        assert!(!state.critical_struck);
    }
}
