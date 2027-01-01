//! `hit_chance.c`: whether an attack reaches its target.

use crate::btlgfx::battle_state::{ROW_AILMENTS, STATE_ASLEEP};
use crate::battle::state::{
    Attack, BattleState, KIND_HARD_TO_FELL, ROW_HELP, STATE_BLIND, STATE_CONFUSED, STATE_NIMBLE,
    STATE_POISONED, STATE_SLOW, STATE_STOPPED, fighter_field_value, is_enemy,
};

fn twentieths(figure: u32, times: u32) -> u32 {
    figure * times / 20 + 1
}

impl BattleState {
    /// `BattleEnemyShrugsOff`.
    #[must_use]
    pub fn battle_enemy_shrugs_off(&self, attack: &Attack) -> bool {
        is_enemy(attack.target)
            && !attack.step.strikes_every_kind
            && (self.fighters.fighters[usize::from(attack.target)].kind_bits
                & attack.step.spared_kinds)
                != 0
    }

    fn accuracy_of(&self, attack: &Attack) -> u32 {
        let actor = &self.fighters.fighters[usize::from(attack.actor)];
        let ailments = actor.states[ROW_AILMENTS];
        let accuracy = u32::from(
            fighter_field_value(actor, attack.step.accuracy_field).unwrap_or(0),
        );
        if ailments & (STATE_CONFUSED | STATE_BLIND) != 0 {
            return twentieths(accuracy, 5);
        }
        if ailments & STATE_POISONED != 0 {
            return twentieths(accuracy, 15);
        }
        accuracy
    }

    fn evasion_of(&self, attack: &Attack) -> u32 {
        const MOST: u32 = 255;
        let target = &self.fighters.fighters[usize::from(attack.target)];
        let ailments = target.states[ROW_AILMENTS];
        let mut evasion = u32::from(
            fighter_field_value(target, attack.step.evasion_field).unwrap_or(0),
        );
        if target.states_of(ROW_HELP) & STATE_NIMBLE != 0 {
            evasion = evasion * 5 / 2;
            return evasion.min(MOST);
        }
        if ailments & (STATE_ASLEEP | STATE_STOPPED) != 0 {
            return twentieths(evasion, 4);
        }
        if ailments & (STATE_CONFUSED | STATE_BLIND) != 0 {
            return twentieths(evasion, 10);
        }
        if ailments & STATE_SLOW != 0 {
            evasion = twentieths(evasion, 15);
        }
        if ailments & STATE_POISONED != 0 {
            evasion = twentieths(evasion, 10);
        }
        evasion
    }

    /// `BattleHitRoll`.
    pub fn battle_hit_roll(&mut self, attack: &Attack, setup: u8, numbers: &[u8]) -> bool {
        let accuracy = self.accuracy_of(attack);
        let evasion = self.evasion_of(attack);
        let chance = if accuracy >= evasion {
            99
        } else {
            accuracy * 100 / evasion
        };
        chance >= u32::from(self.battle_random_between(100, 0, setup, numbers))
    }
}

const _: () = {
    let _ = (KIND_HARD_TO_FELL, ROW_AILMENTS);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::AttackStep;

    #[test]
    fn hit_roll_and_enemy_kind_sparing_follow_states_and_tables() {
        let mut state = BattleState::default();
        let mut attack = Attack {
            actor: 0,
            target: 3,
            step: AttackStep {
                accuracy_field: crate::battle::state::FIELD_ACCURACY,
                evasion_field: crate::battle::state::FIELD_EVASION,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        state.fighters.fighters[0].now.accuracy = 20;
        state.fighters.fighters[3].now.evasion = 10;
        let numbers = vec![99u8; 256];
        assert!(state.battle_hit_roll(&attack, 0, &numbers));
        state.fighters.fighters[0].now.accuracy = 0;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_POISONED;
        state.fighters.fighters[3].kind_bits = KIND_HARD_TO_FELL;
        attack.step.spared_kinds = KIND_HARD_TO_FELL;
        assert!(state.battle_enemy_shrugs_off(&attack));
        attack.step.strikes_every_kind = true;
        assert!(!state.battle_enemy_shrugs_off(&attack));
    }
}
