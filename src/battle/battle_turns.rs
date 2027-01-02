//! `battle_turns.c`: the timer of the turns: whose turn it is, his action, and the answers he gets.

use crate::btlgfx::battle_state::{
    MOVE_KEEPS_AWAY, MOVE_PACE_SMALL, MOVE_TO_DISTANCE, ROW_AILMENTS, WHO_NONE,
};
use crate::btlgfx::figures::{ENEMIES, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    AILMENTS_CANNOT_ACT, AttackNote, BattleState, MOVE_NONE, MOVE_STANDS, MENU_NONE, MENU_OPEN,
    MENU_WAITS, SCRIPT_HOLDS, SCRIPT_NOTHING_TO_DO, SETUP_SHOW, STATE_BLIND, STATE_CONFUSED,
    STATE_LOCKED, TIMER_TURN, is_enemy,
};
use crate::data::tables::items::BattlePartyTables;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::{BattleRequest, Game};

const CONDITION_STRUCK_DOWN: u8 = 21;
const MENU_CLOSED: u8 = 0;

#[derive(Clone, Copy, Default)]
struct OwnTurnKeep {
    acted: bool,
}

#[derive(Clone, Copy, Default)]
struct NextOrderKeep {
    member: u8,
    skip_close: bool,
}

#[derive(Clone, Copy, Default)]
struct AnswerHitKeep {
    part: u16,
    parts_end: u16,
    move_kind: u8,
    target: u8,
}

#[derive(Clone, Copy, Default)]
struct AnswerAttackKeep {
    place: u8,
}

#[derive(Clone, Copy, Default)]
struct TimerTurnKeep {
    fighter: u8,
    over: bool,
    waits: bool,
    skip_close: bool,
}

fn is_show(request: &BattleRequest) -> bool {
    request.setup & SETUP_SHOW != 0
}

impl BattleState {
    fn any_member_ready(&self) -> bool {
        self.member_ready.iter().take(MEMBERS).any(|&ready| ready)
    }

    fn enemy_is_free(&self, fighter: u8) -> bool {
        let index = usize::from(fighter);
        let move_kind = self
            .fighters
            .fighter_wanted_moves
            .get(index)
            .copied()
            .unwrap_or(MOVE_NONE);
        move_kind == MOVE_NONE
            || move_kind == MOVE_STANDS
            || move_kind == MOVE_TO_DISTANCE
            || (MOVE_PACE_SMALL..=MOVE_KEEPS_AWAY).contains(&move_kind)
            || self
                .fighters
                .stands_watching
                .get(index)
                .copied()
                .unwrap_or(false)
    }

    fn enemy_can_act(&mut self, fighter: u8) -> bool {
        let index = usize::from(fighter);
        if self
            .who_stands
            .get(index)
            .copied()
            .unwrap_or(WHO_NONE)
            == WHO_NONE
            || self.clocks[TIMER_TURN][index].left != 0
            || !self.enemy_is_free(fighter)
        {
            return false;
        }
        if let Some(slot) = self.fighters.stands_watching.get_mut(index) {
            *slot = false;
        }
        self.enemy_turns[usize::from(fighter - FIRST_ENEMY as u8)].result == SCRIPT_HOLDS
    }

    fn note_open_menus(&mut self) {
        for member in 0..MEMBERS {
            if self.fighters.member_orders[member].menu == MENU_OPEN {
                self.member_ready[member] = true;
            }
        }
    }

    fn next_in_queue(&mut self) -> u8 {
        let member = self.fighters.command_queue[0];
        if member == FIGHTER_NONE {
            return FIGHTER_NONE;
        }
        for i in 0..MEMBERS {
            self.fighters.command_queue[i] = self.fighters.command_queue[i + 1];
        }
        self.fighters.command_queue[MEMBERS] = FIGHTER_NONE;
        self.fighters.command_queue_length =
            self.fighters.command_queue_length.wrapping_sub(1);
        member
    }

    #[allow(clippy::too_many_arguments)]
    fn own_turn(
        &mut self,
        fighter: u8,
        over: &mut bool,
        waits: &mut bool,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
        request: &BattleRequest,
    ) -> Flow {
        const LOOK: u16 = 0;
        const ENEMY_ACTS: u16 = 1;
        const BY_HIMSELF: u16 = 2;
        let (mut at, mut k) = chain.enter::<OwnTurnKeep>();
        *over = true;
        *waits = false;
        let flow = 'flow: {
            if at == LOOK {
                if is_enemy(fighter) {
                    if !self.enemy_can_act(fighter) {
                        *over = false;
                        *waits = true;
                        break 'flow flow_done();
                    }
                    self.script_enemy = fighter - FIRST_ENEMY as u8;
                    at = ENEMY_ACTS;
                } else {
                    if !self.clocks[TIMER_TURN][usize::from(fighter)].ran_out {
                        break 'flow flow_done();
                    }
                    at = BY_HIMSELF;
                }
            }
            if at == ENEMY_ACTS {
                if self.battle_script_run_action(chain, host, game, tables, draw) == Flow::Waits {
                    break 'flow flow_wait();
                }
                self.clock_start(TIMER_TURN, fighter);
                self.battle_speed_states_on_wait(fighter);
                break 'flow flow_done();
            }
            if self.battle_act_on_its_own(
                fighter,
                &mut k.acted,
                chain,
                host,
                game,
                tables,
                draw,
            ) == Flow::Waits
            {
                break 'flow flow_wait();
            }
            if k.acted {
                self.battle_drop_orders_without_partner(host);
                self.battle_end_member_turn(fighter);
                break 'flow flow_done();
            }
            let index = usize::from(fighter);
            if self.fighters.member_orders[index].menu == MENU_NONE {
                if is_show(request) {
                    self.battle_give_all_menus();
                } else {
                    self.fighters.member_orders[index].menu = MENU_WAITS;
                    host.battle_gfx_may_choose(self, fighter);
                }
            }
            *over = false;
            flow_done()
        };
        // Keep the chain balanced; the inner values over/waits are already set.
        let result = chain.leave(at, k, flow);
        // If we broke out before the end of the LOOK/setup, at is persisted above.
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn next_order(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
        request: &BattleRequest,
        party: &BattlePartyTables,
    ) -> (Flow, bool) {
        const TAKE: u16 = 0;
        const RUNS: u16 = 1;
        let (mut at, mut k) = chain.enter::<NextOrderKeep>();
        let flow = 'flow: {
            if at == TAKE {
                self.note_open_menus();
                if is_show(request) {
                    self.battle_set_up_fixed_orders(request.fixed_orders, &party.show_orders);
                }
                k.member = self.next_in_queue();
                let index = usize::from(k.member);
                if k.member == FIGHTER_NONE
                    || index >= MEMBERS
                    || !self.member_ready[index]
                    || self.fighters.member_orders[index].menu == MENU_OPEN
                {
                    break 'flow flow_done();
                }
                // Original bug: the windows of those who can no longer act
                // were closed only after the third member's turn, not after
                // the first or second.
                k.skip_close = k.member < 2;
                at = RUNS;
            }
            if self.battle_member_turn(k.member, chain, host, game, tables, draw) == Flow::Waits {
                break 'flow flow_wait();
            }
            let index = usize::from(k.member);
            if index < MEMBERS {
                self.member_ready[index] = false;
                self.fighters.member_orders[index].menu = MENU_CLOSED;
            }
            flow_done()
        };
        let skip = k.skip_close;
        (chain.leave(at, k, flow), skip)
    }

    #[allow(clippy::too_many_arguments)]
    fn answer_hit(
        &mut self,
        fighter: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const LOOK: u16 = 0;
        const NEXT_PART: u16 = 1;
        const ANSWERS: u16 = 2;
        const SETTLES: u16 = 3;
        const UNABLE: u8 = AILMENTS_CANNOT_ACT | STATE_LOCKED | STATE_BLIND;
        let (mut at, mut k) = chain.enter::<AnswerHitKeep>();
        let index = usize::from(fighter);
        let flow = 'flow: {
            if at == LOOK {
                if !is_enemy(fighter)
                    || self
                        .who_takes_part
                        .get(index)
                        .copied()
                        .unwrap_or(WHO_NONE)
                        == WHO_NONE
                {
                    break 'flow flow_done();
                }
                let enemy = fighter - FIRST_ENEMY as u8;
                let script = self.battle_script_of(enemy, tables.enemy_scripts);
                if script.answer_parts == 0 {
                    break 'flow flow_done();
                }
                k.part = script.first_part.wrapping_add(u16::from(script.turn_parts));
                k.parts_end = k.part.wrapping_add(u16::from(script.answer_parts));
                let stands = self
                    .who_stands
                    .get(index)
                    .copied()
                    .unwrap_or(WHO_NONE);
                if stands == WHO_NONE {
                    let first_condition = tables
                        .script_parts
                        .get(usize::from(k.part))
                        .map_or(0, |part| part.first_condition);
                    let kind = tables
                        .script_conditions
                        .get(usize::from(first_condition))
                        .map_or(0, |condition| condition.kind);
                    if kind != CONDITION_STRUCK_DOWN {
                        break 'flow flow_done();
                    }
                    let taken = self.who_takes_part[index];
                    if let Some(slot) = self.who_stands.get_mut(index) {
                        *slot = taken;
                    }
                }
                let unable = self
                    .fighters
                    .fighters
                    .get(index)
                    .is_some_and(|who| who.states[ROW_AILMENTS] & UNABLE != 0);
                if unable {
                    break 'flow flow_done();
                }
                k.move_kind = self.fighters.fighter_wanted_moves[index];
                k.target = self.enemy_turns[usize::from(enemy)].target;
                at = NEXT_PART;
            }
            let result = 'answers: loop {
                if at == NEXT_PART {
                    let enemy = fighter - FIRST_ENEMY as u8;
                    let enemy_index = usize::from(enemy);
                    while k.part < k.parts_end {
                        self.script_enemy = enemy;
                        self.enemy_turns[enemy_index].target = self.turn_attacker;
                        if self.battle_script_try_part(k.part, host, tables, draw)
                            == SCRIPT_HOLDS
                        {
                            break;
                        }
                        self.enemy_turns[enemy_index].target = k.target;
                        k.part = k.part.wrapping_add(1);
                    }
                    if k.part == k.parts_end {
                        break 'answers flow_done();
                    }
                    self.enemy_turns[enemy_index].target = self.turn_attacker;
                    at = ANSWERS;
                }
                if at == ANSWERS {
                    if self.battle_script_run_action(chain, host, game, tables, draw)
                        == Flow::Waits
                    {
                        break 'answers flow_wait();
                    }
                    let enemy = fighter - FIRST_ENEMY as u8;
                    self.enemy_turns[usize::from(enemy)].target = k.target;
                    at = SETTLES;
                }
                if self.battle_update_who_stands(chain, host, game) == Flow::Waits {
                    break 'answers flow_wait();
                }
                if self.script_result != SCRIPT_NOTHING_TO_DO {
                    break 'answers flow_done();
                }
                let enemy = fighter - FIRST_ENEMY as u8;
                self.enemy_turns[usize::from(enemy)].ready = false;
                k.part = k.part.wrapping_add(1);
                at = NEXT_PART;
            };
            if result == Flow::Waits {
                break 'flow flow_wait();
            }
            self.fighters.fighter_wanted_moves[index] = k.move_kind;
            flow_done()
        };
        chain.leave(at, k, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn answer_attack(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const LOOK: u16 = 0;
        const ENEMIES_ANSWER: u16 = 1;
        const PARTY_ANSWERS: u16 = 2;
        let (mut at, mut k) = chain.enter::<AnswerAttackKeep>();
        let flow = 'flow: {
            if at == LOOK {
                let confused_attacker = self.answers_due
                    && is_enemy(self.turn_attacker)
                    && self
                        .fighters
                        .fighters
                        .get(usize::from(self.turn_attacker))
                        .is_some_and(|who| who.states[ROW_AILMENTS] & STATE_CONFUSED != 0);
                if confused_attacker {
                    break 'flow flow_done();
                }
                at = if self.answers_due { ENEMIES_ANSWER } else { PARTY_ANSWERS };
            }
            if at == PARTY_ANSWERS {
                if self.battle_answer_attack(chain, host, game, tables, draw) == Flow::Waits {
                    break 'flow flow_wait();
                }
                break 'flow flow_done();
            }
            let flow = 'answer: {
                while usize::from(k.place) < usize::from(self.fighters_struck.count) {
                    let fighter = self
                        .fighters_struck
                        .fighters
                        .get(usize::from(k.place))
                        .copied()
                        .unwrap_or(FIGHTER_NONE);
                    if self.answer_hit(fighter, chain, host, game, tables, draw) == Flow::Waits {
                        break 'answer flow_wait();
                    }
                    self.battle_drop_orders_without_partner(host);
                    self.battle_forget_who_struck();
                    k.place = k.place.wrapping_add(1);
                }
                flow_done()
            };
            if flow == Flow::Waits {
                break 'flow flow_wait();
            }
            flow_done()
        };
        chain.leave(at, k, flow)
    }

    /// `BattleTimerTurn`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_timer_turn(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
        request: &BattleRequest,
        party: &BattlePartyTables,
    ) -> Flow {
        const START: u16 = 0;
        const OWN_TURN: u16 = 1;
        const ORDER: u16 = 2;
        const STANDS: u16 = 3;
        const FALLEN: u16 = 4;
        const ANSWERS: u16 = 5;
        const FALL: u16 = 6;
        let (mut at, mut k) = chain.enter::<TimerTurnKeep>();
        let flow = 'turn: loop {
            match at {
                START => {
                    self.answers_due = false;
                    self.party_may_answer = false;
                    self.fighters.any_enemy_falls = false;
                    self.fighters.enemy_falls = [false; ENEMIES];
                    k.fighter = self.clock_fighter(TIMER_TURN);
                    at = OWN_TURN;
                }
                OWN_TURN => {
                    let mut over = true;
                    let mut waits = false;
                    let result = self.own_turn(
                        k.fighter,
                        &mut over,
                        &mut waits,
                        chain,
                        host,
                        game,
                        tables,
                        draw,
                        request,
                    );
                    if result == Flow::Waits {
                        break 'turn flow_wait();
                    }
                    k.over = over;
                    k.waits = waits;
                    at = ORDER;
                }
                ORDER => {
                    if k.waits && !self.any_member_ready() {
                        at = FALL;
                    } else {
                        if !k.over {
                            let (flow, skip) = self.next_order(
                                chain, host, game, tables, draw, request, party,
                            );
                            k.skip_close = skip;
                            if flow == Flow::Waits {
                                break 'turn flow_wait();
                            }
                        }
                        if !k.skip_close {
                            self.battle_close_menus_of_unable(host);
                        }
                        if !self.any_member_ready() {
                            self.clock_is_served(TIMER_TURN);
                        }
                        at = STANDS;
                    }
                }
                STANDS => {
                    if self.battle_update_who_stands(chain, host, game) == Flow::Waits {
                        break 'turn flow_wait();
                    }
                    self.fighters_struck = self.turn_targets;
                    self.turn_attacker = self.turn_actor;
                    at = FALLEN;
                }
                FALLEN => {
                    if self.battle_clear_fallen_enemies(
                        chain,
                        host,
                        tables,
                        request.setup,
                        request,
                    ) == Flow::Waits
                    {
                        break 'turn flow_wait();
                    }
                    at = if is_show(request) { FALL } else { ANSWERS };
                }
                ANSWERS => {
                    if self.answer_attack(chain, host, game, tables, draw) == Flow::Waits {
                        break 'turn flow_wait();
                    }
                    at = FALL;
                }
                FALL => {
                    if self.battle_show_enemies_fall(chain, host, request.setup, request) == Flow::Waits {
                        break 'turn flow_wait();
                    }
                    self.answers_due = false;
                    if !self.party_all_down {
                        self.battle_script_prepare_all(host, tables, draw);
                    }
                    self.turn_actor = self.turn_attacker;
                    self.battle_forget_who_struck();
                    self.battle_target_clear_lists();
                    self.clear_shown_results();
                    break 'turn flow_done();
                }
                _ => break 'turn flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }

    fn battle_close_menus_of_unable(&mut self, host: &mut dyn BattleHost) {
        self.battle_drop_orders_without_partner(host);
        for member in 0..MEMBERS {
            if self.who_takes_part[member] != WHO_NONE {
                self.battle_take_menu_from_member(member as u8, host);
            }
        }
    }

    /// `BattleForgetWhoStruck`.
    pub fn battle_forget_who_struck(&mut self) {
        let actor = usize::from(self.turn_actor);
        if let Some(note) = self.last_attack_notes.get_mut(actor) {
            *note = AttackNote::default();
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::system::game::{BattleRequest, Game};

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

    struct CountHost {
        closed: usize,
    }
    impl BattleHost for CountHost {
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
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {
            self.closed += 1;
        }
    }

    #[test]
    fn menus_closed_after_third_member_but_not_first_or_second() {
        for (member, expect_close) in [(0usize, false), (1, false), (2, true)] {
            let mut state = BattleState::default();
            state.fighter_order_drawn[0] = 0;
            state.fighters_counted = 1;
            state.timer_places[TIMER_TURN] = 1;
            state.clocks[TIMER_TURN][0].ran_out = true;
            let unable = if member == 2 { 1 } else { 2 };
            state.who_takes_part[unable] = unable as u8;
            state.who_stands[unable] = unable as u8;
            state.fighters.fighters[unable].hp = 10;
            state.fighters.fighters[unable].hp_most = 10;
            state.fighters.fighters[unable].states[ROW_AILMENTS] = AILMENTS_CANNOT_ACT;
            state.member_ready[unable] = true;
            state.who_takes_part[member] = member as u8;
            state.who_stands[member] = member as u8;
            state.fighters.fighters[member].hp = 10;
            state.fighters.fighters[member].hp_most = 10;
            state.member_ready[member] = true;
            state.fighters.member_orders[member].menu = crate::battle::state::MENU_ANSWERED;
            state.fighters.command_queue[0] = member as u8;
            state.fighters.command_queue_length = 1;
            let mut host = CountHost { closed: 0 };
            let mut game = Game::default();
            let mut chain = FlowChain::new();
            let tables = BattleTables::default();
            let numbers = vec![0u8; 256];
            let draw = BattleDraw { setup: 0, numbers: &numbers };
            let party = BattlePartyTables::default();
            let request = BattleRequest::default();
            assert_eq!(
                state.battle_timer_turn(
                    &mut chain, &mut host, &mut game, &tables, draw, &request, &party
                ),
                Flow::Done
            );
            assert_eq!(host.closed != 0, expect_close, "member {member}");
        }
    }

    #[test]
    fn queue_and_enemy_ready_rules_work() {
        let mut state = BattleState::default();
        state.fighter_order_drawn[0] = 0;
        state.fighters_counted = 1;
        state.timer_places[TIMER_TURN] = 1;
        state.fighters.command_queue[0] = 1;
        state.fighters.command_queue[1] = 2;
        state.fighters.command_queue_length = 2;
        state.member_ready[1] = true;
        assert_eq!(state.next_in_queue(), 1);
        assert_eq!(state.fighters.command_queue[0], 2);
        assert_eq!(state.fighters.command_queue[1], FIGHTER_NONE);
        assert_eq!(state.fighters.command_queue_length, 1);
        state.member_ready[1] = true;
        state.fighters.member_orders[1].menu = MENU_OPEN;
        state.note_open_menus();
        assert!(state.member_ready[1]);
        state.fighters.command_queue[0] = FIGHTER_NONE;
        assert_eq!(state.next_in_queue(), FIGHTER_NONE);

        state.who_stands[FIRST_ENEMY] = 7;
        state.fighters.fighter_wanted_moves[FIRST_ENEMY] = MOVE_NONE;
        state.enemy_turns[0].result = SCRIPT_HOLDS;
        assert!(state.enemy_can_act(FIRST_ENEMY as u8));
        state.enemy_turns[0].result = SCRIPT_NOTHING_TO_DO;
        assert!(!state.enemy_can_act(FIRST_ENEMY as u8));
        state.enemy_turns[0].result = SCRIPT_HOLDS;
        state.fighters.fighter_wanted_moves[FIRST_ENEMY] = 0x01;
        assert!(!state.enemy_is_free(FIRST_ENEMY as u8));
        state.fighters.stands_watching[FIRST_ENEMY] = true;
        assert!(state.enemy_is_free(FIRST_ENEMY as u8));
        let request = BattleRequest::default();
        let mut host = Host;
        let mut game = Game::default();
        let mut chain = FlowChain::new();
        let tables = BattleTables::default();
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let party = BattlePartyTables::default();
        state.turn_actor = 0;
        assert_eq!(
            state.battle_timer_turn(
                &mut chain,
                &mut host,
                &mut game,
                &tables,
                draw,
                &request,
                &party
            ),
            Flow::Done
        );
    }
}
