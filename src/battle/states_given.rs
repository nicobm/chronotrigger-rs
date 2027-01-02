//! `states_given.c`: giving battle states and starting their clocks.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, ROW_HELP};
use crate::btlgfx::figures::{FIRST_ENEMY, MEMBERS};
use crate::battle::state::{
    Attack, BattleState, GUARD_ROWS, LONGEST_WAIT, ROW_BARRIERS, STATE_BLEEDS, STATE_HASTE,
    STATE_NIMBLE, STATE_POISONED, STATE_SHIELD, STATE_SLOW, STATE_STOPPED, TIMER_BLEEDS,
    TIMER_HASTE, TIMER_NIMBLE, TIMER_POISON, TIMER_SHIELD, TIMER_SLOW, TIMER_STOP,
};
use crate::data::tables::items::STATE_ROW_NONE;

const ROW_COMES_BACK: usize = 5;

impl BattleState {
    fn start_state_clock(&mut self, target: u8, row: u8, bits: u8) {
        let states = [
            (ROW_AILMENTS as u8, STATE_STOPPED, TIMER_STOP),
            (ROW_AILMENTS as u8, STATE_POISONED, TIMER_POISON),
            (ROW_AILMENTS as u8, STATE_SLOW, TIMER_SLOW),
            (ROW_AILMENTS as u8, STATE_BLEEDS, TIMER_BLEEDS),
            (ROW_HELP as u8, STATE_HASTE, TIMER_HASTE),
            (ROW_HELP as u8, STATE_NIMBLE, TIMER_NIMBLE),
            (ROW_BARRIERS as u8, STATE_SHIELD, TIMER_SHIELD),
            (ROW_BARRIERS as u8, 0x20, crate::battle::state::TIMER_GAINS_MP),
        ];
        for (of_row, state, timer) in states {
            if of_row == row && state & bits != 0 {
                self.clock_start(timer, target);
                if timer == TIMER_POISON {
                    let length = u16::from(self.clocks[timer][usize::from(target)].length)
                        + u16::from(self.fighters.fighters[usize::from(target)].now.stamina);
                    self.clocks[timer][usize::from(target)].left =
                        if length < u16::from(LONGEST_WAIT) { length as u8 } else { LONGEST_WAIT };
                }
                return;
            }
        }
    }

    /// `BattleGiveState`.
    pub fn battle_give_state(&mut self, target: u8, row: u8, bits: u8) {
        let Some(who) = self.fighters.fighters.get_mut(usize::from(target)) else {
            return;
        };
        if row == STATE_ROW_NONE {
            return;
        }
        if usize::from(row) == ROW_COMES_BACK {
            who.guards[ROW_FALLEN] |= bits;
            return;
        }
        if usize::from(row) < GUARD_ROWS && who.guards[usize::from(row)] & bits != 0 {
            return;
        }
        if let Some(slot) = who.states.get_mut(usize::from(row)) {
            *slot |= bits;
        } else {
            return;
        }
        self.start_state_clock(target, row, bits);
        // Original bug: any state in the first three rows ended haste on a slow
        // target, and ended slowness on anyone else, whether or not the new
        // state was haste or slowness.
        if usize::from(row) <= 2
            && let Some(who) = self.fighters.fighters.get_mut(usize::from(target))
        {
            if who.states[ROW_AILMENTS] & STATE_SLOW != 0
                && who.gear_states[0] & STATE_HASTE == 0
            {
                who.states[ROW_HELP] &= !STATE_HASTE;
            } else {
                who.states[ROW_AILMENTS] &= !STATE_SLOW;
            }
        }
        if row == ROW_HELP as u8 && bits & STATE_HASTE != 0 {
            self.fighters.fighters[usize::from(target)].states[ROW_AILMENTS] &= !STATE_SLOW;
        }
    }

    /// `BattleWeaponState`.
    pub fn battle_weapon_state(&mut self, attack: &Attack, setup: u8, numbers: &[u8]) {
        if attack.step.state_row != STATE_ROW_NONE {
            let chance = self.battle_random_between(100, 0, setup, numbers);
            if chance <= attack.step.chance {
                self.battle_give_state(attack.target, attack.step.state_row, attack.step.state_bits);
            }
        }
    }
}

const _: () = {
    let _ = (FIRST_ENEMY, MEMBERS);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;

    #[test]
    fn states_give_clocks_guards_and_haste_slow_rules() {
        let mut state = BattleState::default();
        state.set_clock_lengths();
        state.fighters.fighters[0].guards[ROW_AILMENTS] = STATE_POISONED;
        state.battle_give_state(0, ROW_AILMENTS as u8, STATE_POISONED);
        assert_eq!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_POISONED, 0);
        state.battle_give_state(0, ROW_AILMENTS as u8, STATE_SLOW);
        assert_ne!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_SLOW, 0);
        assert!(state.clocks[TIMER_SLOW][0].runs);
        state.battle_give_state(0, ROW_HELP as u8, STATE_HASTE);
        assert_eq!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_SLOW, 0);
        state.battle_give_state(0, ROW_COMES_BACK as u8, STATE_HASTE);
        assert_ne!(state.fighters.fighters[0].guards[ROW_FALLEN] & STATE_HASTE, 0);
    }

    #[test]
    fn any_new_ailment_ends_slow_or_hastes_slow_rule_as_original() {
        let mut state = BattleState::default();
        state.set_clock_lengths();
        state.fighters.fighters[0].states[ROW_HELP] = STATE_HASTE;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_SLOW;
        state.battle_give_state(0, ROW_AILMENTS as u8, crate::battle::state::STATE_ASLEEP);
        assert_eq!(state.fighters.fighters[0].states[ROW_HELP] & STATE_HASTE, 0);

        state.fighters.fighters[1].states[ROW_HELP] = STATE_HASTE;
        state.fighters.fighters[1].states[ROW_AILMENTS] = 0;
        state.battle_give_state(1, ROW_AILMENTS as u8, crate::battle::state::STATE_ASLEEP);
        assert_eq!(state.fighters.fighters[1].states[ROW_HELP] & STATE_HASTE, STATE_HASTE);

        // with lasting gear haste the slow is removed instead
        state.fighters.fighters[2].states[ROW_HELP] = 0;
        state.fighters.fighters[2].states[ROW_AILMENTS] = STATE_SLOW;
        state.fighters.fighters[2].gear_states[0] = STATE_HASTE;
        state.battle_give_state(2, ROW_AILMENTS as u8, crate::battle::state::STATE_ASLEEP);
        assert_eq!(state.fighters.fighters[2].states[ROW_AILMENTS] & STATE_SLOW, 0);
    }
}
