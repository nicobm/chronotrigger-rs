//! `tech_lists.c`: which techniques the party knows and can use: the lists
//! behind the technique screen.

use crate::data::tables::items::{
    TechniqueGroup, TechniqueRecord, CHARACTER_NONE, GROUPS_THAT_LEARN, REACH_HEALS,
    TECHNIQUES, TECHNIQUE_GROUPS, REACH_ONE_FRIEND,
};
use crate::data::tables::{CHARACTERS, MEMBERS};
use crate::menu::text_codes::MenuTextState;
use crate::system::game::story_byte;
use crate::system::game::{Game, MARCHERS, PARTY};

pub const TECH_KINDS: usize = 3;
pub const TECH_SINGLE: u8 = 0;
pub const TECH_DOUBLE: u8 = 1;
pub const TECH_TRIPLE: u8 = 2;
pub const GROUPS_SINGLE: u8 = 0;
pub const GROUPS_DOUBLE: u8 = CHARACTERS as u8;
pub const GROUPS_TRIPLE: u8 = GROUPS_DOUBLE + 15;
pub const OWN_TECHS_EACH: usize = 8;
pub const FIRST_DOUBLE_TECH: usize = 57;
pub const DOUBLES_EACH: usize = 3;
pub const FIRST_TRIPLE_TECH: usize = 102;
pub const TRIPLES_WITH_STONES: usize = 5;
pub const TECH_ROWS_IN_SIGHT: usize = 8;
pub const TECH_LINES_PANEL: u8 = 0x01;
pub const TECH_LINES_SCREEN: u8 = 0x6D;
pub const TECH_LINES_GLIDE: u8 = 0x6B;
pub const TECH_LINES_PARTS: u8 = 0x75;
pub const TECH_TARGET_PLACES: usize = 8;
pub const TECH_MEMBER_PLACES: usize = 11;
pub const TECH_TARGET_COLUMN: usize = 17;
pub const TECH_TARGET_COLUMNS: usize = 12;
pub const TECH_BAR_POSITIONS: usize = 4;
pub const HELP_TECHNIQUE_KINDS: u8 = 0x76;

#[must_use]
pub const fn first_tech_of(group: u8) -> u8 {
    if group < GROUPS_DOUBLE {
        1 + group * OWN_TECHS_EACH as u8
    } else if group < GROUPS_TRIPLE {
        FIRST_DOUBLE_TECH as u8 + (group - GROUPS_DOUBLE) * DOUBLES_EACH as u8
    } else {
        FIRST_TRIPLE_TECH as u8 + (group - GROUPS_TRIPLE)
    }
}

/// The technique screen's state.
#[derive(Clone, Debug)]
pub struct MenuTechState {
    pub tech_known: [bool; TECHNIQUES],
    pub tech_next: [bool; TECHNIQUES],
    pub tech_for_menu: [bool; TECHNIQUES],
    pub tech_needs: [[u8; TECHNIQUES]; CHARACTERS],
    pub triples_usable: [bool; TRIPLES_WITH_STONES],
    pub tech_kind: u8,
    pub tech_member_cursor: u8,
    pub tech_member_scroll: u8,
    pub techs_listed: u8,
    pub tech_list: [u8; TECHNIQUES],
    pub tech_list_groups: [u8; TECHNIQUES],
    pub tech_first_cursor: u8,
    pub tech_list_scroll: u8,
    pub tech_chosen: u8,
    pub tech_user_row: u8,
    pub tech_partners: [u8; PARTY],
    pub tech_partner_techs: [u8; PARTY],
}

impl Default for MenuTechState {
    fn default() -> Self {
        Self {
            tech_known: [false; TECHNIQUES],
            tech_next: [false; TECHNIQUES],
            tech_for_menu: [false; TECHNIQUES],
            tech_needs: [[0; TECHNIQUES]; CHARACTERS],
            triples_usable: [false; TRIPLES_WITH_STONES],
            tech_kind: 0,
            tech_member_cursor: 0,
            tech_member_scroll: 0,
            techs_listed: 0,
            tech_list: [0; TECHNIQUES],
            tech_list_groups: [0; TECHNIQUES],
            tech_first_cursor: 0,
            tech_list_scroll: 0,
            tech_chosen: 0,
            tech_user_row: 0,
            tech_partners: [CHARACTER_NONE; PARTY],
            tech_partner_techs: [0; PARTY],
        }
    }
}

impl MenuTechState {
    #[must_use]
    pub fn tech_member_row(&self) -> u8 {
        self.tech_member_cursor
            .wrapping_add(self.tech_member_scroll)
    }
}

fn is_with_party(game: &Game, character: u8) -> bool {
    game.march.iter().take(MARCHERS).any(|&place| place == character)
}

fn all_with_party(game: &Game, group: &TechniqueGroup) -> bool {
    (0..PARTY).all(|n| {
        group.characters[n] == CHARACTER_NONE || is_with_party(game, group.characters[n])
    })
}

fn group_knows(game: &Game, group: u8, technique: usize) -> bool {
    let Some(byte) = game.techniques.get(usize::from(group)) else {
        return false;
    };
    if technique >= 8 {
        return false;
    }
    byte & (0x80u8 >> technique) != 0
}

fn copy_known(game: &Game, tech: &mut MenuTechState, group: u8, techniques: usize) {
    for n in 0..techniques {
        let technique = usize::from(first_tech_of(group)) + n;
        if let Some(slot) = tech.tech_known.get_mut(technique) {
            *slot = group_knows(game, group, n);
        }
    }
}

fn show_next_one(game: &Game, tech: &mut MenuTechState, character: u8) {
    const ALL: u8 = 255;
    const BEFORE_MAGIC: [u8; CHARACTERS] = [2, 2, 2, ALL, 2, ALL, 0];
    let taught = (game.story[story_byte::MAGIC_TAUGHT] >> character) & 1 != 0;
    let mut known = OWN_TECHS_EACH;
    while known != 0 && !group_knows(game, character, known - 1) {
        known -= 1;
    }
    let before = BEFORE_MAGIC.get(usize::from(character)).copied().unwrap_or(0);
    if known == OWN_TECHS_EACH || (!taught && known >= usize::from(before)) {
        return;
    }
    let next = usize::from(first_tech_of(character)) + known;
    if let Some(slot) = tech.tech_known.get_mut(next) {
        *slot = true;
    }
    if let Some(slot) = tech.tech_next.get_mut(next) {
        *slot = true;
    }
    if let Some(slot) = tech.tech_for_menu.get_mut(next) {
        *slot = false;
    }
}

fn list_needs(tech: &mut MenuTechState, group: &TechniqueGroup) {
    for n in 0..usize::from(group.count) {
        let technique = usize::from(group.first) + n;
        for of in 0..PARTY {
            let character = group.characters[of];
            if character != CHARACTER_NONE
                && let Some(row) = tech.tech_needs.get_mut(usize::from(character))
                && let Some(slot) = row.get_mut(technique)
            {
                *slot = group.needs[n][of];
            }
        }
    }
}

/// `MenuTechListsMake`: makes the lists of the technique screen: what each
/// character knows and will learn next, which of their own techniques a
/// pair's or a three's needs, and which can be used from the menu.
pub fn menu_tech_lists_make(
    game: &Game,
    text: &mut MenuTextState,
    tech: &mut MenuTechState,
    technique_records: &[TechniqueRecord],
    technique_groups: &[TechniqueGroup],
) {
    const STORY_LATE: u8 = 0x49;
    const THINGS_TAKEN: u8 = 0x01;
    let waiting_too = game.story[story_byte::PROGRESS] >= STORY_LATE
        && game.story[story_byte::FIGHTER_FLAGS] & THINGS_TAKEN == 0;
    text.members_shown_count = if waiting_too {
        text.members_count
    } else {
        text.party_count
    };
    tech.tech_known.fill(false);
    tech.tech_next.fill(false);
    tech.tech_needs = [[0; TECHNIQUES]; CHARACTERS];
    for technique in 0..TECHNIQUES {
        let for_menu = technique != 0
            && technique < FIRST_DOUBLE_TECH
            && technique_records
                .get(technique)
                .is_some_and(|record| record.reach & REACH_HEALS != 0);
        if let Some(slot) = tech.tech_for_menu.get_mut(technique) {
            *slot = for_menu;
        }
    }
    menu_triples_known(game, tech, technique_groups);
    for character in 0..CHARACTERS as u8 {
        if is_with_party(game, character) {
            copy_known(game, tech, character, OWN_TECHS_EACH);
            show_next_one(game, tech, character);
        }
    }
    for n in 0..TECHNIQUE_GROUPS {
        let Some(group) = technique_groups.get(n) else {
            break;
        };
        if all_with_party(game, group) {
            copy_known(game, tech, GROUPS_DOUBLE + n as u8, usize::from(group.count));
        }
        list_needs(tech, group);
    }
}

/// `MenuTriplesKnown`: finds out which of the last five techniques of three
/// the party can use: all three must be with it, and each must know the one
/// of their own that it takes.
pub fn menu_triples_known(game: &Game, tech: &mut MenuTechState, technique_groups: &[TechniqueGroup]) {
    for n in 0..TRIPLES_WITH_STONES {
        let Some(group) = technique_groups.get(GROUPS_THAT_LEARN + n) else {
            continue;
        };
        let mut usable = all_with_party(game, group);
        for of in 0..PARTY {
            if !usable {
                break;
            }
            let need = group.needs[0][of];
            usable = need != 0
                && group_knows(game, group.characters[of], usize::from(need) - 1);
        }
        if let Some(slot) = tech.triples_usable.get_mut(n) {
            *slot = usable;
        }
    }
}

const _: () = {
    let _ = (MEMBERS, REACH_ONE_FRIEND, TECH_KINDS);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::TechniqueRecord;
    use crate::system::game::Game;

    #[test]
    fn lists_mark_known_next_needs_and_triples() {
        let mut game = Game::default();
        game.march = [0, 1, 2, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY, crate::system::game::NOBODY];
        game.techniques[0] = 0x80;
        game.story[story_byte::MAGIC_TAUGHT] = 0x01;
        let mut records = vec![TechniqueRecord::default(); TECHNIQUES];
        records[1].reach = REACH_HEALS;
        records[2].reach = 0;
        let mut groups = vec![TechniqueGroup::default(); TECHNIQUE_GROUPS];
        groups[0].characters = [0, 1, CHARACTER_NONE];
        groups[0].first = 57;
        groups[0].count = 1;
        groups[0].needs[0] = [1, 1, 0];
        let mut text = MenuTextState {
            party_count: 3,
            members_count: 3,
            ..MenuTextState::default()
        };
        let mut tech = MenuTechState::default();
        menu_tech_lists_make(&game, &mut text, &mut tech, &records, &groups);
        assert_eq!(text.members_shown_count, 3);
        assert!(tech.tech_known[1]);
        assert!(tech.tech_for_menu[1]);
        assert!(!tech.tech_for_menu[2]);
        assert!(tech.tech_next[2]);
        assert_eq!(tech.tech_needs[0][57], 1);
        assert_eq!(tech.tech_needs[1][57], 1);
        game.techniques[7] = 0x80;
        groups[25].characters = [0, 1, 2];
        groups[25].needs[0] = [1, 2, 1];
        game.techniques[0] = 0x80;
        game.techniques[1] = 0x80;
        game.techniques[2] = 0x80;
        menu_triples_known(&game, &mut tech, &groups);
        assert!(!tech.triples_usable[0]);
    }
}
