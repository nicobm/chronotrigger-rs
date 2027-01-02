//! `btlgfx_scripts_state.c`: the state of an action's animation, and whom its
//! commands are for (`btlgfx_scripts.h`).

use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE};
use crate::btlgfx::ways::{MOVER_FIGURES, Point};

pub const SCRIPT_PARTS: usize = 16;
pub const PART_ACTOR: usize = 0;
pub const PART_HELPER_1: usize = 1;
pub const PART_HELPER_2: usize = 2;
pub const PART_FIRST_TARGET: usize = 3;
pub const PART_TARGETS: usize = 4;
pub const PART_SPRITES: usize = 8;
pub const SCRIPT_VARIABLES: usize = 27;
pub const SCRIPT_POINTS: usize = 8;
pub const ACTION_POINTS: usize = 6;
pub const COLOUR_LOOPS: usize = 4;

/// The numbers of variables that stand for other things behind the
/// script's own.
pub const SCRIPT_EFFECT_RUNNING: usize = SCRIPT_VARIABLES;
pub const SCRIPT_FIRST: usize = 28;
pub const SCRIPT_SECOND: usize = 29;
pub const SCRIPT_MARK_X: usize = 30;
pub const SCRIPT_MARK_Y: usize = 31;
pub const SCRIPT_ACTION_POINTS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScriptPart {
    pub active: bool,
    pub place: u32,
    pub return_place: u32,
    pub wait: u8,
    pub move_length: u8,
    pub walk_length: u8,
}

/// `ActionScript`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionScript {
    pub parts: [ScriptPart; SCRIPT_PARTS],
    pub run_on: bool,
    pub variables: [i16; SCRIPT_VARIABLES],
    pub first: u8,
    pub second: u8,
    pub mark_x: i16,
    pub mark_y: i16,
}

impl Default for ActionScript {
    fn default() -> Self {
        Self {
            parts: [ScriptPart::default(); SCRIPT_PARTS],
            run_on: false,
            variables: [0; SCRIPT_VARIABLES],
            first: 0,
            second: 0,
            mark_x: 0,
            mark_y: 0,
        }
    }
}

/// `ActionShow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionShow {
    pub playing: bool,
    pub ended: bool,
    pub frames: u32,
    pub actor: u8,
    pub helpers: [u8; 2],
    pub targets: [u8; FIGHTERS + 1],
    pub start_places: [Point; 3],
    pub attack_reach: u8,
    pub weapon: u8,
    pub points: [Point; ACTION_POINTS],
    pub point_ties: [u8; ACTION_POINTS],
    pub numbers_shown: bool,
    pub numbers_bounce: bool,
    pub number_step: u8,
    pub number_page: u8,
}

impl Default for ActionShow {
    fn default() -> Self {
        Self {
            playing: false,
            ended: false,
            frames: 0,
            actor: 0,
            helpers: [0; 2],
            targets: [0; FIGHTERS + 1],
            start_places: [Point::default(); 3],
            attack_reach: 0,
            weapon: 0,
            points: [Point::default(); ACTION_POINTS],
            point_ties: [0; ACTION_POINTS],
            numbers_shown: false,
            numbers_bounce: false,
            number_step: 0,
            number_page: 0,
        }
    }
}

/// `ActionLook`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionLook {
    pub colour_list: u16,
    pub frames: u16,
    pub layouts: u16,
}

/// `ColourLoop`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourLoop {
    pub on: bool,
    pub step: u8,
    pub countdown: u8,
    pub period: u8,
    pub first: u8,
    pub last: u8,
}

/// The shared state of an action's script, show, look and colour loops.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptState {
    pub script: ActionScript,
    pub action_show: ActionShow,
    pub action_look: ActionLook,
    pub colour_loops: [ColourLoop; COLOUR_LOOPS],
    /// The second step of the numbers command is done (`numbers_made`).
    pub numbers_made: bool,
}

impl ScriptState {
    #[must_use]
    pub const fn part_is_sprite(part: usize) -> bool {
        part >= PART_SPRITES
    }

    #[must_use]
    pub const fn part_sprite(part: usize) -> usize {
        part.saturating_sub(PART_SPRITES)
    }

    fn point_part(number: usize) -> Option<(usize, bool)> {
        let part = number.checked_sub(SCRIPT_ACTION_POINTS)?;
        if number < SCRIPT_ACTION_POINTS || part >= 2 * ACTION_POINTS {
            return None;
        }
        let point = part / 2;
        if point >= ACTION_POINTS {
            return None;
        }
        Some((point, part % 2 == 0))
    }

    /// `script_number`: reads a script variable, a special number or an
    /// action point.
    #[must_use]
    pub fn script_number(&self, number: usize, effect_running: bool) -> i32 {
        if number < SCRIPT_VARIABLES {
            return i32::from(self.script.variables[number]);
        }
        match number {
            SCRIPT_EFFECT_RUNNING => i32::from(effect_running),
            SCRIPT_FIRST => i32::from(self.script.first),
            SCRIPT_SECOND => i32::from(self.script.second),
            SCRIPT_MARK_X => i32::from(self.script.mark_x),
            SCRIPT_MARK_Y => i32::from(self.script.mark_y),
            _ => Self::point_part(number).map_or(0, |(point, across)| {
                let place = self.action_show.points.get(point).copied().unwrap_or_default();
                i32::from(if across { place.x } else { place.y })
            }),
        }
    }

    /// `script_number_set`: writes a script variable, a special number or an
    /// action point.
    pub fn script_number_set(
        &mut self,
        number: usize,
        value: i32,
        effect_running: &mut bool,
    ) {
        if number < SCRIPT_VARIABLES {
            self.script.variables[number] = value as i16;
            return;
        }
        match number {
            SCRIPT_EFFECT_RUNNING => *effect_running = value != 0,
            SCRIPT_FIRST => self.script.first = value as u8,
            SCRIPT_SECOND => self.script.second = value as u8,
            SCRIPT_MARK_X => self.script.mark_x = value as i16,
            SCRIPT_MARK_Y => self.script.mark_y = value as i16,
            _ => {
                if let Some((point, across)) = Self::point_part(number)
                    && let Some(place) = self.action_show.points.get_mut(point)
                {
                    if across {
                        place.x = value as i16;
                    } else {
                        place.y = value as i16;
                    }
                }
            }
        }
    }

    /// `script_variable_point`: point `n` from variables `2n` and `2n + 1`.
    #[must_use]
    pub fn script_variable_point(&self, n: usize) -> Option<Point> {
        Some(Point {
            x: self.script.variables.get(2 * n).copied()?,
            y: self.script.variables.get(2 * n + 1).copied()?,
        })
    }

    /// `script_actor`: the figure of the action by the number of a script
    /// part.
    #[must_use]
    pub fn script_actor(&self, n: usize) -> u8 {
        if n == PART_ACTOR {
            return self.action_show.actor;
        }
        if n < PART_FIRST_TARGET {
            return self
                .action_show
                .helpers
                .get(n - PART_HELPER_1)
                .copied()
                .unwrap_or(FIGHTER_NONE);
        }
        let index = n - PART_FIRST_TARGET;
        if index < FIGHTERS {
            self.action_show.targets[index]
        } else {
            FIGHTER_NONE
        }
    }

    /// `script_figures`: the figures that a part's command is for, ending
    /// where nobody is.
    pub fn script_figures(&self, part: usize, list: &mut [u8; FIGHTERS]) -> usize {
        let mut count = 0;
        if part < PART_TARGETS {
            let figure = self.script_actor(part);
            if figure != FIGHTER_NONE
                && let Some(slot) = list.first_mut()
            {
                *slot = figure;
                count = 1;
            }
        } else if part == PART_TARGETS {
            let others = &self.action_show.targets[1..];
            while count < FIGHTERS && others[count] != FIGHTER_NONE {
                list[count] = others[count];
                count += 1;
            }
        }
        count
    }

    /// `script_movers`: the movers a part's command is for: a figure's own
    /// number, or mover numbers behind the figures for sprites.
    pub fn script_movers(&self, part: usize, list: &mut [u8; FIGHTERS]) -> usize {
        if Self::part_is_sprite(part) {
            list[0] = (MOVER_FIGURES + Self::part_sprite(part)) as u8;
            return 1;
        }
        self.script_figures(part, list)
    }

    /// `script_mover`: the first mover of a part, or the actor when there is
    /// nobody.
    #[must_use]
    pub fn script_mover(&self, part: usize) -> usize {
        let mut list = [0u8; FIGHTERS];
        if self.script_movers(part, &mut list) != 0 {
            usize::from(list[0])
        } else {
            usize::from(self.action_show.actor)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actors_figures_and_movers_follow_the_script_parts() {
        let mut state = ScriptState::default();
        state.action_show.actor = 1;
        state.action_show.helpers = [2, FIGHTER_NONE];
        state.action_show.targets = [4, 5, 6, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(state.script_actor(PART_ACTOR), 1);
        assert_eq!(state.script_actor(PART_HELPER_1), 2);
        assert_eq!(state.script_actor(PART_HELPER_2), FIGHTER_NONE);
        assert_eq!(state.script_actor(PART_FIRST_TARGET), 4);
        assert_eq!(state.script_actor(PART_FIRST_TARGET + 2), 6);
        assert_eq!(state.script_actor(PART_FIRST_TARGET + 3), FIGHTER_NONE);
        let mut list = [0u8; FIGHTERS];
        assert_eq!(state.script_figures(PART_ACTOR, &mut list), 1);
        assert_eq!(list[0], 1);
        assert_eq!(state.script_figures(PART_TARGETS, &mut list), 2);
        assert_eq!(&list[..2], &[5, 6]);
        assert_eq!(state.script_figures(PART_SPRITES + 2, &mut list), 0);
        assert_eq!(state.script_movers(PART_SPRITES + 2, &mut list), 1);
        assert_eq!(list[0], (MOVER_FIGURES + 2) as u8);
        assert_eq!(state.script_mover(PART_SPRITES + 3), MOVER_FIGURES + 3);
        state.action_show.actor = 0;
        state.action_show.targets[0] = FIGHTER_NONE;
        assert_eq!(state.script_mover(PART_FIRST_TARGET), 0);
    }

    #[test]
    fn numbers_read_and_write_variables_specials_and_points() {
        let mut state = ScriptState::default();
        let mut running = true;
        state.script_number_set(4, -300, &mut running);
        assert_eq!(state.script.variables[4], -300);
        assert_eq!(state.script_number(4, running), -300);
        assert_eq!(state.script_number(SCRIPT_EFFECT_RUNNING, running), 1);
        state.script_number_set(SCRIPT_EFFECT_RUNNING, 0, &mut running);
        assert!(!running);
        state.script_number_set(SCRIPT_FIRST, 0x1FF, &mut running);
        assert_eq!(state.script.first, 0xFF);
        state.script_number_set(SCRIPT_SECOND, 7, &mut running);
        assert_eq!(state.script_number(SCRIPT_SECOND, running), 7);
        state.script_number_set(SCRIPT_MARK_X, -12, &mut running);
        state.script_number_set(SCRIPT_MARK_Y, 40, &mut running);
        assert_eq!(state.script_number(SCRIPT_MARK_X, running), -12);
        assert_eq!(state.script_number(SCRIPT_MARK_Y, running), 40);
        state.script_number_set(SCRIPT_ACTION_POINTS + 2, 99, &mut running);
        state.script_number_set(SCRIPT_ACTION_POINTS + 3, -99, &mut running);
        assert_eq!(state.action_show.points[1].x, 99);
        assert_eq!(state.action_show.points[1].y, -99);
        assert_eq!(state.script_number(SCRIPT_ACTION_POINTS + 2, running), 99);
        assert_eq!(state.script_number(SCRIPT_ACTION_POINTS + 3, running), -99);
        state.script_number_set(SCRIPT_ACTION_POINTS + 12, 5, &mut running);
        assert_eq!(state.action_show.points[0].x, 0);
        state.script.variables[0] = 11;
        state.script.variables[1] = 22;
        assert_eq!(
            state.script_variable_point(0),
            Some(Point { x: 11, y: 22 })
        );
        assert_eq!(state.script_number(99, running), 0);
    }
}
