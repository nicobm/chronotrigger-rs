//! `state_timers.c`: what happens when a clock runs out: states that wear off and points changed again and again.

use crate::btlgfx::battle_state::{
    ROW_AILMENTS, ROW_FALLEN, ROW_HELP, STATE_FALLEN, WHO_NONE,
};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::BattleDraw;
use crate::battle::state::{
    ACTION_TECHNIQUE, BattleState, CLOCK_ROUNDS, LONGEST_WAIT, POINTS_HP_LOSS, POINTS_MP_GAIN,
    ROW_BARRIERS, STATE_BARRIER, STATE_BLEEDS, STATE_GAINS_MP, STATE_HASTE, STATE_NIMBLE,
    STATE_POISONED, STATE_SHIELD, STATE_SLOW, STATE_STOPPED, TIMER_BARRIER, TIMER_BLEEDS,
    TIMER_GAINS_MP, TIMER_HASTE, TIMER_NIMBLE, TIMER_POISON, TIMER_SHIELD, TIMER_SLOW, TIMER_STOP,
    TIMER_TURN,
};
use crate::data::tables::items::EnemyLoot;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

const TECHNIQUE_COMES_BACK: u8 = 0x7A;
const TECHNIQUE_RUNS_AWAY: u8 = 0x79;
const TECHNIQUE_MISS_ONE: u8 = 0x7B;
const TECHNIQUE_MISS_TWO: u8 = 0x7C;
const TECHNIQUE_MISS_THREE: u8 = 0x7D;
const TECHNIQUE_NUMBERS_ONLY: u8 = 0x7F;

fn last_round(rounds: &mut u8) -> bool {
    *rounds = rounds.wrapping_sub(1);
    if *rounds != 0 {
        return false;
    }
    *rounds = CLOCK_ROUNDS;
    true
}

impl BattleState {
    fn wear_off(&mut self, timer: usize, row: usize, bits: u8) -> Flow {
        let fighter = self.clock_fighter(timer);
        self.clock_start(timer, fighter);
        self.clock_is_served(timer);
        let index = usize::from(fighter);
        let last = if let Some(clock) = self.clocks.get_mut(timer).and_then(|row| row.get_mut(index)) {
            last_round(&mut clock.rounds)
        } else {
            false
        };
        if last {
            if let Some(who) = self.fighters.fighters.get_mut(index)
                && let Some(states) = who.states.get_mut(row)
            {
                *states &= !bits;
            }
            if let Some(clock) = self.clocks.get_mut(timer).and_then(|row| row.get_mut(index)) {
                clock.runs = false;
            }
        }
        flow_done()
    }

    /// `BattleTimerStop`.
    pub fn battle_timer_stop(&mut self) -> Flow {
        self.wear_off(TIMER_STOP, ROW_AILMENTS, STATE_STOPPED)
    }

    /// `BattleTimerSlow`.
    pub fn battle_timer_slow(&mut self) -> Flow {
        self.wear_off(TIMER_SLOW, ROW_AILMENTS, 0)
    }

    /// `BattleTimerHaste`.
    pub fn battle_timer_haste(&mut self) -> Flow {
        self.wear_off(TIMER_HASTE, ROW_HELP, STATE_HASTE)
    }

    /// `BattleTimerNimble`.
    pub fn battle_timer_nimble(&mut self) -> Flow {
        self.wear_off(TIMER_NIMBLE, ROW_HELP, STATE_NIMBLE)
    }

    /// `BattleTimerFirstBarrier`.
    pub fn battle_timer_first_barrier(&mut self) -> Flow {
        self.wear_off(TIMER_SHIELD, ROW_BARRIERS, STATE_SHIELD)
    }

    /// `BattleTimerSecondBarrier`.
    pub fn battle_timer_second_barrier(&mut self) -> Flow {
        self.wear_off(TIMER_BARRIER, ROW_BARRIERS, STATE_BARRIER)
    }

    fn show_change(&mut self, chain: &mut FlowChain, host: &mut dyn BattleHost, game: &crate::system::game::Game) -> Flow {
        if self.battle_show_message(TECHNIQUE_NUMBERS_ONLY, chain, host, game) == Flow::Waits {
            return flow_wait();
        }
        self.clear_shown_results();
        flow_done()
    }

    /// `BattleTimerPoison`.
    pub fn battle_timer_poison(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const LOSES: u16 = 0;
        const SHOWN: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        if at == LOSES {
            let fighter = self.clock_fighter(TIMER_POISON);
            let index = usize::from(fighter);
            let Some(who) = self.fighters.fighters.get(index).copied() else {
                return chain.leave(at, keep, flow_done());
            };
            let clock = self.clocks[TIMER_POISON][index];
            let length = u16::from(clock.length) + u16::from(who.now.stamina);
            self.clock_is_served(TIMER_POISON);
            if who.states[ROW_FALLEN] & STATE_FALLEN != 0
                || who.states[ROW_AILMENTS] & STATE_POISONED == 0
            {
                self.clocks[TIMER_POISON][index].ran_out = false;
                return chain.leave(at, keep, flow_done());
            }
            self.clock_start(TIMER_POISON, fighter);
            self.clocks[TIMER_POISON][index].left =
                if length < u16::from(LONGEST_WAIT) { length as u8 } else { LONGEST_WAIT };
            let loss = u32::from(who.hp_most) / (8 + u32::from(who.now.stamina) / 2);
            self.battle_show_points(0, fighter, loss, POINTS_HP_LOSS);
            self.battle_enter_result(0, fighter, loss as i32, false);
            at = SHOWN;
        }
        let flow = if self.show_change(chain, host, game) == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        };
        chain.leave(at, keep, flow)
    }

    fn start_by_speed(&mut self, timer: usize, fighter: u8, help: u8) {
        let index = usize::from(fighter);
        self.clock_start(timer, fighter);
        if help & STATE_HASTE != 0 {
            let length = self.clocks[timer][index].length;
            self.clocks[timer][index].left = length / 2;
        }
        if self
            .fighters
            .fighters
            .get(index)
            .is_some_and(|who| who.states[ROW_AILMENTS] & STATE_SLOW != 0)
        {
            let length = self.clocks[timer][index].length;
            self.clocks[timer][index].left = length.wrapping_mul(2);
        }
    }

    /// `BattleTimerLosePoint`.
    pub fn battle_timer_lose_point(
        &mut self,
        enemy_loot: &[EnemyLoot],
        draw: BattleDraw<'_>,
    ) -> Flow {
        let fighter = self.clock_fighter(TIMER_BLEEDS);
        let index = usize::from(fighter);
        let help = self
            .fighters
            .fighters
            .get(index)
            .map_or(0, |who| who.states_of(ROW_HELP));
        self.start_by_speed(TIMER_BLEEDS, fighter, help);
        self.clock_is_served(TIMER_BLEEDS);
        if self
            .fighters
            .fighters
            .get(index)
            .is_some_and(|who| who.states[ROW_AILMENTS] & STATE_BLEEDS != 0)
        {
            self.battle_enter_result(0, fighter, 1, false);
            self.battle_enter_points(enemy_loot, draw);
        }
        flow_done()
    }

    /// `BattleTimerGainMagicPoints`.
    pub fn battle_timer_gain_magic_points(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const GAINS: u16 = 0;
        const SHOWN: u16 = 1;
        const GAIN: u32 = 5;
        let (mut at, keep) = chain.enter::<()>();
        if at == GAINS {
            let fighter = self.clock_fighter(TIMER_GAINS_MP);
            let index = usize::from(fighter);
            let Some(who) = self.fighters.fighters.get(index).copied() else {
                return chain.leave(at, keep, flow_done());
            };
            self.start_by_speed(TIMER_GAINS_MP, fighter, who.gear_states[0]);
            self.clock_is_served(TIMER_GAINS_MP);
            let last = last_round(&mut self.clocks[TIMER_GAINS_MP][index].rounds);
            if !last
                || who.states[ROW_FALLEN] & STATE_FALLEN != 0
                || who.states_of(ROW_BARRIERS) & STATE_GAINS_MP == 0
            {
                return chain.leave(at, keep, flow_done());
            }
            self.battle_show_points(0, fighter, GAIN, POINTS_MP_GAIN);
            self.battle_enter_result(0, fighter, -(GAIN as i32), true);
            at = SHOWN;
        }
        let flow = if self.show_change(chain, host, game) == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        };
        chain.leave(at, keep, flow)
    }

    /// `BattleShowMessage`.
    pub fn battle_show_message(
        &mut self,
        technique: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const ORDERS: u16 = 0;
        const SHOWS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        if at == ORDERS {
            self.battle_action = crate::btlgfx::action_actors::BattleAction {
                kind: ACTION_TECHNIQUE,
                number: technique,
                partners: [crate::btlgfx::figures::FIGHTER_NONE; 2],
                ..crate::btlgfx::action_actors::BattleAction::default()
            };
            at = SHOWS;
        }
        let flow = if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
            flow_wait()
        } else {
            flow_done()
        };
        chain.leave(at, keep, flow)
    }
}

const _: () = {
    let _ = (
        WHO_NONE,
        TIMER_TURN,
        TECHNIQUE_COMES_BACK,
        TECHNIQUE_RUNS_AWAY,
        TECHNIQUE_MISS_ONE,
        TECHNIQUE_MISS_TWO,
        TECHNIQUE_MISS_THREE,
    );
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::EnemyLoot;

    struct Host {
        waits: bool,
        acted: usize,
    }

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            self.acted += 1;
            if self.waits {
                self.waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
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
    fn timers_wear_off_and_poison_waits_for_its_picture() {
        let mut state = BattleState::default();
        state.fighter_order_drawn[0] = 0;
        state.fighters_counted = 1;
        state.timer_places[TIMER_STOP] = 1;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_STOPPED;
        state.clocks[TIMER_STOP][0].rounds = 2;
        state.clocks[TIMER_STOP][0].length = 10;
        assert_eq!(state.battle_timer_stop(), Flow::Done);
        assert_ne!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_STOPPED, 0);
        assert_eq!(state.clocks[TIMER_STOP][0].rounds, 1);
        state.battle_timer_stop();
        assert_eq!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_STOPPED, 0);
        assert_eq!(state.clocks[TIMER_STOP][0].rounds, CLOCK_ROUNDS);

        state.fighters.fighters[0].hp_most = 80;
        state.fighters.fighters[0].hp = 80;
        state.fighters.fighters[0].now.stamina = 8;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_POISONED;
        state.clock_is_served(TIMER_STOP);
        state.timer_places[TIMER_POISON] = 1;
        state.clocks[TIMER_POISON][0].length = 60;
        state.clocks[TIMER_POISON][0].rounds = CLOCK_ROUNDS;
        let mut host = Host { waits: true, acted: 0 };
        let mut chain = FlowChain::new();
        assert_eq!(state.battle_timer_poison(&mut chain, &mut host, &crate::system::game::Game::default()), Flow::Waits);
        assert_eq!(state.point_changes[0][0].loss, 80 / (8 + 8 / 2));
        assert_eq!(state.battle_timer_poison(&mut chain, &mut host, &crate::system::game::Game::default()), Flow::Done);
        assert_eq!(state.point_changes[0][0].loss, 0);
        assert!(host.acted >= 2);
        let loot = vec![EnemyLoot::default(); 256];
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        assert_eq!(state.battle_timer_lose_point(&loot, draw), Flow::Done);
        let _ = state.battle_timer_gain_magic_points(&mut chain, &mut host, &crate::system::game::Game::default());
        let _ = state.battle_timer_slow();
        let _ = state.battle_timer_haste();
        let _ = state.battle_timer_nimble();
        let _ = state.battle_timer_first_barrier();
        let _ = state.battle_timer_second_barrier();
    }

    #[test]
    fn magic_point_gain_haste_comes_only_from_gear_as_original() {
        let mut state = BattleState::default();
        state.fighter_order_drawn[0] = 0;
        state.fighters_counted = 1;
        state.timer_places[TIMER_GAINS_MP] = 1;
        state.clocks[TIMER_GAINS_MP][0].length = 100;
        state.clocks[TIMER_GAINS_MP][0].rounds = 2;
        state.fighters.fighters[0].states[ROW_HELP] = STATE_HASTE;
        let mut host = Host { waits: false, acted: 0 };
        let mut chain = FlowChain::new();
        let game = crate::system::game::Game::default();
        let _ = state.battle_timer_gain_magic_points(&mut chain, &mut host, &game);
        assert_eq!(state.clocks[TIMER_GAINS_MP][0].left, 100);
        state.clock_is_served(TIMER_GAINS_MP);
        state.fighters.fighters[0].gear_states[0] = STATE_HASTE;
        let _ = state.battle_timer_gain_magic_points(&mut chain, &mut host, &game);
        assert_eq!(state.clocks[TIMER_GAINS_MP][0].left, 50);
    }
}
