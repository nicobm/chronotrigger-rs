//! `tech_lists.c`: the battle menu's technique lists: single, pair and triple, with their costs.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::btlgfx::menus::{
    COST_NONE, FIRST_PAIR_ENTRY, PAIR_ENTRIES, TECHNIQUE_ENTRIES, TRIPLE_ENTRY, TechniqueEntry,
};
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::BattleState;
use crate::data::tables::items::{
    ACCESSORY_HALF_COST, ACCESSORY_QUARTER_COST, CHARACTER_NONE, OWN_TECHNIQUES, STEPS,
    TECHNIQUE_GROUPS, TECHNIQUE_PAIRS, TechniqueGroup, TechniqueRecord,
};
use crate::system::game::Game;

/// `BattleSaveMp`.
#[must_use]
pub fn battle_save_mp(accessory: u8, cost: u8) -> u8 {
    let mut cost = cost;
    if accessory == ACCESSORY_HALF_COST || accessory == ACCESSORY_QUARTER_COST {
        cost = cost.saturating_add(1) / 2;
    }
    if accessory == ACCESSORY_QUARTER_COST {
        cost = cost.saturating_add(1) / 2;
    }
    cost
}

impl BattleState {
    fn member_for(&self, record: &TechniqueRecord, part: usize) -> u8 {
        let character = record.characters.get(part).copied().unwrap_or(CHARACTER_NONE);
        if character == CHARACTER_NONE {
            return FIGHTER_NONE;
        }
        let member = self
            .member_place_of
            .get(usize::from(character))
            .copied()
            .unwrap_or(FIGHTER_NONE);
        if usize::from(member) < MEMBERS { member } else { FIGHTER_NONE }
    }

    fn partner_for(&self, record: &TechniqueRecord, part: usize, member: u8) -> u8 {
        let partner = self.member_for(record, part);
        if partner == member {
            self.member_for(record, 0)
        } else {
            partner
        }
    }

    fn entry_of(&self, number: u8, techniques: &[TechniqueRecord]) -> TechniqueEntry {
        let record = techniques
            .get(usize::from(number))
            .copied()
            .unwrap_or_default();
        let mut entry = TechniqueEntry {
            number,
            reach: record.reach,
            unusable: false,
            costs: [COST_NONE; MEMBERS],
            partners: [FIGHTER_NONE; 2],
        };
        for part in 0..STEPS {
            let member = self.member_for(&record, part);
            if member != FIGHTER_NONE
                && let Some(cost) = entry.costs.get_mut(usize::from(member))
            {
                let accessory = self
                    .fighters
                    .fighters
                    .get(usize::from(member))
                    .map_or(0, |who| who.accessory);
                *cost = battle_save_mp(accessory, record.costs[part]);
            }
        }
        entry
    }

    /// `BattleListSingleTechs`.
    pub fn battle_list_single_techs(
        &mut self,
        member: u8,
        game: &Game,
        techniques: &[TechniqueRecord],
    ) {
        let index = usize::from(member);
        let character = self
            .who_stands
            .get(index)
            .copied()
            .unwrap_or(WHO_NONE);
        if character == WHO_NONE {
            return;
        }
        let known = game
            .techniques
            .get(usize::from(character))
            .copied()
            .unwrap_or(0);
        for own in 0..OWN_TECHNIQUES {
            if known & (0x80 >> own) != 0 {
                let number = (1 + OWN_TECHNIQUES * usize::from(character) + own) as u8;
                let entry = self.entry_of(number, techniques);
                if let Some(row) = self.technique_menu.get_mut(index)
                    && let Some(slot) = row.get_mut(own)
                {
                    *slot = entry;
                }
            }
        }
    }

    /// `BattleListDoubleTechs`.
    pub fn battle_list_double_techs(
        &mut self,
        member: u8,
        game: &Game,
        tables: &BattleTables<'_>,
    ) {
        let index = usize::from(member);
        if self.who_stands.get(index).copied().unwrap_or(WHO_NONE) == WHO_NONE {
            return;
        }
        let mut listed = 0usize;
        for pair in 0..TECHNIQUE_PAIRS {
            let Some(group) = tables.technique_groups.get(pair).copied() else {
                break;
            };
            let known = game
                .techniques
                .get(crate::system::game::CHARACTERS + pair)
                .copied()
                .unwrap_or(0);
            for technique in 0..usize::from(group.count) {
                let number = group.first.wrapping_add(technique as u8);
                let Some(record) = tables.techniques.get(usize::from(number)).copied() else {
                    continue;
                };
                let first = self.member_for(&record, 0);
                let second = self.member_for(&record, 1);
                if known & (0x80 >> technique) == 0
                    || first == FIGHTER_NONE
                    || second == FIGHTER_NONE
                    || (first != member && second != member)
                {
                    continue;
                }
                let entry_index = FIRST_PAIR_ENTRY + listed;
                let mut entry = self.entry_of(number, tables.techniques);
                entry.partners[0] = self.partner_for(&record, 1, member);
                if let Some(row) = self.technique_menu.get_mut(index)
                    && let Some(slot) = row.get_mut(entry_index)
                {
                    *slot = entry;
                }
                listed += 1;
                if listed == PAIR_ENTRIES {
                    return;
                }
            }
        }
    }

    /// `BattleListTripleTechs`.
    pub fn battle_list_triple_techs(
        &mut self,
        member: u8,
        game: &Game,
        tables: &BattleTables<'_>,
    ) {
        let index = usize::from(member);
        if self.who_stands.get(index).copied().unwrap_or(WHO_NONE) == WHO_NONE {
            return;
        }
        for group_index in TECHNIQUE_PAIRS..TECHNIQUE_GROUPS {
            let Some(group) = tables.technique_groups.get(group_index).copied() else {
                continue;
            };
            let number = group.first;
            let Some(record) = tables.techniques.get(usize::from(number)).copied() else {
                continue;
            };
            let known = game
                .techniques
                .get(crate::system::game::CHARACTERS + group_index)
                .copied()
                .unwrap_or(0);
            if known & 0x80 != 0
                && self.member_for(&record, 0) != FIGHTER_NONE
                && self.member_for(&record, 1) != FIGHTER_NONE
                && self.member_for(&record, 2) != FIGHTER_NONE
            {
                let mut entry = self.entry_of(number, tables.techniques);
                entry.partners[0] = self.partner_for(&record, 1, member);
                entry.partners[1] = self.partner_for(&record, 2, member);
                if let Some(row) = self.technique_menu.get_mut(index)
                    && let Some(slot) = row.get_mut(TRIPLE_ENTRY)
                {
                    *slot = entry;
                }
                return;
            }
        }
    }

    /// `BattlePayMp`.
    pub fn battle_pay_mp(&mut self, character: u8, cost: u8) {
        let Some(member) = self.member_place_of.get(usize::from(character)).copied() else {
            return;
        };
        let index = usize::from(member);
        let Some(fighter) = self.fighters.fighters.get_mut(index) else {
            return;
        };
        let paid = battle_save_mp(fighter.accessory, cost);
        fighter.mp = fighter.mp.saturating_sub(u16::from(paid));
    }
}

const _: () = {
    let _ = (TECHNIQUE_ENTRIES, TechniqueGroup::default);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        CHARACTER_NONE, STEPS, TECHNIQUE_GROUPS, TECHNIQUE_PAIRS, TechniqueGroup, TechniqueRecord,
    };
    use crate::system::game::Game;

    #[test]
    fn technique_lists_entries_and_mp_costs_work() {
        assert_eq!(battle_save_mp(ACCESSORY_HALF_COST, 9), 5);
        assert_eq!(battle_save_mp(ACCESSORY_QUARTER_COST, 9), 3);
        assert_eq!(battle_save_mp(0, 9), 9);

        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.who_stands[1] = 1;
        state.member_place_of[0] = 0;
        state.member_place_of[1] = 1;
        state.fighters.fighters[0].accessory = ACCESSORY_HALF_COST;
        let mut game = Game::default();
        game.techniques[0] = 0x80;
        game.techniques[crate::system::game::CHARACTERS] = 0x80;
        game.techniques[crate::system::game::CHARACTERS + TECHNIQUE_PAIRS] = 0x80;
        let mut techniques = vec![TechniqueRecord::default(); 124];
        techniques[1] = TechniqueRecord {
            characters: [0, CHARACTER_NONE, CHARACTER_NONE],
            costs: [8, 0, 0],
            reach: 3,
            ..TechniqueRecord::default()
        };
        techniques[0x39] = TechniqueRecord {
            characters: [0, 1, CHARACTER_NONE],
            costs: [4, 8, 0],
            reach: 4,
            ..TechniqueRecord::default()
        };
        let mut groups = vec![TechniqueGroup::default(); TECHNIQUE_GROUPS];
        groups[0] = TechniqueGroup {
            first: 0x39,
            count: 1,
            ..TechniqueGroup::default()
        };
        groups[TECHNIQUE_PAIRS] = TechniqueGroup {
            first: 0x66,
            count: 1,
            ..TechniqueGroup::default()
        };
        let tables = BattleTables {
            techniques: &techniques,
            technique_groups: &groups,
            ..BattleTables::default()
        };
        state.battle_list_single_techs(0, &game, &techniques);
        assert_eq!(state.technique_menu[0][0].number, 1);
        assert_eq!(state.technique_menu[0][0].costs[0], 4);
        assert_eq!(state.technique_menu[0][0].reach, 3);
        state.battle_list_double_techs(0, &game, &tables);
        assert_eq!(state.technique_menu[0][FIRST_PAIR_ENTRY].number, 0x39);
        assert_eq!(state.technique_menu[0][FIRST_PAIR_ENTRY].partners[0], 1);
        assert_eq!(state.technique_menu[0][FIRST_PAIR_ENTRY].costs[0], 2);
        state.fighters.fighters[1].mp = 20;
        state.battle_pay_mp(1, 3);
        assert_eq!(state.fighters.fighters[1].mp, 17);
        let _ = STEPS;
    }
}
