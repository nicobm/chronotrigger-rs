//! `native/ct/src/input/touch_asked.c`: the controls for what an event script
//! asks of the player's buttons.
//!
//! The text of the place says which button does what; on a touch screen each
//! has a control of its own that shows what it is for.

use crate::field::event_conditions::{
    SCRIPT_ASKS_ANY, SCRIPT_ASKS_CONFIRM, SCRIPT_ASKS_DASH, SCRIPT_ASKS_TO_SAVE,
};
use crate::input::pads::{
    Buttons, BUTTON_A, BUTTON_B, BUTTON_L, BUTTON_R, BUTTON_X, BUTTON_Y,
};
use crate::input::touch_game::{TouchDeed, TouchSpot};

const STAYS: u8 = 24;

const fn spot_bits(spots: &[TouchSpot]) -> u64 {
    let mut mask = 0u64;
    let mut index = 0usize;
    while index < spots.len() {
        mask |= spots[index].bit();
        index += 1;
    }
    mask
}

struct Play {
    place: u16,
    buttons: Buttons,
    spots: u64,
}

const PLAYS: [Play; 10] = [
    // The machine in Lucca's house: a password from the letters.
    Play {
        place: 0x004,
        buttons: BUTTON_A | BUTTON_L | BUTTON_R,
        spots: spot_bits(&[
            TouchSpot::LetterA,
            TouchSpot::LetterB,
            TouchSpot::LetterL,
            TouchSpot::LetterR,
            TouchSpot::LetterX,
            TouchSpot::LetterY,
        ]),
    },
    // Leene's bell: how far away the leader stands is the player's to judge.
    Play {
        place: 0x005,
        buttons: BUTTON_A,
        spots: spot_bits(&[TouchSpot::Stop]),
    },
    // The dance of old.
    Play {
        place: 0x007,
        buttons: BUTTON_X | BUTTON_Y | BUTTON_L | BUTTON_R,
        spots: spot_bits(&[
            TouchSpot::Dance1,
            TouchSpot::Dance2,
            TouchSpot::Dance3,
            TouchSpot::Dance4,
        ]),
    },
    // The feast in Ioka: a dance of one's own for as long as one likes, and
    // the race with soup.
    Play {
        place: 0x118,
        buttons: BUTTON_X | BUTTON_Y | BUTTON_L | BUTTON_R | BUTTON_B,
        spots: spot_bits(&[
            TouchSpot::Dance1,
            TouchSpot::Dance2,
            TouchSpot::Dance3,
            TouchSpot::Dance4,
            TouchSpot::Dance5,
            TouchSpot::Stop,
        ]),
    },
    Play {
        place: 0x118,
        buttons: BUTTON_A,
        spots: spot_bits(&[TouchSpot::Drink]),
    },
    // The Epoch in the air for the first time: the levers that the others
    // shout for, one and then the other.
    Play {
        place: 0x179,
        buttons: BUTTON_X | BUTTON_Y,
        spots: spot_bits(&[TouchSpot::LetterX, TouchSpot::LetterY]),
    },
    // The factory's crane, and the door that wants a name.
    Play {
        place: 0x0E7,
        buttons: BUTTON_A | BUTTON_B | BUTTON_X | BUTTON_Y,
        spots: spot_bits(&[
            TouchSpot::LetterA,
            TouchSpot::LetterB,
            TouchSpot::LetterX,
            TouchSpot::LetterY,
        ]),
    },
    Play {
        place: 0x0EB,
        buttons: BUTTON_A | BUTTON_B | BUTTON_X | BUTTON_Y,
        spots: spot_bits(&[
            TouchSpot::LetterA,
            TouchSpot::LetterB,
            TouchSpot::LetterX,
            TouchSpot::LetterY,
        ]),
    },
    // Norstein Bekkler's tent: do as the doll does.
    Play {
        place: 0x1B2,
        buttons: BUTTON_A | BUTTON_Y | BUTTON_L | BUTTON_R,
        spots: spot_bits(&[
            TouchSpot::LeftArm,
            TouchSpot::RightArm,
            TouchSpot::Laugh,
            TouchSpot::Startle,
        ]),
    },
    // The contest of drinking.
    Play {
        place: 0x1B7,
        buttons: BUTTON_A,
        spots: spot_bits(&[TouchSpot::Drink]),
    },
];

/// The script-asked controls state (`touch_asked.c`'s static variables).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchAskedState {
    asking_place: u16,
    asked_for: Buttons,
    asked_left: u8,
    confirm_deed: TouchDeed,
    confirm_left: u8,
}

impl Default for TouchAskedState {
    fn default() -> Self {
        Self {
            asking_place: 0,
            asked_for: 0,
            asked_left: 0,
            confirm_deed: TouchDeed::None,
            confirm_left: 0,
        }
    }
}

impl TouchAskedState {
    /// `touch_script_asks`: an event script asks whether `button` is held or
    /// pressed, and the touch controls are told.
    pub fn script_asks(&mut self, place: u16, button: Buttons) {
        if button == SCRIPT_ASKS_CONFIRM || button == SCRIPT_ASKS_TO_SAVE {
            self.confirm_deed = if button == SCRIPT_ASKS_TO_SAVE {
                TouchDeed::Save
            } else {
                TouchDeed::Enter
            };
            self.confirm_left = STAYS;
            return;
        }
        if button == SCRIPT_ASKS_ANY || button == SCRIPT_ASKS_DASH {
            return;
        }
        if place != self.asking_place || self.asked_left == 0 {
            self.asked_for = 0;
        }
        self.asking_place = place;
        self.asked_for |= button;
        self.asked_left = STAYS;
    }

    /// `touch_asked_spots`: which controls are shown for the play at this
    /// place, or 0 when no script asks for one.
    #[must_use]
    pub fn asked_spots(&self) -> u64 {
        if self.asked_left == 0 {
            return 0;
        }
        for play in &PLAYS {
            if play.place == self.asking_place && (play.buttons & self.asked_for) != 0 {
                return play.spots;
            }
        }
        0
    }

    /// `touch_script_deed`: confirm is a save or an enter for a moment when a
    /// script asks for it.
    #[must_use]
    pub fn script_deed(&self) -> TouchDeed {
        if self.confirm_left != 0 {
            self.confirm_deed
        } else {
            TouchDeed::None
        }
    }

    /// `touch_asked_update`: once an update, counts both moments down.
    pub fn update(&mut self) {
        if self.asked_left != 0 {
            self.asked_left -= 1;
        }
        if self.confirm_left != 0 {
            self.confirm_left -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_spots_follow_the_place_and_asked_buttons() {
        let mut asked = TouchAskedState::default();
        assert_eq!(asked.asked_spots(), 0);
        asked.script_asks(0x004, BUTTON_A);
        let spots = asked.asked_spots();
        assert!(spots & TouchSpot::LetterA.bit() != 0);
        assert!(spots & TouchSpot::LetterY.bit() != 0);
        assert!(spots & TouchSpot::LetterL.bit() != 0);
        // Any other button of the play shows all controls of the play.
        assert!(spots & TouchSpot::LetterB.bit() != 0);
        // A different place replaces the play.
        asked.script_asks(0x005, BUTTON_A);
        assert_eq!(asked.asked_spots(), TouchSpot::Stop.bit());
        // Any/dash are no play of their own.
        asked.script_asks(0x005, SCRIPT_ASKS_ANY);
        assert_eq!(asked.asked_spots(), TouchSpot::Stop.bit());
    }

    #[test]
    fn asked_controls_expire_after_stays_updates() {
        let mut asked = TouchAskedState::default();
        asked.script_asks(0x007, BUTTON_X);
        for _ in 0..STAYS {
            assert_ne!(asked.asked_spots(), 0);
            asked.update();
        }
        assert_eq!(asked.asked_spots(), 0);
        asked.script_asks(0x007, BUTTON_X);
        assert_ne!(asked.asked_spots(), 0);
    }

    #[test]
    fn script_deed_shows_save_or_enter_for_a_moment() {
        let mut asked = TouchAskedState::default();
        assert_eq!(asked.script_deed(), TouchDeed::None);
        asked.script_asks(0, SCRIPT_ASKS_TO_SAVE);
        assert_eq!(asked.script_deed(), TouchDeed::Save);
        asked.update();
        assert_eq!(asked.script_deed(), TouchDeed::Save);
        asked.script_asks(0, SCRIPT_ASKS_CONFIRM);
        assert_eq!(asked.script_deed(), TouchDeed::Enter);
        for _ in 0..STAYS {
            asked.update();
        }
        assert_eq!(asked.script_deed(), TouchDeed::None);
    }
}
