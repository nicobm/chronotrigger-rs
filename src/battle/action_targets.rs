//! `action_targets.c`: whom a technique, attack or item strikes, by its reach and area.

use crate::btlgfx::battle_state::{
    ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN, WHO_NONE,
};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ITEM, ACTION_TECHNIQUE, BattleState, ROW_BARRIERS, STATE_BERSERK, is_enemy,
};
use crate::data::tables::items::{
    CHARACTER_NONE, REACH_FALLEN_FRIEND, REACH_KIND, REACH_ONE_ENEMY, REACH_OTHER_SIDE,
    REACH_OWN_SIDE, REACH_SELF, REACH_WHOLE_PARTY,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

const REACH_AND_CHOSEN: u8 = 0x32;
const TECHNIQUE_MISS_ONE: u8 = 0x7B;
const TECHNIQUE_MISS_TWO: u8 = 0x7C;
const TECHNIQUE_MISS_THREE: u8 = 0x7D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    TargetsFound,
    CannotBeDone,
    StrikesNobody,
}

impl BattleState {
    fn held_by_state(who: &crate::btlgfx::battle_state::Fighter) -> bool {
        who.states[ROW_AILMENTS] & crate::battle::state::AILMENTS_CANNOT_ACT != 0
            || who.states_of(ROW_BARRIERS) & STATE_BERSERK != 0
    }

    fn cannot_act(&self, fighter: u8) -> bool {
        self.fighters
            .fighters
            .get(usize::from(fighter))
            .is_some_and(|who| {
                who.states[ROW_FALLEN] & STATE_FALLEN != 0 || Self::held_by_state(who)
            })
    }

    fn actor_cannot_act(&self) -> bool {
        if is_enemy(self.turn_actor) {
            let enemy = usize::from(self.turn_actor - FIRST_ENEMY as u8);
            if self.fighters.enemy_falls.get(enemy).copied().unwrap_or(false) {
                return self
                    .fighters
                    .fighters
                    .get(usize::from(self.turn_actor))
                    .is_some_and(Self::held_by_state);
            }
        }
        self.cannot_act(self.turn_actor)
    }

    fn partner_cannot_act(&self, tables: &BattleTables<'_>) -> bool {
        if self.turn_kind == ACTION_ITEM {
            return false;
        }
        if is_enemy(self.turn_actor) {
            let first = self.battle_action.partners[0];
            return first != FIGHTER_NONE && self.cannot_act(first);
        }
        let Some(record) = tables.techniques.get(usize::from(self.turn_action)) else {
            return false;
        };
        for i in 0..2 {
            let character = record.characters.get(i + 1).copied().unwrap_or(CHARACTER_NONE);
            let partner = if character == CHARACTER_NONE {
                FIGHTER_NONE
            } else {
                self.member_place_of
                    .get(usize::from(character))
                    .copied()
                    .unwrap_or(FIGHTER_NONE)
            };
            if partner != FIGHTER_NONE && self.cannot_act(partner) {
                return true;
            }
        }
        false
    }

    fn no_targets(&mut self) {
        self.turn_targets.fighters = [FIGHTER_NONE; FIGHTERS];
        self.turn_targets.count = 0;
    }

    fn strike_too(&mut self, fighter: u8) {
        let count = usize::from(self.turn_targets.count);
        if count < FIGHTERS {
            self.turn_targets.fighters[count] = fighter;
            self.turn_targets.count = self.turn_targets.count.wrapping_add(1);
        }
    }

    fn take_chosen(&mut self) -> bool {
        let target = self.battle_stand_in_for_target(self.chosen_target);
        if target == FIGHTER_NONE {
            return false;
        }
        self.strike_too(target);
        true
    }

    fn take_side(&mut self, members: bool) -> bool {
        let (first, end) = if members {
            (0, MEMBERS)
        } else {
            (FIRST_ENEMY, FIGHTERS)
        };
        for fighter in first..end {
            if self
                .who_stands
                .get(fighter)
                .copied()
                .unwrap_or(WHO_NONE)
                != WHO_NONE
            {
                self.strike_too(fighter as u8);
            }
        }
        self.turn_targets.count != 0
    }

    fn take_friend(&mut self, fallen: bool) -> bool {
        if !self.take_chosen() {
            return false;
        }
        let target = self.turn_targets.fighters[0];
        let is_down = self
            .fighters
            .fighters
            .get(usize::from(target))
            .is_some_and(|who| who.states[ROW_FALLEN] & STATE_FALLEN != 0);
        if is_down != fallen {
            return false;
        }
        // Original bug: a kept-back enemy was looked for at his fighter number
        // instead of his place among the enemies (out-of-range places guarded).
        !fallen
            || !is_enemy(target)
            || !self
                .enemy_kept_back
                .get(usize::from(target))
                .copied()
                .unwrap_or(false)
    }

    fn take_whole_party(&mut self) -> bool {
        for member in 0..MEMBERS {
            if self.who_takes_part[member] != WHO_NONE {
                self.strike_too(member as u8);
            }
        }
        self.turn_targets.count != 0
    }

    fn replace_fallen_target(&mut self, draw: BattleDraw<'_>) -> bool {
        let wants_members = is_enemy(self.turn_actor);
        let mut other = self.chosen_target;
        if self.chosen_target == FIGHTER_NONE
            || self
                .who_stands
                .get(usize::from(self.chosen_target))
                .copied()
                .unwrap_or(WHO_NONE)
                == WHO_NONE
        {
            other = if wants_members {
                self.draw_who_stands(MEMBERS as u8, 0, draw)
            } else {
                self.draw_who_stands(FIGHTERS as u8, FIRST_ENEMY as u8, draw)
            };
        }
        if other == FIGHTER_NONE {
            return false;
        }
        self.chosen_target = other;
        true
    }

    fn take_by_reach(&mut self, reach: u8, draw: BattleDraw<'_>) -> bool {
        match reach {
            REACH_SELF => self.take_chosen(),
            REACH_OWN_SIDE => self.take_side(!is_enemy(self.turn_actor)),
            REACH_FALLEN_FRIEND => self.take_friend(true),
            REACH_WHOLE_PARTY => self.take_whole_party(),
            REACH_ONE_ENEMY => self.replace_fallen_target(draw) && self.take_chosen(),
            REACH_OTHER_SIDE => self.take_side(is_enemy(self.turn_actor)),
            _ => self.take_friend(false),
        }
    }

    /// Original `drop_fallen`: at an empty place the entry after it was
    /// lost, because the place was passed and the list shifted from there.
    fn drop_fallen(&mut self) {
        let mut at = 0usize;
        loop {
            let who = self.turn_targets.fighters[at];
            if who == FIGHTER_NONE {
                at += 1;
            } else if self
                .who_stands
                .get(usize::from(who))
                .copied()
                .unwrap_or(WHO_NONE)
                != WHO_NONE
            {
                at += 1;
                if at >= FIGHTERS {
                    return;
                }
                continue;
            }
            if at >= FIGHTERS - 1 {
                return;
            }
            for i in at..FIGHTERS - 1 {
                self.turn_targets.fighters[i] = self.turn_targets.fighters[i + 1];
            }
        }
    }

    /// Original `count_targets`: false when all eleven places are filled.
    fn count_targets(&mut self) -> bool {
        for i in 0..FIGHTERS {
            if self.turn_targets.fighters[i] == FIGHTER_NONE {
                self.turn_targets.count = i as u8;
                return true;
            }
        }
        self.turn_targets.count = 0;
        false
    }

    fn area_needs_target(reach: u8) -> bool {
        !matches!(reach, 0x10 | 0x11 | 0x13 | 0x14 | 0x15 | 0x1B | REACH_AND_CHOSEN)
    }

    fn take_by_area(
        &mut self,
        reach: u8,
        area: u8,
        tables: &BattleTables<'_>,
        host: &mut dyn BattleHost,
        draw: BattleDraw<'_>,
    ) -> Outcome {
        if Self::area_needs_target(reach) && !self.replace_fallen_target(draw) {
            return Outcome::CannotBeDone;
        }
        self.battle_find_in_strike_area(area, tables.techniques, tables.strike_areas, host);
        let found = self.fighters.area_found;
        self.turn_targets.fighters = [FIGHTER_NONE; FIGHTERS];
        for i in 0..FIGHTERS {
            let fighter = found[i];
            let kept_back = is_enemy(fighter)
                && self
                    .enemy_kept_back
                    .get(usize::from(fighter.saturating_sub(FIRST_ENEMY as u8)))
                    .copied()
                    .unwrap_or(false);
            if !kept_back {
                self.turn_targets.fighters[i] = fighter;
            }
        }
        if reach == REACH_AND_CHOSEN {
            // Original bug: the chosen target was added again even when the
            // area already held him, so he appeared twice.
            let mut write = None;
            for (i, &fighter) in self.turn_targets.fighters.iter().enumerate() {
                if fighter == FIGHTER_NONE {
                    write = Some(i);
                    break;
                }
            }
            if let Some(i) = write {
                self.turn_targets.fighters[i] = self.chosen_target;
            }
        } else {
            self.drop_fallen();
        }
        if !self.count_targets() {
            return Outcome::CannotBeDone;
        }
        if self.turn_targets.count != 0 {
            Outcome::TargetsFound
        } else if is_enemy(self.turn_actor) {
            Outcome::CannotBeDone
        } else {
            Outcome::StrikesNobody
        }
    }

    fn find_targets(
        &mut self,
        tables: &BattleTables<'_>,
        host: &mut dyn BattleHost,
        draw: BattleDraw<'_>,
    ) -> Outcome {
        if self.actor_cannot_act() || self.partner_cannot_act(tables) {
            return Outcome::CannotBeDone;
        }
        self.no_targets();
        let mut area = 0u8;
        let reach = if self.turn_kind == ACTION_ITEM {
            tables
                .item_uses
                .get(usize::from(self.turn_action))
                .map_or(0, |item| item.reach)
        } else if is_enemy(self.turn_actor) {
            let attack = tables
                .enemy_techniques
                .get(usize::from(self.turn_action))
                .copied()
                .unwrap_or_default();
            area = attack.area;
            attack.reach
        } else {
            let record = tables
                .techniques
                .get(usize::from(self.turn_action))
                .copied()
                .unwrap_or_default();
            area = record.area;
            record.reach
        } & REACH_KIND;
        if area != 0 {
            self.take_by_area(reach, area, tables, host, draw)
        } else if self.take_by_reach(reach, draw) {
            Outcome::TargetsFound
        } else {
            Outcome::CannotBeDone
        }
    }

    fn order_miss(&mut self, tables: &BattleTables<'_>) {
        let characters = tables
            .techniques
            .get(usize::from(self.turn_action))
            .map_or([CHARACTER_NONE; 3], |record| record.characters);
        let number = if characters[2] != CHARACTER_NONE {
            TECHNIQUE_MISS_THREE
        } else if characters[1] != CHARACTER_NONE {
            TECHNIQUE_MISS_TWO
        } else {
            TECHNIQUE_MISS_ONE
        };
        let partners = self.battle_action.partners;
        self.battle_action = crate::btlgfx::action_actors::BattleAction {
            actor: self.turn_actor,
            kind: ACTION_TECHNIQUE,
            number,
            partners,
            main_target: FIRST_ENEMY as u8,
            ..crate::btlgfx::action_actors::BattleAction::default()
        };
    }

    /// `BattleChooseActionTargets`.
    pub fn battle_choose_action_targets(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const FINDS: u16 = 0;
        const MISSES: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: {
            if at == FINDS {
                let outcome = self.find_targets(tables, host, draw);
                self.action_failed = outcome != Outcome::TargetsFound;
                if outcome != Outcome::StrikesNobody {
                    break 'flow flow_done();
                }
                self.order_miss(tables);
                at = MISSES;
            }
            if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
                break 'flow flow_wait();
            }
            flow_done()
        };
        chain.leave(at, keep, flow)
    }
}

const _: () = {
    let _ = ROW_FALLEN;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{AttackStep, StrikeArea, TechniqueRecord};

    struct Host;
    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, state: &mut BattleState) {
            state.fighters.area_found[0] = FIRST_ENEMY as u8;
            state.fighters.area_found[1] = FIGHTER_NONE;
        }
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            Flow::Done
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    struct AreaHost {
        area: [u8; FIGHTERS + 1],
    }
    impl BattleHost for AreaHost {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, state: &mut BattleState) {
            state.fighters.area_found = self.area;
        }
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            Flow::Done
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    fn area_tables() -> Vec<StrikeArea> {
        vec![crate::data::tables::items::StrikeArea::default(); 12]
    }

    #[test]
    fn all_eleven_targets_filled_is_a_failure() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.turn_kind = ACTION_TECHNIQUE;
        state.chosen_target = FIRST_ENEMY as u8;
        state.member_place_of[0] = 0;
        state.who_stands[0] = 0;
        for (fighter, stand) in state.who_stands.iter_mut().enumerate().take(FIGHTERS) {
            *stand = fighter as u8;
        }
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            reach: REACH_OTHER_SIDE,
            area: 1,
            ..TechniqueRecord::default()
        };
        let areas = area_tables();
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            strike_areas: &areas,
            ..BattleTables::default()
        };
        let diffable = [3u8, 4, 5, 6, 7, 8, 9, 10, 0, 1, 2, 0xFF];
        let mut host = AreaHost { area: diffable };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(
                &mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw
            ),
            Flow::Done
        );
        assert!(state.action_failed);
        assert_eq!(state.turn_targets.count, 0);
    }

    #[test]
    fn empty_place_in_area_list_loses_the_target_behind_as_original() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.turn_kind = ACTION_TECHNIQUE;
        state.chosen_target = FIRST_ENEMY as u8;
        state.member_place_of[0] = 0;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        state.who_stands[FIRST_ENEMY + 1] = 2;
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            reach: REACH_OTHER_SIDE,
            area: 1,
            ..TechniqueRecord::default()
        };
        let areas = area_tables();
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            strike_areas: &areas,
            ..BattleTables::default()
        };
        let mut area = [FIGHTER_NONE; FIGHTERS + 1];
        area[0] = FIRST_ENEMY as u8;
        area[1] = FIGHTER_NONE;
        area[2] = (FIRST_ENEMY + 1) as u8;
        let mut host = AreaHost { area };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(
                &mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw
            ),
            Flow::Done
        );
        assert!(!state.action_failed);
        assert_eq!(state.turn_targets.count, 1);
        assert_eq!(state.turn_targets.fighters[0], FIRST_ENEMY as u8);
    }

    #[test]
    fn kept_back_check_reads_fighter_number_place_as_original() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.turn_kind = ACTION_TECHNIQUE;
        state.chosen_target = FIRST_ENEMY as u8;
        state.member_place_of[0] = 0;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        state.fighters.fighters[FIRST_ENEMY].states[crate::btlgfx::battle_state::ROW_FALLEN] =
            crate::btlgfx::battle_state::STATE_FALLEN;
        state.enemy_kept_back[3] = true;
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            reach: REACH_FALLEN_FRIEND,
            ..TechniqueRecord::default()
        };
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut host = Host;
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(
                &mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw
            ),
            Flow::Done
        );
        assert!(state.action_failed);
    }

    #[test]
    fn area_and_chosen_target_adds_chosen_twice_as_original() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.turn_kind = ACTION_TECHNIQUE;
        state.chosen_target = FIRST_ENEMY as u8;
        state.member_place_of[0] = 0;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            reach: 0x32,
            area: 1,
            ..TechniqueRecord::default()
        };
        let areas = area_tables();
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            strike_areas: &areas,
            ..BattleTables::default()
        };
        let mut area = [FIGHTER_NONE; FIGHTERS + 1];
        area[0] = FIRST_ENEMY as u8;
        let mut host = AreaHost { area };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(
                &mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw
            ),
            Flow::Done
        );
        assert!(!state.action_failed);
        assert_eq!(state.turn_targets.count, 2);
        assert_eq!(state.turn_targets.fighters[0], FIRST_ENEMY as u8);
        assert_eq!(state.turn_targets.fighters[1], FIRST_ENEMY as u8);
    }

    #[test]
    fn reach_and_area_make_the_target_list() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.chosen_target = FIRST_ENEMY as u8;
        state.turn_kind = ACTION_TECHNIQUE;
        state.who_stands[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        state.member_place_of[0] = 0;
        let mut techniques = vec![TechniqueRecord::default(); 117];
        techniques[0] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            reach: REACH_OTHER_SIDE,
            area: 0,
            ..TechniqueRecord::default()
        };
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut host = Host;
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(&mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw),
            Flow::Done
        );
        assert!(!state.action_failed);
        assert_eq!(state.turn_targets.count, 1);
        assert_eq!(state.turn_targets.fighters[0], FIRST_ENEMY as u8);

        state.turn_kind = ACTION_TECHNIQUE;
        state.turn_action = 0;
        state.chosen_target = FIRST_ENEMY as u8;
        state.turn_targets.count = 0;
        techniques[0].reach = REACH_ONE_ENEMY;
        techniques[0].area = 1;
        let strike_areas = vec![crate::data::tables::items::StrikeArea::default(); 12];
        let tables = BattleTables {
            techniques: &techniques,
            attack_steps: &vec![AttackStep::default(); 69],
            strike_areas: &strike_areas,
            ..BattleTables::default()
        };
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_choose_action_targets(&mut chain, &mut host, &crate::system::game::Game::default(), &tables, draw),
            Flow::Done
        );
        assert_eq!(state.turn_targets.count, 1);
    }
}
