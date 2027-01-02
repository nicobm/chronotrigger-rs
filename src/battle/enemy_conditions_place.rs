//! `enemy_conditions_place.c`: script conditions about where fighters stand.

use crate::btlgfx::fighter_questions::{PlaceAsked, PlaceQuestion};
use crate::btlgfx::figures::{FIGHTER_NONE, FIRST_ENEMY};
use crate::battle::host::BattleHost;
use crate::battle::state::BattleState;
use crate::data::tables::items::ScriptCondition;

impl BattleState {
    fn ask_question(&mut self, question: PlaceQuestion, other: u8, host: &mut dyn BattleHost) -> bool {
        self.place_asked = PlaceAsked {
            question,
            asker: FIRST_ENEMY as u8 + self.script_enemy,
            other,
            answer: false,
            found: FIGHTER_NONE,
        };
        host.battle_gfx_ask_places(self);
        self.place_asked.answer
    }

    fn ask_about_first(
        &mut self,
        condition: &ScriptCondition,
        further: PlaceQuestion,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.battle_target_by_number(condition.who, host, setup, numbers);
        if self.chosen_targets.count == 0 {
            return false;
        }
        let other = self.chosen_targets.fighters[0];
        self.ask_question(further, other, host) == condition.otherwise
    }

    /// `BattleConditionWithin32`.
    pub fn battle_condition_within_32(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.ask_about_first(condition, PlaceQuestion::FurtherThan32, host, setup, numbers)
    }

    /// `BattleConditionWithin48`.
    pub fn battle_condition_within_48(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        self.ask_about_first(condition, PlaceQuestion::FurtherThan48, host, setup, numbers)
    }

    /// `BattleConditionOwnPlace`.
    pub fn battle_condition_own_place(
        &mut self,
        _condition: &ScriptCondition,
        host: &mut dyn BattleHost,
    ) -> bool {
        let own = FIRST_ENEMY as u8 + self.script_enemy;
        !self.ask_question(PlaceQuestion::LeftPart, own, host)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::fighter_questions::PlaceQuestion;
    use crate::system::flow::Flow;

    struct Host;

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, state: &mut BattleState) {
            state.place_asked.answer = match state.place_asked.question {
                PlaceQuestion::FurtherThan32 => false,
                PlaceQuestion::FurtherThan48 => true,
                PlaceQuestion::LeftPart => true,
                _ => false,
            };
        }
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
    fn place_conditions_ask_display_questions() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        let mut host = Host;
        let numbers = vec![0u8; 256];
        let mut condition = ScriptCondition {
            who: 2,
            otherwise: false,
            ..ScriptCondition::default()
        };
        assert!(state.battle_condition_within_32(&condition, &mut host, 0, &numbers));
        assert!(!state.battle_condition_within_48(&condition, &mut host, 0, &numbers));
        assert!(!state.battle_condition_own_place(&condition, &mut host));
        condition.otherwise = true;
        assert!(!state.battle_condition_within_32(&condition, &mut host, 0, &numbers));
        assert!(state.battle_condition_within_48(&condition, &mut host, 0, &numbers));
    }
}
