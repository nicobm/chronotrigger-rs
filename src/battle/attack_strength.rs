//! `attack_strength.c`: attack strength, target defence and waking a target.

use crate::btlgfx::battle_state::{ROW_AILMENTS, ROW_HELP, ROW_FALLEN, STATE_ASLEEP, STATE_FALLEN};
use crate::btlgfx::figures::{MEMBERS, FIRST_ENEMY};
use crate::battle::state::{
    Attack, BattleState, ELEMENT_DOES_GOOD, ELEMENT_FIGURE, ELEMENT_USUAL, ELEMENT_WEAKER,
    FIELD_MAGIC_DEFENCE, FIELD_NONE, MOST_DEFENCE, ROW_BARRIERS, STATE_BLIND, STATE_CONFUSED,
    STATE_POISONED, STATE_SLOW, STATE_STOPPED, TIMER_TURN, fighter_field_value,
};
use crate::data::tables::items::STATE_ROW_NONE;

const TIMER_TURN_LOCAL: usize = TIMER_TURN;
const STRENGTH_FROM_POWER: u8 = 1;
const STRENGTH_FROM_ACCURACY: u8 = 2;
const STRENGTH_FROM_MAGIC: u8 = 3;
const STRENGTH_FROM_ATTACK: u8 = 4;
const STRENGTH_FROM_FISTS: u8 = 5;
const STRENGTH_FROM_LOST_LIFE: u8 = 6;

fn tenth_of(number: u32) -> u32 {
    let mut share = number >> 6;
    let mut tenth = (number >> 3) - share;
    share >>= 1;
    tenth -= share;
    tenth - (share >> 3)
}

fn spread_from(figure: u8) -> u16 {
    ((77u16 * u16::from(figure)) >> 8) + 1
}

/// Original `BattleDivide` treated a zero low word as a zero dividend even when
/// the product's upper word was not zero.
fn divided_or_zero(product: u32, divisor: u32) -> u32 {
    if product.is_multiple_of(65_536) {
        0
    } else {
        product / divisor
    }
}

impl BattleState {
    fn strength_by_kind(actor: &crate::btlgfx::battle_state::Fighter, attack: &Attack) -> (u32, u16) {
        let power = u32::from(attack.step.power);
        let weapon = u32::from(actor.gear.weapon_power);
        match attack.step.strength_kind {
            STRENGTH_FROM_POWER => {
                let range = u16::from(actor.now.power / 3 + 1);
                let product = (u32::from(actor.now.power) * 12 + weapon * 5) * power;
                (divided_or_zero(product, 18), range)
            }
            STRENGTH_FROM_ACCURACY => {
                let range = spread_from(actor.now.accuracy);
                let product = (u32::from(actor.now.accuracy) * 8 + weapon * 8) * power;
                (divided_or_zero(product, 18), range)
            }
            STRENGTH_FROM_MAGIC => {
                let range = spread_from(actor.now.magic);
                let product =
                    (u32::from(actor.level) * 12 + u32::from(actor.now.magic) * 12) * power;
                (divided_or_zero(product, 15), range)
            }
            STRENGTH_FROM_ATTACK => {
                let range = u16::from(actor.attack / 5 + 2);
                let product = u32::from(actor.attack) * 2 * power;
                (divided_or_zero(product, 18), range)
            }
            STRENGTH_FROM_FISTS => {
                let range = u16::from(actor.level / 3 + 1);
                let product = (u32::from(actor.now.power) * 16
                    + u32::from(actor.level) * u32::from(actor.level) / 5)
                    * power;
                (divided_or_zero(product, 20), range)
            }
            STRENGTH_FROM_LOST_LIFE => {
                let lost = if actor.hp < actor.hp_most {
                    u32::from(actor.hp_most - actor.hp)
                } else {
                    0
                };
                let range = (tenth_of(lost) + 1) as u16;
                let product = u32::from(actor.now.stamina) * power * lost;
                (divided_or_zero(product, 140), range)
            }
            _ => (0, 1),
        }
    }

    fn strength_in_state(actor: &crate::btlgfx::battle_state::Fighter, mut strength: u32) -> u32 {
        let raised = actor.states_of(ROW_BARRIERS);
        let ailments = actor.states[ROW_AILMENTS];
        if raised & crate::battle::state::STATE_BERSERK != 0 {
            return strength + strength / 2;
        }
        if raised & crate::battle::state::STATE_STRONGER_HALF != 0 {
            strength = strength / 2 * 3;
        } else if raised & crate::battle::state::STATE_STRONGER_QUARTER != 0 {
            strength = strength / 4 * 5;
        }
        if ailments & STATE_POISONED != 0 {
            strength = strength * 8 / 10;
        }
        if ailments & STATE_SLOW != 0 {
            strength = strength * 8 / 10;
        }
        if ailments & STATE_CONFUSED != 0 {
            strength /= 4;
        }
        strength
    }

    /// `BattleAttackStrength`: returns `(strength, spread)`.
    pub fn battle_attack_strength(
        &mut self,
        attack: &Attack,
        setup: u8,
        numbers: &[u8],
    ) -> (u32, u32) {
        if attack.step.strength_kind != STRENGTH_FROM_MAGIC {
            self.battle_wake_target(attack.target);
        }
        let Some(actor) = self.fighters.fighters.get(usize::from(attack.actor)).copied() else {
            return (0, 0);
        };
        let (strength, range) = Self::strength_by_kind(&actor, attack);
        let spread = self.battle_random_between(range, 0, setup, numbers);
        (Self::strength_in_state(&actor, strength), u32::from(spread))
    }

    /// `BattleWakeTarget`.
    pub fn battle_wake_target(&mut self, target: u8) {
        let index = usize::from(target);
        let Some(ailments) = self
            .fighters
            .fighters
            .get(index)
            .map(|who| who.states[ROW_AILMENTS])
        else {
            return;
        };
        if ailments & (STATE_ASLEEP | STATE_CONFUSED) == 0 {
            return;
        }
        if let Some(who) = self.fighters.fighters.get_mut(index) {
            who.states[ROW_AILMENTS] &= !(STATE_ASLEEP | STATE_CONFUSED);
        }
        self.clock_start(TIMER_TURN_LOCAL, target);
        self.battle_speed_states_on_wait(target);
    }

    /// `BattleTargetDefence`.
    #[must_use]
    pub fn battle_target_defence(&self, attack: &Attack) -> u32 {
        let Some(target) = self.fighters.fighters.get(usize::from(attack.target)) else {
            return 0;
        };
        let ailments = target.states[ROW_AILMENTS];
        let mut defence = 0u32;
        if attack.step.defence_field != FIELD_NONE {
            defence = u32::from(
                fighter_field_value(target, attack.step.defence_field).unwrap_or(0),
            );
        }
        if attack.step.defence_field == FIELD_MAGIC_DEFENCE {
            defence = defence * 5 / 2;
        }
        if ailments & (STATE_ASLEEP | STATE_STOPPED) != 0 {
            defence = defence * 16 / 20;
        } else {
            if ailments & STATE_POISONED != 0 {
                defence = defence * 18 / 20;
            }
            if ailments & (STATE_BLIND | STATE_CONFUSED) != 0 {
                defence = defence * 18 / 20;
            }
            if ailments & STATE_SLOW != 0 {
                defence = defence * 18 / 20;
            }
        }
        if attack.step.defence_quarters != 0 {
            defence = defence * u32::from(attack.step.defence_quarters) / 4;
        }
        defence.min(MOST_DEFENCE)
    }
}

const _: () = {
    let _ = (
        ELEMENT_DOES_GOOD, ELEMENT_FIGURE, ELEMENT_USUAL, ELEMENT_WEAKER, FIRST_ENEMY, MEMBERS,
        ROW_FALLEN, ROW_HELP, STATE_FALLEN, STATE_ROW_NONE,
    );
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::AttackStep;

    #[test]
    fn strength_and_defence_follow_states_and_figures() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].now.power = 30;
        state.fighters.fighters[0].gear.weapon_power = 10;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_POISONED;
        state.fighters.fighters[1].now.stamina = 20;
        state.fighters.fighters[1].states[ROW_AILMENTS] = STATE_SLOW;
        let attack = Attack {
            actor: 0,
            target: 1,
            step: AttackStep {
                strength_kind: STRENGTH_FROM_POWER,
                power: 2,
                defence_field: crate::battle::state::FIELD_STAMINA,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let numbers = vec![0u8; 256];
        let (strength, spread) = state.battle_attack_strength(&attack, 0, &numbers);
        assert_eq!(strength, (30 * 12 + 10 * 5) * 2 / 18 * 8 / 10);
        assert_eq!(spread, 0);
        assert_eq!(state.battle_target_defence(&attack), 20 * 18 / 20);
        assert_eq!(tenth_of(100), 11);
        state.fighters.fighters[1].states[ROW_AILMENTS] = STATE_ASLEEP;
        state.battle_wake_target(1);
        assert_eq!(state.fighters.fighters[1].states[ROW_AILMENTS] & STATE_ASLEEP, 0);
    }

    #[test]
    fn strength_round_multiple_of_65536_counts_as_zero() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].now.accuracy = 64;
        state.fighters.fighters[0].gear.weapon_power = 0;
        let attack = Attack {
            actor: 0,
            target: 1,
            step: AttackStep {
                strength_kind: STRENGTH_FROM_ACCURACY,
                power: 128,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let numbers = vec![0u8; 256];
        let (strength, _) = state.battle_attack_strength(&attack, 0, &numbers);
        assert_eq!(strength, 0);
    }
}
