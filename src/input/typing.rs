//! `native/ct/src/input/typing.c`: letters from a keyboard for name entry.

use crate::input::controls::Action;
use crate::platform::{self, Input, Key};
use crate::system::settings::settings_has_window;

pub const TYPED_ERASE: char = '\u{0008}';
pub const TYPED_DONE: char = '\r';

const TYPED_MOST: usize = 16;
const TYPING_KEYS: [(Key, Action); 6] = [
    (0x26, Action::Up),
    (0x28, Action::Down),
    (0x25, Action::Left),
    (0x27, Action::Right),
    (0x20, Action::Confirm),
    (0x09, Action::Next),
];

#[derive(Clone, Debug)]
pub struct TypingState {
    typed: [char; TYPED_MOST],
    typed_count: u8,
    asked: u8,
    keyboard_wanted: bool,
    keyboard_there: bool,
    keyboard_typing: bool,
}

impl Default for TypingState {
    fn default() -> Self {
        Self {
            typed: ['\0'; TYPED_MOST],
            typed_count: 0,
            asked: 0,
            keyboard_wanted: false,
            keyboard_there: false,
            keyboard_typing: true,
        }
    }
}

impl TypingState {
    /// Enables or disables direct keyboard typing for names. The enhanced
    /// mode enables it; `--original` disables it so the keyboard acts only as
    /// the SNES pad.
    pub fn set_keyboard_typing(&mut self, enabled: bool) {
        self.keyboard_typing = enabled;
        if !enabled {
            self.typed_count = 0;
            self.asked = 0;
            self.keyboard_wanted = false;
            self.keyboard_there = false;
        }
    }

    #[must_use]
    pub fn on(&self) -> bool {
        self.keyboard_typing && self.asked != 0
    }

    #[must_use]
    pub fn letters(&self, japanese: bool) -> bool {
        self.on() && !japanese
    }

    #[must_use]
    pub fn needs_keyboard(&self, japanese: bool) -> bool {
        self.keyboard_typing
            && !japanese
            && !settings_has_window()
            && !platform::display_info().keyboard
    }

    pub fn switch_keyboard(&mut self) {
        if self.keyboard_typing {
            self.keyboard_wanted = !self.keyboard_wanted;
        }
    }

    pub fn next_letter(&mut self) -> char {
        const ASKED_FOR: u8 = 4;
        if !self.keyboard_typing {
            return '\0';
        }
        let next = self.typed.first().copied().unwrap_or('\0');
        self.asked = ASKED_FOR;
        if self.typed_count == 0 {
            return '\0';
        }
        self.typed_count = self.typed_count.saturating_sub(1);
        let count = usize::from(self.typed_count);
        for index in 0..count {
            if let (Some(value), Some(slot)) =
                (self.typed.get(index + 1).copied(), self.typed.get_mut(index))
            {
                *slot = value;
            }
        }
        next
    }

    fn in_names(letter: char) -> bool {
        letter == TYPED_ERASE
            || letter == TYPED_DONE
            || letter.is_ascii_alphanumeric()
            || "!?/=-+%:&()'.,".contains(letter)
    }

    fn add(&mut self, letter: char, japanese: bool) {
        let ends = letter == TYPED_ERASE || letter == TYPED_DONE;
        if usize::from(self.typed_count) < TYPED_MOST
            && Self::in_names(letter)
            && (ends || !japanese)
            && let Some(slot) = self.typed.get_mut(usize::from(self.typed_count))
        {
            *slot = letter;
            self.typed_count = self.typed_count.saturating_add(1);
        }
    }

    fn add_letter(&mut self, letter: char, shift: bool, capitals: bool, japanese: bool) {
        let mut letter = letter;
        if letter.is_ascii_uppercase() && !capitals {
            letter = letter.to_ascii_lowercase();
        } else if letter.is_ascii_digit() && shift {
            const OVER_FIGURES: [char; 10] =
                [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
            if let Some(digit) = letter.to_digit(10)
                && let Some(over) = OVER_FIGURES.get(digit as usize)
            {
                letter = *over;
            }
        }
        self.add(letter, japanese);
    }

    fn add_signs(&mut self, input: &Input, shift: bool, japanese: bool) {
        const SIGNS: [(Key, char, char); 7] = [
            (0xBA, ':', ':'),
            (0xBB, '=', '+'),
            (0xBC, ',', ','),
            (0xBD, '-', '-'),
            (0xBE, '.', '.'),
            (0xBF, '/', '?'),
            (0xDE, '\'', '\''),
        ];
        for &(key, plain, shifted) in &SIGNS {
            if input.key_pressed(key) {
                self.add(if shift { shifted } else { plain }, japanese);
            }
        }
    }

    fn add_keys(&mut self, input: &Input, letters: &[u8], japanese: bool) {
        let shift = input.key_held(0x10);
        let lock = input.key_held(0x14);
        for &raw in letters {
            let letter = char::from(raw);
            self.add_letter(letter, shift, shift != lock, japanese);
        }
        self.add_signs(input, shift, japanese);
    }

    fn add_characters(&mut self, characters: &[u8], japanese: bool) {
        for &raw in characters {
            self.add(char::from(raw), japanese);
        }
    }

    /// `typing_read`: once per update before controls.
    pub fn read(&mut self, input: &Input, japanese: bool) {
        let letters = platform::take_typed();
        let characters = platform::take_characters();
        if !self.keyboard_typing {
            self.typed_count = 0;
            self.asked = 0;
            return;
        }
        if self.asked != 0 {
            self.asked -= 1;
        }
        if self.asked == 0 {
            self.typed_count = 0;
            self.keyboard_wanted = false;
        } else if self.needs_keyboard(japanese) {
            self.add_characters(&characters, japanese);
        } else {
            self.add_keys(input, &letters, japanese);
        }
        if self.keyboard_wanted != self.keyboard_there {
            self.keyboard_there = self.keyboard_wanted;
            platform::text_input(self.keyboard_there);
        }
    }

    #[must_use]
    pub fn is_typing_key(key: Key) -> bool {
        TYPING_KEYS.iter().any(|&(k, _)| k == key) || key == 0x0D || key == 0x08
    }

    #[must_use]
    pub fn typing_key_action(key: Key) -> Option<Action> {
        TYPING_KEYS
            .iter()
            .find(|&&(k, _)| k == key)
            .map(|&(_, action)| action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_characters_are_limited_to_name_letters() {
        let mut typing = TypingState::default();
        typing.add('A', false);
        typing.add('a', false);
        typing.add('!', false);
        typing.add(' ', false);
        typing.add(TYPED_ERASE, true);
        assert_eq!(typing.next_letter(), 'A');
        assert_eq!(typing.next_letter(), 'a');
        assert_eq!(typing.next_letter(), '!');
        assert_eq!(typing.next_letter(), TYPED_ERASE);
        assert_eq!(typing.next_letter(), '\0');
        assert!(typing.on());
    }

    #[test]
    fn shift_maps_digits_to_symbols() {
        let mut typing = TypingState::default();
        typing.add_letter('1', true, true, false);
        assert_eq!(typing.next_letter(), '!');
    }

    #[test]
    fn original_mode_disables_direct_keyboard_typing() {
        let mut typing = TypingState::default();
        typing.add_letter('A', false, false, false);
        typing.set_keyboard_typing(false);
        assert_eq!(typing.next_letter(), '\0');
        assert!(!typing.on());
        assert!(!typing.letters(false));
        let input = Input::default();
        typing.read(&input, false);
        assert_eq!(typing.next_letter(), '\0');
        typing.set_keyboard_typing(true);
        typing.add_letter('B', false, true, false);
        assert_eq!(typing.next_letter(), 'B');
    }
}
