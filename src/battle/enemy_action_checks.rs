//! `enemy_action_checks.c`: testing and setting up each script action when it is prepared.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{ENEMIES, FIRST_ENEMY};
use crate::battle::enemy_script_run::{ACTION_ATTACK_TARGET, ACTION_RAISE, ACTION_USE_TECHNIQUE, ACTION_WALK};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::BattleState;
use crate::data::tables::items::ScriptAction;

impl BattleState {
    fn start_walk(&mut self, move_kind: u8, aim: u8) {
        let fighter = FIRST_ENEMY + usize::from(self.script_enemy);
        if let Some(slot) = self.fighters.fighter_wanted_moves.get_mut(fighter) {
            *slot = move_kind;
        }
        if let Some(slot) = self.fighters.enemy_aims.get_mut(usize::from(self.script_enemy)) {
            *slot = aim;
        }
    }

    fn check_walk(
        &mut self,
        action: &ScriptAction,
        host: &mut dyn BattleHost,
        draw: BattleDraw<'_>,
    ) -> bool {
        self.battle_target_by_number(action.who, host, draw.setup, draw.numbers);
        // Original bug: even with nobody to go by, the walk started with the
        // empty place's number (255), beyond the end of the lists.
        let aim = self.chosen_targets.fighters.first().copied().unwrap_or(WHO_NONE);
        self.start_walk(action.move_kind, aim);
        true
    }

    fn check_strike(
        &mut self,
        action: &ScriptAction,
        host: &mut dyn BattleHost,
        draw: BattleDraw<'_>,
    ) -> bool {
        self.battle_target_by_number(action.who, host, draw.setup, draw.numbers);
        let target = if self.chosen_targets.count == 1 {
            self.chosen_targets.fighters[0]
        } else {
            self.first_drawn_target()
        };
        if target == crate::btlgfx::figures::FIGHTER_NONE {
            return false;
        }
        if action.kind == ACTION_USE_TECHNIQUE {
            if let Some(turn) = self.enemy_turns.get_mut(usize::from(self.script_enemy)) {
                turn.target = target;
            }
        } else {
            self.start_walk(action.move_kind, target);
        }
        true
    }

    /// `BattleActionCheckRandom`.
    pub fn battle_action_check_random(&mut self, action: u16, draw: BattleDraw<'_>) -> u16 {
        const EACH_IN_100: u8 = 25;
        let drawn = self.battle_random_between(100, 0, draw.setup, draw.numbers);
        action + 1 + u16::from(drawn / EACH_IN_100)
    }

    fn check_raise(&self) -> bool {
        (0..ENEMIES).any(|enemy| self.enemy_can_come_back(enemy as u8))
    }

    /// `BattleScriptActionCheck`.
    pub fn battle_script_action_check(
        &mut self,
        action: &ScriptAction,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> bool {
        let _ = tables;
        match action.kind {
            ACTION_WALK => self.check_walk(action, host, draw),
            ACTION_ATTACK_TARGET | ACTION_USE_TECHNIQUE => self.check_strike(action, host, draw),
            ACTION_RAISE => self.check_raise(),
            _ => true,
        }
    }
}

const _: () = {
    let _ = WHO_NONE;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::btlgfx::battle_state::WHO_NONE;
    use crate::data::tables::items::{AttackStep, EnemyAttack, EnemyScript, ItemFacts, ItemUse, ScriptAction, ScriptPart, ScriptCondition};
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
    fn walk_attack_and_random_checks_prepare_actions() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 7;
        let mut host = Host;
        let numbers = vec![30u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let tables = BattleTables::default();
        let walk = ScriptAction {
            kind: ACTION_WALK,
            who: 1,
            move_kind: 0x01,
            ..ScriptAction::default()
        };
        assert!(state.battle_script_action_check(&walk, &mut host, &tables, draw));
        assert_eq!(state.chosen_targets.fighters[0], 0);
        assert_eq!(state.fighters.fighter_wanted_moves[FIRST_ENEMY], 0x01);
        assert_eq!(state.fighters.enemy_aims[0], 0);
        let strike = ScriptAction {
            kind: ACTION_USE_TECHNIQUE,
            who: 1,
            number: 4,
            ..ScriptAction::default()
        };
        assert!(state.battle_script_action_check(&strike, &mut host, &tables, draw));
        assert_eq!(state.enemy_turns[0].target, 0);
        assert_eq!(state.battle_action_check_random(5, draw), 7);
        let raise = ScriptAction {
            kind: ACTION_RAISE,
            ..ScriptAction::default()
        };
        state.who_takes_part[FIRST_ENEMY] = WHO_NONE;
        assert!(!state.battle_script_action_check(&raise, &mut host, &tables, draw));
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        assert!(state.battle_script_action_check(&raise, &mut host, &tables, draw));
        let empty_walk = ScriptAction {
            kind: ACTION_WALK,
            who: 0,
            move_kind: 0x01,
            ..ScriptAction::default()
        };
        state.who_stands[0] = WHO_NONE;
        state.who_stands[1] = WHO_NONE;
        assert!(state.battle_script_action_check(&empty_walk, &mut host, &tables, draw));
        assert_eq!(state.fighters.enemy_aims[0], WHO_NONE);
        let _ = (AttackStep::default, EnemyAttack::default, EnemyScript::default, ItemFacts::default, ItemUse::default, ScriptPart::default, ScriptCondition::default);
    }
}
