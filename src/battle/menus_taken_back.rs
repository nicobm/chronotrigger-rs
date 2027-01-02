//! `menus_taken_back.c`: taking orders and turns from members who cannot act.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN};
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::state::{
    AILMENTS_CANNOT_ACT, BattleState, MENU_NONE, ORDER_NONE, ROW_BARRIERS, STATE_BERSERK,
};

impl BattleState {
    /// `BattleCanTakePart`: whether a member can act as told.
    #[must_use]
    pub fn battle_can_take_part(&self, member: u8) -> bool {
        let Some(who) = self.fighters.fighters.get(usize::from(member)) else {
            return false;
        };
        who.states[ROW_FALLEN] & STATE_FALLEN == 0
            && who.states_of(ROW_BARRIERS) & STATE_BERSERK == 0
            && who.states[ROW_AILMENTS] & AILMENTS_CANNOT_ACT == 0
    }

    fn take_order_back(&mut self, member: u8) {
        let index = usize::from(member);
        self.battle_give_back_chosen_item(member);
        if let Some(order) = self.fighters.member_orders.get_mut(index) {
            order.menu = MENU_NONE;
            order.kind = ORDER_NONE;
            order.partners = [FIGHTER_NONE; 2];
        }
        if let Some(ready) = self.member_ready.get_mut(index) {
            *ready = false;
        }
        let wait = &mut self.clocks[crate::battle::state::TIMER_TURN][index];
        let length = wait.length;
        wait.left = length;
        wait.runs = false;
        wait.ran_out = false;
        self.fighters.gauge_wait_shown[index] = length;
        self.fighters.gauge_length_shown[index] = length;
    }

    /// `BattlePartnersActed`: takes the order and turn from every marked member.
    pub fn battle_partners_acted(
        &mut self,
        marked: &[bool; MEMBERS],
        closes: bool,
        host: &mut dyn BattleHost,
    ) {
        for member in 0..MEMBERS {
            if !marked[member] || (closes && !self.member_ready[member]) {
                continue;
            }
            self.take_order_back(member as u8);
            if closes {
                host.battle_gfx_may_not_choose(self, member as u8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::flow::Flow;

    struct Host {
        closed: Vec<u8>,
    }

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
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, member: u8) {
            self.closed.push(member);
        }
    }

    #[test]
    fn unable_members_lose_orders_and_ready_members_are_cleared() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].states[ROW_AILMENTS] = AILMENTS_CANNOT_ACT;
        state.fighters.member_orders[0].partners = [1, FIGHTER_NONE];
        state.member_ready[0] = true;
        state.clocks[crate::battle::state::TIMER_TURN][0].length = 30;
        assert!(!state.battle_can_take_part(0));
        assert!(state.battle_can_take_part(1));
        let mut host = Host { closed: vec![] };
        state.battle_partners_acted(&[true, false, false], true, &mut host);
        assert_eq!(state.fighters.member_orders[0].partners, [FIGHTER_NONE; 2]);
        assert!(!state.member_ready[0]);
        assert_eq!(state.clocks[crate::battle::state::TIMER_TURN][0].left, 30);
        assert_eq!(host.closed, vec![0]);
    }
}
