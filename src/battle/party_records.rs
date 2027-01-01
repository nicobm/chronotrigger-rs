//! `party_records.c`: the party's records in the battle: from the characters' own, or from a show battle.

use crate::btlgfx::battle_state::{Fighter, WHO_NONE};
use crate::battle::state::{BattleState, SETUP_SHOW};
use crate::data::tables::items::{
    Abilities as ItemAbilities, Character as TableCharacter, ITEMS, ShowPoints,
};
use crate::system::game::{Abilities as GameAbilities, Character as GameCharacter, Game, BAG_PLACES, CHARACTERS};

fn abilities_of(abilities: ItemAbilities) -> GameAbilities {
    GameAbilities {
        power: abilities.power,
        stamina: abilities.stamina,
        speed: abilities.speed,
        magic: abilities.magic,
        accuracy: abilities.accuracy,
        evasion: abilities.evasion,
        magic_defence: abilities.magic_defence,
    }
}

fn item_abilities_of(abilities: GameAbilities) -> ItemAbilities {
    ItemAbilities {
        power: abilities.power,
        stamina: abilities.stamina,
        speed: abilities.speed,
        magic: abilities.magic,
        accuracy: abilities.accuracy,
        evasion: abilities.evasion,
        magic_defence: abilities.magic_defence,
    }
}

pub(crate) fn game_character_of(character: &TableCharacter) -> GameCharacter {
    GameCharacter {
        number: character.number,
        marks: character.marks,
        hp: character.hp,
        hp_most: character.hp_most,
        mp: character.mp,
        mp_most: character.mp_most,
        abilities: abilities_of(character.abilities),
        level: character.level,
        experience: character.experience,
        technique_points: character.technique_points,
        kind_bits: character.kind_bits,
        enemy_kind: character.enemy_kind,
        own_attack: character.own_attack,
        states: character.states,
        guards: character.guards,
        gear_states: character.gear_states,
        helmet: character.helmet,
        armour: character.armour,
        weapon: character.weapon,
        accessory: character.accessory,
        experience_wanted: character.experience_wanted,
        points_wanted: character.points_wanted,
        raised: abilities_of(character.raised),
        with_gear: abilities_of(character.with_gear),
        attack: character.attack,
        defence: character.defence,
        hp_most_with_gear: character.hp_most_with_gear,
    }
}

impl BattleState {
    /// `BattleCopyMemberRecord`.
    pub fn battle_copy_member_record(&mut self, member: u8, game: &Game) {
        let index = usize::from(member);
        let character_number = self
            .who_stands
            .get(index)
            .copied()
            .unwrap_or(WHO_NONE);
        if character_number == WHO_NONE {
            return;
        }
        let Some(character) = game.characters.get(usize::from(character_number)) else {
            return;
        };
        let Some(fighter) = self.fighters.fighters.get_mut(index) else {
            return;
        };
        *fighter = Fighter {
            number: character.number,
            marks: character.marks,
            hp: character.hp,
            hp_most: character.hp_most,
            mp: character.mp,
            mp_most: character.mp_most,
            plain: item_abilities_of(character.abilities),
            level: character.level,
            experience: character.experience,
            technique_points: character.technique_points,
            kind_bits: character.kind_bits,
            enemy_kind: character.enemy_kind,
            own_attack: character.own_attack,
            states: character.states,
            guards: character.guards,
            gear_states: character.gear_states,
            helmet: character.helmet,
            armour: character.armour,
            weapon: character.weapon,
            accessory: character.accessory,
            experience_wanted: character.experience_wanted,
            points_wanted: character.points_wanted,
            first: item_abilities_of(character.raised),
            now: item_abilities_of(character.with_gear),
            attack: character.attack,
            defence: character.defence,
            elements: [0; 4],
            gear: crate::btlgfx::battle_state::FighterGear::default(),
        };
    }

    fn show_records_and_items(game: &mut Game, start_characters: &[TableCharacter]) {
        for i in 0..CHARACTERS {
            if let Some(start) = start_characters.get(i)
                && let Some(slot) = game.characters.get_mut(i)
            {
                *slot = game_character_of(start);
            }
        }
        for i in 0..BAG_PLACES {
            let value = if i < ITEMS { i as u8 } else { 0 };
            game.bag_items[i] = value;
            game.bag_counts[i] = value;
        }
    }

    /// `BattleMakeShowParty`.
    pub fn battle_make_show_party(
        &mut self,
        game: &mut Game,
        setup: u8,
        fixed_orders: u8,
        show_points: &[[ShowPoints; CHARACTERS]],
        start_characters: &[TableCharacter],
    ) {
        const POWER: u8 = 35;
        const ACCURACY: u8 = 35;
        const STAMINA: u8 = 128;
        if setup & SETUP_SHOW == 0 {
            return;
        }
        Self::show_records_and_items(game, start_characters);
        let Some(points) = show_points.get(usize::from(fixed_orders)) else {
            return;
        };
        for (i, &point) in points.iter().enumerate().take(CHARACTERS) {
            if let Some(character) = game.characters.get_mut(i) {
                character.abilities.power = POWER;
                character.abilities.accuracy = ACCURACY;
                character.abilities.stamina = STAMINA;
                character.hp = point.hp;
                character.hp_most = point.hp_most;
                character.mp = point.mp;
                character.mp_most = point.mp_most;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::btlgfx::battle_state::{ROW_FALLEN, STATE_FALLEN};
    use crate::data::tables::items::{Abilities as ItemAbilities, Character as TableCharacter, ShowPoints};
    use crate::system::game::Game;

    #[test]
    fn member_records_copy_from_characters_and_show_party_uses_start_records() {
        let mut state = BattleState::default();
        state.who_stands[0] = 1;
        let mut game = Game::default();
        game.characters[1].number = 1;
        game.characters[1].hp = 77;
        game.characters[1].hp_most = 90;
        game.characters[1].abilities = crate::system::game::Abilities {
            power: 12,
            ..Default::default()
        };
        game.characters[1].with_gear.power = 15;
        game.characters[1].raised.power = 11;
        game.characters[1].states[ROW_FALLEN] = STATE_FALLEN;
        state.battle_copy_member_record(0, &game);
        assert_eq!(state.fighters.fighters[0].hp, 77);
        assert_eq!(state.fighters.fighters[0].plain.power, 12);
        assert_eq!(state.fighters.fighters[0].now.power, 15);
        assert_eq!(state.fighters.fighters[0].first.power, 11);
        assert_eq!(state.fighters.fighters[0].states[ROW_FALLEN], STATE_FALLEN);

        let mut start = vec![TableCharacter::default(); CHARACTERS];
        start[0] = TableCharacter {
            number: 0,
            abilities: ItemAbilities {
                power: 1,
                ..ItemAbilities::default()
            },
            ..TableCharacter::default()
        };
        let points = vec![
            [
                ShowPoints {
                    hp: 40,
                    hp_most: 50,
                    mp: 5,
                    mp_most: 6,
                };
                CHARACTERS
            ];
            3
        ];
        state.battle_make_show_party(&mut game, SETUP_SHOW, 0, &points, &start);
        assert_eq!(game.characters[0].hp, 40);
        assert_eq!(game.characters[0].hp_most, 50);
        assert_eq!(game.characters[0].abilities.power, 35);
        assert_eq!(game.characters[0].abilities.stamina, 128);
        assert_eq!(game.bag_items[5], 5);
        assert_eq!(game.bag_counts[5], 5);
    }
}
