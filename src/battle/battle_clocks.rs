//! `battle_clocks.c`: the battle's clocks and waits.

use crate::battle::state::KIND_HIDES_LIFE;
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::battle::state::{
    BattleState, CLOCK_ROUNDS, FighterClock, LONGEST_WAIT, TIMERS, TIMER_STOP, TIMER_TURN, WHO_NONE,
};
use crate::data::tables::items::SPEED_THAT_COUNTS;

const WAIT_WITHOUT_SPEED: u8 = 105;
const WAIT_LESS_FOR_SPEED: u8 = 6;

impl BattleState {
    pub fn clock_start(&mut self, timer: usize, fighter: u8) {
        if let Some(clock) = self.clocks.get_mut(timer).and_then(|clocks| clocks.get_mut(usize::from(fighter))) {
            clock.left = clock.length;
            clock.runs = true;
            clock.ran_out = false;
        }
    }

    #[must_use]
    pub fn clock_fighter(&self, timer: usize) -> u8 {
        let place = self.timer_places.get(timer).copied().unwrap_or(0);
        let place = if place == 0 {
            usize::from(self.fighters_counted)
        } else {
            usize::from(place)
        };
        if place == 0 {
            return FIGHTER_NONE;
        }
        self.fighter_order_drawn
            .get(place - 1)
            .copied()
            .unwrap_or(FIGHTER_NONE)
    }

    #[must_use]
    pub fn clock_was_found(&self, timer: usize) -> bool {
        self.timer_found.get(timer).copied().unwrap_or(false)
    }

    pub fn clock_is_served(&mut self, timer: usize) {
        if let Some(found) = self.timer_found.get_mut(timer) {
            *found = false;
        }
    }

    pub fn clocks_run(&mut self) {
        for timer in 0..TIMERS {
            for fighter in 0..FIGHTERS {
                let stop = self.clocks[TIMER_STOP][fighter];
                let mut clock = self.clocks[timer][fighter];
                if !clock.runs || clock.ran_out {
                    continue;
                }
                if stop.runs || stop.ran_out {
                    clock = stop;
                }
                if clock.left != 0 {
                    clock.left -= 1;
                }
                if clock.left == 0 {
                    clock.ran_out = true;
                }
                if stop.runs || stop.ran_out {
                    self.clocks[TIMER_STOP][fighter] = clock;
                } else {
                    self.clocks[timer][fighter] = clock;
                }
            }
        }
    }

    pub fn clocks_find(&mut self) {
        for timer in 0..TIMERS {
            loop {
                let place = self.timer_places[timer];
                if usize::from(place) >= FIGHTERS {
                    self.timer_places[timer] = 0;
                    break;
                }
                self.timer_places[timer] = place.wrapping_add(1);
                let fighter = self
                    .fighter_order_drawn
                    .get(usize::from(place))
                    .copied()
                    .unwrap_or(FIGHTER_NONE);
                if fighter != FIGHTER_NONE
                    && self.clocks[timer][usize::from(fighter)].ran_out
                {
                    self.timer_found[timer] = true;
                    break;
                }
            }
        }
    }

    pub fn clear_clocks(&mut self) {
        self.clocks = [[FighterClock::default(); FIGHTERS]; TIMERS];
        self.timer_places = [0; TIMERS];
        self.timer_found = [false; TIMERS];
        for clocks in &mut self.clocks {
            for clock in clocks {
                clock.rounds = CLOCK_ROUNDS;
            }
        }
        self.fighters.enemy_life_shown = false;
        for enemy in 0..ENEMIES {
            self.fighters.enemy_life_known[enemy] = self.who_takes_part[FIRST_ENEMY + enemy]
                != WHO_NONE
                && (self.fighters.fighters[FIRST_ENEMY + enemy].enemy_kind & KIND_HIDES_LIFE)
                    == 0;
        }
    }

    pub fn number_fighters(&mut self) {
        for (fighter, slot) in self.fighter_stand_in.iter_mut().enumerate() {
            *slot = fighter as u8;
        }
    }

    pub fn set_clock_lengths(&mut self) {
        let lengths = [
            60, 150, 90, 110, 90, 60, 30, 25, 60, WAIT_WITHOUT_SPEED,
        ];
        for (timer, clocks) in self.clocks.iter_mut().enumerate() {
            let length = lengths[timer];
            for clock in clocks {
                clock.length = length;
                clock.left = length;
            }
        }
    }

    fn usual_wait(&mut self, fighter: usize, battle_speed: u8, wait_added_by_speed: &[[i8; SPEED_THAT_COUNTS]]) -> u8 {
        let who = &mut self.fighters.fighters[fighter];
        if who.now.speed > SPEED_THAT_COUNTS as u8 {
            who.now.speed = SPEED_THAT_COUNTS as u8;
        }
        let row = if who.now.speed == 0 {
            0
        } else {
            usize::from(who.now.speed - 1)
        };
        let added = wait_added_by_speed
            .get(usize::from(battle_speed))
            .and_then(|line| line.get(row))
            .copied()
            .unwrap_or(0);
        (i32::from(WAIT_WITHOUT_SPEED) - i32::from(WAIT_LESS_FOR_SPEED) * i32::from(who.now.speed) + i32::from(added)) as u8
    }

    pub fn start_waits(&mut self, battle_speed: u8, wait_added_by_speed: &[[i8; SPEED_THAT_COUNTS]]) {
        let mut shortest = LONGEST_WAIT;
        for fighter in 0..FIGHTERS {
            self.clocks[TIMER_TURN][fighter].left = LONGEST_WAIT;
            let stands = if fighter < MEMBERS {
                self.who_stands[fighter]
            } else {
                self.who_takes_part[fighter]
            };
            if stands == WHO_NONE {
                continue;
            }
            let wait = self.usual_wait(fighter, battle_speed, wait_added_by_speed);
            let clock = &mut self.clocks[TIMER_TURN][fighter];
            clock.length = wait;
            clock.left = wait;
            clock.runs = self.who_stands[fighter] != WHO_NONE;
            if clock.runs && clock.left != 0 && clock.left < shortest {
                shortest = clock.left;
            }
        }
        for clock in &mut self.clocks[TIMER_TURN] {
            if clock.runs && clock.left != 0 {
                clock.left = clock.left.wrapping_sub(shortest.saturating_sub(1));
            }
        }
        for member in 0..MEMBERS {
            let left = self.clocks[TIMER_TURN][member].left;
            self.fighters.gauge_wait_shown[member] = left;
            self.fighters.gauge_length_shown[member] = left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_start_run_find_and_clear() {
        let mut state = BattleState::default();
        state.number_fighters();
        assert_eq!(state.fighter_stand_in[0], 0);
        assert_eq!(state.fighter_stand_in[FIGHTERS - 1], (FIGHTERS - 1) as u8);
        state.who_takes_part[FIRST_ENEMY] = 5;
        state.fighters.fighters[FIRST_ENEMY].enemy_kind = KIND_HIDES_LIFE;
        state.who_takes_part[FIRST_ENEMY + 1] = 6;
        state.clear_clocks();
        assert!(!state.fighters.enemy_life_known[0]);
        assert!(state.fighters.enemy_life_known[1]);
        assert_eq!(state.clocks[TIMER_STOP][0].rounds, CLOCK_ROUNDS);

        state.clocks[TIMER_STOP][0].length = 2;
        state.clock_start(TIMER_STOP, 0);
        assert!(state.clocks[TIMER_STOP][0].runs);
        state.clocks_run();
        assert_eq!(state.clocks[TIMER_STOP][0].left, 1);
        state.clocks_run();
        assert_eq!(state.clocks[TIMER_STOP][0].left, 0);
        assert!(state.clocks[TIMER_STOP][0].ran_out);

        state.fighter_order_drawn = [0, 1, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE];
        state.fighters_counted = 2;
        state.timer_places[TIMER_STOP] = 0;
        state.clocks_find();
        assert!(state.clock_was_found(TIMER_STOP));
        assert_eq!(state.clock_fighter(TIMER_STOP), 0);
        state.clock_is_served(TIMER_STOP);
        assert!(!state.clock_was_found(TIMER_STOP));
    }

    #[test]
    fn clock_lengths_and_waits_follow_speed_table() {
        let mut state = BattleState::default();
        state.set_clock_lengths();
        assert_eq!(state.clocks[0][0].length, 60);
        assert_eq!(state.clocks[TIMER_TURN][0].length, WAIT_WITHOUT_SPEED);
        let speed = vec![[0i8; SPEED_THAT_COUNTS]; 8];
        state.who_stands[0] = 1;
        state.fighters.fighters[0].now.speed = 8;
        state.who_stands[1] = 2;
        state.fighters.fighters[1].now.speed = 4;
        state.start_waits(0, &speed);
        let first = state.clocks[TIMER_TURN][0].left;
        let second = state.clocks[TIMER_TURN][1].left;
        assert_eq!(first, 1);
        assert!(second > 1);
        assert_eq!(state.fighters.gauge_wait_shown[0], 1);
        assert_eq!(state.fighters.gauge_length_shown[0], 1);
    }
}
