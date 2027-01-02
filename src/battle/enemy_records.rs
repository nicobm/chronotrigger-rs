//! `enemy_records.c`: enemies' records from their tables, brought back, and marks for the field.

use crate::btlgfx::battle_state::{Fighter, ROW_FALLEN, ROW_HELP, STATE_FALLEN, WHO_NONE};
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::state::{BattleState, PART_NONE, TIMER_TURN};
use crate::data::tables::items::{Abilities, EnemyRecord};
use crate::system::game::story_byte;
use crate::system::game::{BattleRequest, Game, NOBODY};

const COMES_WITH_HALF: u8 = 1;

impl BattleState {
    /// `BattleListFighters`.
    pub fn battle_list_fighters(&mut self, game: &Game, request: &BattleRequest) {
        self.fighters.fighters = [Fighter::default(); FIGHTERS];
        self.fighters.gauge_wait_shown = [0xFF; MEMBERS];
        self.fighters.gauge_length_shown = [0xFF; MEMBERS];
        self.who_stands = [WHO_NONE; FIGHTERS];
        self.who_takes_part = [WHO_NONE; FIGHTERS];
        self.member_place_of = [FIGHTER_NONE; 7];
        self.party_all_down = false;
        for member in 0..MEMBERS {
            let character = game.march.get(member).copied().unwrap_or(NOBODY);
            if character & NOBODY == 0 {
                self.who_stands[member] = character;
                self.who_takes_part[member] = character;
                if let Some(place) = self.member_place_of.get_mut(usize::from(character)) {
                    *place = member as u8;
                }
            }
        }
        for enemy in 0..ENEMIES {
            let place = request.enemies[enemy];
            self.enemy_kept_back[enemy] = place.there && place.kept_back;
            if place.there {
                self.who_takes_part[FIRST_ENEMY + enemy] = place.kind;
                self.who_stands[FIRST_ENEMY + enemy] =
                    if place.kept_back { WHO_NONE } else { place.kind };
            }
        }
    }

    /// `BattleMakeEnemyRecord`.
    pub fn battle_make_enemy_record(&mut self, enemy: u8, enemy_records: &[EnemyRecord]) {
        let fighter_index = FIRST_ENEMY + usize::from(enemy);
        let kind = self.who_takes_part[fighter_index];
        let from = enemy_records
            .get(usize::from(kind))
            .copied()
            .unwrap_or_default();
        let mut states = [0u8; crate::btlgfx::battle_state::STATE_ROWS];
        states[ROW_HELP] = from.gear_states[0];
        states[ROW_HELP + 1] = from.gear_states[1];
        self.fighters.fighters[fighter_index] = Fighter {
            number: kind,
            hp: from.hp,
            hp_most: from.hp,
            level: from.level,
            kind_bits: from.kind_bits,
            enemy_kind: from.enemy_kind,
            own_attack: from.own_attack,
            now: Abilities {
                power: 0,
                stamina: from.stamina,
                speed: from.speed,
                magic: from.magic,
                accuracy: from.accuracy,
                evasion: from.evasion,
                magic_defence: from.magic_defence,
            },
            attack: from.attack,
            defence: from.defence,
            guards: from.guards,
            gear_states: from.gear_states,
            states,
            elements: from.elements,
            ..Fighter::default()
        };
    }

    /// `enemy_can_come_back`.
    #[must_use]
    pub fn enemy_can_come_back(&self, enemy: u8) -> bool {
        let fighter = FIRST_ENEMY + usize::from(enemy);
        self.who_takes_part[fighter] != WHO_NONE
            && self.who_stands[fighter] == WHO_NONE
            && !self.enemy_kept_back.get(usize::from(enemy)).copied().unwrap_or(false)
    }

    /// `BattleEnemyBringsBack`.
    pub fn battle_enemy_brings_back(&mut self, comes_with: u8, enemy_records: &[EnemyRecord]) {
        for enemy in 0..ENEMIES {
            let fighter = FIRST_ENEMY + enemy;
            if !self.enemy_can_come_back(enemy as u8) {
                continue;
            }
            self.add_target(fighter as u8);
            self.who_stands[fighter] = self.who_takes_part[fighter];
            let length = self.clocks[TIMER_TURN][fighter].length;
            self.clocks[TIMER_TURN][fighter].left = length;
            self.enemy_turns[enemy].part_begun = PART_NONE;
            // Original bug: the stand-in was written at the enemy's place 0..7
            // instead of at his fighter number 3..10, so party places and
            // other enemies were touched.
            self.fighter_stand_in[enemy] = enemy as u8;
            self.enemy_gone[enemy] = false;
            self.battle_make_enemy_record(enemy as u8, enemy_records);
            if comes_with == COMES_WITH_HALF {
                self.fighters.fighters[fighter].hp = self.fighters.fighters[fighter].hp_most / 2;
            }
        }
    }

    /// `BattleFellAllEnemies`.
    pub fn battle_fell_all_enemies(&mut self) {
        for who in self.fighters.fighters.iter_mut().skip(FIRST_ENEMY).take(FIGHTERS - FIRST_ENEMY) {
            who.states[ROW_FALLEN] = STATE_FALLEN;
        }
    }

    /// `BattleNoteEnemyMarks`.
    pub fn battle_note_enemy_marks(&self, game: &mut Game) {
        let mut marks = 0u8;
        for (enemy, &gone) in self.enemy_gone.iter().enumerate().take(ENEMIES) {
            if gone {
                marks |= 1u8 << enemy;
            }
        }
        if let Some(byte) = game.story.get_mut(story_byte::ENEMIES_FALLEN) {
            *byte = marks;
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, TIMER_TURN};
    use crate::data::tables::items::{EnemyRecord, ENEMY_KINDS};
    use crate::system::game::{BattleEnemyPlace, BattleRequest, Game};

    #[test]
    fn enemy_records_list_make_bring_back_and_marks() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        game.march = [crate::system::game::NOBODY; crate::system::game::MARCHERS];
        game.march[0] = 0;
        let mut request = BattleRequest::default();
        request.enemies[0] = BattleEnemyPlace {
            there: true,
            kind: 7,
            ..BattleEnemyPlace::default()
        };
        state.battle_list_fighters(&game, &request);
        assert_eq!(state.who_stands[0], 0);
        assert_eq!(state.who_takes_part[FIRST_ENEMY], 7);
        assert_eq!(state.member_place_of[0], 0);

        let mut records = vec![EnemyRecord::default(); ENEMY_KINDS];
        records[7] = EnemyRecord {
            hp: 30,
            level: 4,
            guards: [1, 2, 3],
            gear_states: [4, 5],
            stamina: 6,
            speed: 7,
            magic: 8,
            accuracy: 9,
            evasion: 10,
            magic_defence: 11,
            attack: 12,
            defence: 13,
            elements: [1, 2, 3, 4],
            kind_bits: 0x80,
            enemy_kind: 1,
            own_attack: 2,
        };
        state.battle_make_enemy_record(0, &records);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].hp, 30);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].now.stamina, 6);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].states[ROW_HELP], 4);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].elements, [1, 2, 3, 4]);

        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        state.clocks[TIMER_TURN][FIRST_ENEMY].length = 40;
        state.battle_enemy_brings_back(COMES_WITH_HALF, &records);
        assert_eq!(state.who_stands[FIRST_ENEMY], 7);
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].hp, 15);
        assert_eq!(state.clocks[TIMER_TURN][FIRST_ENEMY].left, 40);
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8);

        state.fighter_stand_in = [0; FIGHTERS];
        state.who_stands[FIRST_ENEMY] = WHO_NONE;
        state.battle_enemy_brings_back(COMES_WITH_HALF, &records);
        assert_eq!(state.fighter_stand_in[0], 0);
        assert_eq!(state.fighter_stand_in[FIRST_ENEMY], 0);
        assert_eq!(state.fighter_stand_in[FIRST_ENEMY + 2], 0);

        state.battle_fell_all_enemies();
        assert_eq!(state.fighters.fighters[FIRST_ENEMY].states[ROW_FALLEN], STATE_FALLEN);
        state.enemy_gone[0] = true;
        state.enemy_gone[3] = true;
        state.battle_note_enemy_marks(&mut game);
        assert_eq!(game.story[story_byte::ENEMIES_FALLEN], 0b0000_1001);
    }
}
