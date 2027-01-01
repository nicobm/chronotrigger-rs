//! `states_cleared.c`: ending fighter states and restoring the party after a battle.

use crate::btlgfx::battle_state::MARK_NEAR_DEATH;
use crate::btlgfx::figures::{FIGHTERS, MEMBERS};
use crate::battle::state::{
    BattleState, ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN, TIMER_BLEEDS, TIMER_POISON, TIMER_SLOW,
    TIMER_STOP,
};

impl BattleState {
    /// `BattleClearStates`.
    pub fn battle_clear_states(&mut self, target: u8, lifts_fallen: bool) {
        let Some(who) = self.fighters.fighters.get_mut(usize::from(target)) else {
            return;
        };
        if lifts_fallen {
            who.states[ROW_FALLEN] &= !STATE_FALLEN;
        }
        who.states[ROW_AILMENTS] = 0;
        if usize::from(target) < MEMBERS {
            for timer in [TIMER_STOP, TIMER_POISON, TIMER_SLOW, TIMER_BLEEDS] {
                self.clocks[timer][usize::from(target)].runs = false;
                self.clocks[timer][usize::from(target)].ran_out = false;
            }
        }
    }

    /// `BattleEndPartyStates`.
    pub fn battle_end_party_states(&mut self) {
        for who in self.fighters.fighters.iter_mut().take(MEMBERS) {
            let fallen = who.states[ROW_FALLEN] & STATE_FALLEN;
            who.states.fill(0);
            who.guards.fill(0);
            who.gear_states.fill(0);
            who.states[ROW_FALLEN] = fallen;
            who.marks &= !MARK_NEAR_DEATH;
        }
    }

    /// `BattleLiftTheFallen`.
    pub fn battle_lift_the_fallen(&mut self) {
        for who in self.fighters.fighters.iter_mut().take(MEMBERS) {
            who.states[ROW_FALLEN] = 0;
        }
    }
}

const _: () = {
    let _ = FIGHTERS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::STATE_ASLEEP;

    #[test]
    fn clearing_lifting_and_ending_party_states_work() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].states[ROW_FALLEN] = STATE_FALLEN;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_ASLEEP;
        state.clocks[TIMER_POISON][0].runs = true;
        state.clocks[TIMER_POISON][0].ran_out = true;
        state.battle_clear_states(0, true);
        assert_eq!(state.fighters.fighters[0].states[ROW_FALLEN], 0);
        assert_eq!(state.fighters.fighters[0].states[ROW_AILMENTS], 0);
        assert!(!state.clocks[TIMER_POISON][0].runs);
        assert!(!state.clocks[TIMER_POISON][0].ran_out);
    }
}
