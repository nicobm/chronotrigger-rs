//! `target_lists.c`: the lists of an action's targets and the action hand-over.

use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE};
use crate::battle::host::BattleHost;
use crate::battle::state::{
    BattleState, SETUP_SHOW, TargetList,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::BattleRequest;

/// `target_alone`: a list of one fighter.
#[must_use]
pub fn target_alone(fighter: u8) -> TargetList {
    let mut list = TargetList::new();
    list.fighters[0] = fighter;
    list.count = 1;
    list
}

impl BattleState {
    /// `BattleTargetClearLists`.
    pub fn battle_target_clear_lists(&mut self) {
        self.chosen_targets = TargetList::new();
        self.turn_targets = TargetList::new();
    }

    /// `add_target`.
    pub fn add_target(&mut self, fighter: u8) {
        let count = usize::from(self.chosen_targets.count);
        if count < FIGHTERS {
            self.chosen_targets.fighters[count] = fighter;
            self.chosen_targets.count += 1;
        }
    }

    /// `aim_at`.
    pub fn aim_at(&mut self, fighter: u8) {
        self.chosen_targets = TargetList::new();
        if fighter != FIGHTER_NONE {
            self.add_target(fighter);
        }
    }

    /// `first_drawn_target`.
    #[must_use]
    pub fn first_drawn_target(&self) -> u8 {
        for order in 0..ENEMIES {
            let drawn = self.enemy_order_drawn.get(order).copied().unwrap_or(FIGHTER_NONE);
            for &fighter in self
                .chosen_targets
                .fighters
                .iter()
                .take(usize::from(self.chosen_targets.count).min(FIGHTERS))
            {
                if fighter == drawn {
                    return fighter;
                }
            }
        }
        FIGHTER_NONE
    }

    /// `BattleTargetByNumber`: carries out one target choice and keeps the
    /// list for the turn.
    pub fn battle_target_by_number(
        &mut self,
        choice: u8,
        host: &mut dyn BattleHost,
        setup: u8,
        numbers: &[u8],
    ) {
        self.battle_target_clear_lists();
        match choice {
            0 => self.battle_target_nobody(),
            1 => self.battle_target_whole_party(),
            2 => self.battle_target_self(),
            3 => self.battle_target_last_attacker(),
            4 => self.battle_target_member_by_chance(setup, numbers),
            5 => self.battle_target_nearest_member(host),
            6 => self.battle_target_farthest_member(host),
            7 => self.battle_target_weakest_member(),
            8 => self.battle_target_strongest_member(),
            9 => self.battle_target_member_asleep(),
            10 => self.battle_target_other_enemies(),
            11 => self.battle_target_all_enemies(),
            12 => self.battle_target_nearest_other_enemy(host),
            13 => self.battle_target_farthest_other_enemy(host),
            14 => self.battle_target_other_enemy_by_chance(setup, numbers),
            15 => self.battle_target_weakest_enemy(),
            16..=23 => self.battle_target_enemy_place(choice - 16),
            _ => self.battle_target_nobody(),
        }
        self.turn_targets = self.chosen_targets;
        self.chosen_target = self.chosen_targets.fighters[0];
    }

    /// `BattleOrderMainTarget`.
    pub fn battle_order_main_target(&mut self) {
        self.battle_action.main_target = if self.chosen_targets.count != 0 {
            self.chosen_targets.fighters[0]
        } else {
            FIGHTER_NONE
        };
    }

    /// `BattleOrderOtherTargets`.
    pub fn battle_order_other_targets(&mut self) {
        self.battle_action.other_targets = [false; FIGHTERS];
        for n in 1..usize::from(self.chosen_targets.count).min(FIGHTERS) {
            let fighter = self.chosen_targets.fighters[n];
            if fighter != FIGHTER_NONE
                && let Some(slot) = self.battle_action.other_targets.get_mut(usize::from(fighter))
            {
                *slot = true;
            }
        }
    }

    /// `BattleShowActionAndSettle`: plays the action and enters its points.
    pub fn battle_show_action_and_settle(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        let (at, keep) = chain.enter::<()>();
        let flow = if host.battle_gfx_act(self, game) == Flow::Waits {
            Flow::Waits
        } else {
            host.battle_enter_points(self);
            flow_done()
        };
        chain.leave(at, keep, flow)
    }

    /// `BattleShowEnemiesFall`: shows the enemies marked for falling.
    pub fn battle_show_enemies_fall(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        setup: u8,
        request: &BattleRequest,
    ) -> Flow {
        const NOTE: u16 = 0;
        const FALL: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        if at == NOTE {
            if !self.fighters.any_enemy_falls {
                return chain.leave(at, keep, flow_done());
            }
            for enemy in 0..ENEMIES {
                self.enemy_gone[enemy] |= self.fighters.enemy_falls[enemy];
            }
            at = FALL;
        }
        let flow = if setup & SETUP_SHOW == 0
            && host.battle_gfx_clear_fallen(self, request) == Flow::Waits
        {
            flow_wait()
        } else {
            self.fighters.any_enemy_falls = false;
            flow_done()
        };
        chain.leave(at, keep, flow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::system::flow::Flow;

    struct Host {
        place_found: u8,
        act_waits: bool,
        points: usize,
    }

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, state: &mut BattleState) {
            state.place_asked.found = self.place_found;
        }
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            if self.act_waits { Flow::Waits } else { Flow::Done }
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            self.points += 1;
            state.point_changes[0][0].loss = 0;
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn target_choices_fill_lists_and_order_the_action() {
        let mut state = BattleState::default();
        state.who_stands[0] = 1;
        state.who_stands[FIRST_ENEMY_CONST] = 2;
        let mut host = Host {
            place_found: FIRST_ENEMY_CONST as u8,
            act_waits: true,
            points: 0,
        };
        let numbers = vec![0u8; 256];
        state.battle_target_by_number(5, &mut host, 0, &numbers);
        assert_eq!(state.chosen_target, FIRST_ENEMY_CONST as u8);
        state.battle_target_by_number(16 + 2, &mut host, 0, &numbers);
        assert_eq!(state.chosen_target, FIRST_ENEMY_CONST as u8 + 2);
        state.chosen_targets = TargetList::new();
        state.add_target(0);
        state.add_target(2);
        state.battle_order_main_target();
        state.battle_order_other_targets();
        assert_eq!(state.battle_action.main_target, 0);
        assert!(state.battle_action.other_targets[2]);

        let mut chain = FlowChain::new();
        assert_eq!(state.battle_show_action_and_settle(&mut chain, &mut host, &crate::system::game::Game::default()), Flow::Waits);
        host.act_waits = false;
        assert_eq!(state.battle_show_action_and_settle(&mut chain, &mut host, &crate::system::game::Game::default()), Flow::Done);
        assert_eq!(host.points, 1);
    }

    #[test]
    fn falling_enemies_are_noted_and_shown() {
        let mut state = BattleState::default();
        state.fighters.any_enemy_falls = true;
        state.fighters.enemy_falls[2] = true;
        let mut host = Host {
            place_found: FIGHTER_NONE,
            act_waits: false,
            points: 0,
        };
        let mut chain = FlowChain::new();
        assert_eq!(state.battle_show_enemies_fall(&mut chain, &mut host, 0, &BattleRequest::default()), Flow::Done);
        assert!(state.enemy_gone[2]);
        assert!(!state.fighters.any_enemy_falls);
    }

    #[test]
    fn enemy_choice_reads_places_zero_to_seven_for_fighter_numbers() {
        let mut state = BattleState {
            enemy_order_drawn: [5, 4, 3, 2, 1, 0, 7, 6],
            ..BattleState::default()
        };
        state.chosen_targets.fighters[0] = (FIRST_ENEMY_CONST + 7) as u8;
        state.chosen_targets.count = 1;
        assert_eq!(state.first_drawn_target(), FIGHTER_NONE);
        state.chosen_targets.fighters[0] = (FIRST_ENEMY_CONST + 4) as u8;
        state.chosen_targets.count = 1;
        assert_eq!(state.first_drawn_target(), (FIRST_ENEMY_CONST + 4) as u8);
    }

    const FIRST_ENEMY_CONST: usize = 3;
}
