//! `sound_effects.c`: the menus' own sound effects: one for the hand, one for
//! a choice, and those that screens name.

use crate::sound::{SOUND_EFFECT, SOUND_EFFECT_LOWER};

const PAUSE_FRAMES: u8 = 3;
const MIDDLE: u8 = 0x80;

/// What playing a menu sound asks of the sound module.
pub trait MenuSoundHost {
    fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8);
}

/// The menu effects' pause and last effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuSoundState {
    pub effect_pause: u8,
    pub effect_last: u8,
}

/// `MenuSoundRequest`: plays an effect in the middle between left and right,
/// unless it was played a moment ago.
fn menu_sound_request(
    state: &mut MenuSoundState,
    host: &mut dyn MenuSoundHost,
    command: u8,
    effect: u8,
) {
    if state.effect_pause != 0 && effect == state.effect_last {
        return;
    }
    state.effect_last = effect;
    state.effect_pause = PAUSE_FRAMES;
    host.sound_request(command, effect, MIDDLE, 0);
}

/// `MenuSoundPlay`: plays an effect.
pub fn menu_sound_play(state: &mut MenuSoundState, host: &mut dyn MenuSoundHost, effect: u8) {
    menu_sound_request(state, host, SOUND_EFFECT, effect);
}

/// `MenuSoundLowerVoices`: plays an effect at once beside another one.
pub fn menu_sound_lower_voices(
    state: &mut MenuSoundState,
    host: &mut dyn MenuSoundHost,
    effect: u8,
) {
    state.effect_pause = 0;
    menu_sound_request(state, host, SOUND_EFFECT_LOWER, effect);
}

/// `MenuCursorSound`: plays the sound of the hand, effect 0.
pub fn menu_cursor_sound(state: &mut MenuSoundState, host: &mut dyn MenuSoundHost) {
    menu_sound_play(state, host, 0);
}

/// `MenuSoundOne`: plays effect 1: a way back, or something that is not to be
/// had.
pub fn menu_sound_one(state: &mut MenuSoundState, host: &mut dyn MenuSoundHost) {
    menu_sound_play(state, host, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        calls: Vec<(u8, u8, u8, u8)>,
    }
    impl MenuSoundHost for Host {
        fn sound_request(&mut self, command: u8, effect: u8, middle: u8, fourth: u8) {
            self.calls.push((command, effect, middle, fourth));
        }
    }

    #[test]
    fn same_effect_is_held_back_and_lower_voices_plays_at_once() {
        let mut state = MenuSoundState::default();
        let mut host = Host { calls: Vec::new() };
        menu_cursor_sound(&mut state, &mut host);
        menu_cursor_sound(&mut state, &mut host);
        assert_eq!(host.calls, vec![(SOUND_EFFECT, 0, MIDDLE, 0)]);
        assert_eq!(state.effect_pause, 3);
        state.effect_pause = 0;
        menu_sound_one(&mut state, &mut host);
        assert_eq!(host.calls.len(), 2);
        assert_eq!(host.calls[1], (SOUND_EFFECT, 1, MIDDLE, 0));
        state.effect_pause = 2;
        menu_sound_lower_voices(&mut state, &mut host, 1);
        assert_eq!(host.calls.len(), 3);
        assert_eq!(host.calls[2], (SOUND_EFFECT_LOWER, 1, MIDDLE, 0));
        assert_eq!(state.effect_pause, 3);
    }
}
