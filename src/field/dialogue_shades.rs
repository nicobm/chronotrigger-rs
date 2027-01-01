//! `dialogue_shades.c`: the shaded ground of the dialogue window.

use crate::field::{Dialogue, DialogueShade, DIALOGUE_OPEN_LINES};

/// `FieldDialogueShade`: the grey mixed into one line of the window as far
/// as it is open.
#[must_use]
pub fn field_dialogue_shade(dialogue: &Dialogue, line: i32) -> DialogueShade {
    const SHADES: i32 = 8;
    const SHADE_LINES: i32 = DIALOGUE_OPEN_LINES / SHADES;
    let open = i32::from(dialogue.open_lines);
    let at = DIALOGUE_OPEN_LINES - open + line;
    if line == 2 * open - 1 {
        return DialogueShade::default();
    }
    if at < DIALOGUE_OPEN_LINES {
        DialogueShade {
            strength: (SHADES - at / SHADE_LINES) as u8,
            subtract: false,
        }
    } else {
        DialogueShade {
            strength: ((at - DIALOGUE_OPEN_LINES) / SHADE_LINES) as u8,
            subtract: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Dialogue;

    #[test]
    fn shades_are_light_above_middle_and_dark_below() {
        let dialogue = Dialogue {
            open_lines: 40,
            ..Dialogue::default()
        };
        assert_eq!(field_dialogue_shade(&dialogue, 0).strength, 8);
        assert!(!field_dialogue_shade(&dialogue, 0).subtract);
        assert_eq!(field_dialogue_shade(&dialogue, 20).strength, 4);
        assert_eq!(field_dialogue_shade(&dialogue, 40).strength, 0);
        assert!(field_dialogue_shade(&dialogue, 40).subtract);
        assert_eq!(field_dialogue_shade(&dialogue, 45).strength, 1);
        assert_eq!(field_dialogue_shade(&dialogue, 79), DialogueShade::default());
        let half = Dialogue {
            open_lines: 20,
            ..Dialogue::default()
        };
        assert_eq!(field_dialogue_shade(&half, 0).strength, 4);
        assert_eq!(field_dialogue_shade(&half, 39), DialogueShade::default());
    }
}
