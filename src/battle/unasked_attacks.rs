//! `unasked_attacks.c`: blows that nobody ordered: berserk and confused members, and answers to an attack.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, MEMBERS};
use crate::battle::host::BattleHost;
use crate::battle::rules_tables::{BattleDraw, BattleTables};
use crate::battle::state::{
    AILMENTS_CANNOT_ACT, BattleState, ROW_BARRIERS, STATE_BERSERK, STATE_BLIND, STATE_CONFUSED,
    STATE_LOCKED, is_member,
};
use crate::battle::target_lists::target_alone;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use crate::system::game::Game;

#[derive(Clone, Copy, Default)]
struct AnswerKeep {
    place: u8,
}

impl BattleState {
    fn anybody(&mut self, first: u8, but: u8, draw: BattleDraw<'_>) -> u8 {
        const NOBODY: u8 = 0xFF;
        let first_index = usize::from(first);
        let any = (first_index..FIGHTERS).any(|fighter| {
            fighter as u8 != but
                && self
                    .who_stands
                    .get(fighter)
                    .copied()
                    .unwrap_or(WHO_NONE)
                    != WHO_NONE
        });
        if !any {
            // Original drew again until somebody standing came out; with
            // nobody there it would never end, so end here instead.
            return FIGHTER_NONE;
        }
        // Original bug: drew from the whole range and tried again for each
        // empty place, instead of drawing once from those who stood. A table
        // that never reaches a standing place would hang the original; stop
        // after one full turn of its 256 bytes instead.
        let mut tries = 0usize;
        loop {
            tries += 1;
            if tries > 256 {
                return FIGHTER_NONE;
            }
            let drawn = if first == crate::btlgfx::figures::FIRST_ENEMY as u8 {
                self.battle_random_between(FIGHTERS as u16, first, draw.setup, draw.numbers)
            } else {
                self.battle_random_between(FIGHTERS as u16, 0, draw.setup, draw.numbers)
            };
            if drawn != NOBODY
                && drawn != but
                && drawn < FIGHTERS as u8
                && self
                    .who_stands
                    .get(usize::from(drawn))
                    .copied()
                    .unwrap_or(WHO_NONE)
                    != WHO_NONE
            {
                return drawn;
            }
        }
    }

    /// `BattleActOnItsOwn`.
    #[allow(clippy::too_many_arguments)]
    pub fn battle_act_on_its_own(
        &mut self,
        member: u8,
        acted: &mut bool,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const LOOK: u16 = 0;
        const STRIKES: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        let index = usize::from(member);
        let flow = 'flow: loop {
            match at {
                LOOK => {
                    *acted = false;
                    let Some(fighter) = self.fighters.fighters.get(index).copied() else {
                        break 'flow flow_done();
                    };
                    let target = if fighter.states_of(ROW_BARRIERS) & STATE_BERSERK != 0 {
                        self.anybody(crate::btlgfx::figures::FIRST_ENEMY as u8, FIGHTER_NONE, draw)
                    } else if fighter.states[ROW_AILMENTS] & STATE_CONFUSED != 0 {
                        self.anybody(0, member, draw)
                    } else {
                        break 'flow flow_done();
                    };
                    *acted = true;
                    if target == FIGHTER_NONE {
                        break 'flow flow_done();
                    }
                    self.turn_actor = member;
                    self.turn_targets = target_alone(target);
                    at = STRIKES;
                }
                STRIKES => {
                    if self.battle_member_attack(chain, host, game, tables, draw) == Flow::Waits {
                        break 'flow flow_wait();
                    }
                    break 'flow flow_done();
                }
                _ => break 'flow flow_done(),
            }
        };
        chain.leave(at, keep, flow)
    }

    fn will_answer(&mut self, member: u8, draw: BattleDraw<'_>) -> bool {
        const UNABLE: u8 = AILMENTS_CANNOT_ACT | STATE_LOCKED | STATE_BLIND;
        let index = usize::from(member);
        let Some(fighter) = self.fighters.fighters.get(index).copied() else {
            return false;
        };
        if self
            .who_stands
            .get(index)
            .copied()
            .unwrap_or(WHO_NONE)
            == WHO_NONE
            || fighter.states[ROW_FALLEN] & STATE_FALLEN != 0
            || fighter.states[ROW_AILMENTS] & UNABLE != 0
            || fighter.gear.answer_chance == 0
        {
            return false;
        }
        self.battle_random_between(100, 0, draw.setup, draw.numbers) < fighter.gear.answer_chance
    }

    /// `BattleAnswerAttack`.
    pub fn battle_answer_attack(
        &mut self,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &mut Game,
        tables: &BattleTables<'_>,
        draw: BattleDraw<'_>,
    ) -> Flow {
        const LOOK: u16 = 0;
        const STRIKES: u16 = 1;
        let (mut at, mut k) = chain.enter::<AnswerKeep>();
        if !self.party_may_answer {
            return chain.leave(at, k, flow_done());
        }
        let flow = 'flow: {
            while usize::from(k.place) < usize::from(self.fighters_struck.count) {
                if at == LOOK {
                    let member = self
                        .fighters_struck
                        .fighters
                        .get(usize::from(k.place))
                        .copied()
                        .unwrap_or(FIGHTER_NONE);
                    if !is_member(member) || !self.will_answer(member, draw) {
                        k.place = k.place.wrapping_add(1);
                        continue;
                    }
                    self.turn_actor = member;
                    self.turn_targets = target_alone(self.turn_attacker);
                    at = STRIKES;
                }
                if self.battle_member_attack(chain, host, game, tables, draw) == Flow::Waits {
                    break 'flow flow_wait();
                }
                at = LOOK;
                let target = self.turn_targets.fighters[0];
                if self
                    .fighters
                    .fighters
                    .get(usize::from(target))
                    .is_some_and(|who| who.states[ROW_FALLEN] & STATE_FALLEN != 0)
                {
                    break;
                }
                k.place = k.place.wrapping_add(1);
            }
            self.party_may_answer = false;
            flow_done()
        };
        chain.leave(at, k, flow)
    }
}

const _: () = {
    let _ = MEMBERS;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::btlgfx::figures::FIRST_ENEMY;
    use crate::data::tables::items::{AttackStep, EnemyLoot, ItemFacts, ItemUse, TechniqueRecord, ADDED_EFFECTS, AddedEffect};
    use crate::system::game::Game;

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
        fn battle_enter_points(&mut self, state: &mut BattleState) {
            state.clear_results();
        }
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
    }

    #[test]
    fn berserk_and_confused_members_act_on_their_own() {
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.who_takes_part[0] = 0;
        state.member_place_of[0] = 0;
        state.who_stands[1] = 1;
        state.who_stands[FIRST_ENEMY] = 2;
        state.fighters.fighters[0].states[ROW_BARRIERS] = STATE_BERSERK;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_CONFUSED;
        state.fighters.fighters[0].now.power = 10;
        state.fighters.fighters[FIRST_ENEMY].hp = 50;
        state.fighters.fighters[FIRST_ENEMY].hp_most = 50;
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
        techniques[crate::battle::state::PLAIN_TECHNIQUES as usize] = TechniqueRecord {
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
        let mut host = Host;
        let mut game = Game::default();
        let mut chain = FlowChain::new();
        let mut acted = false;
        assert_eq!(
            state.battle_act_on_its_own(0, &mut acted, &mut chain, &mut host, &mut game, &tables, draw),
            Flow::Done
        );
        assert!(acted);
        assert_eq!(state.turn_actor, 0);
        assert_eq!(state.turn_targets.fighters[0], FIRST_ENEMY as u8);
        state.party_may_answer = true;
        state.fighters_struck.fighters[0] = 0;
        state.fighters_struck.count = 1;
        state.turn_attacker = FIRST_ENEMY as u8;
        state.fighters.fighters[0].gear.answer_chance = 100;
        let mut chain = FlowChain::new();
        assert_eq!(
            state.battle_answer_attack(&mut chain, &mut host, &mut game, &tables, draw),
            Flow::Done
        );
        assert!(!state.party_may_answer);
    }

    #[test]
    fn berserk_member_redraws_over_empty_places_like_original() {
        let mut state = BattleState::default();
        state.who_stands[crate::btlgfx::figures::FIRST_ENEMY + 2] = 3;
        state.fighters.fighters[0].states[crate::battle::state::ROW_BARRIERS] = STATE_BERSERK;
        state.who_stands[0] = 0;
        let numbers = vec![0u8, 2u8, 0u8];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        // first draw 3 (empty), second draw 3+2 = 5 (enemy place 2, stands)
        let found = state.anybody(crate::btlgfx::figures::FIRST_ENEMY as u8, FIGHTER_NONE, draw);
        assert_eq!(found, (crate::btlgfx::figures::FIRST_ENEMY + 2) as u8);
        assert_eq!(state.draw_place, 2);
    }
}
