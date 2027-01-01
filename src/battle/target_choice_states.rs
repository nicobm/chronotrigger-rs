//! `target_choice_states.c`: the sleeping-member target choice.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, STATE_ASLEEP, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::battle::state::BattleState;

impl BattleState {
    /// `BattleTargetMemberAsleep`.
    pub fn battle_target_member_asleep(&mut self) {
        for member in 0..MEMBERS {
            let states = self.fighters.fighters[member].states;
            if self.who_stands[member] != WHO_NONE
                && states[ROW_AILMENTS] & STATE_ASLEEP != 0
                && states[ROW_FALLEN] & STATE_FALLEN == 0
            {
                self.add_target(member as u8);
            }
        }
        if self.chosen_targets.count >= 2 {
            let drawn = self.first_drawn_target();
            let target = if drawn != FIGHTER_NONE {
                drawn
            } else {
                self.chosen_targets.fighters[0]
            };
            self.aim_at(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, ROW_AILMENTS};

    #[test]
    fn sleeping_members_are_chosen_by_drawn_order() {
        let mut state = BattleState::default();
        state.who_stands[0] = 1;
        state.who_stands[1] = 2;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_ASLEEP;
        state.fighters.fighters[1].states[ROW_AILMENTS] = STATE_ASLEEP;
        state.enemy_order_drawn[0] = 1;
        state.battle_target_member_asleep();
        assert_eq!(state.chosen_targets.count, 1);
        assert_eq!(state.chosen_targets.fighters[0], 1);
        state.who_stands[1] = WHO_NONE;
        state.enemy_order_drawn[0] = FIGHTER_NONE;
        state.battle_target_clear_lists();
        state.battle_target_member_asleep();
        assert_eq!(state.chosen_targets.fighters[0], 0);
    }
}
