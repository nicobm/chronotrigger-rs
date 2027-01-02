//! `enemy_conditions_target.c`: script conditions about one or more fighters.

use crate::battle::host::BattleHost;
use crate::battle::state::{
    BattleState, ROW_AILMENTS, STATE_STOPPED, fighter_field_value,
};
use crate::data::tables::items::ScriptCondition;

impl BattleState {
    fn so_for_one(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
        question: impl Fn(&Self, u8, &ScriptCondition) -> bool,
    ) -> bool {
        self.battle_target_by_number(condition.who, host, setup, numbers);
        for n in 0..usize::from(self.chosen_targets.count) {
            let fighter = self.chosen_targets.fighters[n];
            if question(self, fighter, condition) {
                return true;
            }
        }
        false
    }

    /// `BattleConditionAlways`.
    #[must_use]
    pub fn battle_condition_always(&self, _condition: &ScriptCondition) -> bool {
        true
    }

    fn has_half_life(&self, fighter: u8, _condition: &ScriptCondition) -> bool {
        let who = &self.fighters.fighters[usize::from(fighter)];
        who.states[ROW_AILMENTS] & STATE_STOPPED == 0 && who.hp <= who.hp_most / 2
    }

    /// `BattleConditionHalfLife`.
    pub fn battle_condition_half_life(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::has_half_life)
    }

    fn is_in_states(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        let Some(states) = fighter_field_value(
            &self.fighters.fighters[usize::from(fighter)],
            condition.field,
        ) else {
            return false;
        };
        u16::from(states) & condition.number == condition.number
    }

    /// `BattleConditionInState`.
    pub fn battle_condition_in_state(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::is_in_states)
    }

    fn is_of_kind(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        u16::from(self.who_stands[usize::from(fighter)]) == condition.number
    }

    /// `BattleConditionIsKind`.
    pub fn battle_condition_is_kind(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::is_of_kind)
    }

    fn has_points_at_most(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        self.fighters.fighters[usize::from(fighter)].hp <= condition.number
    }

    /// `BattleConditionPointsAtMost`.
    pub fn battle_condition_points_at_most(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::has_points_at_most)
    }

    fn figure_at_least(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        fighter_field_value(&self.fighters.fighters[usize::from(fighter)], condition.field)
            .is_some_and(|figure| u16::from(figure) >= condition.number)
    }

    /// `BattleConditionByteAtLeast`.
    pub fn battle_condition_byte_at_least(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::figure_at_least)
    }

    fn figure_at_most(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        fighter_field_value(&self.fighters.fighters[usize::from(fighter)], condition.field)
            .is_some_and(|figure| u16::from(figure) <= condition.number)
    }

    /// `BattleConditionByteAtMost`.
    pub fn battle_condition_byte_at_most(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::figure_at_most)
    }

    fn figure_is(&self, fighter: u8, condition: &ScriptCondition) -> bool {
        fighter_field_value(&self.fighters.fighters[usize::from(fighter)], condition.field)
            .is_some_and(|figure| u16::from(figure) == condition.number)
    }

    /// `BattleConditionByteIs`.
    pub fn battle_condition_byte_is(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.so_for_one(condition, host, setup, numbers, Self::figure_is)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::system::flow::Flow;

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
        fn battle_enter_points(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn target_conditions_read_states_kind_hp_and_figures() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.who_stands[3] = 9;
        state.fighters.fighters[3].hp = 5;
        state.fighters.fighters[3].hp_most = 10;
        state.fighters.fighters[3].states[ROW_AILMENTS] = 0x40;
        state.fighters.fighters[3].level = 7;
        let mut host = Host;
        let numbers = vec![0u8; 256];
        let mut condition = ScriptCondition {
            who: 2,
            ..ScriptCondition::default()
        };
        assert!(state.battle_condition_always(&condition));
        assert!(state.battle_condition_half_life(&condition, &mut host, 0, &numbers));
        condition.field = 1;
        condition.number = 0x40;
        assert!(state.battle_condition_in_state(&condition, &mut host, 0, &numbers));
        condition.number = 9;
        assert!(state.battle_condition_is_kind(&condition, &mut host, 0, &numbers));
        condition.number = 5;
        assert!(state.battle_condition_points_at_most(&condition, &mut host, 0, &numbers));
        condition.field = crate::battle::state::FIELD_LEVEL;
        condition.number = 7;
        assert!(state.battle_condition_byte_at_least(&condition, &mut host, 0, &numbers));
        assert!(state.battle_condition_byte_at_most(&condition, &mut host, 0, &numbers));
        assert!(state.battle_condition_byte_is(&condition, &mut host, 0, &numbers));
        condition.number = 8;
        assert!(!state.battle_condition_byte_is(&condition, &mut host, 0, &numbers));
    }
}
