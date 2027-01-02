//! `native/ct/src/system/window_wipe.c`: the ragged wipe and the game's
//! deterministic random numbers.

use crate::system::game::PlayTime;
use crate::video::lines::{LINE_WIN1_LEFT, LINE_WIN1_RIGHT, LINE_WIN2_LEFT, LINE_WIN2_RIGHT, LINES_FIRST, LINES_LAST};
use crate::video::picture::{Picture, PICTURE_LEFT};
use crate::video::view::View;

const STEPS: u8 = 32;
const ROWS_BESIDE: i32 = 64;
const WIPE_LINES: usize = 224 + 2 * ROWS_BESIDE as usize;
const WHOLE_WAY: u32 = 0x100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WipeWay {
    #[default]
    Rests = 0,
    Covers = 1,
    Uncovers = 2,
}

impl WipeWay {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Covers,
            2 => Self::Uncovers,
            _ => Self::Rests,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WipeState {
    way: WipeWay,
    steps: u8,
    edges: [u16; WIPE_LINES],
}

impl Default for WipeState {
    fn default() -> Self {
        Self {
            way: WipeWay::Rests,
            steps: 0,
            edges: [0; WIPE_LINES],
        }
    }
}

impl WipeState {
    pub fn start(&mut self, way: WipeWay) {
        self.way = way;
        self.steps = 0;
        let value = if way == WipeWay::Uncovers { WHOLE_WAY as u16 } else { 0 };
        self.edges.fill(value);
    }

    #[must_use]
    pub fn going(&self) -> WipeWay {
        self.way
    }

    #[must_use]
    pub fn steps(&self) -> u8 {
        self.steps
    }

    /// One frame of the wipe.
    pub fn step(&mut self, random: &mut RandomState, time: &PlayTime) -> bool {
        if self.way == WipeWay::Rests {
            return false;
        }
        self.steps = self.steps.saturating_add(1);
        if self.steps >= STEPS {
            self.way = WipeWay::Rests;
            self.steps = 0;
            return false;
        }
        let mut together = 0u32;
        let mut speed = 0u16;
        let mut high = 0u16;
        for line in 0..WIPE_LINES {
            if together == 0 {
                let count = u16::from(system_random(random, time) & 0x1F) + 3;
                // When a line on the way back reaches the rim the original
                // puts 3 in the high byte of the next run, so the current
                // speed holds for every line that is left.
                together = u32::from((high << 8) | count);
                speed = u16::from(system_random(random, time) & 0x03) + 8;
            }
            together -= 1;
            let edge = &mut self.edges[line];
            if self.way == WipeWay::Uncovers {
                if *edge < speed {
                    *edge = 0;
                    high = 3;
                } else {
                    *edge -= speed;
                }
            } else {
                *edge = (*edge + speed).min(WHOLE_WAY as u16);
            }
        }
        true
    }

    /// `WindowWipeDraw`: draws the wipe into the picture's line values.
    pub fn draw(&self, picture: &mut Picture, view: &View, window: usize) {
        let first = picture.first_column(view);
        let columns = picture.last_column(view) + 1 - first;
        let (left_field, right_field) = if window == 0 {
            (LINE_WIN1_LEFT, LINE_WIN1_RIGHT)
        } else {
            (LINE_WIN2_LEFT, LINE_WIN2_RIGHT)
        };
        picture.window_edges_off(window);
        let count = (LINES_LAST - LINES_FIRST + 1) as usize;
        let mut left_values = vec![0i32; count];
        let mut right_values = vec![0i32; count];
        for line in LINES_FIRST..=LINES_LAST {
            let kept = (line + ROWS_BESIDE).clamp(0, WIPE_LINES as i32 - 1) as usize;
            let covered = i64::from(self.edges[kept]) * i64::from(columns) / i64::from(WHOLE_WAY);
            let covered_i32 = covered as i32;
            let index = (line - LINES_FIRST) as usize;
            if let (Some(left), Some(right)) = (left_values.get_mut(index), right_values.get_mut(index)) {
                *left = if covered_i32 != 0 { PICTURE_LEFT } else { 1 };
                *right = if covered_i32 != 0 {
                    first + covered_i32 - 1
                } else {
                    0
                };
            }
        }
        {
            let mut left = picture.lines_tall(left_field);
            for (offset, &value) in left_values.iter().enumerate() {
                left.set(LINES_FIRST + offset as i32, value);
            }
        }
        {
            let mut right = picture.lines_tall(right_field);
            for (offset, &value) in right_values.iter().enumerate() {
                right.set(LINES_FIRST + offset as i32, value);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RandomState {
    kept: u16,
    frames: u16,
}

impl RandomState {
    pub fn frame(&mut self) {
        self.frames = self.frames.wrapping_add(1);
    }

    /// `SystemRandomWord`: the original's deterministic random sequence,
    /// stirred with the playing time and frame count.
    pub fn word(&mut self, time: &PlayTime) -> u16 {
        let mut number = self
            .kept
            .wrapping_add(u16::from(time.frames))
            .wrapping_add(u16::from(time.seconds) << 8)
            .wrapping_add(self.frames.wrapping_mul(0x0101))
            .wrapping_add(0x2D51);
        if number == 0 {
            number = 0x6255;
        }
        number ^= number << 7;
        number ^= number >> 9;
        number ^= number << 8;
        self.kept = number;
        number
    }

    /// `SystemRandom`: a byte of the word.
    pub fn byte(&mut self, time: &PlayTime) -> u8 {
        let number = self.word(time);
        (number ^ (number >> 8)) as u8
    }
}

pub fn window_wipe_start(wipe: &mut WipeState, way: WipeWay) {
    wipe.start(way);
}

pub fn window_wipe_going(wipe: &WipeState) -> WipeWay {
    wipe.going()
}

pub fn window_wipe_step(wipe: &mut WipeState, random: &mut RandomState, time: &PlayTime) -> bool {
    wipe.step(random, time)
}

pub fn window_wipe_steps(wipe: &WipeState) -> u8 {
    wipe.steps()
}

pub fn window_wipe_draw(picture: &mut Picture, view: &View, wipe: &WipeState, window: usize) {
    wipe.draw(picture, view, window);
}

pub fn system_random_frame(random: &mut RandomState) {
    random.frame();
}

pub fn system_random_word(random: &mut RandomState, time: &PlayTime) -> u16 {
    random.word(time)
}

pub fn system_random(random: &mut RandomState, time: &PlayTime) -> u8 {
    random.byte(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_sequence_is_deterministic_and_nonzero() {
        let time = PlayTime {
            frames: 12,
            seconds: 3,
            ..PlayTime::default()
        };
        let mut a = RandomState::default();
        let mut b = RandomState::default();
        for _ in 0..100 {
            let va = a.byte(&time);
            let vb = b.byte(&time);
            assert_eq!(va, vb);
        }
        assert_ne!(RandomState::default().word(&time), 0);
    }

    #[test]
    fn wipe_back_clipping_holds_the_speed_for_all_remaining_lines() {
        let time = PlayTime::default();
        let mut random = RandomState::default();
        let mut wipe = WipeState::default();
        wipe.start(WipeWay::Uncovers);
        wipe.edges.fill(0x80);
        wipe.edges[0] = 0;
        let mut expected = RandomState::default();
        for _ in 0..4 {
            let _ = expected.byte(&time);
        }
        assert!(wipe.step(&mut random, &time));
        assert_eq!(random, expected);
    }

    #[test]
    fn wipe_covers_in_at_most_32_steps() {
        let time = PlayTime::default();
        let mut random = RandomState::default();
        let mut wipe = WipeState::default();
        wipe.start(WipeWay::Covers);
        let mut steps = 0;
        while wipe.step(&mut random, &time) {
            steps += 1;
            assert!(steps <= 32);
        }
        assert_eq!(steps, 31);
        assert_eq!(wipe.going(), WipeWay::Rests);
    }
}
