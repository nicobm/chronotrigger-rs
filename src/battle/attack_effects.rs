//! `attack_effects.c`: added effects on attack damage and states.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::state::{
    Attack, BattleState, ELEMENT_DOES_GOOD, ELEMENT_FIGURE, ELEMENT_USUAL, ELEMENT_WEAKER,
    KIND_HARD_TO_FELL, MOST_DAMAGE, ROW_AILMENTS, STATE_ASLEEP, STATE_CONFUSED, STATE_POISONED,
    STATE_SLOW, STATE_STOPPED, fighter_field,
};
use crate::data::tables::items::AddedEffect;
use crate::system::game::Game;

const EFFECT_NONE: u8 = 0;
const EFFECT_CRITICAL: u8 = 1;
const EFFECT_SCALE: u8 = 2;
const EFFECT_AGAINST_KIND: u8 = 3;
const EFFECT_FOR_THE_FALLEN: u8 = 4;
const EFFECT_BY_CLOCK: u8 = 5;
const EFFECT_RANDOM_STATE: u8 = 6;
const EFFECT_STATE_FOR_KIND: u8 = 7;
const EFFECT_STATE: u8 = 8;
const EFFECT_ALL_BUT_ONE: u8 = 9;
const EFFECT_ELEMENT: u8 = 10;
const EFFECT_SCALE_AND_ELEMENT: u8 = 11;
const EFFECT_BETTER_LOOT: u8 = 12;
const EFFECT_HALVE_LIFE: u8 = 13;
const EFFECT_CLEAR_BITS: u8 = 14;
const EFFECT_LAST_FIGURE: u8 = 15;
const EFFECT_FELLS_ATTACKER: u8 = 16;
const EFFECT_FELLS_TARGET: u8 = 17;
const EFFECT_FELL: u8 = 18;
const EFFECT_CRITICAL_DOUBLED: u8 = 19;
const EFFECT_CRITICAL_MOST: u8 = 20;

fn tenth_of(number: u32) -> u32 {
    let mut share = number >> 6;
    let mut tenth = (number >> 3) - share;
    share >>= 1;
    tenth -= share;
    tenth - (share >> 3)
}

impl BattleState {
    fn works_by_chance(&mut self, effect: &AddedEffect, setup: u8, numbers: &[u8]) -> bool {
        self.battle_random_between(100, 0, setup, numbers) <= effect.chance
    }

    fn critical(
        &mut self,
        attack: &mut Attack,
        effect: &AddedEffect,
        setup: u8,
        numbers: &[u8],
    ) {
        let chance = self
            .fighters
            .fighters
            .get(usize::from(attack.actor))
            .map_or(0, |who| who.gear.critical_chance);
        if self.battle_random_between_aside(100, 0, setup, numbers) <= chance {
            attack.points = attack.points.wrapping_mul(u32::from(effect.times));
            self.battle_action.critical = true;
            self.critical_struck = true;
        }
    }

    fn for_the_fallen(&mut self, attack: &mut Attack) {
        let mut times = 1u32;
        for &who in self.who_stands.iter().take(MEMBERS) {
            times += u32::from(who == WHO_NONE);
        }
        attack.points = attack.points.wrapping_mul(times);
    }

    fn by_clock(&self, attack: &mut Attack, game: &Game) {
        let points = attack.points;
        match game.time.seconds % 10 {
            0 => attack.points = tenth_of(points),
            1 | 2 => attack.points = points / 2,
            7 | 8 => attack.points = points * 2,
            9 => attack.points = points * 3,
            _ => {}
        }
    }

    fn random_state(
        &mut self,
        attack: &Attack,
        setup: u8,
        numbers: &[u8],
    ) {
        const LAST: u8 = 100;
        let drawn = self.battle_random_between(101, 0, setup, numbers);
        let mut state = STATE_POISONED;
        if drawn < 40 {
            state = STATE_CONFUSED;
        } else if drawn < 65 {
            state = STATE_STOPPED;
        } else if drawn < 90 {
            state = STATE_ASLEEP;
        } else if drawn == LAST {
            state = STATE_POISONED | STATE_SLOW | STATE_CONFUSED;
        }
        self.battle_give_state(attack.target, ROW_AILMENTS as u8, state);
    }

    fn give_state(
        &mut self,
        attack: &Attack,
        effect: &AddedEffect,
        to_all: bool,
        setup: u8,
        numbers: &[u8],
    ) {
        let enemy_kind = self
            .fighters
            .fighters
            .get(usize::from(attack.target))
            .map_or(0, |who| who.enemy_kind);
        if self.works_by_chance(effect, setup, numbers)
            && (to_all || enemy_kind & effect.kinds != 0)
        {
            self.battle_give_state(attack.target, ROW_AILMENTS as u8, effect.bits);
        }
    }

    fn by_element(&mut self, attack: &mut Attack) {
        let Some(figures) = self
            .fighters
            .fighters
            .get(usize::from(attack.target))
            .map(|who| who.elements)
        else {
            return;
        };
        for (element, raw) in figures.iter().copied().enumerate() {
            if attack.note.elements & (0x80 >> element) != 0 {
                let mut figure = raw & ELEMENT_FIGURE;
                if raw & ELEMENT_DOES_GOOD != 0 {
                    attack.does_good = true;
                }
                if raw & ELEMENT_WEAKER != 0 {
                    figure = figure.wrapping_sub(2);
                }
                attack.points = if figure == 0 {
                    0
                } else {
                    attack.points * ELEMENT_USUAL / u32::from(figure)
                };
                return;
            }
        }
    }

    fn fell_target(&mut self, target: u8) {
        let index = usize::from(target);
        if let Some(who) = self.fighters.fighters.get_mut(index) {
            who.hp = 0;
        }
        if index >= FIRST_ENEMY {
            self.fighters.any_enemy_falls = true;
            if let Some(slot) = self.fighters.enemy_falls.get_mut(index - FIRST_ENEMY) {
                *slot = true;
            }
        }
    }

    fn take_off_the_picture(&mut self, fighter: u8) {
        if let Some(slot) = self
            .battle_action
            .other_targets
            .get_mut(usize::from(fighter))
        {
            *slot = false;
        }
        if self.battle_action.main_target != fighter {
            return;
        }
        self.battle_action.main_target = FIGHTER_NONE;
        for other in 0..FIGHTERS {
            if self.battle_action.other_targets[other] {
                self.battle_action.other_targets[other] = false;
                self.battle_action.main_target = other as u8;
                return;
            }
        }
        self.battle_action.second_look = true;
    }

    fn fell_by_chance(
        &mut self,
        attack: &mut Attack,
        effect: &AddedEffect,
        setup: u8,
        numbers: &[u8],
    ) {
        let hard = self
            .fighters
            .fighters
            .get(usize::from(attack.target))
            .is_some_and(|who| who.kind_bits & KIND_HARD_TO_FELL != 0);
        let works = self.works_by_chance(effect, setup, numbers);
        if !hard && works {
            if let Some(who) = self.fighters.fighters.get_mut(usize::from(attack.target)) {
                who.hp = 0;
            }
            return;
        }
        attack.points = 0;
        self.take_off_the_picture(attack.target);
    }

    fn run_effect(
        &mut self,
        attack: &mut Attack,
        number: u8,
        game: &Game,
        added_effects: &[AddedEffect],
        setup: u8,
        numbers: &[u8],
    ) {
        let Some(effect) = added_effects.get(usize::from(number)).copied() else {
            return;
        };
        let actor_index = usize::from(attack.actor);
        let target_index = usize::from(attack.target);
        match effect.kind {
            EFFECT_NONE | EFFECT_BETTER_LOOT => {}
            EFFECT_CRITICAL => self.critical(attack, &effect, setup, numbers),
            EFFECT_AGAINST_KIND => {
                let matches = self
                    .fighters
                    .fighters
                    .get(target_index)
                    .is_some_and(|who| who.enemy_kind & effect.kinds != 0);
                if matches {
                    attack.points = attack
                        .points
                        .wrapping_mul(u32::from(effect.times))
                        / u32::from(effect.over.max(1));
                }
            }
            EFFECT_SCALE | EFFECT_SCALE_AND_ELEMENT => {
                attack.points = attack
                    .points
                    .wrapping_mul(u32::from(effect.times))
                    / u32::from(effect.over.max(1));
                if effect.kind == EFFECT_SCALE_AND_ELEMENT {
                    self.by_element(attack);
                }
            }
            EFFECT_FOR_THE_FALLEN => self.for_the_fallen(attack),
            EFFECT_BY_CLOCK => self.by_clock(attack, game),
            EFFECT_RANDOM_STATE => self.random_state(attack, setup, numbers),
            EFFECT_STATE_FOR_KIND => {
                self.give_state(attack, &effect, false, setup, numbers);
            }
            EFFECT_STATE => self.give_state(attack, &effect, true, setup, numbers),
            EFFECT_ALL_BUT_ONE => {
                if self.works_by_chance(&effect, setup, numbers) {
                    let hp = self
                        .fighters
                        .fighters
                        .get(target_index)
                        .map_or(0, |who| u32::from(who.hp));
                    attack.points = if hp == 0 { 0 } else { hp - 1 };
                    self.barriers_passed = true;
                }
            }
            EFFECT_ELEMENT => self.by_element(attack),
            EFFECT_HALVE_LIFE => {
                let hard = self
                    .fighters
                    .fighters
                    .get(target_index)
                    .is_some_and(|who| who.kind_bits & KIND_HARD_TO_FELL != 0);
                if !hard && self.works_by_chance(&effect, setup, numbers) {
                    let hp = self
                        .fighters
                        .fighters
                        .get(target_index)
                        .map_or(0, |who| u32::from(who.hp));
                    attack.points = hp / 2;
                }
            }
            EFFECT_CLEAR_BITS => {
                if let Some(who) = self.fighters.fighters.get_mut(target_index)
                    && let Some(field) = fighter_field(who, effect.field)
                {
                    *field &= !effect.bits;
                }
            }
            EFFECT_LAST_FIGURE => {
                let hp = self
                    .fighters
                    .fighters
                    .get(actor_index)
                    .map_or(0, |who| u32::from(who.hp % 10));
                attack.points = attack.points.wrapping_mul(hp)
                    / u32::from(effect.over.max(1));
            }
            EFFECT_FELLS_ATTACKER => {
                if let Some(who) = self.fighters.fighters.get_mut(actor_index) {
                    who.hp = 0;
                }
            }
            EFFECT_FELLS_TARGET => self.fell_target(attack.target),
            EFFECT_FELL => self.fell_by_chance(attack, &effect, setup, numbers),
            EFFECT_CRITICAL_DOUBLED => {
                if self.critical_struck {
                    attack.points = attack.points.wrapping_mul(2);
                }
            }
            EFFECT_CRITICAL_MOST if self.critical_struck => {
                attack.points = MOST_DAMAGE;
            }
            _ => {}
        }
    }

    /// `BattleAddedEffects`.
    pub fn battle_added_effects(
        &mut self,
        attack: &mut Attack,
        game: &Game,
        added_effects: &[AddedEffect],
        setup: u8,
        numbers: &[u8],
    ) {
        self.run_effect(attack, attack.effect, game, added_effects, setup, numbers);
        if attack.step.weapon_effect_too {
            let weapon_effect = self
                .fighters
                .fighters
                .get(usize::from(attack.actor))
                .map_or(0, |who| who.gear.weapon_effect);
            self.run_effect(attack, weapon_effect, game, added_effects, setup, numbers);
        }
    }

    /// `BattleEffectChance`.
    pub fn battle_effect_chance(
        &mut self,
        attack: &Attack,
        added_effects: &[AddedEffect],
        setup: u8,
        numbers: &[u8],
    ) -> bool {
        let Some(effect) = added_effects.get(usize::from(attack.effect)).copied() else {
            return false;
        };
        effect.kind == EFFECT_BETTER_LOOT
            && self.battle_random_between(100, 0, setup, numbers) < effect.chance
    }
}

const _: () = {
    let _ = (ELEMENT_FIGURE, FIGHTERS, FIGHTER_NONE, STATE_ASLEEP, tenth_of);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::AttackStep;
    use crate::data::tables::items::{AddedEffect, ADDED_EFFECTS};
    use crate::system::game::Game;

    #[test]
    fn scale_element_and_fell_effects_change_damage_and_targets() {
        let mut state = BattleState::default();
        let game = Game::default();
        state.fighters.fighters[0].hp = 100;
        state.fighters.fighters[0].hp_most = 100;
        state.fighters.fighters[1].hp = 50;
        state.fighters.fighters[1].elements = [
            8, ELEMENT_WEAKER | 8, ELEMENT_DOES_GOOD | 8, 4,
        ];
        let mut effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        effects[1] = AddedEffect {
            kind: EFFECT_SCALE,
            times: 2,
            over: 1,
            ..AddedEffect::default()
        };
        effects[2] = AddedEffect {
            kind: EFFECT_ELEMENT,
            ..AddedEffect::default()
        };
        effects[3] = AddedEffect {
            kind: EFFECT_CRITICAL,
            times: 2,
            chance: 100,
            ..AddedEffect::default()
        };
        effects[4] = AddedEffect {
            kind: EFFECT_FELL,
            chance: 100,
            ..AddedEffect::default()
        };
        let mut attack = Attack {
            actor: 0,
            target: 1,
            effect: 1,
            note: crate::battle::state::AttackNote {
                elements: 0x80,
                ..Default::default()
            },
            step: AttackStep {
                weapon_effect_too: true,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        attack.points = 10;
        state.fighters.fighters[0].gear.critical_chance = 100;
        state.fighters.fighters[0].gear.weapon_effect = 3;
        let numbers = vec![0u8; 256];
        state.battle_added_effects(&mut attack, &game, &effects, 0, &numbers);
        assert!(attack.points > 10);
        assert!(state.critical_struck);
        attack.effect = 2;
        attack.points = 16;
        state.fighters.fighters[1].elements[0] = 8;
        state.battle_added_effects(&mut attack, &game, &effects, 0, &numbers);
        assert_eq!(attack.points, 16);
        attack.effect = 4;
        attack.points = 10;
        state.fighters.fighters[1].hp = 5;
        state.battle_added_effects(&mut attack, &game, &effects, 0, &numbers);
        assert_eq!(state.fighters.fighters[1].hp, 0);
    }

    #[test]
    fn kept_effect_quirks_clock_state_and_one_hit_point_follow_original() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        let mut attack = Attack {
            actor: 0,
            target: 1,
            ..Attack::default()
        };
        for seconds in [3u8, 4, 5, 6] {
            attack.points = 16;
            game.time.seconds = seconds;
            state.by_clock(&mut attack, &game);
            assert_eq!(attack.points, 16);
        }
        let numbers = vec![100u8; 256];
        state.random_state(&attack, 0, &numbers);
        let states = state.fighters.fighters[1].states[ROW_AILMENTS];
        assert_eq!(
            states & (STATE_POISONED | STATE_SLOW | STATE_CONFUSED),
            STATE_POISONED | STATE_SLOW | STATE_CONFUSED
        );
        let mut effects = vec![AddedEffect::default(); ADDED_EFFECTS];
        effects[0] = AddedEffect {
            kind: EFFECT_ALL_BUT_ONE,
            chance: 100,
            ..AddedEffect::default()
        };
        state.fighters.fighters[1].hp = 10;
        attack.points = 5;
        attack.effect = 0;
        state.battle_added_effects(&mut attack, &game, &effects, 0, &numbers);
        assert!(state.barriers_passed);
        assert_eq!(attack.points, 9);
    }
}
