//! `target_areas.c`: who is in the area that an action strikes.

use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::btlgfx::target_shapes::SearchArea;
use crate::battle::host::BattleHost;
use crate::battle::state::{BattleState, is_enemy};
use crate::data::tables::items::{CHARACTER_NONE, StrikeArea, TechniqueRecord};

const MIDDLE_FIRST: u8 = 0;
const MIDDLE_TARGET: u8 = 1;
const MIDDLE_SECOND: u8 = 2;

impl BattleState {
    fn note_partners(&mut self, record: &TechniqueRecord) {
        if is_enemy(self.turn_actor) {
            return;
        }
        for i in 0..2 {
            let character = record
                .characters
                .get(i + 1)
                .copied()
                .unwrap_or(CHARACTER_NONE);
            let partner = if character == CHARACTER_NONE {
                FIGHTER_NONE
            } else {
                self.member_place_of
                    .get(usize::from(character))
                    .copied()
                    .unwrap_or(FIGHTER_NONE)
            };
            if let Some(slot) = self.battle_action.partners.get_mut(i) {
                *slot = partner;
            }
        }
    }

    fn middle_of(&self, area: &StrikeArea, record: &TechniqueRecord) -> u8 {
        match area.middle {
            MIDDLE_FIRST => {
                if is_enemy(self.turn_actor) {
                    self.turn_actor
                } else {
                    let character = record.characters.first().copied().unwrap_or(CHARACTER_NONE);
                    if character == CHARACTER_NONE {
                        FIGHTER_NONE
                    } else {
                        self.member_place_of
                            .get(usize::from(character))
                            .copied()
                            .unwrap_or(FIGHTER_NONE)
                    }
                }
            }
            MIDDLE_SECOND => self.battle_action.partners[0],
            MIDDLE_TARGET => self.chosen_target,
            _ => self.turn_actor,
        }
    }

    /// `BattleFindInStrikeArea`.
    pub fn battle_find_in_strike_area(
        &mut self,
        area: u8,
        techniques: &[TechniqueRecord],
        strike_areas: &[StrikeArea],
        host: &mut dyn BattleHost,
    ) {
        let record = techniques
            .get(usize::from(self.turn_action))
            .copied()
            .unwrap_or_default();
        let Some(laid) = strike_areas.get(usize::from(area)).copied() else {
            return;
        };
        self.note_partners(&record);
        let middle = self.middle_of(&laid, &record);
        self.search_area = SearchArea {
            shape: laid.shape,
            of_members: is_enemy(self.turn_actor),
            fighters: [middle, self.chosen_target],
            size: laid.size,
            ends_at_second: laid.ends_at_target,
        };
        host.battle_gfx_find_group(self);
    }
}

const _: () = {
    let _ = (MEMBERS, MIDDLE_SECOND);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::system::flow::Flow;

    struct Host;

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, state: &mut BattleState) {
            state.fighters.area_found[0] = 1;
        }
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
    fn strike_area_sets_partners_middle_and_search_area() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.turn_action = 0;
        state.chosen_target = 4;
        state.member_place_of[0] = 0;
        state.member_place_of[1] = 1;
        let technique = TechniqueRecord {
            characters: [0, 1, CHARACTER_NONE],
            ..TechniqueRecord::default()
        };
        let area = StrikeArea {
            shape: 1,
            middle: MIDDLE_FIRST,
            size: 3,
            ends_at_target: true,
        };
        let mut host = Host;
        state.battle_find_in_strike_area(0, &[technique], &[area], &mut host);
        assert_eq!(state.battle_action.partners[0], 1);
        assert_eq!(state.battle_action.partners[1], FIGHTER_NONE);
        assert_eq!(state.search_area.shape, 1);
        assert!(!state.search_area.of_members);
        assert_eq!(state.search_area.fighters, [0, 4]);
        assert_eq!(state.search_area.size, 3);
        assert!(state.search_area.ends_at_second);
        assert_eq!(state.fighters.area_found[0], 1);
    }
}
