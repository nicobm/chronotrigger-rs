//! `enemy_conditions_battle.c`: script conditions about the whole battle.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTERS, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::state::BattleState;
use crate::data::tables::items::ScriptCondition;

impl BattleState {
    fn enemy_present(&self, condition: &ScriptCondition) -> bool {
        let mut found = false;
        for &who in self.who_stands.iter().take(FIGHTERS).skip(FIRST_ENEMY) {
            found |= u16::from(who) == condition.number;
        }
        found != condition.otherwise
    }

    fn standing(&self, first: usize, end: usize) -> u16 {
        let mut count = 0u16;
        for &who in self.who_stands.iter().take(end).skip(first) {
            count += u16::from(who != WHO_NONE);
        }
        count
    }

    fn few_enemies(&self, condition: &ScriptCondition) -> bool {
        self.standing(FIRST_ENEMY, FIGHTERS) <= condition.number
    }

    fn few_members(&self, condition: &ScriptCondition) -> bool {
        self.standing(0, MEMBERS) <= condition.number
    }

    fn counter_reached(&self, condition: &ScriptCondition) -> bool {
        u16::from(self.enemy_turns[usize::from(self.script_enemy)].counter) >= condition.number
    }

    fn by_chance(&mut self, condition: &ScriptCondition, setup: u8, numbers: &[u8]) -> bool {
        u16::from(self.battle_random_between(100, 0, setup, numbers)) < condition.number
    }

    fn only_kind_left(&self, condition: &ScriptCondition) -> bool {
        if condition.special {
            return false;
        }
        for &who in self.who_stands.iter().take(FIGHTERS).skip(FIRST_ENEMY) {
            if who != WHO_NONE && u16::from(who) != condition.number {
                return false;
            }
        }
        true
    }

    fn struck_down(&self, _condition: &ScriptCondition) -> bool {
        self.fighters.enemy_falls[usize::from(self.script_enemy)]
    }

    /// `BattleScriptCondition`: runs one of the script condition routines.
    pub fn battle_script_condition(
        &mut self,
        condition: &ScriptCondition,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        match condition.kind {
            0 => self.battle_condition_always(condition),
            1 => self.battle_condition_half_life(condition, host, setup, numbers),
            2 => self.battle_condition_in_state(condition, host, setup, numbers),
            3 => self.battle_condition_is_kind(condition, host, setup, numbers),
            4 => self.enemy_present(condition),
            5 => self.few_enemies(condition),
            6 => self.counter_reached(condition),
            7 => self.battle_condition_points_at_most(condition, host, setup, numbers),
            8 => self.battle_condition_byte_at_least(condition, host, setup, numbers),
            9 => self.battle_condition_byte_at_most(condition, host, setup, numbers),
            10 => self.battle_condition_byte_is(condition, host, setup, numbers),
            11 => self.battle_condition_within_32(condition, host, setup, numbers),
            12 => self.battle_condition_within_48(condition, host, setup, numbers),
            13 => self.battle_condition_own_place(condition, host),
            14 => self.battle_condition_hit_by_technique(condition),
            15 => self.battle_condition_hit_by_number(condition),
            16 => self.battle_condition_hit_by_sort(condition),
            17 => self.battle_condition_hit_by_element(condition),
            18 => self.by_chance(condition, setup, numbers),
            19 => self.only_kind_left(condition),
            20 => self.few_members(condition),
            21 => self.struck_down(condition),
            _ => false,
        }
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
    fn battle_conditions_cover_presence_counts_counter_chance_and_kind() {
        let mut state = BattleState::default();
        state.script_enemy = 0;
        state.who_stands[0] = 1;
        state.who_stands[FIRST_ENEMY] = 2;
        state.who_stands[FIRST_ENEMY + 1] = 2;
        state.enemy_turns[0].counter = 4;
        state.fighters.enemy_falls[0] = true;
        let mut host = Host;
        let numbers = vec![0u8, 1, 2];
        let check = |state: &mut BattleState,
                     host: &mut dyn BattleHost,
                     kind: u8,
                     number: u16,
                     special: bool| {
            let condition = ScriptCondition {
                kind,
                number,
                special,
                ..ScriptCondition::default()
            };
            state.battle_script_condition(&condition, host, 0, &numbers)
        };
        assert!(check(&mut state, &mut host, 0, 0, false));
        assert!(check(&mut state, &mut host, 4, 2, false));
        assert!(!check(&mut state, &mut host, 5, 1, false));
        assert!(check(&mut state, &mut host, 5, 2, false));
        assert!(check(&mut state, &mut host, 6, 4, false));
        assert!(check(&mut state, &mut host, 18, 1, false));
        assert!(check(&mut state, &mut host, 19, 2, false));
        assert!(check(&mut state, &mut host, 20, 1, false));
        assert!(check(&mut state, &mut host, 21, 0, false));
        assert!(!check(&mut state, &mut host, 19, 2, true));
    }
}
