//! `enemy_actions.c`: an enemy's technique or plain attack, carried out into the result lists.

use crate::btlgfx::figures::FIGHTER_NONE;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{ACTION_ATTACK, ACTION_TECHNIQUE, Attack, AttackNote, BattleState};
use crate::data::tables::items::EnemyAttack;
use crate::system::game::Game;

impl BattleState {
    fn carry_out(
        &mut self,
        what: &EnemyAttack,
        kind: u8,
        number: u8,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let mut attack = Attack {
            actor: self.turn_actor,
            target: FIGHTER_NONE,
            step: what.step,
            effect: what.effect,
            note: AttackNote {
                attacker: self.turn_actor,
                kind,
                number,
                elements: what.elements,
                special: what.special,
            },
            ..Attack::default()
        };
        self.clear_results();
        self.battle_step_kind(&mut attack, game, tables, draw);
    }

    /// `BattleEnemyTechnique`.
    pub fn battle_enemy_technique(
        &mut self,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let what = tables
            .enemy_techniques
            .get(usize::from(self.turn_action))
            .copied()
            .unwrap_or_default();
        self.carry_out(&what, ACTION_TECHNIQUE, self.turn_action, game, tables, draw);
    }

    /// `BattleEnemyAttack`.
    pub fn battle_enemy_attack(
        &mut self,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let what = tables
            .enemy_blows
            .get(usize::from(self.turn_action))
            .copied()
            .unwrap_or_default();
        self.carry_out(&what, ACTION_ATTACK, 0, game, tables, draw);
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::ROW_FALLEN;
    use crate::battle::rules_tables::{BattleDraw, BattleTables};
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{ADDED_EFFECTS, AddedEffect, AttackStep, EnemyAttack, EnemyLoot, ItemFacts, ItemUse};
    use crate::system::game::Game;

    #[test]
    fn enemy_blow_enters_results_and_last_attack_note() {
        let mut state = BattleState::default();
        state.turn_actor = 3;
        state.turn_action = 0;
        state.fighters.fighters[3].now.power = 20;
        state.fighters.fighters[0].hp = 100;
        state.fighters.fighters[0].hp_most = 100;
        state.who_stands[0] = 0;
        state.turn_targets.fighters[0] = 0;
        state.turn_targets.count = 1;
        let blows = vec![EnemyAttack {
            step: AttackStep {
                kind: 3,
                always_hits: true,
                strength_kind: 1,
                power: 2,
                accuracy_field: crate::battle::state::FIELD_ACCURACY,
                evasion_field: crate::battle::state::FIELD_EVASION,
                defence_field: crate::battle::state::FIELD_STAMINA,
                ..AttackStep::default()
            },
            effect: 0,
            ..EnemyAttack::default()
        }];
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let facts = vec![ItemFacts::default(); 242];
        let uses = vec![ItemUse::default(); 10];
        let tables = BattleTables {
            enemy_blows: &blows,
            added_effects: &effects,
            enemy_loot: &loot,
            item_facts: &facts,
            item_uses: &uses,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        state.battle_enemy_attack(&mut game, &tables, draw);
        assert!(state.point_changes[0][0].loss > 0);
        assert_eq!(state.last_attack_notes[0].attacker, 3);
        assert_eq!(state.last_attack_notes[0].kind, ACTION_ATTACK);
        let _ = ROW_FALLEN;
    }
}
