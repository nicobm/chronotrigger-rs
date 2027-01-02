//! `level_gain.c`: what experience brings after a battle: levels and the figures that grow with them.

use crate::btlgfx::battle_state::{Fighter, ROW_FALLEN, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::{
    BattleState, MOST_FIGURE, MOST_HIT_POINTS, MOST_MAGIC_POINTS,
};
use crate::data::tables::items::{
    BattlePartyTables, GAIN_STEPS, GainStep, MOST_LEVEL,
};
use crate::system::game::{Character as GameCharacter, Game, CHARACTERS};

fn gain_at(steps: &[GainStep; GAIN_STEPS], level: u8) -> u8 {
    let mut i = 0usize;
    while i < GAIN_STEPS - 1 && steps[i].last_level < level {
        i += 1;
    }
    steps[i].gain
}

fn up_to(value: u32, most: u16) -> u16 {
    if value < u32::from(most) { value as u16 } else { most }
}

fn grown(first: u8, growth: u8, level: u8) -> u8 {
    let value = u32::from(first)
        + u32::from(growth) * u32::from(level.saturating_sub(1)) / 100;
    if value < MOST_FIGURE { value as u8 } else { MOST_FIGURE as u8 }
}

fn add_experience(all: &mut u32, gained: u32) {
    // Original bug: the 24-bit limit 9999999 (0x98967F) was held to byte by
    // byte; an overflow could be left above the limit or come out below it.
    let low_sum = (*all & 0xFFFF) + (gained & 0xFFFF);
    let mut low = low_sum & 0xFFFF;
    let mut high = ((*all >> 16) & 0xFF) + u32::from(low_sum > 0xFFFF);
    if high >= 0x98 {
        high = 0x98;
        if low >= 0x9680 {
            low = 0x967F;
        }
    }
    *all = ((high & 0xFF) << 16) | low;
}

fn raise_fighter_points(fighter: &mut Fighter, number: u8, level: u8, party: &BattlePartyTables) {
    let hp_gain = party
        .hit_point_gains
        .get(usize::from(number))
        .map_or(0, |steps| gain_at(steps, level));
    let mp_gain = party
        .magic_point_gains
        .get(usize::from(number))
        .map_or(0, |steps| gain_at(steps, level));
    fighter.hp_most = up_to(
        u32::from(fighter.hp_most) + u32::from(hp_gain),
        MOST_HIT_POINTS as u16,
    );
    fighter.mp_most = up_to(
        u32::from(fighter.mp_most) + u32::from(mp_gain),
        MOST_MAGIC_POINTS as u16,
    );
}

fn spend_fighter_experience(
    fighter: &mut Fighter,
    number: u8,
    mut in_hand: u32,
    party: &BattlePartyTables,
) -> u8 {
    let growth = party
        .growth_of_characters
        .get(usize::from(number))
        .copied()
        .unwrap_or_default();
    let mut gained = 0u8;
    while u32::from(fighter.level) < MOST_LEVEL as u32
        && in_hand >= u32::from(fighter.experience_wanted)
    {
        fighter.level = fighter.level.saturating_add(1);
        let level = fighter.level;
        in_hand -= u32::from(fighter.experience_wanted);
        fighter.experience_wanted = party
            .experience_for_level
            .get(usize::from(level))
            .copied()
            .unwrap_or(0);
        gained = gained.wrapping_add(1);
        raise_fighter_points(fighter, number, level, party);
        let first = fighter.first;
        fighter.plain.power = grown(first.power, growth.power, level);
        fighter.plain.stamina = grown(first.stamina, growth.stamina, level);
        fighter.plain.accuracy = grown(first.accuracy, growth.accuracy, level);
        fighter.plain.evasion = grown(first.evasion, growth.evasion, level);
        fighter.plain.magic = grown(first.magic, growth.magic, level);
        fighter.plain.magic_defence =
            grown(first.magic_defence, growth.magic_defence, level);
    }
    fighter.experience_wanted = if u32::from(fighter.level) < MOST_LEVEL as u32 {
        (u32::from(fighter.experience_wanted).saturating_sub(in_hand)) as u16
    } else {
        0
    };
    gained
}

fn raise_reserve_points(character: &mut GameCharacter, level: u8, party: &BattlePartyTables) {
    let number = character.number;
    let hp_gain = party
        .hit_point_gains
        .get(usize::from(number))
        .map_or(0, |steps| gain_at(steps, level));
    let mp_gain = party
        .magic_point_gains
        .get(usize::from(number))
        .map_or(0, |steps| gain_at(steps, level));
    character.hp_most = up_to(
        u32::from(character.hp_most) + u32::from(hp_gain),
        MOST_HIT_POINTS as u16,
    );
    character.mp_most = up_to(
        u32::from(character.mp_most) + u32::from(mp_gain),
        MOST_MAGIC_POINTS as u16,
    );
}

fn spend_reserve_experience(
    character: &mut GameCharacter,
    in_hand: u32,
    party: &BattlePartyTables,
) -> u8 {
    let number = character.number;
    let growth = party
        .growth_of_characters
        .get(usize::from(number))
        .copied()
        .unwrap_or_default();
    // Original bug: a character waiting outside the battle got only one level
    // and the rest of his share was lost.
    if u32::from(character.level) < MOST_LEVEL as u32
        && in_hand >= u32::from(character.experience_wanted)
    {
        character.level = character.level.saturating_add(1);
        let level = character.level;
        character.experience_wanted = party
            .experience_for_level
            .get(usize::from(level))
            .copied()
            .unwrap_or(0);
        raise_reserve_points(character, level, party);
        let first = character.raised;
        character.abilities.power = grown(first.power, growth.power, level);
        character.abilities.stamina = grown(first.stamina, growth.stamina, level);
        character.abilities.accuracy = grown(first.accuracy, growth.accuracy, level);
        character.abilities.evasion = grown(first.evasion, growth.evasion, level);
        character.abilities.magic = grown(first.magic, growth.magic, level);
        character.abilities.magic_defence =
            grown(first.magic_defence, growth.magic_defence, level);
        1
    } else if u32::from(character.level) < MOST_LEVEL as u32 && in_hand < u32::from(character.experience_wanted) {
        character.experience_wanted =
            (u32::from(character.experience_wanted) - in_hand) as u16;
        0
    } else {
        if usize::from(character.level) >= MOST_LEVEL {
            character.experience_wanted = 0;
        }
        0
    }
}

impl BattleState {
    /// `BattleShareRewards`.
    pub fn battle_share_rewards(
        &mut self,
        game: &mut Game,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) {
        let experience = self.spoils.experience;
        for member in 0..MEMBERS {
            if self.who_stands[member] == WHO_NONE {
                continue;
            }
            let mut fighter = self.fighters.fighters[member];
            let number = fighter.number;
            add_experience(&mut fighter.experience, experience);
            let gained = spend_fighter_experience(&mut fighter, number, experience, party);
            self.fighters.fighters[member] = fighter;
            self.member_news[member].levels =
                self.member_news[member].levels.wrapping_add(gained);
            self.spoils.tells_experience = true;
        }
        self.battle_learn_techniques(game, party, tables);
        let share = ((u64::from(self.spoils.experience) * 15) / 20) as u32;
        for i in 0..CHARACTERS {
            if game.joined & (0x80 >> i) == 0 {
                continue;
            }
            if self.member_place_of.get(i).copied().unwrap_or(FIGHTER_NONE) != FIGHTER_NONE {
                continue;
            }
            let Some(character) = game.characters.get_mut(i) else {
                continue;
            };
            add_experience(&mut character.experience, share);
            if character.states[ROW_FALLEN] & STATE_FALLEN == 0 {
                spend_reserve_experience(character, share, party);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::add_experience;
    use crate::battle::rules_tables::BattleTables;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::{
        Abilities as ItemAbilities, BattlePartyTables, GAIN_STEPS, GainStep, OWN_TECHNIQUES,
    };
    use crate::system::game::Game;

    #[test]
    fn rewards_level_members_and_share_with_reserve() {
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.fighters.fighters[0].number = 0;
        state.fighters.fighters[0].level = 1;
        state.fighters.fighters[0].hp_most = 20;
        state.fighters.fighters[0].mp_most = 4;
        state.fighters.fighters[0].first = ItemAbilities {
            power: 10,
            ..ItemAbilities::default()
        };
        state.fighters.fighters[0].plain = state.fighters.fighters[0].first;
        state.fighters.fighters[0].experience_wanted = 10;
        state.spoils.experience = 20;
        let mut game = Game::default();
        game.joined = 0x80;
        game.characters[0].number = 0;
        game.characters[0].level = 1;
        game.characters[0].experience_wanted = 10;
        game.characters[0].raised.power = 10;
        let mut party = BattlePartyTables {
            hit_point_gains: vec![
                [GainStep { last_level: 0, gain: 5 }; GAIN_STEPS];
                7
            ],
            magic_point_gains: vec![
                [GainStep { last_level: 0, gain: 1 }; GAIN_STEPS];
                7
            ],
            growth_of_characters: vec![ItemAbilities {
                power: 100,
                ..ItemAbilities::default()
            }; 7],
            experience_for_level: vec![10; 100],
            points_for_technique: vec![[0u16; OWN_TECHNIQUES]; 7],
            ..BattlePartyTables::default()
        };
        party.experience_for_level[2] = 1000;
        let techniques = vec![crate::data::tables::items::TechniqueRecord::default(); 124];
        let groups = vec![crate::data::tables::items::TechniqueGroup::default(); 30];
        let tables = BattleTables {
            techniques: &techniques,
            technique_groups: &groups,
            ..BattleTables::default()
        };
        state.battle_share_rewards(&mut game, &party, &tables);
        assert_eq!(state.fighters.fighters[0].experience, 20);
        assert_eq!(state.fighters.fighters[0].level, 2);
        assert_eq!(state.fighters.fighters[0].hp_most, 25);
        assert_eq!(state.fighters.fighters[0].mp_most, 5);
        assert_eq!(state.fighters.fighters[0].plain.power, 11);
        assert_eq!(state.member_news[0].levels, 1);
        assert!(state.spoils.tells_experience);
        assert_eq!(game.characters[0].experience, 15);
        assert_eq!(game.characters[0].level, 2);
        assert_eq!(game.characters[0].abilities.power, 11);
    }

    #[test]
    fn reserve_character_gains_only_one_level_and_loses_the_rest() {
        use crate::data::tables::items::{
            Abilities as ItemAbilities, BattlePartyTables, GAIN_STEPS, GainStep, OWN_TECHNIQUES,
            TechniqueGroup, TechniqueRecord,
        };
        let mut state = BattleState::default();
        state.who_stands[0] = 0;
        state.member_place_of[0] = 0;
        state.fighters.fighters[0].number = 0;
        state.spoils.experience = 100;
        let mut game = Game::default();
        game.joined = 0xC0;
        game.characters[0].number = 0;
        game.characters[1].number = 1;
        game.characters[1].level = 1;
        game.characters[1].experience_wanted = 10;
        game.characters[1].raised.power = 10;
        let mut party = BattlePartyTables {
            hit_point_gains: vec![[GainStep { last_level: 0, gain: 5 }; GAIN_STEPS]; 7],
            magic_point_gains: vec![[GainStep { last_level: 0, gain: 1 }; GAIN_STEPS]; 7],
            growth_of_characters: vec![ItemAbilities { power: 100, ..ItemAbilities::default() }; 7],
            experience_for_level: vec![10; 100],
            points_for_technique: vec![[0u16; OWN_TECHNIQUES]; 7],
            ..BattlePartyTables::default()
        };
        party.experience_for_level[2] = 500;
        let techniques = vec![TechniqueRecord::default(); 124];
        let groups = vec![TechniqueGroup::default(); 30];
        let tables = BattleTables {
            techniques: &techniques,
            technique_groups: &groups,
            ..BattleTables::default()
        };
        state.battle_share_rewards(&mut game, &party, &tables);
        // share is 100*15/20 = 75; enough for level 2, but only one level is
        // granted and its remainder is lost
        assert_eq!(game.characters[1].experience, 75);
        assert_eq!(game.characters[1].level, 2);
        assert_eq!(game.characters[1].experience_wanted, 500);
        assert_eq!(game.characters[1].abilities.power, 11);
    }

    #[test]
    fn experience_limit_is_clamped_byte_by_byte_as_original() {
        let mut all = 0x98u32 << 16 | 0x967Eu32;
        add_experience(&mut all, 2);
        assert_eq!(all, 0x98967F);
        let mut above = 0x99u32 << 16;
        add_experience(&mut above, 0);
        assert_eq!(above, 0x980000);
    }
}
