//! `enemy_script_run.c`: finding the part of an enemy's script for this turn.

use crate::btlgfx::battle_state::{ROW_AILMENTS, WHO_NONE};
use crate::btlgfx::figures::{FIGHTERS, FIRST_ENEMY};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    BattleState, ROW_BARRIERS, SCRIPT_FAILS, SCRIPT_HOLDS, SCRIPT_NOTHING_TO_DO,
    STATE_BERSERK, STATE_CONFUSED,
};
use crate::data::tables::items::{
    EnemyScript, SCRIPT_ACTION_KINDS, SCRIPT_BERSERK, SCRIPT_CONFUSED, ScriptCondition,
};

pub(crate) const ACTION_WALK: u8 = 0;
pub(crate) const ACTION_ATTACK_TARGET: u8 = 1;
pub(crate) const ACTION_USE_TECHNIQUE: u8 = 2;
pub(crate) const ACTION_ONE_OF_FOUR: u8 = 3;
pub(crate) const ACTION_REPLACE: u8 = 4;
pub(crate) const ACTION_DIE: u8 = 5;
pub(crate) const ACTION_CHANGE: u8 = 6;
pub(crate) const ACTION_COUNT_UP: u8 = 7;
pub(crate) const ACTION_COUNT_FROM_ZERO: u8 = 8;
pub(crate) const ACTION_RAISE: u8 = 9;
pub(crate) const COMES_WITH_LEFT: u8 = 2;
pub(crate) const TARGET_NOBODY: u8 = 0;

impl BattleState {
    /// `BattleScriptOf`.
    #[must_use]
    pub fn battle_script_of(&self, enemy: u8, enemy_scripts: &[EnemyScript]) -> EnemyScript {
        let fighter_index = FIRST_ENEMY + usize::from(enemy);
        let Some(who) = self.fighters.fighters.get(fighter_index).copied() else {
            return EnemyScript::default();
        };
        if who.states_of(ROW_BARRIERS) & STATE_BERSERK != 0 {
            return enemy_scripts
                .get(SCRIPT_BERSERK)
                .copied()
                .unwrap_or_default();
        }
        if who.states[ROW_AILMENTS] & !who.guards[ROW_AILMENTS] & STATE_CONFUSED != 0 {
            return enemy_scripts
                .get(SCRIPT_CONFUSED)
                .copied()
                .unwrap_or_default();
        }
        let kind = self
            .who_takes_part
            .get(fighter_index)
            .copied()
            .unwrap_or(WHO_NONE);
        enemy_scripts
            .get(usize::from(kind))
            .copied()
            .unwrap_or_default()
    }

    fn condition_picks_somebody(condition: &ScriptCondition) -> bool {
        matches!(condition.kind, 1 | 2 | 3 | 7 | 8 | 9 | 10)
    }

    /// `BattleScriptTryPart`.
    pub fn battle_script_try_part(
        &mut self,
        part: u16,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> u8 {
        self.script_result = SCRIPT_HOLDS;
        let Some(tried) = tables.script_parts.get(usize::from(part)).copied() else {
            self.script_result = SCRIPT_FAILS;
            return self.script_result;
        };
        let mut made_ready = false;
        let mut pending_pick = false;
        for n in 0..usize::from(tried.conditions) {
            let condition_index = usize::from(tried.first_condition) + n;
            let Some(condition) = tables.script_conditions.get(condition_index).copied() else {
                self.script_result = SCRIPT_FAILS;
                break;
            };
            let last = n + 1 == usize::from(tried.conditions);
            if !self.battle_script_condition(&condition, host, draw.setup, draw.numbers) {
                self.script_result = SCRIPT_FAILS;
                break;
            }
            if Self::condition_picks_somebody(&condition) {
                if !last || made_ready {
                    pending_pick = true;
                    continue;
                }
                pending_pick = false;
            } else if pending_pick {
                // Original bug: while a picked target was kept, a later
                // condition that does not pick one made no action ready.
                continue;
            }
            if !self.battle_script_make_ready(part, host, tables, draw) {
                self.script_result = SCRIPT_NOTHING_TO_DO;
                break;
            }
            made_ready = true;
        }
        self.script_result
    }

    /// `BattleScriptFindPart`.
    pub fn battle_script_find_part(
        &mut self,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        let script = self.battle_script_of(self.script_enemy, tables.enemy_scripts);
        for n in 0..usize::from(script.turn_parts) {
            let part = script.first_part.wrapping_add(n as u16);
            let result = self.battle_script_try_part(part, host, tables, draw);
            if let Some(turn) = self.enemy_turns.get_mut(usize::from(self.script_enemy)) {
                turn.result = result;
            }
            if result == SCRIPT_HOLDS {
                break;
            }
            if result == SCRIPT_NOTHING_TO_DO
                && let Some(turn) = self.enemy_turns.get_mut(usize::from(self.script_enemy))
            {
                turn.ready = false;
            }
        }
    }
}

const _: () = {
    let _ = (FIGHTERS, SCRIPT_ACTION_KINDS);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, SCRIPT_HOLDS};
    use crate::data::tables::items::{
        EnemyScript, ScriptAction, ScriptCondition, ScriptPart, SCRIPT_CONFUSED, SCRIPT_BERSERK,
    };
    use crate::system::flow::Flow;

    struct Host;
    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            Flow::Done
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn scripts_follow_states_and_try_parts() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = 7;
        let mut scripts = vec![EnemyScript::default(); 258];
        scripts[7] = EnemyScript {
            first_part: 0,
            turn_parts: 1,
            answer_parts: 0,
        };
        scripts[SCRIPT_BERSERK].first_part = 100;
        scripts[SCRIPT_CONFUSED].first_part = 200;
        let parts = vec![
            ScriptPart {
                first_condition: 0,
                first_action: 0,
                conditions: 1,
                actions: 1,
            },
            ScriptPart::default(),
        ];
        let conditions = vec![ScriptCondition::default()];
        let actions = vec![ScriptAction {
            kind: ACTION_WALK,
            who: 2,
            move_kind: 0x11,
            ..ScriptAction::default()
        }];
        let tables = BattleTables {
            enemy_scripts: &scripts,
            script_parts: &parts,
            script_conditions: &conditions,
            script_actions: &actions,
            ..BattleTables::default()
        };
        assert_eq!(state.battle_script_of(0, &scripts).first_part, 0);
        state.fighters.fighters[FIRST_ENEMY].states[ROW_AILMENTS] = STATE_CONFUSED;
        assert_eq!(state.battle_script_of(0, &scripts).first_part, 200);
        state.fighters.fighters[FIRST_ENEMY].states[crate::battle::state::ROW_BARRIERS] = STATE_BERSERK;
        assert_eq!(state.battle_script_of(0, &scripts).first_part, 100);
        state.fighters.fighters[FIRST_ENEMY].states[crate::battle::state::ROW_BARRIERS] = 0;
        state.fighters.fighters[FIRST_ENEMY].states[ROW_AILMENTS] = 0;

        let mut host = Host;
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        assert_eq!(
            state.battle_script_try_part(0, &mut host, &tables, draw),
            SCRIPT_HOLDS
        );
        assert!(state.enemy_turns[0].ready);
        assert_eq!(state.enemy_turns[0].next_action, 0);
        assert_eq!(state.enemy_turns[0].part_begun, 0);
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8);
        assert_eq!(state.fighters.enemy_aims[0], FIRST_ENEMY as u8);
    }

    #[test]
    fn picked_target_followed_by_nonpicking_condition_leaves_action_unready() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.turn_actor = FIRST_ENEMY as u8;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = 7;
        state.fighters.fighters[FIRST_ENEMY].hp = 1;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 10;
        let mut scripts = vec![EnemyScript::default(); 258];
        scripts[7] = EnemyScript {
            first_part: 0,
            turn_parts: 1,
            answer_parts: 0,
        };
        let parts = vec![ScriptPart {
            first_condition: 0,
            first_action: 0,
            conditions: 2,
            actions: 1,
        }];
        let conditions = vec![
            ScriptCondition {
                kind: 1,
                who: 2,
                ..ScriptCondition::default()
            },
            ScriptCondition::default(),
        ];
        let actions = vec![ScriptAction {
            kind: ACTION_WALK,
            who: 2,
            move_kind: 0x11,
            ..ScriptAction::default()
        }];
        let tables = BattleTables {
            enemy_scripts: &scripts,
            script_parts: &parts,
            script_conditions: &conditions,
            script_actions: &actions,
            ..BattleTables::default()
        };
        let mut host = Host;
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        assert_eq!(
            state.battle_script_try_part(0, &mut host, &tables, draw),
            SCRIPT_HOLDS
        );
        assert!(!state.enemy_turns[0].ready);
        assert_eq!(
            state.enemy_turns[0].part_begun,
            crate::battle::state::PART_NONE
        );
    }
}
