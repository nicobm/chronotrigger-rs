//! `target_choice_lists.c`: target choices that name fixed fighters or whole sides.

use crate::btlgfx::battle_state::WHO_NONE;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::state::BattleState;

impl BattleState {
    fn add_standing(&mut self, first: u8, end: u8, but: u8) {
        for fighter in first..end {
            if fighter != but && self.who_stands.get(usize::from(fighter)).copied() != Some(WHO_NONE) {
                self.add_target(fighter);
            }
        }
    }

    /// `BattleTargetNobody`.
    pub fn battle_target_nobody(&mut self) {}

    /// `BattleTargetWholeParty`.
    pub fn battle_target_whole_party(&mut self) {
        self.add_standing(0, MEMBERS as u8, FIGHTER_NONE);
    }

    /// `BattleTargetSelf`.
    pub fn battle_target_self(&mut self) {
        let target = FIRST_ENEMY as u8 + self.script_enemy;
        self.aim_at(target);
    }

    /// `BattleTargetLastAttacker`.
    pub fn battle_target_last_attacker(&mut self) {
        let note = self.last_attack_notes[FIRST_ENEMY + usize::from(self.script_enemy)];
        self.aim_at(note.attacker);
    }

    /// `BattleTargetOtherEnemies`.
    pub fn battle_target_other_enemies(&mut self) {
        let but = FIRST_ENEMY as u8 + self.script_enemy;
        self.add_standing(FIRST_ENEMY as u8, FIGHTERS as u8, but);
    }

    /// `BattleTargetAllEnemies`.
    pub fn battle_target_all_enemies(&mut self) {
        self.add_standing(FIRST_ENEMY as u8, FIGHTERS as u8, FIGHTER_NONE);
    }

    /// `BattleTargetEnemyPlace`.
    pub fn battle_target_enemy_place(&mut self, enemy: u8) {
        self.aim_at(FIRST_ENEMY as u8 + enemy);
    }
}

const _: () = {
    let _ = FIRST_ENEMY;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;

    #[test]
    fn fixed_target_choices_use_who_stands() {
        let mut state = BattleState::default();
        state.script_enemy = 2;
        state.who_stands[0] = 1;
        state.who_stands[2] = 3;
        state.who_stands[FIRST_ENEMY] = 4;
        state.who_stands[FIRST_ENEMY + 1] = 5;
        state.battle_target_whole_party();
        assert_eq!(state.chosen_targets.count, 2);
        assert_eq!(state.chosen_targets.fighters[0], 0);
        assert_eq!(state.chosen_targets.fighters[1], 2);
        state.battle_target_clear_lists();
        state.battle_target_other_enemies();
        assert_eq!(state.chosen_targets.count, 2);
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8);
        assert_eq!(state.chosen_targets.fighters[1], FIRST_ENEMY as u8 + 1);
        state.battle_target_clear_lists();
        state.battle_target_all_enemies();
        assert_eq!(state.chosen_targets.count, 2);
        state.battle_target_self();
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8 + 2);
        state.battle_target_enemy_place(1);
        assert_eq!(state.chosen_targets.fighters[0], FIRST_ENEMY as u8 + 1);
        state.last_attack_notes[FIRST_ENEMY + 2].attacker = 0;
        state.battle_target_last_attacker();
        assert_eq!(state.chosen_targets.fighters[0], 0);
    }
}
