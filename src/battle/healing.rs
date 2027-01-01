//! `healing.c`: giving hit points and magic points back, and draining them from one fighter into another.

use crate::btlgfx::battle_state::{ROW_FALLEN, STATE_FALLEN};
use crate::battle::rules_tables::BattleDraw;
use crate::battle::state::{
    Attack, BattleState, MOST_HIT_POINTS, POINTS_HP_GAIN, POINTS_HP_LOSS, POINTS_MP_GAIN,
    POINTS_MP_LOSS, is_member,
};
use crate::data::tables::items::{HEALS_ALL, HEALS_HP, HEALS_MP};

const WITHOUT_CHANCE: u32 = 50;
const MAGIC_FIGURE: u32 = 10;

impl BattleState {
    /// `BattleGiveBackPoints`.
    pub fn battle_give_back_points(
        &mut self,
        attack: &Attack,
        heals: u8,
        figure: u8,
        rate: u8,
        draw: BattleDraw<'_>,
    ) {
        let target = usize::from(attack.target);
        let Some(target_fighter) = self.fighters.fighters.get(target).copied() else {
            return;
        };
        let mut page = attack.page;
        if heals & HEALS_HP != 0 {
            let mut points = u32::from(target_fighter.hp_most);
            if rate != HEALS_ALL {
                points = u32::from(figure) * u32::from(rate);
                if points % WITHOUT_CHANCE != 0 {
                    points += u32::from(self.battle_random_between(
                        u16::from(figure),
                        0,
                        draw.setup,
                        draw.numbers,
                    ));
                }
            }
            if is_member(attack.target) && points > MOST_HIT_POINTS {
                points = MOST_HIT_POINTS;
            }
            self.battle_enter_result(attack.part, attack.target, -(points as i32), false);
            self.battle_show_points(page, attack.target, points, POINTS_HP_GAIN);
            page = page.wrapping_add(1);
        }
        if heals & HEALS_MP != 0 {
            let points = if rate == HEALS_ALL {
                u32::from(target_fighter.mp_most)
            } else {
                u32::from(rate) * MAGIC_FIGURE
            };
            self.battle_enter_result(
                attack.part.wrapping_add(1),
                attack.target,
                -(points as i32),
                true,
            );
            self.battle_show_points(page, attack.target, points, POINTS_MP_GAIN);
        }
    }

    /// `BattleDrain`.
    pub fn battle_drain(
        &mut self,
        attack: &Attack,
        of_magic: bool,
        page: u8,
        draw: BattleDraw<'_>,
    ) {
        let Some(target) = self.fighters.fighters.get(usize::from(attack.target)).copied() else {
            return;
        };
        let has = u32::from(if of_magic { target.mp } else { target.hp });
        let mut points = has * u32::from(attack.step.strength) / 20;
        let range = points / 10 + 3;
        points += u32::from(self.battle_random_between(
            if range < 256 { range as u16 } else { 256 },
            0,
            draw.setup,
            draw.numbers,
        ));
        if points == 0 {
            points = 1;
        }
        if points > has {
            points = has;
        }
        let (gain, loss) = if of_magic {
            (POINTS_MP_GAIN, POINTS_MP_LOSS)
        } else {
            (POINTS_HP_GAIN, POINTS_HP_LOSS)
        };
        self.battle_enter_result(attack.part, attack.actor, -(points as i32), of_magic);
        self.battle_show_points(page, attack.actor, points, gain);
        self.battle_enter_result(attack.part, attack.target, points as i32, of_magic);
        self.battle_show_points(page, attack.target, points, loss);
        self.battle_wake_target(attack.target);
    }
}

const _: () = {
    let _ = (ROW_FALLEN, STATE_FALLEN);
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, ROW_AILMENTS, STATE_ASLEEP};
    use crate::data::tables::items::{AttackStep, HEALS_ALL, HEALS_HP, HEALS_MP};

    #[test]
    fn healing_and_draining_enter_results_and_shown_points() {
        let mut state = BattleState::default();
        state.fighters.fighters[0].hp = 10;
        state.fighters.fighters[0].hp_most = 100;
        state.fighters.fighters[0].mp = 5;
        state.fighters.fighters[0].mp_most = 20;
        let attack = Attack {
            actor: 1,
            target: 0,
            part: 0,
            page: 0,
            step: AttackStep {
                strength: 1,
                ..AttackStep::default()
            },
            ..Attack::default()
        };
        let numbers = vec![0u8; 256];
        let draw = BattleDraw { setup: 0, numbers: &numbers };
        state.battle_give_back_points(&attack, HEALS_HP | HEALS_MP, 50, 1, draw);
        assert_eq!(state.point_changes[0][0].loss, -50);
        assert_eq!(state.point_changes[1][0].loss, -10);
        assert!(state.point_changes[1][0].of_magic);
        assert_eq!(state.shown_points[0][0].points, 50);
        assert_eq!(state.shown_points[1][0].points, 10);

        let mut drain_attack = attack;
        drain_attack.actor = 1;
        drain_attack.target = 0;
        drain_attack.step.strength = 20;
        state.fighters.fighters[0].hp = 50;
        state.fighters.fighters[0].states[ROW_AILMENTS] = STATE_ASLEEP;
        state.battle_drain(&drain_attack, false, 0, draw);
        assert_eq!(state.point_changes[0][1].loss, -50);
        assert_eq!(state.point_changes[0][0].loss, 50);
        assert_eq!(state.fighters.fighters[0].states[ROW_AILMENTS] & STATE_ASLEEP, 0);

        state.fighters.fighters[0].mp_most = 30;
        let all = BattleDraw { setup: 0, numbers: &numbers };
        let mut heal_all = attack;
        heal_all.step.strength = 0;
        state.battle_give_back_points(&heal_all, HEALS_MP, 0, HEALS_ALL, all);
        assert_eq!(state.point_changes[1][0].loss, -30);
    }
}
