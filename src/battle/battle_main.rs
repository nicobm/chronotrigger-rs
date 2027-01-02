//! `battle_main.c`: a whole battle, round by round.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::item_and_money_services::{battle_add_item, battle_add_money};
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    BattleState, LONGEST_WAIT, MESSAGE_FLED, SETUP_SHOW, TIMERS, TIMER_TURN, is_member,
};
use crate::data::tables::items::BattlePartyTables;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::story_byte;
use crate::system::game::{BattleRequest, Game, BATTLE_ENEMIES};

const ENDING_NONE: u8 = 0;
const ENDING_WON: u8 = 1;
const ENDING_NO_REWARDS: u8 = 2;
const BATTLE_WON: u8 = 0;
const BATTLE_LOST: u8 = 1;
const TECHNIQUE_RUNS_AWAY: u8 = 0x79;

#[derive(Clone, Copy, Default)]
struct PrepareKeep {
    show: u8,
}

#[derive(Clone, Copy, Default)]
struct DefeatKeep {
    rounds: u8,
}

#[derive(Clone, Copy, Default)]
struct ServeTimersKeep {
    timer: u8,
}

#[derive(Clone, Copy, Default)]
struct RunRoundsKeep {
    odd: bool,
}

#[derive(Clone, Copy, Default)]
struct MainKeep {
    ending: u8,
}

fn is_show(request: &BattleRequest) -> bool {
    request.setup & SETUP_SHOW != 0
}

impl BattleState {
    fn set_waits_of_show(&mut self) {
        for (fighter, clocks) in self.clocks[TIMER_TURN].iter_mut().enumerate().take(FIGHTERS) {
            clocks.left = if is_member(fighter as u8) { 1 } else { LONGEST_WAIT };
        }
    }

    fn tell_who_remains(request: &mut BattleRequest, all: bool) {
        for enemy in request.enemies.iter_mut().take(BATTLE_ENEMIES) {
            enemy.remains = all || enemy.stays;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_battle(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) -> Flow {
        const SET_UP: u16 = 0;
        const DISPLAY_STARTS: u16 = 1;
        let (mut at, mut k) = chain.enter::<PrepareKeep>();
        let flow = 'flow: {
            if at == SET_UP {
                self.clear_memory();
                self.draws_begin(game);
                self.battle_set_up(game, request, party, tables);
                k.show = request.setup & SETUP_SHOW;
                request.setup &= !SETUP_SHOW;
                at = DISPLAY_STARTS;
            }
            if host.battle_gfx_start(self, game, request) == Flow::Waits {
                break 'flow flow_wait();
            }
            let setup = request.setup;
            self.draw_orders(setup, &party.battle_random_numbers);
            let draw = BattleDraw {
                setup,
                numbers: &party.battle_random_numbers,
            };
            self.battle_script_prepare_all(host, tables, draw);
            request.setup |= k.show;
            if is_show(request) {
                self.set_waits_of_show();
            }
            flow_done()
        };
        chain.leave(at, k, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_defeat(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow {
        const START: u16 = 0;
        const FALLS: u16 = 1;
        const LOST: u16 = 2;
        const ROUNDS: u8 = 8;
        let (mut at, mut k) = chain.enter::<DefeatKeep>();
        let flow = 'flow: loop {
            match at {
                START => {
                    self.battle_end_party_states();
                    Self::tell_who_remains(request, false);
                    if let Some(result) = game.story.get_mut(story_byte::BATTLE_RESULT) {
                        *result = BATTLE_LOST;
                    }
                    self.battle_close_all_menus(host);
                    self.fighters.defeat_shown = true;
                    at = FALLS;
                }
                FALLS => {
                    while k.rounds < ROUNDS {
                        if host.battle_gfx_frame(self, game) == Flow::Waits {
                            break 'flow flow_wait();
                        }
                        k.rounds = k.rounds.wrapping_add(1);
                    }
                    self.fighters.defeat_shown = false;
                    at = LOST;
                }
                LOST => {
                    if host.battle_gfx_lost(self, request, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_victory(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow {
        const START: u16 = 0;
        const POSES: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                START => {
                    Self::tell_who_remains(request, false);
                    if let Some(result) = game.story.get_mut(story_byte::BATTLE_RESULT) {
                        *result = BATTLE_WON;
                    }
                    self.battle_end_party_states();
                    at = POSES;
                }
                POSES => {
                    if host.battle_gfx_won(self, request, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_flight(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow {
        const START: u16 = 0;
        const MESSAGE: u16 = 1;
        const PICTURES: u16 = 2;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                START => {
                    if let Some(result) = game.story.get_mut(story_byte::BATTLE_RESULT) {
                        *result = BATTLE_WON;
                    }
                    self.battle_fell_all_enemies();
                    at = MESSAGE;
                }
                MESSAGE => {
                    if host.battle_gfx_message(self, game, MESSAGE_FLED) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.battle_end_party_states();
                    self.battle_close_all_menus(host);
                    at = PICTURES;
                }
                PICTURES => {
                    if self.battle_show_message(TECHNIQUE_RUNS_AWAY, chain, host, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.battle_lift_the_fallen();
                    self.battle_keep_party_records(game);
                    self.battle_keep_items(game);
                    Self::tell_who_remains(request, false);
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    fn enemies_left(&self) -> bool {
        self.who_stands
            .iter()
            .take(FIGHTERS)
            .skip(FIRST_ENEMY)
            .any(|&who| who != WHO_NONE)
    }

    fn update_fighters(&mut self) {
        for fighter in 0..FIGHTERS {
            if is_member(fighter as u8) {
                self.battle_mark_near_death(fighter as u8);
            }
            self.battle_mark_states(fighter as u8);
        }
    }

    fn close_menus_only(&mut self, host: &mut dyn BattleHost) {
        for member in 0..MEMBERS {
            if self.who_takes_part[member] != WHO_NONE {
                self.battle_take_menu_from_member(member as u8, host);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn serve_timers(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const NEXT: u16 = 0;
        const SERVED: u16 = 1;
        let (mut at, mut k) = chain.enter::<ServeTimersKeep>();
        let flow = 'flow: {
            while usize::from(k.timer) < TIMERS {
                let timer = usize::from(k.timer);
                if at == NEXT && !self.clock_was_found(timer) {
                    k.timer = k.timer.wrapping_add(1);
                    continue;
                }
                at = SERVED;
                let result = match timer {
                    0 => self.battle_timer_stop(),
                    1 => self.battle_timer_poison(chain, host, game),
                    2 => self.battle_timer_slow(),
                    3 => self.battle_timer_haste(),
                    4 => self.battle_timer_nimble(),
                    5 => self.battle_timer_first_barrier(),
                    6 => self.battle_timer_lose_point(tables.enemy_loot, draw),
                    7 => self.battle_timer_gain_magic_points(chain, host, game),
                    8 => self.battle_timer_second_barrier(),
                    9 => self.battle_timer_turn(
                        chain, host, game, tables, draw, request, party,
                    ),
                    _ => flow_done(),
                };
                if result == Flow::Waits {
                    break 'flow flow_wait();
                }
                at = NEXT;
                k.timer = k.timer.wrapping_add(1);
            }
            flow_done()
        };
        chain.leave(at, k, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_rounds(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
        ending: &mut u8,
    ) -> Flow {
        const SHOWN: u16 = 0;
        const SETTLED: u16 = 1;
        const TIMERS_RUN: u16 = 2;
        const DEFEAT: u16 = 3;
        const VICTORY: u16 = 4;
        const FLIGHT: u16 = 5;
        let (mut at, mut k) = chain.enter::<RunRoundsKeep>();
        let flow = 'rounds: loop {
            match at {
                SHOWN => {
                    if host.battle_gfx_frame(self, game) == Flow::Waits {
                        break 'rounds flow_wait();
                    }
                    k.odd = !k.odd;
                    self.clear_results();
                    at = SETTLED;
                }
                SETTLED => {
                    if self.battle_update_who_stands(chain, host, game) == Flow::Waits {
                        break 'rounds flow_wait();
                    }
                    if self.party_all_down {
                        at = DEFEAT;
                        continue;
                    }
                    if !self.enemies_left() {
                        at = VICTORY;
                        continue;
                    }
                    self.update_fighters();
                    if self.fighters.battle_waits {
                        self.close_menus_only(host);
                    } else if !is_show(request) && self.fighters.escape_effort != 0 {
                        at = FLIGHT;
                        continue;
                    } else {
                        self.clocks_run();
                        for member in 0..MEMBERS {
                            let left = self.clocks[TIMER_TURN][member].left;
                            self.fighters.gauge_wait_shown[member] = left;
                        }
                        if k.odd {
                            self.clocks_find();
                            at = TIMERS_RUN;
                            continue;
                        }
                    }
                    if is_show(request) {
                        Self::tell_who_remains(request, true);
                        *ending = ENDING_NO_REWARDS;
                        break 'rounds flow_done();
                    }
                    at = SHOWN;
                }
                TIMERS_RUN => {
                    let numbers = &party.battle_random_numbers;
                    let draw = BattleDraw {
                        setup: request.setup,
                        numbers,
                    };
                    if self.serve_timers(
                        chain, host, game, request, party, tables, draw,
                    ) == Flow::Waits
                    {
                        break 'rounds flow_wait();
                    }
                    if is_show(request) {
                        Self::tell_who_remains(request, true);
                        *ending = ENDING_NO_REWARDS;
                        break 'rounds flow_done();
                    }
                    at = SHOWN;
                }
                DEFEAT => {
                    if self.show_defeat(chain, host, game, request) == Flow::Waits {
                        break 'rounds flow_wait();
                    }
                    *ending = ENDING_NO_REWARDS;
                    break 'rounds flow_done();
                }
                VICTORY => {
                    if self.show_victory(chain, host, game, request) == Flow::Waits {
                        break 'rounds flow_wait();
                    }
                    *ending = if is_show(request) {
                        ENDING_NO_REWARDS
                    } else {
                        ENDING_WON
                    };
                    break 'rounds flow_done();
                }
                FLIGHT => {
                    if self.show_flight(chain, host, game, request) == Flow::Waits {
                        break 'rounds flow_wait();
                    }
                    *ending = ENDING_NO_REWARDS;
                    break 'rounds flow_done();
                }
                _ => break 'rounds flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }

    #[allow(clippy::too_many_arguments)]
    fn give_rewards(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) -> Flow {
        const SHARE: u16 = 0;
        const TOLD: u16 = 1;
        const SPOILS_ITEMS: usize = crate::battle::battle_spoils::SPOILS_ITEMS;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: loop {
            match at {
                SHARE => {
                    if request.no_spoils {
                        self.spoils.experience = 0;
                        self.spoils.money = 0;
                        self.spoils.technique_points = 0;
                    } else {
                        self.battle_experience_to_money();
                        let money = self.spoils.money;
                        battle_add_money(game, money);
                        self.battle_share_rewards(game, party, tables);
                    }
                    at = TOLD;
                }
                TOLD => {
                    if self.battle_tell_spoils(chain, host, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.battle_lift_the_fallen();
                    self.battle_keep_party_records(game);
                    self.battle_keep_items(game);
                    for item in self.spoils.items.iter().take(SPOILS_ITEMS).copied() {
                        battle_add_item(game, item);
                    }
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    /// `BattleMain`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_main(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        request: &mut BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) -> Flow {
        const PREPARE: u16 = 0;
        const ROUNDS: u16 = 1;
        const REWARDS: u16 = 2;
        let (mut at, mut k) = chain.enter::<MainKeep>();
        let flow = 'main: loop {
            match at {
                PREPARE => {
                    if self.prepare_battle(chain, host, game, request, party, tables)
                        == Flow::Waits
                    {
                        break 'main flow_wait();
                    }
                    at = ROUNDS;
                }
                ROUNDS => {
                    let mut ending = k.ending;
                    if self.run_rounds(
                        chain,
                        host,
                        game,
                        request,
                        party,
                        tables,
                        &mut ending,
                    ) == Flow::Waits
                    {
                        break 'main flow_wait();
                    }
                    k.ending = ending;
                    self.restore_most_points();
                    at = REWARDS;
                }
                REWARDS => {
                    if k.ending == ENDING_WON {
                        if self.give_rewards(chain, host, game, request, party, tables)
                            == Flow::Waits
                        {
                            break 'main flow_wait();
                        }
                    } else {
                        self.battle_end_party_states();
                        self.battle_lift_the_fallen();
                        self.battle_keep_party_records(game);
                    }
                    self.draws_end(game);
                    self.battle_note_enemy_marks(game);
                    host.battle_gfx_leave(self, game, request);
                    break 'main flow_done();
                }
                _ => break 'main flow_done(),
            }
        };
        chain.leave(at, k, flow)
    }
}

const _: () = {
    let _ = (ENDING_NONE, FIGHTER_NONE);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::system::game::{BattleEnemyPlace, BattleRequest, Game};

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
    fn remains_and_show_waits_are_set() {
        let mut request = BattleRequest::default();
        request.enemies[0].stays = true;
        request.enemies[1].remains = true;
        BattleState::tell_who_remains(&mut request, false);
        assert!(request.enemies[0].remains);
        assert!(!request.enemies[1].remains);
        BattleState::tell_who_remains(&mut request, true);
        assert!(request.enemies[1].remains);

        let mut state = BattleState::default();
        state.set_waits_of_show();
        assert_eq!(state.clocks[TIMER_TURN][0].left, 1);
        assert_eq!(state.clocks[TIMER_TURN][FIRST_ENEMY].left, LONGEST_WAIT);
        state.who_stands[FIRST_ENEMY] = 7;
        assert!(state.enemies_left());
        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        assert!(!state.enemies_left());
        let mut host = Host;
        let mut chain = FlowChain::new();
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let mut state = BattleState::default();
        assert_eq!(
            state.show_victory(&mut chain, &mut host, &mut game, &mut request),
            Flow::Done
        );
        assert_eq!(game.story[story_byte::BATTLE_RESULT], BATTLE_WON);
        let _ = BattleEnemyPlace::default();
    }
}
