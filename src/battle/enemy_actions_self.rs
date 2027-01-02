//! `enemy_actions_self.c`: script actions that change who is in the battle, or only count.

use crate::btlgfx::battle_state::{ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::enemy_script_run::{
    ACTION_COUNT_UP, COMES_WITH_LEFT, TARGET_NOBODY,
};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::{
    ACTION_TECHNIQUE, BattleState, SCRIPT_GOES_ON, SCRIPT_NOTHING_TO_DO, SCRIPT_SHOWS,
};
use crate::data::tables::items::ScriptAction;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

impl BattleState {
    fn order_picture(&mut self, number: u8) {
        self.battle_action.actor = self.turn_actor;
        self.battle_action.kind = ACTION_TECHNIQUE;
        self.battle_action.number = number;
    }

    fn find_replacement(&self, kind: u8) -> u8 {
        for fighter in FIRST_ENEMY..FIGHTERS {
            let pair = self.fighter_stand_in[fighter];
            if self.who_takes_part[fighter] == kind
                && self.who_stands[fighter] != kind
                && (pair as usize == fighter || pair == self.turn_actor)
                && self
                    .enemy_kept_back
                    .get(fighter - FIRST_ENEMY)
                    .copied()
                    .unwrap_or(false)
            {
                return fighter as u8;
            }
        }
        FIGHTER_NONE
    }

    fn change_places(&mut self, comes: u8) {
        let coming = usize::from(comes);
        let actor = usize::from(self.turn_actor);
        let pair = self.fighter_stand_in[coming];
        self.who_stands[coming] = self.who_takes_part[coming];
        if let Some(slot) = self.enemy_kept_back.get_mut(coming - FIRST_ENEMY) {
            *slot = false;
        }
        self.fighter_stand_in[coming] = self.fighter_stand_in[actor];
        self.who_stands[actor] = WHO_NONE;
        if let Some(slot) = self.enemy_kept_back.get_mut(actor - FIRST_ENEMY) {
            *slot = true;
        }
        self.fighter_stand_in[actor] = pair;
    }

    /// `BattleScriptReplace`.
    pub fn battle_script_replace(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        _host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
    ) -> Flow {
        let (at, keep) = chain.enter::<()>();
        self.order_picture(action.number);
        self.script_next_step = SCRIPT_SHOWS;
        let comes = self.find_replacement(action.called);
        if comes == FIGHTER_NONE {
            self.script_result = SCRIPT_NOTHING_TO_DO;
            return chain.leave(at, keep, flow_done());
        }
        self.change_places(comes);
        self.aim_at(comes);
        self.battle_order_main_target();
        if action.comes_with == COMES_WITH_LEFT {
            let hp = self.fighters.fighters[usize::from(self.turn_actor)].hp;
            if let Some(fighter) = self.fighters.fighters.get_mut(usize::from(comes)) {
                fighter.hp = hp;
            }
        } else {
            self.battle_make_enemy_record(
                comes - FIRST_ENEMY as u8,
                tables.enemy_records,
            );
        }
        chain.leave(at, keep, flow_done())
    }

    /// `BattleScriptDie`.
    pub fn battle_script_die(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const DIES: u16 = 0;
        const SPEAKS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                DIES => {
                    self.battle_target_clear_lists();
                    self.order_picture(action.number);
                    let actor = usize::from(self.turn_actor);
                    if let Some(fighter) = self.fighters.fighters.get_mut(actor) {
                        fighter.hp = 0;
                        fighter.states[ROW_FALLEN] |= STATE_FALLEN;
                    }
                    self.who_stands[actor] = WHO_NONE;
                    self.who_takes_part[actor] = WHO_NONE;
                    self.aim_at(self.turn_actor);
                    self.battle_order_main_target();
                    self.script_next_step = SCRIPT_SHOWS;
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

    /// `BattleScriptCounters`.
    pub fn battle_script_counters(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const COUNTS: u16 = 0;
        const SPEAKS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                COUNTS => {
                    if let Some(turn) = self.enemy_turns.get_mut(usize::from(self.script_enemy)) {
                        turn.counter = if action.kind == ACTION_COUNT_UP {
                            turn.counter.wrapping_add(1)
                        } else {
                            0
                        };
                    }
                    self.script_next_step = SCRIPT_GOES_ON;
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

    /// `BattleScriptRaiseEnemies`.
    pub fn battle_script_raise_enemies(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        game: &crate::system::game::Game,
    ) -> Flow {
        const RAISES: u16 = 0;
        const SPEAKS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                RAISES => {
                    self.battle_target_clear_lists();
                    self.battle_change_stat(action);
                    self.battle_enemy_brings_back(action.comes_with, tables.enemy_records);
                    self.order_picture(action.number);
                    self.battle_order_main_target();
                    self.battle_order_other_targets();
                    self.script_next_step = SCRIPT_SHOWS;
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
    let _ = (MEMBERS, TARGET_NOBODY);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::enemy_script_run::{ACTION_COUNT_FROM_ZERO, ACTION_DIE};
    use crate::battle::state::{BattleState, SCRIPT_GOES_ON};
    use crate::data::tables::items::ScriptAction;
    use crate::system::flow::Flow;

    struct Host {
        waits: bool,
    }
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
        fn battle_gfx_enemy_speech(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game, _line: u8) -> Flow {
            if self.waits {
                self.waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
    }

    #[test]
    fn counters_and_die_change_state_and_wait_for_speech() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.turn_actor = FIRST_ENEMY as u8;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.who_stands[FIRST_ENEMY] = 7;
        state.enemy_turns[0].counter = 4;
        let mut action = ScriptAction {
            kind: ACTION_COUNT_UP,
            line: 1,
            ..ScriptAction::default()
        };
        let mut host = Host { waits: true };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_script_counters(&action, &mut chain, &mut host, &crate::system::game::Game::default()),
            Flow::Waits
        );
        assert_eq!(state.enemy_turns[0].counter, 5);
        assert_eq!(state.script_next_step, SCRIPT_GOES_ON);
        assert_eq!(
            state.battle_script_counters(&action, &mut chain, &mut host, &crate::system::game::Game::default()),
            Flow::Done
        );
        action.kind = ACTION_COUNT_FROM_ZERO;
        action.line = 0;
        assert_eq!(
            state.battle_script_counters(&action, &mut chain, &mut host, &crate::system::game::Game::default()),
            Flow::Done
        );
        assert_eq!(state.enemy_turns[0].counter, 0);

        let die = ScriptAction {
            kind: ACTION_DIE,
            number: 9,
            line: 2,
            ..ScriptAction::default()
        };
        host.waits = true;
        assert_eq!(
            state.battle_script_die(&die, &mut chain, &mut host, &crate::system::game::Game::default()),
            Flow::Waits
        );
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].hp, 0);
        assert_eq!(state.who_stands[FIRST_ENEMY], WHO_NONE);
        assert_eq!(state.who_takes_part[FIRST_ENEMY], WHO_NONE);
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8);
        assert_eq!(
            state.battle_script_die(&die, &mut chain, &mut host, &crate::system::game::Game::default()),
            Flow::Done
        );
    }
}
