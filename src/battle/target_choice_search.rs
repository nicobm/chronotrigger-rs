//! `target_choice_search.c`: target choices by chance, distance and hit points.

use crate::btlgfx::battle_state::{ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::fighter_questions::{PlaceAsked, PlaceQuestion};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::state::BattleState;

const PLACE_NEAREST_MEMBER: u8 = 0;
const PLACE_FARTHEST_MEMBER: u8 = 1;
const PLACE_NEAREST_ENEMY: u8 = 2;
const PLACE_FARTHEST_ENEMY: u8 = 3;

impl BattleState {
    fn find_by_distance(&mut self, question: u8, host: &mut dyn BattleHost) -> u8 {
        let asker = FIRST_ENEMY as u8 + self.script_enemy;
        let place = PlaceQuestion::from_u8(question).unwrap_or_default();
        self.place_asked = PlaceAsked {
            question: place,
            asker,
            other: asker,
            answer: false,
            found: FIGHTER_NONE,
        };
        host.battle_gfx_ask_places(self);
        self.place_asked.found
    }

    /// `BattleTargetMemberByChance`.
    pub fn battle_target_member_by_chance(&mut self, setup: u8, numbers: &[u8]) {
        const DRAWS_TO: u16 = 99;
        const DRAWS_EACH: u8 = 33;
        if self.who_stands[0] == WHO_NONE
            && self.who_stands[1] == WHO_NONE
            && self.who_stands[2] == WHO_NONE
        {
            return;
        }
        let mut member;
        loop {
            let draw = self.battle_random_between(DRAWS_TO, 0, setup, numbers);
            member = draw / DRAWS_EACH;
            if usize::from(member) < MEMBERS && self.who_stands[usize::from(member)] != WHO_NONE {
                break;
            }
        }
        self.aim_at(member);
    }

    /// `BattleTargetNearestMember`.
    pub fn battle_target_nearest_member(&mut self, host: &mut dyn BattleHost) {
        let found = self.find_by_distance(PLACE_NEAREST_MEMBER, host);
        if found != FIGHTER_NONE
            && self
                .who_stands
                .get(usize::from(found))
                .is_some_and(|&who| who != WHO_NONE)
        {
            self.aim_at(found);
        }
    }

    /// `BattleTargetFarthestMember`.
    pub fn battle_target_farthest_member(&mut self, host: &mut dyn BattleHost) {
        let found = self.find_by_distance(PLACE_FARTHEST_MEMBER, host);
        self.aim_at(found);
    }

    /// `BattleTargetWeakestMember`.
    pub fn battle_target_weakest_member(&mut self) {
        let mut weakest = 0u8;
        for member in 1..MEMBERS {
            if self.fighters.fighters[member].hp != 0
                && (weakest == 0 || self.fighters.fighters[member].hp < self.fighters.fighters[usize::from(weakest)].hp)
            {
                weakest = member as u8;
            }
        }
        self.aim_at(weakest);
    }

    /// `BattleTargetStrongestMember`.
    pub fn battle_target_strongest_member(&mut self) {
        let mut strongest = 0u8;
        for member in 1..MEMBERS {
            if self.fighters.fighters[member].hp
                >= self.fighters.fighters[usize::from(strongest)].hp
            {
                strongest = member as u8;
            }
        }
        self.aim_at(strongest);
    }

    fn other_enemy_by_distance(&mut self, question: u8, host: &mut dyn BattleHost) {
        let found = self.find_by_distance(question, host);
        if found != FIRST_ENEMY as u8 + self.script_enemy {
            self.aim_at(found);
        }
    }

    /// `BattleTargetNearestOtherEnemy`.
    pub fn battle_target_nearest_other_enemy(&mut self, host: &mut dyn BattleHost) {
        self.other_enemy_by_distance(PLACE_NEAREST_ENEMY, host);
    }

    /// `BattleTargetFarthestOtherEnemy`.
    pub fn battle_target_farthest_other_enemy(&mut self, host: &mut dyn BattleHost) {
        self.other_enemy_by_distance(PLACE_FARTHEST_ENEMY, host);
    }

    /// `BattleTargetWeakestEnemy`.
    pub fn battle_target_weakest_enemy(&mut self) {
        let mut weakest = FIGHTER_NONE;
        for fighter in FIRST_ENEMY..FIGHTERS {
            if self.who_stands[fighter] != WHO_NONE
                && self.fighters.fighters[fighter].hp != 0
                && (weakest == FIGHTER_NONE
                    || self.fighters.fighters[fighter].hp
                        < self.fighters.fighters[usize::from(weakest)].hp)
            {
                weakest = fighter as u8;
            }
        }
        self.aim_at(weakest);
    }

    /// `BattleTargetOtherEnemyByChance`.
    pub fn battle_target_other_enemy_by_chance(&mut self, setup: u8, numbers: &[u8]) {
        self.battle_target_other_enemies();
        if self.chosen_targets.count >= 2 {
            let draw = self.battle_random_between(
                u16::from(self.chosen_targets.count),
                0,
                setup,
                numbers,
            );
            let target = self
                .chosen_targets
                .fighters
                .get(usize::from(draw))
                .copied()
                .unwrap_or(FIGHTER_NONE);
            self.aim_at(target);
        }
    }
}

const _: () = {
    let _ = (ROW_FALLEN, STATE_FALLEN);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::flow::Flow;

    struct Host {
        found: u8,
    }

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, state: &mut BattleState) {
            state.place_asked.found = self.found;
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
    fn chance_health_and_distance_choices_aim_at_expected_fighter() {
        let mut state = BattleState::default();
        state.who_stands[0] = 1;
        state.who_stands[1] = 2;
        state.who_stands[FIRST_ENEMY] = 3;
        state.who_stands[FIRST_ENEMY + 1] = 4;
        let numbers: Vec<u8> = (0..=255u8).collect();
        state.battle_target_member_by_chance(0, &numbers);
        assert_eq!(state.chosen_targets.fighters[0], 0);
        state.fighters.fighters[0].hp = 100;
        state.fighters.fighters[1].hp = 5;
        state.fighters.fighters[2].hp = 10;
        state.battle_target_weakest_member();
        assert_eq!(state.chosen_targets.fighters[0], 1);
        state.fighters.fighters[1].hp = 5;
        state.fighters.fighters[2].hp = 20;
        state.fighters.fighters[0].hp = 10;
        state.battle_target_strongest_member();
        assert_eq!(state.chosen_targets.fighters[0], 2);
        state.fighters.fighters[FIRST_ENEMY].hp = 7;
        state.fighters.fighters[FIRST_ENEMY + 1].hp = 3;
        state.battle_target_weakest_enemy();
        assert_eq!(state.chosen_targets.fighters[0], (FIRST_ENEMY + 1) as u8);
        state.battle_target_other_enemies();
        assert_eq!(state.chosen_targets.count, 2);
        let mut host = Host { found: 1 };
        state.battle_target_nearest_member(&mut host);
        assert_eq!(state.chosen_targets.fighters[0], 1);
        state.script_enemy = 0;
        host.found = (FIRST_ENEMY + 1) as u8;
        state.battle_target_nearest_other_enemy(&mut host);
        assert_eq!(state.chosen_targets.fighters[0], (FIRST_ENEMY + 1) as u8);
    }

    #[test]
    fn weakest_member_never_takes_the_first_while_another_has_hp() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].hp = 1;
        state.fighters.fighters[1].hp = 0;
        state.fighters.fighters[2].hp = 50;
        state.battle_target_weakest_member();
        assert_eq!(state.chosen_targets.fighters[0], 2);
        state.fighters.fighters[2].hp = 0;
        state.battle_target_weakest_member();
        assert_eq!(state.chosen_targets.fighters[0], 0);
    }
}
