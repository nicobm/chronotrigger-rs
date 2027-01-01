//! `equipment_in_battle.c`: what weapon, armour and helmet do to a member's figures.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::MEMBERS;
use crate::battle::state::{BattleState, ELEMENT_USUAL};
use crate::data::tables::items::{
    AccessoryRecord, FIRST_ACCESSORY, FigureRaise, ItemFacts, WeaponRecord,
};

impl BattleState {
    fn apply_piece(fighter: &mut crate::btlgfx::battle_state::Fighter, item: u8, item_facts: &[ItemFacts], figure_raises: &[FigureRaise]) {
        let facts = item_facts.get(usize::from(item)).copied().unwrap_or_default();
        if facts.extras != 0 {
            Self::battle_raise_figures(&mut fighter.now, facts.extras, figure_raises);
        }
        for (element, slot) in fighter.elements.iter_mut().enumerate() {
            if facts.elements & (0x80 >> element) != 0 {
                *slot = slot.wrapping_add(facts.element_bonus);
            }
        }
    }

    /// `BattleSetUpMemberFigures`.
    pub fn battle_set_up_member_figures(
        &mut self,
        member: u8,
        item_facts: &[ItemFacts],
        figure_raises: &[FigureRaise],
    ) {
        let index = usize::from(member);
        if index >= MEMBERS || self.who_stands[index] == WHO_NONE {
            return;
        }
        let mut fighter = self.fighters.fighters[index];
        fighter.now = fighter.plain;
        let weapon = fighter.weapon;
        let armour = fighter.armour;
        let helmet = fighter.helmet;
        Self::apply_piece(&mut fighter, weapon, item_facts, figure_raises);
        Self::apply_piece(&mut fighter, armour, item_facts, figure_raises);
        Self::apply_piece(&mut fighter, helmet, item_facts, figure_raises);
        self.fighters.fighters[index] = fighter;
    }

    /// `BattleCopyPieceData`.
    pub fn battle_copy_piece_data(
        &mut self,
        member: u8,
        weapon_records: &[WeaponRecord],
        accessory_records: &[AccessoryRecord],
    ) {
        let index = usize::from(member);
        if index >= MEMBERS || self.who_stands[index] == WHO_NONE {
            return;
        }
        let fighter = self.fighters.fighters[index];
        let weapon = weapon_records
            .get(usize::from(fighter.weapon))
            .copied()
            .unwrap_or_default();
        let accessory_index = usize::from(fighter.accessory.saturating_sub(FIRST_ACCESSORY as u8));
        let answer_chance = accessory_records
            .get(accessory_index)
            .map_or(0, |record| record.answer_chance);
        let fighter = &mut self.fighters.fighters[index];
        fighter.gear = crate::btlgfx::battle_state::FighterGear {
            weapon_power: weapon.power,
            critical_chance: weapon.critical_chance,
            weapon_effect: weapon.effect,
            answer_chance,
        };
    }
}

const _: () = {
    let _ = (ELEMENT_USUAL, MEMBERS);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        ACCESSORIES, ITEMS, AccessoryRecord, FigureRaise, ItemFacts, WEAPONS, WeaponRecord, RAISE_POWER,
    };

    #[test]
    fn member_figures_and_gear_copy_from_records() {
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.fighters.fighters[0].plain.power = 10;
        state.fighters.fighters[0].weapon = 1;
        state.fighters.fighters[0].armour = 2;
        state.fighters.fighters[0].elements = [4, 4, 4, 4];
        let mut facts = vec![ItemFacts::default(); ITEMS];
        facts[1].extras = 1;
        facts[1].elements = 0x80;
        facts[1].element_bonus = 2;
        let raises = vec![
            FigureRaise {
                figures: RAISE_POWER,
                amount: 5,
            };
            22
        ];
        state.battle_set_up_member_figures(0, &facts, &raises);
        assert_eq!(state.fighters.fighters[0].now.power, 15);
        assert_eq!(state.fighters.fighters[0].elements[0], 6);

        let mut weapons = vec![WeaponRecord::default(); WEAPONS];
        weapons[1] = WeaponRecord {
            power: 7,
            critical_chance: 9,
            effect: 2,
        };
        let mut accessories = vec![AccessoryRecord::default(); ACCESSORIES];
        accessories[0] = AccessoryRecord {
            field: 5,
            bits: 0x10,
            extras: 0,
            answer_chance: 33,
        };
        state.fighters.fighters[0].accessory = FIRST_ACCESSORY as u8;
        state.battle_copy_piece_data(0, &weapons, &accessories);
        assert_eq!(state.fighters.fighters[0].gear.weapon_power, 7);
        assert_eq!(state.fighters.fighters[0].gear.weapon_effect, 2);
        assert_eq!(state.fighters.fighters[0].gear.answer_chance, 33);
    }
}
