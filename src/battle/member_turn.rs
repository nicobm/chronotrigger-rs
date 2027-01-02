//! `member_turn.c`: a member's turn: the order given in the menu is carried out and forgotten.

use crate::btlgfx::action_actors::BattleAction;
use crate::btlgfx::battle_state::{ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    ACTION_ATTACK, ACTION_ITEM, ACTION_TECHNIQUE, BattleState, MESSAGE_ITEM,
    MESSAGE_NOTHING_TO_STEAL, ORDER_ATTACK, ORDER_ITEM, ORDER_NONE, ORDER_TECHNIQUE,
    PLAIN_TECHNIQUES, THEFT_ITEM, THEFT_NOTHING_LEFT, TIMER_TURN, is_enemy,
};
use crate::data::tables::items::{
    CHARACTER_NONE, FIRST_USED_ITEM, STEPS, USE_CURES, USE_GIVES_STATE, USE_HEALS,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::Game;

#[derive(Clone, Copy, Default)]
struct TechKeep {
    message: u8,
}

impl BattleState {
    fn mark_who_takes_part(&self, member: u8) -> [bool; MEMBERS] {
        let mut marked = [false; MEMBERS];
        let index = usize::from(member);
        if index < MEMBERS {
            marked[index] = true;
        }
        for &partner in self
            .fighters
            .member_orders
            .get(index)
            .map_or(&[FIGHTER_NONE; 2], |order| &order.partners)
        {
            if usize::from(partner) < MEMBERS {
                marked[usize::from(partner)] = true;
            }
        }
        marked
    }

    fn order_member_picture(&mut self, actor: u8, kind: u8, number: u8) {
        self.battle_action = BattleAction {
            actor,
            kind,
            number,
            partners: [FIGHTER_NONE; 2],
            ..BattleAction::default()
        };
        self.chosen_targets = self.turn_targets;
        self.battle_order_main_target();
        self.battle_order_other_targets();
    }

    fn end_member_action(&mut self) {
        if is_enemy(self.chosen_targets.fighters[0]) {
            self.answers_due = true;
        }
        self.clear_shown_results();
    }

    fn item_effect(&mut self, item_uses: &[crate::data::tables::items::ItemUse], draw: BattleDraw<'_>) {
        let Some(item) = item_uses.get(usize::from(self.turn_action)).copied() else {
            return;
        };
        if item.kind & USE_HEALS != 0 {
            self.battle_item_heal(item_uses, draw);
        } else if item.kind & USE_CURES != 0 {
            self.battle_item_cure(item_uses, draw);
        } else if item.kind & USE_GIVES_STATE != 0 {
            self.battle_item_state(item_uses);
        }
    }

    fn use_item(
        &mut self,
        member: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const START: u16 = 0;
        const AIMS: u16 = 1;
        const SHOWS: u16 = 2;
        let (mut at, keep) = chain.enter::<()>();
        let index = usize::from(member);
        let flow = 'flow: loop {
            match at {
                START => {
                    let order = self.fighters.member_orders[index];
                    self.turn_kind = ACTION_ITEM;
                    self.turn_action = order.number.wrapping_sub(FIRST_USED_ITEM as u8);
                    self.turn_targets = crate::battle::target_lists::target_alone(order.target);
                    self.chosen_target = order.target;
                    self.action_failed = false;
                    at = AIMS;
                }
                AIMS => {
                    if self.battle_choose_action_targets(chain, host, game, tables, draw) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    if self.action_failed {
                        break 'flow flow_done();
                    }
                    let number = self.turn_action.wrapping_add(FIRST_USED_ITEM as u8);
                    self.order_member_picture(self.turn_actor, ACTION_ITEM, number);
                    self.item_effect(tables.item_uses, draw);
                    at = SHOWS;
                }
                SHOWS => {
                    if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    self.end_member_action();
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    fn pay_for_technique(&mut self, record: &crate::data::tables::items::TechniqueRecord) {
        for part in 0..STEPS {
            let character = record.characters[part];
            if character == CHARACTER_NONE {
                break;
            }
            self.battle_pay_mp(character, record.costs[part]);
        }
    }

    fn theft_message(&mut self) -> Option<u8> {
        if self.theft_outcome == THEFT_NOTHING_LEFT {
            Some(MESSAGE_NOTHING_TO_STEAL)
        } else if self.theft_outcome == THEFT_ITEM {
            self.message_values.item = self.stolen_item;
            Some(MESSAGE_ITEM)
        } else {
            None
        }
    }

    fn show_won_items(&mut self) {
        for member in 0..MEMBERS {
            if self.fighters.items_won[member].item != 0 {
                self.fighters.item_won_waits[member] = true;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn use_technique(
        &mut self,
        member: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const START: u16 = 0;
        const AIMS: u16 = 1;
        const SHOWS: u16 = 2;
        const SAYS: u16 = 3;
        const SAID: u16 = 4;
        let (mut at, mut k) = chain.enter::<TechKeep>();
        let index = usize::from(member);
        let flow = 'flow: loop {
            match at {
                START => {
                    let order = self.fighters.member_orders[index];
                    self.turn_kind = ACTION_TECHNIQUE;
                    self.turn_action = order.number;
                    self.turn_targets = crate::battle::target_lists::target_alone(order.target);
                    self.chosen_target = order.target;
                    self.action_failed = false;
                    at = AIMS;
                }
                AIMS => {
                    if self.battle_choose_action_targets(chain, host, game, tables, draw) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    if self.action_failed {
                        break 'flow flow_done();
                    }
                    let Some(record) = tables.techniques.get(usize::from(self.turn_action)).copied()
                    else {
                        break 'flow flow_done();
                    };
                    let actor = self
                        .member_place_of
                        .get(usize::from(record.characters[0]))
                        .copied()
                        .unwrap_or(FIGHTER_NONE);
                    self.order_member_picture(actor, ACTION_TECHNIQUE, self.turn_action);
                    if !self.battle_member_technique(game, tables, draw) {
                        break 'flow flow_done();
                    }
                    self.pay_for_technique(&record);
                    at = SHOWS;
                }
                SHOWS => {
                    if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    if let Some(message) = self.theft_message() {
                        k.message = message;
                        at = SAYS;
                    } else {
                        at = SAID;
                    }
                }
                SAYS | SAID => {
                    if at == SAYS {
                        if host.battle_gfx_message(self, game, k.message) == Flow::Waits {
                            break 'flow flow_wait();
                        }
                        self.show_won_items();
                    }
                    self.end_member_action();
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        if flow == Flow::Waits {
            chain.leave(at, k, flow)
        } else {
            self.battle_restart_gauges_after_tech(tables.techniques);
            self.battle_forget_order(member);
            chain.leave(at, k, flow)
        }
    }

    /// `BattleMemberTurn`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_member_turn(
        &mut self,
        member: u8,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const START: u16 = 0;
        const ATTACKS: u16 = 1;
        const USES_ITEM: u16 = 2;
        const USES_TECHNIQUE: u16 = 3;
        const ENDS: u16 = 4;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: {
            if at == START {
                self.turn_actor = member;
                let marked = self.mark_who_takes_part(member);
                for i in 0..MEMBERS {
                    if marked[i] && !self.battle_can_take_part(i as u8) {
                        self.battle_partners_acted(&marked, false, host);
                        break 'flow flow_done();
                    }
                }
                let order = self.fighters.member_orders[usize::from(member)];
                if order.kind == ORDER_ATTACK {
                    self.turn_targets = crate::battle::target_lists::target_alone(order.target);
                }
                at = match order.kind {
                    ORDER_NONE => ENDS,
                    ORDER_ATTACK => ATTACKS,
                    ORDER_TECHNIQUE => USES_TECHNIQUE,
                    ORDER_ITEM => USES_ITEM,
                    _ => ENDS,
                };
            }
            if at == USES_TECHNIQUE {
                let result =
                    self.use_technique(member, chain, host, game, tables, draw);
                break 'flow if result == Flow::Waits { flow_wait() } else { flow_done() };
            }
            if at == ATTACKS {
                let result = self.battle_member_attack(chain, host, game, tables, draw);
                if result == Flow::Waits {
                    break 'flow flow_wait();
                }
            } else if at == USES_ITEM {
                let result = self.use_item(member, chain, host, game, tables, draw);
                if result == Flow::Waits {
                    break 'flow flow_wait();
                }
            }
            self.battle_end_member_turn(member);
            flow_done()
        };
        chain.leave(at, keep, flow)
    }

    /// `BattleEndMemberTurn`.
    pub fn battle_end_member_turn(&mut self, member: u8) {
        let index = usize::from(member);
        let length = self.clocks[TIMER_TURN][index].length;
        self.clocks[TIMER_TURN][index].left = length;
        self.clocks[TIMER_TURN][index].ran_out = false;
        self.battle_speed_states_on_wait(member);
        self.battle_forget_order(member);
    }

    fn forget_kind(&mut self, member: u8) {
        if let Some(order) = self.fighters.member_orders.get_mut(usize::from(member)) {
            order.kind = ORDER_NONE;
            order.partners = [FIGHTER_NONE; 2];
        }
    }

    /// `BattleForgetOrder`.
    pub fn battle_forget_order(&mut self, member: u8) {
        let index = usize::from(member);
        let partners = self
            .fighters
            .member_orders
            .get(index)
            .map_or([FIGHTER_NONE; 2], |order| order.partners);
        for partner in partners {
            if usize::from(partner) < MEMBERS {
                self.forget_kind(partner);
            }
        }
        self.forget_kind(member);
        self.turn_actor = member;
        if let Some(order) = self.fighters.member_orders.get_mut(index) {
            order.target = 0;
            order.number = 0;
        }
    }

    /// `BattleMemberAttack`.
    pub fn battle_member_attack(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const WORKS_OUT: u16 = 0;
        const SHOWS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let flow = 'flow: {
            if at == WORKS_OUT {
                self.turn_kind = ACTION_ATTACK;
                let first = self.turn_targets.fighters[0];
                self.turn_targets = crate::battle::target_lists::target_alone(first);
                self.action_failed = false;
                self.order_member_picture(self.turn_actor, ACTION_ATTACK, 0);
                let actor = usize::from(self.turn_actor);
                if self
                    .who_stands
                    .get(actor)
                    .copied()
                    .unwrap_or(WHO_NONE)
                    == WHO_NONE
                {
                    break 'flow flow_done();
                }
                self.turn_action = PLAIN_TECHNIQUES
                    .wrapping_add(self.who_stands[actor]);
                if !self.battle_member_technique(game, tables, draw) {
                    break 'flow flow_done();
                }
                at = SHOWS;
            }
            if self.battle_show_action_and_settle(chain, host, game) == Flow::Waits {
                break 'flow flow_wait();
            }
            self.end_member_action();
            flow_done()
        };
        chain.leave(at, keep, flow)
    }
}

const _: () = {
    let _ = (FIGHTERS, ROW_FALLEN, STATE_FALLEN, ORDER_NONE);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::rules_tables::{BattleDraw, BattleTables};
    use crate::battle::state::BattleState;
    use crate::btlgfx::figures::FIRST_ENEMY;
    use crate::data::tables::items::{
        ADDED_EFFECTS, AddedEffect, AttackStep, EnemyLoot, ItemFacts, ItemUse, TechniqueRecord,
    };
    use crate::system::flow::Flow;
    use crate::system::game::Game;

    struct Host {
        waits: bool,
    }
    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            if self.waits {
                self.waits = false;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn member_turn_runs_attack_and_forgets_order() {
        let mut state = BattleState::default();
        state.turn_actor = 0;
        state.who_stands[0] = 0;
        state.who_takes_part[0] = 0;
        state.member_place_of[0] = 0;
        state.who_stands[FIRST_ENEMY] = 1;
        state.fighters.fighters[0].now.power = 20;
        state.fighters.fighters[FIRST_ENEMY].hp = 100;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 100;
        state.fighters.member_orders[0].kind = ORDER_ATTACK;
        state.fighters.member_orders[0].target = FIRST_ENEMY as u8;
        state.clocks[TIMER_TURN][0].length = 50;
        let steps = vec![AttackStep {
            kind: 3,
            always_hits: true,
            strength_kind: 1,
            power: 2,
            accuracy_field: crate::battle::state::FIELD_ACCURACY,
            evasion_field: crate::battle::state::FIELD_EVASION,
            defence_field: crate::battle::state::FIELD_STAMINA,
            ..AttackStep::default()
        }; 69];
        let mut techniques = vec![TechniqueRecord::default(); 124];
        techniques[PLAIN_TECHNIQUES as usize] = TechniqueRecord {
            characters: [0, 0xff, 0xff],
            steps: [0, 0xff, 0xff],
            plain: true,
            ..TechniqueRecord::default()
        };
        let effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        let loot = vec![EnemyLoot::default(); 256];
        let facts = vec![ItemFacts::default(); 242];
        let uses = vec![ItemUse::default(); 10];
        let tables = BattleTables {
            attack_steps: &steps,
            techniques: &techniques,
            added_effects: &effects,
            enemy_loot: &loot,
            item_facts: &facts,
            item_uses: &uses,
            ..BattleTables::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        let mut game = Game::default();
        let mut host = Host { waits: true };
        let mut chain = FlowChain::new();
        // The attack flow waits in the display once; the outer routine waits with it.
        let flow = state.battle_member_turn(0, &mut chain, &mut host, &mut game, &tables, draw);
        assert_eq!(flow, Flow::Waits);
        let flow = state.battle_member_turn(0, &mut chain, &mut host, &mut game, &tables, draw);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.turn_actor, 0);
        assert_eq!(state.fighters.member_orders[0].kind, ORDER_NONE);
        assert_eq!(state.fighters.member_orders[0].target, 0);
        assert_eq!(state.fighters.member_orders[0].number, 0);
        assert_eq!(state.clocks[TIMER_TURN][0].left, 50);
        assert!(state.point_changes[0][FIRST_ENEMY].loss == 0);
    }
}
