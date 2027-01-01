//! `touch_asked.c`: the controls for what an event script asks of the
//! player's buttons. The place's text says which button does what; on a touch
//! screen each has a control of its own that shows what it does.

use crate::field::event_conditions::{
    FieldTouchAsksHost, SCRIPT_ASKS_ANY, SCRIPT_ASKS_CONFIRM, SCRIPT_ASKS_DASH,
    SCRIPT_ASKS_TO_SAVE,
};
use crate::input::pads::Buttons;
use crate::input::touch_game::{TouchDeed, TouchSpot, spot_bit};

/// Places whose scripts ask for buttons in a play of their own, and all the
/// controls of that play. They come together, whichever button the script
/// asked for just now: a lock does not say its next letter.
const PLAYS: &[(u16, Buttons, u64)] = &[
    // The machine in Lucca's house: a password from the letters.
    (
        0x004,
        crate::input::pads::BUTTON_A
            | crate::input::pads::BUTTON_L
            | crate::input::pads::BUTTON_R,
        spot_bit(TouchSpot::LetterA)
            | spot_bit(TouchSpot::LetterB)
            | spot_bit(TouchSpot::LetterL)
            | spot_bit(TouchSpot::LetterR)
            | spot_bit(TouchSpot::LetterX)
            | spot_bit(TouchSpot::LetterY),
    ),
    // Leene's bell: how far away the leader stands is the player's to judge.
    (0x005, crate::input::pads::BUTTON_A, spot_bit(TouchSpot::Stop)),
    // The dance of old.
    (
        0x007,
        crate::input::pads::BUTTON_X
            | crate::input::pads::BUTTON_Y
            | crate::input::pads::BUTTON_L
            | crate::input::pads::BUTTON_R,
        spot_bit(TouchSpot::Dance1)
            | spot_bit(TouchSpot::Dance2)
            | spot_bit(TouchSpot::Dance3)
            | spot_bit(TouchSpot::Dance4),
    ),
    // The feast in Ioka: a dance of one's own for as long as one likes, and
    // the race with soup.
    (
        0x118,
        crate::input::pads::BUTTON_X
            | crate::input::pads::BUTTON_Y
            | crate::input::pads::BUTTON_L
            | crate::input::pads::BUTTON_R
            | crate::input::pads::BUTTON_B,
        spot_bit(TouchSpot::Dance1)
            | spot_bit(TouchSpot::Dance2)
            | spot_bit(TouchSpot::Dance3)
            | spot_bit(TouchSpot::Dance4)
            | spot_bit(TouchSpot::Dance5)
            | spot_bit(TouchSpot::Stop),
    ),
    (0x118, crate::input::pads::BUTTON_A, spot_bit(TouchSpot::Drink)),
    // The Epoch in the air for the first time: the levers that the others
    // shout for, one and then the other.
    (
        0x179,
        crate::input::pads::BUTTON_X | crate::input::pads::BUTTON_Y,
        spot_bit(TouchSpot::LetterX) | spot_bit(TouchSpot::LetterY),
    ),
    // The factory's crane, and the door that wants a name.
    (
        0x0E7,
        crate::input::pads::BUTTON_A
            | crate::input::pads::BUTTON_B
            | crate::input::pads::BUTTON_X
            | crate::input::pads::BUTTON_Y,
        spot_bit(TouchSpot::LetterA)
            | spot_bit(TouchSpot::LetterB)
            | spot_bit(TouchSpot::LetterX)
            | spot_bit(TouchSpot::LetterY),
    ),
    (
        0x0EB,
        crate::input::pads::BUTTON_A
            | crate::input::pads::BUTTON_B
            | crate::input::pads::BUTTON_X
            | crate::input::pads::BUTTON_Y,
        spot_bit(TouchSpot::LetterA)
            | spot_bit(TouchSpot::LetterB)
            | spot_bit(TouchSpot::LetterX)
            | spot_bit(TouchSpot::LetterY),
    ),
    // Norstein Bekkler's tent: do as the doll does.
    (
        0x1B2,
        crate::input::pads::BUTTON_A
            | crate::input::pads::BUTTON_Y
            | crate::input::pads::BUTTON_L
            | crate::input::pads::BUTTON_R,
        spot_bit(TouchSpot::LeftArm)
            | spot_bit(TouchSpot::RightArm)
            | spot_bit(TouchSpot::Laugh)
            | spot_bit(TouchSpot::Startle),
    ),
    // The contest of drinking.
    (0x1B7, crate::input::pads::BUTTON_A, spot_bit(TouchSpot::Drink)),
];

/// A script comes to its question again and again, with some frames between;
/// so long the answer's control stays (in updates).
pub const STAYS: u8 = 24;

/// The state that `touch_asked.c` keeps for the script's button questions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchAsked {
    asking_place: u16,
    asked_for: Buttons,
    asked_left: u8,
    confirm_deed: TouchDeed,
    confirm_left: u8,
}

impl TouchAsked {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `touch_script_asks`: records the button an event script asked about.
    pub fn touch_script_asks(&mut self, place: u16, button: Buttons) {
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
            return; // A touch on the picture is any button; dash has its own.
        }
        if place != self.asking_place || self.asked_left == 0 {
            self.asked_for = 0;
        }
        self.asking_place = place;
        self.asked_for |= button;
        self.asked_left = STAYS;
    }

    /// `touch_asked_spots`: the places' special controls for the script's
    /// question, or none.
    #[must_use]
    pub fn touch_asked_spots(&self) -> u64 {
        if self.asked_left == 0 {
            return 0;
        }
        for &(place, buttons, spots) in PLAYS {
            if place == self.asking_place && buttons & self.asked_for != 0 {
                return spots;
            }
        }
        0
    }

    /// `touch_script_deed`: what confirm does by the script, for some moments.
    #[must_use]
    pub fn touch_script_deed(&self) -> TouchDeed {
        if self.confirm_left != 0 {
            self.confirm_deed
        } else {
            TouchDeed::None
        }
    }

    /// `touch_asked_update`: once an update, runs the remembered moments down.
    pub fn touch_asked_update(&mut self) {
        if self.asked_left != 0 {
            self.asked_left -= 1;
        }
        if self.confirm_left != 0 {
            self.confirm_left -= 1;
        }
    }
}

impl FieldTouchAsksHost for TouchAsked {
    fn touch_script_asks(&mut self, place: u16, button: Buttons) {
        TouchAsked::touch_script_asks(self, place, button);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::pads::{BUTTON_A, BUTTON_B};

    #[test]
    fn script_asks_show_the_play_spots_and_confirm_deed() {
        let mut asked = TouchAsked::new();
        assert_eq!(asked.touch_asked_spots(), 0);
        assert_eq!(asked.touch_script_deed(), TouchDeed::None);

        asked.touch_script_asks(0x005, BUTTON_A);
        assert_eq!(asked.touch_asked_spots(), spot_bit(TouchSpot::Stop));
        // Later asks from the same play add the control without replacing it.
        asked.touch_script_asks(0x118, BUTTON_B);
        assert_eq!(
            asked.touch_asked_spots(),
            spot_bit(TouchSpot::Dance1)
                | spot_bit(TouchSpot::Dance2)
                | spot_bit(TouchSpot::Dance3)
                | spot_bit(TouchSpot::Dance4)
                | spot_bit(TouchSpot::Dance5)
                | spot_bit(TouchSpot::Stop)
        );
        // Another place starts its own play afresh.
        asked.touch_script_asks(0x004, BUTTON_A);
        assert_eq!(
            asked.touch_asked_spots(),
            spot_bit(TouchSpot::LetterA)
                | spot_bit(TouchSpot::LetterB)
                | spot_bit(TouchSpot::LetterL)
                | spot_bit(TouchSpot::LetterR)
                | spot_bit(TouchSpot::LetterX)
                | spot_bit(TouchSpot::LetterY)
        );
        // Any/dash ask about controls the overlay already has.
        asked.touch_script_asks(0x1B7, BUTTON_B);
        assert_eq!(asked.touch_asked_spots(), 0);

        asked.touch_script_asks(0, SCRIPT_ASKS_CONFIRM);
        assert_eq!(asked.touch_script_deed(), TouchDeed::Enter);
        asked.touch_script_asks(0, SCRIPT_ASKS_TO_SAVE);
        assert_eq!(asked.touch_script_deed(), TouchDeed::Save);
    }

    #[test]
    fn asked_moments_run_down_with_updates() {
        let mut asked = TouchAsked::new();
        asked.touch_script_asks(0x005, BUTTON_A);
        asked.touch_script_asks(0, SCRIPT_ASKS_CONFIRM);
        for _ in 0..STAYS {
            asked.touch_asked_update();
        }
        assert_eq!(asked.touch_asked_spots(), 0);
        assert_eq!(asked.touch_script_deed(), TouchDeed::None);
        asked.touch_asked_update();
        assert_eq!(asked.touch_asked_spots(), 0);
    }
}
