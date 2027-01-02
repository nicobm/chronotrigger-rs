//! `shared_tech_partners.c`: dropping orders whose shared technique lost a partner.

use crate::btlgfx::figures::MEMBERS;
use crate::battle::host::BattleHost;
use crate::battle::state::BattleState;

impl BattleState {
    /// `BattleDropOrdersWithoutPartner`.
    pub fn battle_drop_orders_without_partner(&mut self, host: &mut dyn BattleHost) {
        let mut marked = [false; MEMBERS];
        for member in 0..MEMBERS {
            let mut group = [false; MEMBERS];
            group[member] = true;
            for &partner in &self.fighters.member_orders[member].partners {
                if usize::from(partner) < MEMBERS {
                    group[usize::from(partner)] = true;
                }
            }
            let mut off = false;
            for (i, &in_group) in group.iter().enumerate() {
                off |= in_group && !self.battle_can_take_part(i as u8);
            }
            for (i, &in_group) in group.iter().enumerate() {
                marked[i] |= off && in_group;
            }
        }
        self.battle_partners_acted(&marked, true, host);
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::ROW_AILMENTS;
    use crate::battle::state::{AILMENTS_CANNOT_ACT, BattleState};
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
    fn missing_partner_clears_shared_orders() {
        let mut state = BattleState::default();
        state.fighters.member_orders[0].partners = [1, 0xFF];
        state.fighters.member_orders[1].partners = [0, 0xFF];
        state.member_ready[0] = true;
        state.member_ready[1] = true;
        state.fighters.fighters[1].states[ROW_AILMENTS] = AILMENTS_CANNOT_ACT;
        let mut host = Host { closed: vec![] };
        state.battle_drop_orders_without_partner(&mut host);
        assert_eq!(state.fighters.member_orders[0].partners, [0xFF, 0xFF]);
        assert!(!state.member_ready[0]);
        assert!(!state.member_ready[1]);
        assert_eq!(host.closed, vec![0, 1]);
    }
}
