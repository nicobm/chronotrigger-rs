//! `fighter_state_marks.c`: marking states and near-death clocks for battle fighters.

use crate::btlgfx::battle_state::{MARK_NEAR_DEATH, ROW_AILMENTS, ROW_FALLEN, STATE_ASLEEP, STATE_FALLEN};
use crate::btlgfx::figures::{FIGHTERS, FIRST_ENEMY, MEMBERS};
use crate::battle::state::{
    BattleState, MOVE_NONE, MOVE_STANDS, PART_NONE, ROW_BARRIERS, ROW_HELP, STATE_BARRIER,
    STATE_BLEEDS, STATE_CONFUSED, STATE_GAINS_MP, STATE_HASTE, STATE_LOCKED, STATE_NIMBLE,
    STATE_POISONED, STATE_SHIELD, STATE_SLOW, STATE_STOPPED, TIMER_BARRIER, TIMER_BLEEDS,
    TIMER_GAINS_MP, TIMER_HASTE, TIMER_NIMBLE, TIMER_POISON, TIMER_SHIELD, TIMER_SLOW,
    TIMER_STOP, TIMER_TURN,
};

impl BattleState {
    /// `BattleMarkNearDeath`.
    pub fn battle_mark_near_death(&mut self, fighter: u8) {
        let Some(who) = self.fighters.fighters.get_mut(usize::from(fighter)) else {
            return;
        };
        if who.hp <= who.hp_most / 8 {
            who.marks |= MARK_NEAR_DEATH;
        } else {
            who.marks &= !MARK_NEAR_DEATH;
        }
    }

    fn mark_clocks(&mut self, fighter: u8) {
        const OF_STATES: [(usize, usize, u8); 9] = [
            (TIMER_STOP, ROW_AILMENTS, STATE_STOPPED),
            (TIMER_POISON, ROW_AILMENTS, STATE_POISONED),
            (TIMER_SLOW, ROW_AILMENTS, STATE_SLOW),
            (TIMER_HASTE, ROW_HELP, STATE_HASTE),
            (TIMER_NIMBLE, ROW_HELP, STATE_NIMBLE),
            (TIMER_SHIELD, ROW_BARRIERS, STATE_SHIELD),
            (TIMER_BLEEDS, ROW_AILMENTS, STATE_BLEEDS),
            (TIMER_GAINS_MP, ROW_BARRIERS, STATE_GAINS_MP),
            (TIMER_BARRIER, ROW_BARRIERS, STATE_BARRIER),
        ];
        let Some(who) = self.fighters.fighters.get(usize::from(fighter)).copied() else {
            return;
        };
        if who.states[ROW_AILMENTS] & STATE_ASLEEP != 0 {
            self.clocks[TIMER_TURN][usize::from(fighter)].runs = false;
            self.clocks[TIMER_TURN][usize::from(fighter)].ran_out = false;
            if usize::from(fighter) >= FIRST_ENEMY {
                self.fighters.fighter_wanted_moves[usize::from(fighter)] = MOVE_NONE;
            }
        }
        for (timer, row, state) in OF_STATES {
            self.clocks[timer][usize::from(fighter)].runs = who.states_of(row) & state != 0;
        }
    }

    /// `BattleMarkStates`.
    pub fn battle_mark_states(&mut self, fighter: u8) {
        let Some(who) = self.fighters.fighters.get(usize::from(fighter)).copied() else {
            return;
        };
        let down = who.states[ROW_FALLEN] & STATE_FALLEN != 0;
        let confused = who.states[ROW_AILMENTS] & STATE_CONFUSED != 0;
        if !down {
            self.mark_clocks(fighter);
        }
        if usize::from(fighter) < MEMBERS {
            self.fighters.member_techs_locked[usize::from(fighter)] =
                !down && who.states[ROW_AILMENTS] & STATE_LOCKED != 0;
            return;
        }
        if confused != self.confusion_seen[usize::from(fighter)] {
            self.confusion_seen[usize::from(fighter)] = confused;
            let enemy = usize::from(fighter - FIRST_ENEMY as u8);
            if let Some(turn) = self.enemy_turns.get_mut(enemy) {
                turn.part_begun = PART_NONE;
            }
        }
        if who.states[ROW_AILMENTS] & STATE_STOPPED != 0 {
            self.fighters.fighter_wanted_moves[usize::from(fighter)] = MOVE_STANDS;
        }
    }
}

const _: () = {
    let _ = FIGHTERS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, STATE_CONFUSED};

    #[test]
    fn near_death_mark_and_state_clocks_work() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].hp = 1;
        state.fighters.fighters[0].hp_most = 8;
        state.battle_mark_near_death(0);
        assert_ne!(state.fighters.fighters[0].marks & MARK_NEAR_DEATH, 0);
        state.fighters.fighters[0].hp = 8;
        state.battle_mark_near_death(0);
        assert_eq!(state.fighters.fighters[0].marks & MARK_NEAR_DEATH, 0);

        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_ASLEEP | STATE_CONFUSED;
        state.battle_mark_states(0);
        assert!(!state.clocks[TIMER_TURN][0].runs);
    }
}
