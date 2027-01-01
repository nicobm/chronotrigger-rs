//! `battle_random.c`: the battle's deterministic draws from its 256-number table.

use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY};
use crate::btlgfx::battle_state::WHO_NONE;
use crate::battle::state::{BattleState, SETUP_SHOW};
use crate::system::game::Game;

impl BattleState {
    /// `BattleRandomBetween`.
    pub fn battle_random_between(&mut self, end: u16, low: u8, setup: u8, numbers: &[u8]) -> u8 {
        draw(end, low, &mut self.draw_place, setup, numbers)
    }

    /// `BattleRandomBetweenAside`.
    pub fn battle_random_between_aside(&mut self, end: u16, low: u8, setup: u8, numbers: &[u8]) -> u8 {
        draw(end, low, &mut self.aside_place, setup, numbers)
    }

    /// `draws_begin`: starts both draw places where the last battle left off.
    pub fn draws_begin(&mut self, game: &Game) {
        self.draw_place = game.number_begun;
        self.aside_place = game.number_begun;
    }

    /// `draws_end`: keeps where the draws got to for the next battle.
    pub fn draws_end(&self, game: &mut Game) {
        game.number_begun = self.draw_place;
    }

    /// `draw_orders`: draws the order of the timers and of the enemies' places.
    pub fn draw_orders(&mut self, setup: u8, numbers: &[u8]) {
        let mut left = [0u8; FIGHTERS];
        let mut entries = 0usize;
        self.fighter_order_drawn = [FIGHTER_NONE; FIGHTERS];
        for (fighter, &stands) in self.who_stands.iter().enumerate() {
            if fighter >= FIRST_ENEMY || stands != WHO_NONE {
                left[entries] = fighter as u8;
                entries += 1;
            }
        }
        self.fighters_counted = entries as u8;
        shuffle(
            &mut self.fighter_order_drawn,
            &mut left,
            entries,
            &mut self.draw_place,
            setup,
            numbers,
        );
        let mut entries = 0usize;
        self.enemy_order_drawn = [FIGHTER_NONE; ENEMIES];
        for (fighter, &takes_part) in self.who_takes_part.iter().enumerate().skip(FIRST_ENEMY) {
            if takes_part != WHO_NONE {
                left[entries] = (fighter - FIRST_ENEMY) as u8;
                entries += 1;
            }
        }
        shuffle(
            &mut self.enemy_order_drawn,
            &mut left,
            entries,
            &mut self.draw_place,
            setup,
            numbers,
        );
    }
}

fn draw(end: u16, low: u8, place: &mut u8, setup: u8, numbers: &[u8]) -> u8 {
    if setup & SETUP_SHOW != 0 {
        return low;
    }
    if end <= u16::from(low) {
        return end as u8;
    }
    let index = usize::from(*place);
    *place = place.wrapping_add(1);
    let number = numbers.get(index).copied().unwrap_or(0);
    let width = end - u16::from(low);
    (u16::from(low) + u16::from(number) % width) as u8
}

fn shuffle(
    drawn: &mut [u8],
    left: &mut [u8],
    entries: usize,
    place: &mut u8,
    setup: u8,
    numbers: &[u8],
) {
    let mut remaining = entries;
    let mut out = 0usize;
    while remaining != 0 {
        let at = draw(remaining as u16, 0, place, setup, numbers);
        let index = usize::from(at);
        if let Some(slot) = drawn.get_mut(out) {
            *slot = left.get(index).copied().unwrap_or(FIGHTER_NONE);
        }
        if index < remaining {
            remaining -= 1;
            left.copy_within(index + 1..remaining + 1, index);
        }
        out += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::state::BattleState;

    #[test]
    fn random_draws_follow_table_place_and_setup_show() {
        let mut state = BattleState::default();
        let numbers: Vec<u8> = (0..=255u8).collect();
        assert_eq!(state.battle_random_between(10, 0, 0, &numbers), 0);
        assert_eq!(state.battle_random_between(10, 0, 0, &numbers), 1);
        assert_eq!(state.battle_random_between(10, 5, 0, &numbers), 7);
        assert_eq!(state.battle_random_between(5, 7, 0, &numbers), 5);
        assert_eq!(state.battle_random_between(10, 3, SETUP_SHOW, &numbers), 3);
        assert_eq!(state.aside_place, 0);
        assert_eq!(state.battle_random_between_aside(100, 0, 0, &numbers), 0);
        assert_eq!(state.draw_place, 3);
        assert_eq!(state.aside_place, 1);
    }

    #[test]
    fn draws_begin_end_and_orders_are_deterministic() {
        let mut state = BattleState::default();
        let mut game = Game {
            number_begun: 200,
            ..Game::default()
        };
        state.draws_begin(&game);
        assert_eq!(state.draw_place, 200);
        assert_eq!(state.aside_place, 200);
        state.draw_place = 4;
        state.draws_end(&mut game);
        assert_eq!(game.number_begun, 4);

        let numbers: Vec<u8> = (0..=255u8).collect();
        state.who_stands[0] = 1;
        state.who_stands[1] = 2;
        state.who_stands[FIRST_ENEMY] = 3;
        state.who_takes_part[FIRST_ENEMY] = 3;
        state.who_takes_part[FIRST_ENEMY + 2] = 4;
        state.draw_place = 0;
        state.draw_orders(0, &numbers);
        assert_eq!(state.fighters_counted, 10);
        assert!(state.fighter_order_drawn.contains(&0));
        assert!(state.fighter_order_drawn.contains(&1));
        assert!(state.fighter_order_drawn.contains(&3));
        assert!(state.enemy_order_drawn.contains(&0));
        assert!(state.enemy_order_drawn.contains(&2));
        assert!(!state.enemy_order_drawn.contains(&1));
    }
}
