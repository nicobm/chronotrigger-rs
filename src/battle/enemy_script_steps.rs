//! `enemy_script_steps.c`: the enemy scripts' parts, actions and carrying them out.

use crate::btlgfx::action_actors::BattleAction;
use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::enemy_script_run::{
    ACTION_ATTACK_TARGET, ACTION_CHANGE, ACTION_COUNT_FROM_ZERO, ACTION_COUNT_UP, ACTION_DIE,
    ACTION_ONE_OF_FOUR, ACTION_RAISE, ACTION_REPLACE, ACTION_USE_TECHNIQUE, ACTION_WALK,
};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ATTACK, ACTION_TECHNIQUE, BattleState, MOVE_STANDS, NO_SCRIPT_ACTION, PART_NONE,
    SCRIPT_GOES_ON, SCRIPT_HOLDS, SCRIPT_STRIKES, STATE_ASLEEP, STATE_STOPPED, is_enemy,
};
use crate::data::tables::items::{SCRIPT_ACTION_KINDS, SORT_UNANSWERED, ScriptAction, ScriptPart};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::Game;

#[derive(Clone, Copy, Default)]
struct RunKeep {
    action: u16,
    answered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AimResult {
    Ready,
    LostTurn,
    PartyGone,
}

impl BattleState {
    /// `BattleScriptPrepareAll`.
    pub fn battle_script_prepare_all(
        &mut self,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) {
        for enemy in 0..ENEMIES {
            if let Some(turn) = self.enemy_turns.get_mut(enemy) {
                turn.result = SCRIPT_HOLDS;
            }
            let ready = self.enemy_turns[enemy].ready;
            let active = self.enemy_kept_back[enemy]
                || self
                    .who_stands
                    .get(FIRST_ENEMY + enemy)
                    .copied()
                    .unwrap_or(WHO_NONE)
                    != WHO_NONE;
            if active && !ready {
                self.script_enemy = enemy as u8;
                self.battle_script_find_part(host, tables, draw);
            }
        }
        self.script_enemy = 0;
    }

    fn next_in_part(
        &mut self,
        part: &ScriptPart,
        number: u16,
        tables: &BattleTables<'_>,
    ) -> u16 {
        let enemy = usize::from(self.script_enemy);
        let Some(turn) = self.enemy_turns.get(enemy).copied() else {
            return part.first_action;
        };
        let goes_on = turn.part_begun == number
            && turn.next_action
                < part.first_action.wrapping_add(u16::from(part.actions));
        if let Some(slot) = self.enemy_turns.get_mut(enemy) {
            slot.part_begun = number;
        }
        let one_of_four = tables
            .script_actions
            .get(usize::from(part.first_action))
            .is_some_and(|action| action.kind == ACTION_ONE_OF_FOUR);
        if !goes_on || one_of_four {
            part.first_action
        } else {
            turn.next_action
        }
    }

    /// `BattleScriptMakeReady`.
    pub fn battle_script_make_ready(
        &mut self,
        number: u16,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> bool {
        let Some(part) = tables.script_parts.get(usize::from(number)).copied() else {
            return false;
        };
        let enemy = usize::from(self.script_enemy);
        let answers_due = self.answers_due;
        let mut action = if answers_due {
            part.first_action
        } else {
            self.next_in_part(&part, number, tables)
        };
        if part.actions == 0 {
            if answers_due {
                self.script_answer = NO_SCRIPT_ACTION;
            } else if let Some(turn) = self.enemy_turns.get_mut(enemy) {
                turn.next_action = NO_SCRIPT_ACTION;
            }
            return true;
        }
        if tables
            .script_actions
            .get(usize::from(action))
            .is_some_and(|script| script.kind == ACTION_ONE_OF_FOUR)
        {
            action = self.battle_action_check_random(action, draw);
        }
        if answers_due {
            self.script_answer = action;
        } else if let Some(turn) = self.enemy_turns.get_mut(enemy) {
            turn.next_action = action;
        }
        let Some(script_action) = tables.script_actions.get(usize::from(action)).copied() else {
            return false;
        };
        if !self.battle_script_action_check(&script_action, host, tables, draw) {
            return false;
        }
        if !answers_due && let Some(turn) = self.enemy_turns.get_mut(enemy) {
            turn.ready = true;
        }
        true
    }

    fn any_member(&mut self, draw: BattleDraw<'_>) -> u8 {
        const DRAWS_TO: u16 = 0x30;
        const DRAWS_EACH: u8 = 0x10;
        let mut member = 0u8;
        while self
            .who_stands
            .get(usize::from(member))
            .copied()
            .unwrap_or(WHO_NONE)
            == WHO_NONE
        {
            if member == (MEMBERS - 1) as u8 {
                return FIGHTER_NONE;
            }
            member += 1;
        }
        loop {
            let drawn = self.battle_random_between(DRAWS_TO, 0, draw.setup, draw.numbers);
            let member = drawn / DRAWS_EACH;
            if self
                .who_stands
                .get(usize::from(member))
                .copied()
                .unwrap_or(WHO_NONE)
                != WHO_NONE
            {
                return member;
            }
        }
    }

    fn enemy_still_able(&self) -> bool {
        let actor = usize::from(self.turn_actor);
        let Some(fighter) = self.fighters.fighters.get(actor) else {
            return false;
        };
        let enemy = self.turn_actor.saturating_sub(FIRST_ENEMY as u8);
        if !self.fighters.enemy_falls.get(usize::from(enemy)).copied().unwrap_or(false)
            && fighter.states[ROW_FALLEN] & STATE_FALLEN != 0
        {
            return false;
        }
        fighter.states[ROW_AILMENTS] & (STATE_STOPPED | STATE_ASLEEP) == 0
    }

    fn aim_action(
        &mut self,
        action: &ScriptAction,
        answered: &mut bool,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> AimResult {
        let technique = action.kind == ACTION_USE_TECHNIQUE;
        let mut target = if self.turn_targets.count == 0 {
            FIGHTER_NONE
        } else {
            self.turn_targets.fighters[0]
        };
        self.battle_action.actor = self.turn_actor;
        self.battle_action.kind = if technique { ACTION_TECHNIQUE } else { ACTION_ATTACK };
        self.battle_action.number = action.number;
        if is_enemy(target)
            && self
                .who_stands
                .get(usize::from(target))
                .copied()
                .unwrap_or(WHO_NONE)
                == WHO_NONE
        {
            // Original bug: the turn was lost but it still asked for an
            // answer, as though another enemy had been struck.
            let unanswered = technique
                && tables
                    .enemy_techniques
                    .get(usize::from(self.turn_action))
                    .is_some_and(|attack| attack.elements & SORT_UNANSWERED != 0);
            *answered = !unanswered;
            if let Some(slot) = self.fighters.fighter_wanted_moves.get_mut(usize::from(self.turn_actor)) {
                *slot = MOVE_STANDS;
            }
            return AimResult::LostTurn;
        }
        if target == FIGHTER_NONE
            || self
                .who_stands
                .get(usize::from(target))
                .copied()
                .unwrap_or(WHO_NONE)
                == WHO_NONE
        {
            target = self.any_member(draw);
            if target == FIGHTER_NONE {
                return AimResult::PartyGone;
            }
            if let Some(slot) = self.turn_targets.fighters.first_mut() {
                *slot = target;
            }
        }
        self.chosen_targets.fighters[0] = target;
        self.battle_order_main_target();
        if technique {
            self.battle_enemy_technique(game, tables, draw);
        } else {
            self.battle_enemy_attack(game, tables, draw);
        }
        let unanswered = technique
            && tables
                .enemy_techniques
                .get(usize::from(self.turn_action))
                .is_some_and(|attack| attack.elements & SORT_UNANSWERED != 0);
        *answered = is_enemy(target) && !unanswered;
        if self.chosen_targets.count != 0 && self.enemy_still_able() {
            AimResult::Ready
        } else {
            AimResult::LostTurn
        }
    }

    fn end_action(&mut self, answered: bool) {
        if let Some(turn) = self.enemy_turns.get_mut(usize::from(self.script_enemy)) {
            turn.ready = false;
        }
        self.clear_shown_results();
        if answered {
            self.answers_due = true;
        }
    }

    fn action_that_is_ready(&mut self) -> u16 {
        if self.answers_due {
            return self.script_answer;
        }
        if let Some(slot) = self
            .fighters
            .stands_watching
            .get_mut(usize::from(self.turn_actor))
        {
            *slot = false;
        }
        let enemy = usize::from(self.script_enemy);
        let turn = self.enemy_turns[enemy];
        if turn.part_begun == PART_NONE {
            NO_SCRIPT_ACTION
        } else {
            turn.next_action
        }
    }

    /// `BattleScriptRunAction`.
    pub fn battle_script_run_action(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const START: u16 = 0;
        const ACTS: u16 = 1;
        const SHOWS: u16 = 2;
        let (mut at, mut k) = chain.enter::<RunKeep>();
        let flow = 'flow: loop {
            match at {
                START => {
                    self.script_result = SCRIPT_HOLDS;
                    self.turn_actor =
                        FIRST_ENEMY as u8 + self.script_enemy;
                    self.battle_action = BattleAction::default();
                    self.critical_struck = false;
                    k.action = self.action_that_is_ready();
                    if k.action == NO_SCRIPT_ACTION {
                        self.end_action(false);
                        break 'flow flow_done();
                    }
                    at = ACTS;
                }
                ACTS => {
                    let Some(action) =
                        tables.script_actions.get(usize::from(k.action)).copied()
                    else {
                        self.end_action(k.answered);
                        break 'flow flow_done();
                    };
                    if self.battle_script_action(
                        &action, chain, host, game, tables, draw,
                    ) == Flow::Waits
                    {
                        break 'flow flow_wait();
                    }
                    let mut aimed = AimResult::Ready;
                    if self.script_result == SCRIPT_HOLDS && self.script_next_step == SCRIPT_STRIKES {
                        let mut answered = k.answered;
                        aimed = self.aim_action(&action, &mut answered, game, tables, draw);
                        k.answered = answered;
                    }
                    if self.script_result != SCRIPT_HOLDS || aimed != AimResult::Ready {
                        if aimed != AimResult::PartyGone {
                            self.end_action(k.answered);
                        }
                        break 'flow flow_done();
                    }
                    at = SHOWS;
                }
                SHOWS => {
                    if self.script_next_step != SCRIPT_GOES_ON
                        && self.battle_show_action_and_settle(chain, host, game) == Flow::Waits
                    {
                        break 'flow flow_wait();
                    }
                    if !self.answers_due
                        && let Some(turn) =
                            self.enemy_turns.get_mut(usize::from(self.script_enemy))
                    {
                        turn.next_action = k.action.wrapping_add(1);
                    }
                    self.end_action(k.answered);
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }

    /// `BattleScriptAction`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_script_action(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
                match action.kind {
            ACTION_WALK | ACTION_ONE_OF_FOUR => self.battle_script_walk_on(action, chain),
            ACTION_ATTACK_TARGET => self.battle_script_attack(action, chain),
            ACTION_USE_TECHNIQUE => {
                self.battle_script_technique(action, chain, host, tables, draw, game)
            }
            ACTION_REPLACE => self.battle_script_replace(action, chain, host, tables),
            ACTION_DIE => self.battle_script_die(action, chain, host, game),
            ACTION_CHANGE => self.battle_script_change_own_stats(action, chain, host, game),
            ACTION_COUNT_UP | ACTION_COUNT_FROM_ZERO => {
                self.battle_script_counters(action, chain, host, game)
            }
            ACTION_RAISE => self.battle_script_raise_enemies(action, chain, host, tables, game),
            _ => flow_done(),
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
    use crate::battle::rules_tables::{BattleDraw, BattleTables};
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        EnemyScript, ScriptAction, ScriptCondition, ScriptPart,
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
    fn preparing_and_running_a_walk_action_advances_the_script() {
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
        let parts = vec![ScriptPart {
            first_condition: 0,
            first_action: 0,
            conditions: 1,
            actions: 1,
        }];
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
        let mut host = Host;
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        state.battle_script_prepare_all(&mut host, &tables, draw);
        assert_eq!(state.script_enemy, 0);
        assert!(state.enemy_turns[0].ready);
        assert_eq!(state.enemy_turns[0].next_action, 0);
        let mut game = Game::default();
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_script_run_action(&mut chain, &mut host, &mut game, &tables, draw),
            Flow::Done
        );
        assert_eq!(state.turn_actor, FIRST_ENEMY as u8);
        assert_eq!(state.enemy_turns[0].next_action, 1);
        assert!(!state.enemy_turns[0].ready);
        assert_eq!(state.script_result, SCRIPT_HOLDS);
    }

    #[test]
    fn lost_turn_on_fallen_enemy_target_still_asks_for_answer() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.turn_actor = FIRST_ENEMY as u8;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = 7;
        state.turn_targets.fighters[0] = (FIRST_ENEMY + 1) as u8;
        state.turn_targets.count = 1;
        state.who_stands[FIRST_ENEMY + 1] = WHO_NONE;
        let action = ScriptAction {
            kind: ACTION_USE_TECHNIQUE,
            number: 0,
            ..ScriptAction::default()
        };
        let tables = BattleTables::default();
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        let mut answered = false;
        let result = state.aim_action(&action, &mut answered, &mut game, &tables, draw);
        assert_eq!(result, AimResult::LostTurn);
        assert!(answered);
        assert_eq!(state.fighters.fighter_wanted_moves[FIRST_ENEMY], MOVE_STANDS);
    }

    #[test]
    fn party_gone_leaves_the_ready_action_and_shown_numbers() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = 7;
        state.fighters.fighters[FIRST_ENEMY].own_attack = 0;
        state.enemy_turns[0].part_begun = 0;
        state.enemy_turns[0].next_action = 0;
        state.enemy_turns[0].ready = true;
        state.shown_points[0][0].points = 42;
        state.shown_points[0][0].kind = crate::battle::state::POINTS_HP_LOSS;
        let actions = vec![ScriptAction {
            kind: ACTION_ATTACK_TARGET,
            number: 0,
            ..ScriptAction::default()
        }];
        let tables = BattleTables {
            script_actions: &actions,
            ..BattleTables::default()
        };
        let mut host = Host;
        let mut game = Game::default();
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_script_run_action(&mut chain, &mut host, &mut game, &tables, draw),
            Flow::Done
        );
        assert!(state.enemy_turns[0].ready);
        assert_eq!(state.shown_points[0][0].points, 42);
    }
}
