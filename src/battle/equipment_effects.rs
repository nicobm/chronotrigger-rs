//! `equipment_effects.c`: what gear does for a member as the battle begins.

use crate::btlgfx::battle_state::{ROW_AILMENTS, WHO_NONE};
use crate::btlgfx::figures::MEMBERS;
use crate::battle::state::{
    BattleState, ELEMENT_USUAL, MOST_EVASION, MOST_FIGURE, MOST_HIT_POINTS, MOST_SPEED, ROW_BARRIERS,
    STATE_BARRIER, STATE_CONFUSED, STATE_SHIELD, fighter_field,
};
use crate::data::tables::items::{
    ACCESSORY_CLEAR_MIND, ACCESSORY_HALF_MORE_LIFE, ACCESSORY_MONEY, ACCESSORY_QUARTER_MORE_LIFE,
    ACCESSORY_SURER_CRITICAL, AccessoryRecord, ArmourRecord, FigureRaise, FIRST_ACCESSORY,
    FIRST_ARMOUR, RAISE_ACCURACY, RAISE_EVASION, RAISE_MAGIC, RAISE_MAGIC_DEFENCE, RAISE_POWER,
    RAISE_SPEED, RAISE_STAMINA, Abilities,
};

const WEAPON_FIRST: u8 = 0x3D;
const WEAPON_SECOND: u8 = 0x42;
const EVERY_OTHER: u8 = 50;
const USUAL_ELEMENT: u8 = ELEMENT_USUAL as u8;
const OWN_ELEMENT: u8 = USUAL_ELEMENT + 1;

impl BattleState {
    /// `BattleNoteAccessories`.
    pub fn battle_note_accessories(&mut self) {
        self.money_for_experience = false;
        for member in 0..MEMBERS {
            if self.fighters.fighters[member].accessory == ACCESSORY_MONEY {
                self.money_for_experience = true;
            }
        }
    }

    /// `BattleAccessoryGivesState`.
    pub fn battle_accessory_gives_state(&mut self) {
        for who in self.fighters.fighters.iter_mut().take(MEMBERS) {
            if who.accessory == ACCESSORY_CLEAR_MIND {
                who.guards[ROW_AILMENTS] |= STATE_CONFUSED;
            }
        }
    }

    /// `BattleRaiseFigures`.
    pub fn battle_raise_figures(
        abilities: &mut Abilities,
        raise: u8,
        figure_raises: &[FigureRaise],
    ) {
        let Some(row) = figure_raises.get(usize::from(raise)).copied() else {
            return;
        };
        if row.figures & RAISE_POWER != 0 {
            abilities.power = raise_one(abilities.power, row.amount, MOST_FIGURE as u8);
        }
        if row.figures & RAISE_SPEED != 0 {
            abilities.speed = raise_one(abilities.speed, row.amount, MOST_SPEED as u8);
        }
        if row.figures & RAISE_STAMINA != 0 {
            abilities.stamina = raise_one(abilities.stamina, row.amount, MOST_FIGURE as u8);
        }
        if row.figures & RAISE_ACCURACY != 0 {
            abilities.accuracy = raise_one(abilities.accuracy, row.amount, MOST_FIGURE as u8);
        }
        if row.figures & RAISE_EVASION != 0 {
            abilities.evasion = raise_one(abilities.evasion, row.amount, MOST_EVASION as u8);
        }
        if row.figures & RAISE_MAGIC != 0 {
            abilities.magic = raise_one(abilities.magic, row.amount, MOST_FIGURE as u8);
        }
        if row.figures & RAISE_MAGIC_DEFENCE != 0 {
            abilities.magic_defence =
                raise_one(abilities.magic_defence, row.amount, MOST_FIGURE as u8);
        }
    }

    fn set_bits(&mut self, member: usize, field: u8, bits: u8) {
        if let Some(fighter) = self.fighters.fighters.get_mut(member)
            && let Some(place) = fighter_field(fighter, field)
        {
            *place |= bits;
        }
    }

    /// `BattleAccessoryAtStart`.
    pub fn battle_accessory_at_start(
        &mut self,
        member: u8,
        accessory_records: &[AccessoryRecord],
    ) {
        let index = usize::from(member);
        if self.who_stands[index] == WHO_NONE {
            return;
        }
        let fighter = self.fighters.fighters[index];
        let accessory_index = usize::from(fighter.accessory.saturating_sub(FIRST_ACCESSORY as u8));
        let accessory = accessory_records
            .get(accessory_index)
            .copied()
            .unwrap_or_default();
        self.set_bits(index, accessory.field, accessory.bits);
        let mut most = u32::from(fighter.hp_most);
        if fighter.accessory == ACCESSORY_QUARTER_MORE_LIFE {
            most += most / 4;
        } else if fighter.accessory == ACCESSORY_HALF_MORE_LIFE {
            most += most / 2;
        } else {
            return;
        }
        self.fighters.fighters[index].hp_most =
            if most < MOST_HIT_POINTS { most as u16 } else { MOST_HIT_POINTS as u16 };
    }

    fn surer_critical(fighter: &mut crate::btlgfx::battle_state::Fighter) {
        if fighter.accessory == ACCESSORY_SURER_CRITICAL
            && (fighter.weapon == WEAPON_FIRST || fighter.weapon == WEAPON_SECOND)
        {
            fighter.gear.critical_chance = EVERY_OTHER;
        }
    }

    /// `BattleMemberElements`.
    pub fn battle_member_elements(&mut self, member: u8, character_elements: &[u8]) {
        let index = usize::from(member);
        if self.who_stands[index] == WHO_NONE {
            return;
        }
        let number = usize::from(self.fighters.fighters[index].number);
        let own = character_elements.get(number).copied().unwrap_or(0);
        let fighter = &mut self.fighters.fighters[index];
        for (element, slot) in fighter.elements.iter_mut().enumerate() {
            *slot = if own & (0x80 >> element) != 0 { OWN_ELEMENT } else { USUAL_ELEMENT };
        }
    }

    /// `BattleEquipmentEffects`.
    pub fn battle_equipment_effects(&mut self, armour_records: &[ArmourRecord]) {
        for member in 0..MEMBERS {
            if self.who_stands[member] == WHO_NONE {
                continue;
            }
            Self::surer_critical(&mut self.fighters.fighters[member]);
            let armour = self.fighters.fighters[member].armour;
            let helmet = self.fighters.fighters[member].helmet;
            let armour_index = usize::from(armour.saturating_sub(FIRST_ARMOUR as u8));
            let helmet_index = usize::from(helmet.saturating_sub(FIRST_ARMOUR as u8));
            let armour_record = armour_records.get(armour_index).copied().unwrap_or_default();
            let helmet_record = armour_records.get(helmet_index).copied().unwrap_or_default();
            self.set_bits(member, armour_record.field, armour_record.bits);
            self.set_bits(member, helmet_record.field, helmet_record.bits);
        }
    }
}

fn raise_one(figure: u8, amount: u8, most: u8) -> u8 {
    let sum = u16::from(figure) + u16::from(amount);
    if sum < u16::from(most) { sum as u8 } else { most }
}

const _: () = {
    let _ = (ROW_BARRIERS, STATE_BARRIER, STATE_SHIELD, MEMBERS);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        ACCESSORIES, ARMOURS, AccessoryRecord, ArmourRecord, FigureRaise, FIRST_ACCESSORY,
        FIRST_ARMOUR,
    };

    #[test]
    fn accessory_and_armour_effects_change_members() {
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.fighters.fighters[0].accessory = ACCESSORY_MONEY;
        state.battle_note_accessories();
        assert!(state.money_for_experience);
        state.fighters.fighters[0].accessory = ACCESSORY_CLEAR_MIND;
        state.battle_accessory_gives_state();
        assert_ne!(state.fighters.fighters[0].guards[ROW_AILMENTS] & STATE_CONFUSED, 0);
        state.fighters.fighters[0].accessory = ACCESSORY_HALF_MORE_LIFE;
        state.fighters.fighters[0].hp_most = 100;
        let accessories = vec![AccessoryRecord::default(); ACCESSORIES];
        state.battle_accessory_at_start(0, &accessories);
        assert_eq!(state.fighters.fighters[0].hp_most, 150);
        state.fighters.fighters[0].weapon = WEAPON_FIRST;
        state.fighters.fighters[0].accessory = ACCESSORY_SURER_CRITICAL;
        let armour = vec![ArmourRecord::default(); ARMOURS];
        state.battle_equipment_effects(&armour);
        assert_eq!(state.fighters.fighters[0].gear.critical_chance, 50);

        let mut abilities = Abilities {
            power: 10,
            ..Abilities::default()
        };
        let raises = vec![
            FigureRaise {
                figures: RAISE_POWER | RAISE_EVASION,
                amount: 5,
            };
            22
        ];
        BattleState::battle_raise_figures(&mut abilities, 0, &raises);
        assert_eq!(abilities.power, 15);
        assert_eq!(abilities.evasion, 5);
        state.fighters.fighters[0].number = 0;
        state.who_stands[0] = 0;
        state.battle_member_elements(0, &[0x80]);
        assert_eq!(state.fighters.fighters[0].elements[0], OWN_ELEMENT);
        assert_eq!(state.fighters.fighters[0].elements[1], USUAL_ELEMENT);
        let _ = (FIRST_ACCESSORY, FIRST_ARMOUR);
    }
}
