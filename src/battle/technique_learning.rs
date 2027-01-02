//! `technique_learning.c`: what the party learns from technique points after a battle.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::{BattleState, MARK_LEARNS_NOTHING};
use crate::data::tables::items::{OWN_TECHNIQUES, TECHNIQUE_PAIRS};
use crate::system::game::story_byte;
use crate::data::tables::items::BattlePartyTables;
use crate::system::game::{Game, CHARACTERS};

const GROUPS_THAT_LEARN: usize = 25;

impl BattleState {
    fn waits_for_leave(
        character: u8,
        technique: u8,
        game: &Game,
        techniques: &[crate::data::tables::items::TechniqueRecord],
    ) -> bool {
        techniques.get(usize::from(technique)).is_some_and(|record| record.needs_leave)
            && (game.story[story_byte::MAGIC_TAUGHT] & (1u8 << character)) == 0
    }

    fn learn_technique(&mut self, member: u8, technique: u8, game: &mut Game) {
        let index = usize::from(member);
        let character = usize::from(self.fighters.fighters.get(index).map_or(0, |who| who.number));
        let counted = game.techniques_counted.get(character).copied().unwrap_or(0);
        if let Some(known) = game.techniques.get_mut(character) {
            *known |= 0x80 >> counted;
        }
        if let Some(news) = self.member_news.get_mut(index) {
            let at = usize::from(news.technique_count);
            if let Some(slot) = news.techniques.get_mut(at) {
                *slot = technique;
            }
            news.technique_count = news.technique_count.wrapping_add(1);
        }
        let next = counted.saturating_add(1);
        if let Some(count) = game.techniques_counted.get_mut(character) {
            *count = next;
        }
        if next >= OWN_TECHNIQUES as u8
            && let Some(fighter) = self.fighters.fighters.get_mut(index)
        {
            fighter.marks |= MARK_LEARNS_NOTHING;
        }
    }

    fn member_gets_points(
        &mut self,
        member: u8,
        game: &mut Game,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) {
        let index = usize::from(member);
        let Some(mut fighter) = self.fighters.fighters.get(index).copied() else {
            return;
        };
        let character = fighter.number;
        let mut in_hand = self.spoils.technique_points;
        while fighter.marks & MARK_LEARNS_NOTHING == 0 {
            let known = game
                .techniques_counted
                .get(usize::from(character))
                .copied()
                .unwrap_or(0);
            let technique = (1u16
                + u16::from(OWN_TECHNIQUES as u8) * u16::from(character)
                + u16::from(known)) as u8;
            if Self::waits_for_leave(character, technique, game, tables.techniques) {
                break;
            }
            self.spoils.tells_points = true;
            if in_hand < u32::from(fighter.points_wanted) {
                fighter.points_wanted -= in_hand as u16;
                break;
            }
            let left = in_hand - u32::from(fighter.points_wanted);
            self.learn_technique(member, technique, game);
            fighter = self.fighters.fighters[index];
            if fighter.marks & MARK_LEARNS_NOTHING != 0 {
                fighter.points_wanted = 0;
                break;
            }
            let cost = party
                .points_for_technique
                .get(usize::from(character))
                .and_then(|row| row.get(usize::from(known) + 1))
                .copied()
                .unwrap_or(0);
            let cost = u32::from(cost);
            if cost < left {
                in_hand = left;
                fighter.points_wanted = cost as u16;
            } else {
                fighter.points_wanted = (cost - left) as u16;
            }
        }
        // Original bug: the 24-bit limit was held to byte by byte, adding only
        // the low word of the battle's points and carrying into the third byte.
        let low_sum = (fighter.technique_points & 0xFFFF) + (self.spoils.technique_points & 0xFFFF);
        let mut low = low_sum & 0xFFFF;
        let mut high = ((fighter.technique_points >> 16) & 0xFF)
            .wrapping_add(u32::from(low_sum > 0xFFFF))
            & 0xFF;
        if low >= 0x967F && high >= 0x98 {
            low = 0x967F;
            high = 0x98;
        }
        fighter.technique_points = (high << 16) | low;
        self.fighters.fighters[index] = fighter;
    }

    fn group_knows_enough(
        group: &crate::data::tables::items::TechniqueGroup,
        technique: usize,
        game: &Game,
    ) -> bool {
        for (i, &character) in group.characters.iter().enumerate().take(3) {
            if character == crate::data::tables::items::CHARACTER_NONE {
                break;
            }
            let counted = game
                .techniques_counted
                .get(usize::from(character))
                .copied()
                .unwrap_or(0);
            let needed = group.needs.get(technique).and_then(|row| row.get(i)).copied().unwrap_or(0);
            if counted < needed {
                return false;
            }
        }
        true
    }

    fn learn_group_techniques(
        &mut self,
        number: usize,
        game: &mut Game,
        tables: &BattleTables<'_>,
    ) {
        let Some(group) = tables.technique_groups.get(number).copied() else {
            return;
        };
        let known_index = CHARACTERS + number;
        let mut known = game.techniques.get(known_index).copied().unwrap_or(0);
        let mut added = [0u8; 8];
        let mut added_count = 0usize;
        for i in 0..usize::from(group.count).min(8) {
            let technique = group.first.wrapping_add(i as u8);
            let needs_leave = tables
                .techniques
                .get(usize::from(technique))
                .is_some_and(|record| record.needs_leave);
            if known & (0x80 >> i) == 0
                && Self::group_knows_enough(&group, i, game)
                && !needs_leave
            {
                known |= 0x80 >> i;
                added[added_count] = technique;
                added_count += 1;
            }
        }
        if let Some(slot) = game.techniques.get_mut(known_index) {
            *slot = known;
        }
        if number < TECHNIQUE_PAIRS {
            for &technique in added.iter().take(added_count) {
                let at = usize::from(self.pair_news.count);
                if let Some(slot) = self.pair_news.techniques.get_mut(at) {
                    *slot = technique;
                    self.pair_news.count = self.pair_news.count.wrapping_add(1);
                }
            }
        } else {
            for &technique in added.iter().take(added_count) {
                let at = usize::from(self.triple_news.count);
                if let Some(slot) = self.triple_news.techniques.get_mut(at) {
                    *slot = technique;
                    self.triple_news.count = self.triple_news.count.wrapping_add(1);
                }
            }
        }
    }

    fn group_learns(
        &mut self,
        characters: u32,
        game: &mut Game,
        tables: &BattleTables<'_>,
    ) {
        for number in 0..GROUPS_THAT_LEARN {
            let Some(group) = tables.technique_groups.get(number).copied() else {
                continue;
            };
            let mut bits = 0u32;
            for &character in group.characters.iter().take(3) {
                if character == crate::data::tables::items::CHARACTER_NONE {
                    break;
                }
                bits |= 1u32 << character;
            }
            if bits == characters {
                self.learn_group_techniques(number, game, tables);
                return;
            }
        }
    }

    /// `BattleLearnTechniques`.
    pub fn battle_learn_techniques(
        &mut self,
        game: &mut Game,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) {
        for member in 0..MEMBERS {
            if self.who_stands[member] != WHO_NONE
                && self.fighters.fighters[member].marks & MARK_LEARNS_NOTHING == 0
            {
                self.member_gets_points(member as u8, game, party, tables);
            }
        }
        let mut present = [0u32; MEMBERS];
        let mut count = 0usize;
        for character in 0..CHARACTERS {
            let place = self.member_place_of.get(character).copied().unwrap_or(FIGHTER_NONE);
            if usize::from(place) < MEMBERS
                && self.who_stands[usize::from(place)] != WHO_NONE
                && count < MEMBERS
            {
                present[count] = 1u32 << character;
                count += 1;
            }
        }
        if count == MEMBERS {
            self.group_learns(present[1] | present[2], game, tables);
            self.group_learns(present[0] | present[2], game, tables);
            self.group_learns(present[0] | present[1], game, tables);
            self.group_learns(present[0] | present[1] | present[2], game, tables);
        } else if count == 2 {
            self.group_learns(present[0] | present[1], game, tables);
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        BattlePartyTables, OWN_TECHNIQUES, TECHNIQUE_GROUPS, TechniqueGroup, TechniqueRecord,
    };
    use crate::system::game::Game;

    #[test]
    fn technique_points_learn_own_and_group_techniques() {
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.member_place_of[0] = 0;
        state.fighters.fighters[0].number = 0;
        state.fighters.fighters[0].points_wanted = 5;
        state.spoils.technique_points = 6;
        let mut game = Game::default();
        let mut techniques = vec![TechniqueRecord::default(); 124];
        techniques[1].needs_leave = false;
        let groups = vec![TechniqueGroup::default(); TECHNIQUE_GROUPS];
        let tables = BattleTables {
            techniques: &techniques,
            technique_groups: &groups,
            ..BattleTables::default()
        };
        let mut points = vec![[0u16; OWN_TECHNIQUES]; 7];
        points[0][1] = 10;
        let party = BattlePartyTables {
            points_for_technique: points,
            ..BattlePartyTables::default()
        };
        state.battle_learn_techniques(&mut game, &party, &tables);
        assert_eq!(game.techniques[0] & 0x80, 0x80);
        assert_eq!(game.techniques_counted[0], 1);
        assert_eq!(state.member_news[0].technique_count, 1);
        assert_eq!(state.member_news[0].techniques[0], 1);
        assert_eq!(state.fighters.fighters[0].technique_points, 6);
        assert!(state.spoils.tells_points);
        assert_eq!(state.fighters.fighters[0].points_wanted, 3);
    }
}
