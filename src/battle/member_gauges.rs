//! `member_gauges.c`: member waits, menus and restarting gauges after techniques.

use crate::btlgfx::battle_state::{MemberOrder, ROW_AILMENTS, ROW_HELP};
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::state::{
    BattleState, LONGEST_WAIT, MENU_ANSWERED, MENU_NONE, STATE_HASTE, STATE_SLOW, TIMER_TURN,
};
use crate::data::tables::items::{CHARACTER_NONE, MemberOrder as TableMemberOrder, STEPS, TechniqueRecord};

const LENGTH_SHOWN: u8 = 48;

impl BattleState {
    /// `BattleTakeMenuFromMember`.
    pub fn battle_take_menu_from_member(&mut self, member: u8, host: &mut dyn BattleHost) {
        let index = usize::from(member);
        if self.battle_can_take_part(member) || !self.member_ready.get(index).copied().unwrap_or(false) {
            return;
        }
        if let Some(ready) = self.member_ready.get_mut(index) {
            *ready = false;
        }
        let clock = &mut self.clocks[TIMER_TURN][index];
        clock.runs = false;
        clock.ran_out = false;
        if let Some(order) = self.fighters.member_orders.get_mut(index) {
            order.menu = MENU_NONE;
        }
        host.battle_gfx_may_not_choose(self, member);
        self.battle_give_back_chosen_item(member);
    }

    /// `BattleGiveAllMenus`.
    pub fn battle_give_all_menus(&mut self) {
        for member in 0..MEMBERS {
            self.member_ready[member] = true;
            self.fighters.member_orders[member].menu = MENU_ANSWERED;
        }
    }

    /// `BattleSetUpFixedOrders`.
    pub fn battle_set_up_fixed_orders(
        &mut self,
        fixed_orders: u8,
        show_orders: &[[TableMemberOrder; MEMBERS]],
    ) {
        let Some(orders) = show_orders.get(usize::from(fixed_orders)) else {
            return;
        };
        for member in 0..MEMBERS {
            let source = orders[member];
            self.fighters.member_orders[member] = MemberOrder {
                menu: source.menu,
                kind: source.kind,
                target: source.target,
                partners: source.partners,
                number: source.number,
            };
        }
        self.fighters.command_queue = [FIGHTER_NONE; MEMBERS + 1];
        self.fighters.command_queue_length = 0;
        for member in 0..MEMBERS {
            self.fighters.gauge_wait_shown[member] = 0;
            self.fighters.gauge_length_shown[member] = LENGTH_SHOWN;
            if self.fighters.member_orders[member].menu == MENU_ANSWERED {
                let length = usize::from(self.fighters.command_queue_length);
                if length < MEMBERS + 1 {
                    self.fighters.command_queue[length] = member as u8;
                    self.fighters.command_queue_length += 1;
                }
            }
        }
    }

    /// `BattleCloseAllMenus`.
    pub fn battle_close_all_menus(&mut self, host: &mut dyn BattleHost) {
        for member in 0..MEMBERS {
            host.battle_gfx_may_not_choose(self, member as u8);
        }
    }

    /// `BattleSpeedStatesOnWait`.
    pub fn battle_speed_states_on_wait(&mut self, fighter: u8) {
        let index = usize::from(fighter);
        let Some(who) = self.fighters.fighters.get(index).copied() else {
            return;
        };
        let mut wait = u32::from(self.clocks[TIMER_TURN][index].left);
        if who.states_of(ROW_HELP) & STATE_HASTE != 0 {
            wait /= 2;
        }
        if who.states[ROW_AILMENTS] & STATE_SLOW != 0 {
            wait *= 2;
        }
        if wait > u32::from(LONGEST_WAIT) {
            wait = u32::from(LONGEST_WAIT);
        } else if wait == 0 {
            wait = 1;
        }
        self.clocks[TIMER_TURN][index].left = wait as u8;
        if index < MEMBERS {
            self.fighters.gauge_wait_shown[index] = wait as u8;
            self.fighters.gauge_length_shown[index] = wait as u8;
        }
    }

    fn wait_after_technique(&mut self, member: u8, tenths_more: u8, leader: bool) {
        let index = usize::from(member);
        let length = self.clocks[TIMER_TURN][index].length;
        self.clocks[TIMER_TURN][index].left = length;
        self.clocks[TIMER_TURN][index].ran_out = false;
        self.battle_speed_states_on_wait(member);
        let left = u32::from(self.clocks[TIMER_TURN][index].left);
        let longer = left + left * u32::from(tenths_more) / 10;
        let left = if longer < u32::from(LONGEST_WAIT) {
            longer as u8
        } else {
            LONGEST_WAIT
        };
        self.clocks[TIMER_TURN][index].left = left;
        if index < MEMBERS {
            if !leader {
                self.fighters.gauge_wait_shown[index] = left;
            }
            self.fighters.gauge_length_shown[index] = left;
        }
    }

    /// `BattleRestartGaugesAfterTech`.
    pub fn battle_restart_gauges_after_tech(&mut self, techniques: &[TechniqueRecord]) {
        let Some(record) = techniques.get(usize::from(self.turn_action)).copied() else {
            return;
        };
        for part in 0..STEPS {
            let character = record.characters[part];
            if character == CHARACTER_NONE {
                break;
            }
            let Some(member) = self.member_place_of.get(usize::from(character)).copied() else {
                continue;
            };
            let index = usize::from(member);
            if index >= MEMBERS {
                continue;
            }
            self.member_ready[index] = false;
            self.fighters.member_orders[index].menu = MENU_NONE;
            let tenths = if part == 0 { 0 } else { record.waits[part] };
            self.wait_after_technique(member, tenths, part == 0);
        }
    }
}

const _: () = {
    let _ = FIGHTER_NONE;
};

#[cfg(test)]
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
    fn menus_waits_and_technique_restarts_work() {
        let mut state = BattleState::default();
        state.battle_give_all_menus();
        assert!(state.member_ready[0]);
        assert_eq!(state.fighters.member_orders[0].menu, MENU_ANSWERED);
        state.clocks[TIMER_TURN][0].length = 50;
        state.clocks[TIMER_TURN][0].left = 50;
        state.fighters.fighters[0].states[ROW_HELP] = 0x80;
        state.battle_speed_states_on_wait(0);
        assert_eq!(state.clocks[TIMER_TURN][0].left, 25);
        assert_eq!(state.fighters.gauge_wait_shown[0], 25);

        let technique = TechniqueRecord {
            characters: [0, 1, CHARACTER_NONE],
            waits: [0, 5, 0],
            ..TechniqueRecord::default()
        };
        state.turn_action = 0;
        state.member_place_of[0] = 0;
        state.member_place_of[1] = 1;
        state.member_ready[0] = true;
        state.member_ready[1] = true;
        state.clocks[TIMER_TURN][0].length = 40;
        state.clocks[TIMER_TURN][1].length = 40;
        state.battle_restart_gauges_after_tech(&[technique]);
        assert!(!state.member_ready[0]);
        assert!(!state.member_ready[1]);
        assert_eq!(state.clocks[TIMER_TURN][0].left, 20);
        assert_eq!(state.clocks[TIMER_TURN][1].left, 60);
        let mut host = Host;
        let _ = state.battle_can_take_part(0);
        state.battle_take_menu_from_member(0, &mut host);
        state.battle_close_all_menus(&mut host);
    }

    #[test]
    fn first_participant_wait_is_never_lengthened_by_technique() {
        let mut state = BattleState::default();
        let technique = TechniqueRecord {
            characters: [0, 1, CHARACTER_NONE],
            waits: [9, 9, 0],
            ..TechniqueRecord::default()
        };
        state.turn_action = 0;
        state.member_place_of[0] = 0;
        state.member_place_of[1] = 1;
        state.clocks[TIMER_TURN][0].length = 40;
        state.clocks[TIMER_TURN][1].length = 40;
        state.fighters.gauge_wait_shown[0] = 77;
        state.battle_restart_gauges_after_tech(&[technique]);
        assert_eq!(state.clocks[TIMER_TURN][0].left, 40);
        assert_eq!(state.fighters.gauge_wait_shown[0], 40);
        assert_eq!(state.fighters.gauge_length_shown[0], 40);
        assert_eq!(state.clocks[TIMER_TURN][1].left, 76);
    }
}
