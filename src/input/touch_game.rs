//! `native/ct/src/input/touch_game.h`: what the game is doing, for touch controls.

/// `TouchLayout`: what kind of place the game is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchLayout {
    #[default]
    Watch = 0,
    Talk,
    Walk,
    Menu,
    Battle,
    Dial,
    Race,
    Look,
}

/// `TouchSpot`: a touch button, one bit in `TouchGame::spots`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchSpot {
    #[default]
    Hand = 0,
    Prompt,
    Menu,
    Party,
    Time,
    Map,
    Dash,
    Pause,
    Next,
    Move,
    Stop,
    Drink,
    Dance1,
    Dance2,
    Dance3,
    Dance4,
    Dance5,
    LeftArm,
    RightArm,
    Laugh,
    Startle,
    LetterA,
    LetterB,
    LetterL,
    LetterR,
    LetterX,
    LetterY,
    Code,
    Back,
    Done,
    Erase,
    Type,
    Delete,
    Reset,
    Leave,
    Less,
    More,
    LessTen,
    MoreTen,
    PageUp,
    PageDown,
    Before,
    After,
    Run,
    Boost,
    TurnLeft,
    TurnRight,
    Nearer,
    Farther,
}

pub const TOUCH_SPOTS: usize = 49;

impl TouchSpot {
    #[must_use]
    pub const fn bit(self) -> u64 {
        1u64 << (self as u8)
    }
}

/// `SPOT_BIT(spot)`.
#[must_use]
pub const fn spot_bit(spot: TouchSpot) -> u64 {
    spot.bit()
}

/// `TouchDeed`: what ACTION_CONFIRM does where the party is now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchDeed {
    #[default]
    None = 0,
    Talk,
    Look,
    Open,
    Save,
    Enter,
    BoardEpoch,
    BoardDactyls,
    Land,
    Go,
}

pub const TOUCH_DEEDS: usize = 10;

/// `TouchPrompt`: where the prompt is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPrompt {
    pub x: i16,
    pub y: i16,
    pub hangs: bool,
}

/// `TouchTarget`: something on the picture that is touched itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchTarget {
    pub x: i16,
    pub y: i16,
    pub wide: i16,
    pub high: i16,
}

pub const TOUCH_TARGETS: usize = 8;

/// `touch_line_target`: a line of a list whose first line is at `x, y`.
#[must_use]
pub fn touch_line_target(x: i16, y: i16, wide: i16, high: i16, n: i32) -> TouchTarget {
    TouchTarget {
        x,
        y: (i32::from(y) + n * i32::from(high)) as i16,
        wide,
        high,
    }
}

/// `TouchGame`: what an area tells the touch controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchGame {
    pub layout: TouchLayout,
    pub may_pass: bool,
    pub new_presses_only: bool,
    pub eight_ways: bool,
    pub done_confirms: bool,
    pub deed: TouchDeed,
    pub prompt_shown: bool,
    pub prompt: TouchPrompt,
    pub spots: u64,
    pub leader: u8,
    pub era: u8,
    pub target_count: u8,
    pub chosen: u8,
    pub targets: [TouchTarget; TOUCH_TARGETS],
    pub free_from: i16,
    pub free_to: i16,
}

impl Default for TouchGame {
    fn default() -> Self {
        Self {
            layout: TouchLayout::Watch,
            may_pass: false,
            new_presses_only: false,
            eight_ways: false,
            done_confirms: false,
            deed: TouchDeed::None,
            prompt_shown: false,
            prompt: TouchPrompt::default(),
            spots: 0,
            leader: 0,
            era: 0,
            target_count: 0,
            chosen: 0,
            targets: [TouchTarget::default(); TOUCH_TARGETS],
            free_from: 0,
            free_to: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_fit_in_the_bit_mask_and_next_is_bit_eight() {
        assert_eq!(TouchSpot::Next as u8, 8);
        assert_eq!(TouchSpot::Farther as u8, (TOUCH_SPOTS - 1) as u8);
        assert_eq!(spot_bit(TouchSpot::Next), 1 << 8);
        assert_eq!(TOUCH_SPOTS, (TouchSpot::Farther as usize) + 1);
    }

    #[test]
    fn line_targets_step_by_the_line_height() {
        let target = touch_line_target(10, 20, 30, 16, 2);
        assert_eq!(
            target,
            TouchTarget {
                x: 10,
                y: 52,
                wide: 30,
                high: 16
            }
        );
    }
}
