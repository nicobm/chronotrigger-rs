//! `enemy_conditions_hit.c`: script conditions about the last hit an enemy took.

use crate::btlgfx::figures::{FIRST_ENEMY};
use crate::battle::state::{ACTION_TECHNIQUE, AttackNote, BattleState};
use crate::data::tables::items::ScriptCondition;

impl BattleState {
    fn last_hit(&self) -> AttackNote {
        self.last_attack_notes
            .get(FIRST_ENEMY + usize::from(self.script_enemy))
            .copied()
            .unwrap_or_default()
    }

    /// `BattleConditionHitByTechnique`.
    #[must_use]
    pub fn battle_condition_hit_by_technique(&self, condition: &ScriptCondition) -> bool {
        let hit = self.last_hit();
        hit.kind == ACTION_TECHNIQUE && hit.special == condition.special
    }

    /// `BattleConditionHitByNumber`.
    #[must_use]
    pub fn battle_condition_hit_by_number(&self, condition: &ScriptCondition) -> bool {
        self.battle_condition_hit_by_technique(condition) && self.last_hit().number == condition.number as u8
    }

    /// `BattleConditionHitBySort`.
    #[must_use]
    pub fn battle_condition_hit_by_sort(&self, condition: &ScriptCondition) -> bool {
        self.last_hit().special == condition.special
    }

    /// `BattleConditionHitByElement`.
    #[must_use]
    pub fn battle_condition_hit_by_element(&self, condition: &ScriptCondition) -> bool {
        let hit = self.last_hit();
        hit.elements & (condition.number as u8) == condition.number as u8
    }
}

const _: () = {
    let _ = FIRST_ENEMY;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FIRST_ENEMY;

    #[test]
    fn hit_conditions_read_last_attack_note() {
        let mut state = BattleState::default();
        state.script_enemy = 2;
        state.last_attack_notes[FIRST_ENEMY + 2] = AttackNote {
            attacker: 0,
            kind: ACTION_TECHNIQUE,
            number: 0x44,
            elements: 0x90,
            special: true,
        };
        let mut condition = ScriptCondition {
            special: true,
            number: 0x44,
            ..ScriptCondition::default()
        };
        assert!(state.battle_condition_hit_by_technique(&condition));
        assert!(state.battle_condition_hit_by_number(&condition));
        assert!(state.battle_condition_hit_by_sort(&condition));
        condition.number = 0x90;
        assert!(state.battle_condition_hit_by_element(&condition));
        condition.number = 0x10;
        assert!(state.battle_condition_hit_by_element(&condition));
        condition.number = 0x40;
        assert!(!state.battle_condition_hit_by_element(&condition));
        condition.special = false;
        assert!(!state.battle_condition_hit_by_technique(&condition));
    }
}
