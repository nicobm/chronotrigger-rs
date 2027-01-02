//! `enemy_actions_strike.c`: script actions that strike, and the walk whose turn does nothing.

use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::enemy_script_run::{ACTION_ATTACK_TARGET, TARGET_NOBODY};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ATTACK, ACTION_TECHNIQUE, BattleState, SCRIPT_GOES_ON, SCRIPT_NOTHING_TO_DO,
    SCRIPT_STRIKES, is_member,
};
use crate::data::tables::items::ScriptAction;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

impl BattleState {
    fn note_member_struck(&mut self) {
        if self.turn_targets.count != 0
            && is_member(self.turn_targets.fighters[0])
        {
            self.party_may_answer = true;
        }
    }

    fn strike_only(&mut self, target: u8) {
        self.aim_at(target);
        self.turn_targets = self.chosen_targets;
        self.chosen_target = target;
    }

    /// `BattleScriptWalkOn`.
    pub fn battle_script_walk_on(
        &mut self,
        _action: &ScriptAction,
        chain: &mut FlowChain,
    ) -> Flow {
        let (at, keep) = chain.enter::<()>();
        self.script_next_step = SCRIPT_GOES_ON;
        chain.leave(at, keep, flow_done())
    }

    /// `BattleScriptAttack`.
    pub fn battle_script_attack(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
    ) -> Flow {
        const ATTACK_FROM_RECORD: u8 = 1;
        let (at, keep) = chain.enter::<()>();
        self.turn_kind = ACTION_ATTACK;
        let own_attack = self
            .fighters
            .fighters
            .get(usize::from(self.turn_actor))
            .map_or(0, |who| who.own_attack);
        self.turn_action = if action.number == ATTACK_FROM_RECORD { own_attack } else { 0 };
        let aim = self
            .fighters
            .enemy_aims
            .get(usize::from(self.script_enemy))
            .copied()
            .unwrap_or(FIGHTER_NONE);
        self.strike_only(aim);
        self.note_member_struck();
        self.script_next_step = SCRIPT_STRIKES;
        chain.leave(at, keep, flow_done())
    }

    fn choose_partner(
        &mut self,
        choice: u8,
        host: &mut dyn BattleHost,
        draw: BattleDraw<'_>,
    ) -> u8 {
        if choice == TARGET_NOBODY {
            return FIGHTER_NONE;
        }
        self.battle_target_by_number(choice, host, draw.setup, draw.numbers);
        if self.chosen_targets.count != 0 {
            self.chosen_targets.fighters[0]
        } else {
            FIGHTER_NONE
        }
    }

    /// `BattleScriptTechnique`.
    pub fn battle_script_technique(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
        game: &crate::system::game::Game,
    ) -> Flow {
        const START: u16 = 0;
        const TARGETS: u16 = 1;
        const SPEAKS: u16 = 2;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                START => {
                    self.battle_change_stat(action);
                    self.turn_kind = ACTION_TECHNIQUE;
                    self.turn_action = action.number;
                    let first = action.partners[0];
                    let second = action.partners[1];
                    self.battle_action.partners[0] = self.choose_partner(first, host, draw);
                    self.battle_action.partners[1] = self.choose_partner(second, host, draw);
                    self.battle_target_clear_lists();
                    let target = self
                        .enemy_turns
                        .get(usize::from(self.script_enemy))
                        .map_or(FIGHTER_NONE, |turn| turn.target);
                    self.strike_only(target);
                    self.script_next_step = SCRIPT_STRIKES;
                    at = TARGETS;
                }
                TARGETS => {
                    if self.battle_choose_action_targets(chain, host, game, tables, draw) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    if self.action_failed {
                        self.script_result = SCRIPT_NOTHING_TO_DO;
                        break 'flow flow_done();
                    }
                    self.chosen_targets = self.turn_targets;
                    self.battle_order_main_target();
                    self.battle_order_other_targets();
                    self.note_member_struck();
                    at = SPEAKS;
                }
                SPEAKS => {
                    if action.line != 0
                        && host.battle_gfx_enemy_speech(self, game, action.line) == Flow::Waits
                    {
                        break 'flow flow_wait();
                    }
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }
}

const _: () = {
    let _ = (FIGHTERS, FIRST_ENEMY, MEMBERS, ACTION_ATTACK_TARGET);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::WHO_NONE;
    use crate::battle::rules_tables::BattleTables;
    use crate::battle::state::BattleState;
    use crate::battle::enemy_script_run::ACTION_USE_TECHNIQUE;
    use crate::data::tables::items::{ScriptAction, TechniqueRecord};
    use crate::btlgfx::battle_state::MemberOrder;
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
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn attack_and_technique_script_actions_set_turns() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.turn_actor = FIRST_ENEMY as u8;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 7;
        state.fighters.fighters[FIRST_ENEMY].own_attack = 5;
        state.fighters.enemy_aims[0] = 0;
        let mut chain = FlowChain::new();
        let attack = ScriptAction {
            kind: ACTION_ATTACK_TARGET,
            number: 1,
            ..ScriptAction::default()
        };
        assert_eq!(state.battle_script_attack(&attack, &mut chain), Flow::Done);
        assert_eq!(state.turn_kind, ACTION_ATTACK);
        assert_eq!(state.turn_action, 5);
        assert_eq!(state.chosen_target, 0);
        assert!(state.party_may_answer);
        assert_eq!(state.script_next_step, SCRIPT_STRIKES);

        state.party_may_answer = false;
        state.who_stands[1] = 1;
        state.fighters.fighters[1].hp = 50;
        state.fighters.fighters[1].hp_most = 50;
        state.member_place_of[0] = 0;
        state.member_place_of[1] = 1;
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, 0xff, 0xff],
            reach: crate::data::tables::items::REACH_ONE_ENEMY,
            area: 0,
            ..TechniqueRecord::default()
        };
        let tables = BattleTables {
            techniques: &techniques,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let technique = ScriptAction {
            kind: ACTION_USE_TECHNIQUE,
            who: 1,
            number: 0,
            ..ScriptAction::default()
        };
        let mut host = Host;
        state.enemy_turns[0].target = 0;
        assert_eq!(
            state.battle_script_technique(&technique, &mut chain, &mut host, &tables, draw, &crate::system::game::Game::default()),
            Flow::Done
        );
        assert_eq!(state.turn_kind, ACTION_TECHNIQUE);
        assert_eq!(state.turn_action, 0);
        assert_eq!(state.chosen_targets.fighters[0], 0);
        let _ = (WHO_NONE, MemberOrder::default());
    }
}
