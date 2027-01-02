//! `battle_setup.c`: the beginning of a battle: records, clocks, lists and the party's figures.

use crate::btlgfx::battle_state::{AYLA, WHO_NONE};
use crate::btlgfx::figures::{ENEMIES, MEMBERS};
use crate::battle::item_menu_list::{battle_list_items, battle_list_weapons};
use crate::battle::rules_tables::BattleTables;
use crate::battle::state::{BattleState, ELEMENT_USUAL, MARLE, LUCCA};
use crate::data::tables::items::{
    BattlePartyTables, FIRST_ACCESSORY, FIRST_ARMOUR, WEAPON_BARE_HANDS,
};
use crate::system::game::{BattleRequest, Game};

const MOST_STRENGTH: u16 = 0xFF;

impl BattleState {
    /// `keep_usual_most_points`.
    pub fn keep_usual_most_points(&mut self) {
        for (member, slot) in self.usual_most_points.iter_mut().enumerate().take(MEMBERS) {
            *slot = self.fighters.fighters[member].hp_most;
        }
    }

    /// `restore_most_points`.
    pub fn restore_most_points(&mut self) {
        for (member, &points) in self.usual_most_points.iter().enumerate().take(MEMBERS) {
            self.fighters.fighters[member].hp_most = points;
        }
    }

    fn bare_hands_weapon(level: u8) -> u8 {
        WEAPON_BARE_HANDS + level / 24
    }

    fn leave_out_who_sits_out(&mut self) {
        for member in 0..MEMBERS {
            if self.fighters.member_sits_out[member] {
                self.who_stands[member] = WHO_NONE;
                self.who_takes_part[member] = WHO_NONE;
            }
        }
    }

    fn set_member_strength(&mut self, member: u8, tables: &BattleTables<'_>) {
        let index = usize::from(member);
        if self.who_stands.get(index).copied().unwrap_or(WHO_NONE) == WHO_NONE {
            return;
        }
        let fighter = self.fighters.fighters[index];
        let armour_index = usize::from(fighter.armour.saturating_sub(FIRST_ARMOUR as u8));
        let helmet_index = usize::from(fighter.helmet.saturating_sub(FIRST_ARMOUR as u8));
        let armour_defence = tables
            .armour_records
            .get(armour_index)
            .map_or(0, |record| record.defence);
        let helmet_defence = tables
            .armour_records
            .get(helmet_index)
            .map_or(0, |record| record.defence);
        let defence = u16::from(fighter.now.stamina)
            + u16::from(armour_defence)
            + u16::from(helmet_defence);
        self.fighters.fighters[index].defence =
            if defence < MOST_STRENGTH { defence as u8 } else { MOST_STRENGTH as u8 };

        let accessory_index = usize::from(fighter.accessory.saturating_sub(FIRST_ACCESSORY as u8));
        let accessory = tables
            .accessory_records
            .get(accessory_index)
            .copied()
            .unwrap_or_default();
        if accessory.extras != 0 {
            Self::battle_raise_figures(
                &mut self.fighters.fighters[index].now,
                accessory.extras,
                tables.figure_raises,
            );
        }
        let now = self.fighters.fighters[index].now;
        let base = if fighter.number == MARLE || fighter.number == LUCCA {
            now.accuracy
        } else {
            now.power
        };
        // Original bug: the weapon's power should be read from weapon*6 + 0x262,
        // but the record's place was used instead, reading fixed bytes out of the
        // enemy loot table at 0xCC5E00 + record place. The sum is cut to 8 bits.
        let record_place = [0x5E00usize, 0x5E80, 0x5F00][index.min(2)];
        let stray = match record_place {
            0x5E00 => tables
                .enemy_loot
                .first()
                .map_or(0, |loot| loot.experience as u8),
            0x5E80 => tables
                .enemy_loot
                .get(18)
                .map_or(0, |loot| loot.money as u8),
            0x5F00 => tables
                .enemy_loot
                .get(36)
                .map_or(0, |loot| loot.dropped_item),
            _ => 0,
        };
        self.fighters.fighters[index].attack = base.wrapping_add(stray);
    }

    fn mark_loot(&mut self, tables: &BattleTables<'_>) {
        for enemy in 0..ENEMIES {
            let kind = self.who_stands[crate::btlgfx::figures::FIRST_ENEMY + enemy];
            let loot = tables
                .enemy_loot
                .get(usize::from(kind))
                .copied()
                .unwrap_or_default();
            self.robbed_item_left[enemy] = kind != WHO_NONE && loot.robbed_item != 0;
            self.dropped_item_left[enemy] = kind != WHO_NONE && loot.dropped_item != 0;
        }
    }

    /// `BattleSetUp`.
    pub fn battle_set_up(
        &mut self,
        game: &mut Game,
        request: &BattleRequest,
        party: &BattlePartyTables,
        tables: &BattleTables<'_>,
    ) {
        self.battle_make_show_party(
            game,
            request.setup,
            request.fixed_orders,
            &party.show_points,
            tables.start_characters,
        );
        self.battle_list_fighters(game, request);
        for enemy in 0..ENEMIES {
            if self.who_takes_part[crate::btlgfx::figures::FIRST_ENEMY + enemy] != WHO_NONE {
                self.battle_make_enemy_record(enemy as u8, tables.enemy_records);
            }
        }
        for member in 0..MEMBERS {
            if self.who_stands[member] != WHO_NONE {
                self.battle_copy_member_record(member as u8, game);
                if self.fighters.fighters[member].number == AYLA {
                    let level = self.fighters.fighters[member].level;
                    self.fighters.fighters[member].weapon = Self::bare_hands_weapon(level);
                }
            }
        }
        self.leave_out_who_sits_out();
        self.battle_note_accessories();
        self.clear_command_lists();
        for member in 0..MEMBERS {
            self.battle_member_elements(member as u8, tables.character_elements);
            self.battle_list_single_techs(member as u8, game, tables.techniques);
            self.battle_list_double_techs(member as u8, game, tables);
            self.battle_list_triple_techs(member as u8, game, tables);
        }
        battle_list_items(self, game, tables.item_facts, tables.item_uses);
        battle_list_weapons(self, tables.item_facts);
        for member in 0..MEMBERS {
            self.battle_set_up_member_figures(
                member as u8,
                tables.item_facts,
                tables.figure_raises,
            );
            self.battle_copy_piece_data(
                member as u8,
                tables.weapon_records,
                tables.accessory_records,
            );
            self.set_member_strength(member as u8, tables);
        }
        self.clear_clocks();
        self.set_clock_lengths();
        self.start_waits(game.settings.battle_speed, &party.wait_added_by_speed);
        self.battle_equipment_effects(tables.armour_records);
        for member in 0..MEMBERS {
            self.battle_mark_near_death(member as u8);
        }
        self.keep_usual_most_points();
        for member in 0..MEMBERS {
            self.battle_accessory_at_start(member as u8, tables.accessory_records);
        }
        self.mark_loot(tables);
        self.number_fighters();
        self.battle_accessory_gives_state();
    }
}

const _: () = {
    let _ = (ELEMENT_USUAL, WEAPON_BARE_HANDS);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;
    use crate::data::tables::items::BattlePartyTables;
    use crate::system::game::{BattleRequest, Game, MARCHERS, NOBODY};

    #[test]
    fn setup_builds_party_clocks_lists_and_loot_flags() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        game.march = [NOBODY; MARCHERS];
        game.march[0] = 0;
        game.characters[0].number = 0;
        game.characters[0].hp = 40;
        game.characters[0].hp_most = 50;
        game.characters[0].mp = 5;
        game.characters[0].mp_most = 6;
        game.characters[0].level = 1;
        game.characters[0].abilities.stamina = 3;
        game.characters[0].weapon = 0x44;
        let request = BattleRequest::default();
        let mut party = BattlePartyTables::default();
        party.wait_added_by_speed = vec![[0i8; 16]; 8];
        party.show_points = vec![[crate::data::tables::items::ShowPoints::default(); 7]; 3];
        let tables = BattleTables::default();
        state.battle_set_up(&mut game, &request, &party, &tables);
        assert_eq!(state.who_stands[0], 0);
        assert_eq!(state.who_takes_part[0], 0);
        assert_eq!(state.member_place_of[0], 0);
        assert_eq!(state.fighters.fighters[0].hp, 40);
        assert_eq!(state.fighters.fighters[0].defence, 3);
        assert_eq!(state.usual_most_points[0], 50);
        assert!(state.clocks[crate::battle::state::TIMER_TURN][0].length > 0);
        assert_eq!(state.fighter_stand_in[3], 3);
        assert!(!state.money_for_experience);
    }

    #[test]
    fn member_attack_uses_record_place_loot_bytes_and_wraps_to_eight_bits() {
        let mut state = BattleState::default();
        let mut game = Game::default();
        game.march = [NOBODY; MARCHERS];
        game.march[0] = 0;
        game.characters[0].number = 0;
        game.characters[0].hp = 40;
        game.characters[0].hp_most = 50;
        game.characters[0].abilities.power = 250;
        game.characters[0].with_gear.power = 250;
        game.characters[0].weapon = 0x44;
        let request = BattleRequest::default();
        let mut party = BattlePartyTables::default();
        party.wait_added_by_speed = vec![[0i8; 16]; 8];
        party.show_points = vec![[crate::data::tables::items::ShowPoints::default(); 7]; 3];
        let mut tables = BattleTables::default();
        let loot = vec![
            crate::data::tables::items::EnemyLoot {
                experience: 0x020A,
                ..Default::default()
            };
            256
        ];
        tables.enemy_loot = &loot;
        state.battle_set_up(&mut game, &request, &party, &tables);
        // power 250 + loot[0].experience low byte 0x0A wraps to 4
        assert_eq!(state.fighters.fighters[0].attack, 4);
    }
}
