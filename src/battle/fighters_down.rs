//! `fighters_down.c`: who still stands, who has just fallen, and what is shown of it.

use crate::btlgfx::action_actors::BattleAction;
use crate::btlgfx::battle_state::{
    MARK_NEAR_DEATH, ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN, STATE_ROWS, WHO_NONE,
};
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::{
    ACTION_TECHNIQUE, BattleState, GUARD_COMES_BACK, MESSAGE_CAME_BACK, PART_NONE,
    POINTS_HP_GAIN, SETUP_SHOW, TIMER_TURN, TIMERS, is_enemy,
};
use crate::battle::target_lists::target_alone;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::{BattleRequest, Game};

const TECHNIQUE_COMES_BACK: u8 = 0x7A;
const CONDITION_STRUCK_DOWN: u8 = 21;

#[derive(Clone, Copy, Default)]
struct WhoStandsKeep {
    fighter: u8,
}

#[derive(Clone, Copy, Default)]
struct ClearFallenKeep {
    falls_later: [bool; ENEMIES],
}

impl BattleState {
    fn take_out(&mut self, fighter: u8) {
        let index = usize::from(fighter);
        if let Some(slot) = self.who_stands.get_mut(index) {
            *slot = WHO_NONE;
        }
        if let Some(who) = self.fighters.fighters.get_mut(index) {
            for state in who
                .states
                .iter_mut()
                .skip(ROW_AILMENTS)
                .take(STATE_ROWS - ROW_AILMENTS)
            {
                *state = 0;
            }
            who.marks &= !MARK_NEAR_DEATH;
        }
        for clocks in self.clocks.iter_mut().take(TIMERS) {
            if let Some(clock) = clocks.get_mut(index) {
                clock.runs = false;
                clock.ran_out = false;
            }
        }
    }

    fn begin_to_come_back(&mut self, member: u8) {
        let index = usize::from(member);
        let magic = self.fighters.fighters[index].now.magic;
        let points = 5u32 * u32::from(magic);
        self.battle_show_points(0, member, points, POINTS_HP_GAIN);
        self.battle_enter_result(0, member, -(points as i32), false);
        self.battle_action = BattleAction {
            actor: 0,
            kind: ACTION_TECHNIQUE,
            number: TECHNIQUE_COMES_BACK,
            partners: [FIGHTER_NONE; 2],
            ..BattleAction::default()
        };
        self.chosen_targets = target_alone(member);
        self.battle_order_main_target();
    }

    fn stand_up(&mut self, fighter: u8) {
        let index = usize::from(fighter);
        if let Some(who) = self.fighters.fighters.get_mut(index) {
            who.states[ROW_FALLEN] &= !STATE_FALLEN;
        }
        if let Some(slot) = self.who_stands.get_mut(index) {
            *slot = self.who_takes_part[index];
        }
        if let Some(clock) = self.clocks[TIMER_TURN].get_mut(index) {
            clock.runs = true;
        }
    }

    /// `BattleUpdateWhoStands`.
    pub fn battle_update_who_stands(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &Game,
    ) -> Flow {
        let (at, mut k) = chain.enter::<WhoStandsKeep>();
        let flow = 'flow: {
            while usize::from(k.fighter) < FIGHTERS {
                if self.battle_update_fighter_stands(k.fighter, chain, host, game) == Flow::Waits {
                    break 'flow flow_wait();
                }
                if is_enemy(k.fighter)
                    && self
                        .who_stands
                        .get(usize::from(k.fighter))
                        .copied()
                        .unwrap_or(WHO_NONE)
                        == WHO_NONE
                {
                    let enemy = usize::from(k.fighter - FIRST_ENEMY as u8);
                    let aim = self.fighters.enemy_aims[enemy];
                    if usize::from(aim) < FIGHTERS
                        && self
                            .who_stands
                            .get(usize::from(aim))
                            .copied()
                            .unwrap_or(WHO_NONE)
                            == WHO_NONE
                        && let Some(turn) = self.enemy_turns.get_mut(enemy)
                    {
                        turn.part_begun = PART_NONE;
                        turn.ready = false;
                    }
                }
                k.fighter = k.fighter.wrapping_add(1);
            }
            self.party_all_down = true;
            for member in 0..MEMBERS {
                if self
                    .who_stands
                    .get(member)
                    .copied()
                    .unwrap_or(WHO_NONE)
                    != WHO_NONE
                {
                    self.party_all_down = false;
                }
            }
            flow_done()
        };
        chain.leave(at, k, flow)
    }

    /// `BattleUpdateFighterStands`.
    pub fn battle_update_fighter_stands(
        &mut self,
        fighter: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &Game,
    ) -> Flow {
        const LOOK: u16 = 0;
        const COMES_BACK: u16 = 1;
        const TOLD: u16 = 2;
        let (mut at, keep) = chain.enter::<()>();
        let index = usize::from(fighter);
        let flow = 'flow: loop {
            match at {
                LOOK => {
                    let kept_back = is_enemy(fighter)
                        && self
                            .enemy_kept_back
                            .get(usize::from(fighter.saturating_sub(FIRST_ENEMY as u8)))
                            .copied()
                            .unwrap_or(false);
                    if self
                        .who_takes_part
                        .get(index)
                        .copied()
                        .unwrap_or(WHO_NONE)
                        == WHO_NONE
                    {
                        break 'flow flow_done();
                    }
                    self.stand_up(fighter);
                    if !kept_back {
                        if self
                            .fighters
                            .fighters
                            .get(index)
                            .is_some_and(|who| who.hp != 0)
                        {
                            break 'flow flow_done();
                        }
                        if let Some(who) = self.fighters.fighters.get_mut(index) {
                            who.states[ROW_FALLEN] = STATE_FALLEN;
                        }
                    }
                    self.take_out(fighter);
                    if is_enemy(fighter) {
                        let enemy = usize::from(fighter - FIRST_ENEMY as u8);
                        if !kept_back
                            && !self.enemy_gone.get(enemy).copied().unwrap_or(false)
                        {
                            if let Some(slot) = self.fighters.enemy_falls.get_mut(enemy) {
                                *slot = true;
                            }
                            self.fighters.any_enemy_falls = true;
                        }
                        break 'flow flow_done();
                    }
                    let comes_back = self
                        .fighters
                        .fighters
                        .get(index)
                        .is_some_and(|who| who.guards[ROW_FALLEN] & GUARD_COMES_BACK != 0);
                    if !comes_back {
                        let length = self.clocks[TIMER_TURN][index].length;
                        self.clocks[TIMER_TURN][index].left = length;
                        if index < MEMBERS {
                            self.fighters.gauge_wait_shown[index] = length;
                            self.fighters.gauge_length_shown[index] = length;
                        }
                        break 'flow flow_done();
                    }
                    if let Some(who) = self.fighters.fighters.get_mut(index) {
                        who.guards[ROW_FALLEN] &= !GUARD_COMES_BACK;
                    }
                    self.begin_to_come_back(fighter);
                    at = COMES_BACK;
                }
                COMES_BACK => {
                    if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.message_values.numbers[0] =
                        u32::from(self.who_takes_part[index]);
                    at = TOLD;
                }
                TOLD => {
                    if host.battle_gfx_message(self, game, MESSAGE_CAME_BACK) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.clear_shown_results();
                    // Original bug: a member who came back by himself was not
                    // made to stand until the next round, so all others down
                    // still lost the battle.
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    fn goes_his_own_way(&self, enemy: u8, tables: &BattleTables<'_>) -> bool {
        let script = self.battle_script_of(enemy, tables.enemy_scripts);
        if script.answer_parts == 0 {
            return false;
        }
        let part_index = usize::from(script.first_part) + usize::from(script.turn_parts);
        let Some(answer) = tables.script_parts.get(part_index) else {
            return false;
        };
        tables
            .script_conditions
            .get(usize::from(answer.first_condition))
            .is_some_and(|condition| condition.kind == CONDITION_STRUCK_DOWN)
    }

    /// `BattleClearFallenEnemies`.
    pub fn battle_clear_fallen_enemies(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        tables: &BattleTables<'_>,
        setup: u8,
        request: &BattleRequest,
    ) -> Flow {
        const LOOK: u16 = 0;
        const FALL: u16 = 1;
        const SHOWN: u16 = 2;
        let (mut at, mut k) = chain.enter::<ClearFallenKeep>();
        let flow = 'flow: loop {
            match at {
                LOOK => {
                    k.falls_later = self.fighters.enemy_falls;
                    self.fighters.enemy_falls = [false; ENEMIES];
                    self.fighters.any_enemy_falls = false;
                    // Original bug: only the first eight places of the struck
                    // list were looked at for who fell.
                    for i in 0..ENEMIES.min(self.fighters_struck.fighters.len()) {
                        let fighter = self.fighters_struck.fighters[i];
                        if is_enemy(fighter) {
                            let enemy = usize::from(fighter - FIRST_ENEMY as u8);
                            let gone = self.enemy_gone.get(enemy).copied().unwrap_or(false);
                            let stands = self
                                .who_stands
                                .get(usize::from(fighter))
                                .copied()
                                .unwrap_or(WHO_NONE);
                            let kept = self
                                .enemy_kept_back
                                .get(enemy)
                                .copied()
                                .unwrap_or(false);
                            if !gone
                                && stands == WHO_NONE
                                && !kept
                                && !self.goes_his_own_way(enemy as u8, tables)
                            {
                                self.fighters.enemy_falls[enemy] = true;
                                self.enemy_gone[enemy] = true;
                                self.fighters.any_enemy_falls = true;
                                k.falls_later[enemy] = false;
                            }
                        }
                    }
                    at = if self.fighters.any_enemy_falls && setup & SETUP_SHOW == 0 {
                        FALL
                    } else {
                        SHOWN
                    };
                }
                FALL => {
                    if host.battle_gfx_clear_fallen(self, request) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    at = SHOWN;
                }
                SHOWN => {
                    self.fighters.enemy_falls = k.falls_later;
                    self.fighters.any_enemy_falls =
                        self.fighters.enemy_falls.iter().take(ENEMIES).any(|&fall| fall);
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }
}

const _: () = {
    let _ = FIRST_ENEMY;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::rules_tables::BattleTables;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        AttackStep, EnemyAttack, EnemyLoot, ItemFacts, ItemUse, ScriptCondition, ScriptPart,
    };
    use crate::system::flow::Flow;

    struct Host {
        act_waits: bool,
        message_waits: bool,
        clear_waits: bool,
    }
    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            if self.act_waits {
                self.act_waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            if self.clear_waits {
                self.clear_waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.fighters.fighters[0].hp = 10;
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
        fn battle_gfx_message(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game, number: u8) -> Flow {
            if number == MESSAGE_CAME_BACK && self.message_waits {
                self.message_waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
    }

    #[test]
    fn all_others_down_member_who_comes_back_is_not_standing_that_round() {
        let mut state = BattleState::default();
        state.who_takes_part[0] = 0;
        state.who_stands[0] = 0;
        state.fighters.fighters[0].hp = 0;
        state.fighters.fighters[0].hp_most = 50;
        state.fighters.fighters[0].now.magic = 4;
        state.fighters.fighters[0].guards[ROW_FALLEN] = GUARD_COMES_BACK;
        let mut host = Host {
            act_waits: false,
            message_waits: false,
            clear_waits: false,
        };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Done
        );
        assert_eq!(state.who_stands[0], WHO_NONE);
        assert!(state.party_all_down);
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Done
        );
        assert_eq!(state.who_stands[0], 0);
        assert!(!state.party_all_down);
    }

    #[test]
    fn only_first_eight_struck_places_are_checked_for_falls() {
        let mut state = BattleState::default();
        state.fighters_struck.fighters = [FIGHTER_NONE; FIGHTERS];
        state.fighters_struck.fighters[8] = FIRST_ENEMY as u8;
        state.fighters_struck.count = 9;
        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        state.who_takes_part[FIRST_ENEMY] = 7;
        let mut scripts = vec![crate::data::tables::items::EnemyScript::default(); 258];
        scripts[7] = crate::data::tables::items::EnemyScript::default();
        let parts = vec![ScriptPart::default(); 2];
        let conditions = vec![ScriptCondition::default(); 2];
        let tables = BattleTables {
            enemy_scripts: &scripts,
            script_parts: &parts,
            script_conditions: &conditions,
            ..BattleTables::default()
        };
        let mut host = Host {
            act_waits: false,
            message_waits: false,
            clear_waits: false,
        };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_clear_fallen_enemies(
                &mut chain, &mut host, &tables, 0, &BattleRequest::default()
            ),
            Flow::Done
        );
        assert!(!state.enemy_gone[0]);
    }

    #[test]
    fn fallen_members_come_back_and_enemies_fall_once() {
        let mut state = BattleState::default();
        state.who_takes_part[0] = 0;
        state.who_stands[0] = 0;
        state.fighters.fighters[0].hp = 0;
        state.fighters.fighters[0].hp_most = 50;
        state.fighters.fighters[0].now.magic = 4;
        state.fighters.fighters[0].guards[ROW_FALLEN] = GUARD_COMES_BACK;
        state.who_takes_part[1] = 1;
        state.who_stands[1] = 1;
        state.fighters.fighters[1].hp = 20;
        state.fighters.fighters[1].hp_most = 20;
        state.clocks[TIMER_TURN][0].length = 30;
        let mut host = Host {
            act_waits: true,
            message_waits: true,
            clear_waits: false,
        };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Waits
        );
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Waits
        );
        assert_eq!(state.fighters.fighters[0].hp, 10);
        assert_eq!(state.message_values.numbers[0], 0);
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Done
        );
        // Original bug: coming back by himself did not count as standing until
        // the next update, so with everyone else down the battle was lost.
        assert_eq!(state.who_stands[0], WHO_NONE);
        assert_eq!(state.fighters.fighters[0].states[ROW_FALLEN] & STATE_FALLEN, STATE_FALLEN);
        assert!(!state.party_all_down);
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_update_who_stands(&mut chain, &mut host, &Game::default()),
            Flow::Done
        );
        assert_eq!(state.who_stands[0], 0);
        assert_eq!(state.fighters.fighters[0].states[ROW_FALLEN] & STATE_FALLEN, 0);

        state.fighters_struck.fighters[0] = FIRST_ENEMY as u8;
        state.fighters_struck.count = 1;
        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        state.who_takes_part[FIRST_ENEMY] = 7;
        state.fighters.enemy_falls[0] = true;
        state.fighters.any_enemy_falls = true;
        let mut scripts = vec![crate::data::tables::items::EnemyScript::default(); 258];
        scripts[7] = crate::data::tables::items::EnemyScript::default();
        let parts = vec![ScriptPart::default(); 2];
        let conditions = vec![ScriptCondition::default(); 2];
        let loot = vec![EnemyLoot::default(); 256];
        let facts = vec![ItemFacts::default(); 242];
        let uses = vec![ItemUse::default(); 10];
        let steps = vec![AttackStep::default(); 69];
        let attacks = vec![EnemyAttack::default(); 1];
        let tables = BattleTables {
            enemy_scripts: &scripts,
            script_parts: &parts,
            script_conditions: &conditions,
            enemy_loot: &loot,
            item_facts: &facts,
            item_uses: &uses,
            attack_steps: &steps,
            enemy_blows: &attacks,
            ..BattleTables::default()
        };
        host.clear_waits = true;
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_clear_fallen_enemies(&mut chain, &mut host, &tables, 0, &BattleRequest::default()),
            Flow::Waits
        );
        assert_eq!(
            state.battle_clear_fallen_enemies(&mut chain, &mut host, &tables, 0, &BattleRequest::default()),
            Flow::Done
        );
        assert!(state.enemy_gone[0]);
        assert!(!state.fighters.enemy_falls[0]);
        assert!(!state.fighters.any_enemy_falls);
    }
}
