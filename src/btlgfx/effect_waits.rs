//! `effect_waits.c`: frames that pass while the battle's menus go on, and the
//! sounds that effects ask for. The sound requests are ported; the two wait
//! flows wait for the battle menus module.

use crate::btlgfx::screen::EffectState;
use crate::sound::{SOUND_EFFECT, sound_request};

/// Where battle sounds are requested; the game routes it to the sound stack.
pub trait SoundHost {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
}

/// The default sound host, sending requests to the global sound stack.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalSound;

impl SoundHost for GlobalSound {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        sound_request(command, value_1, value_2, value_3);
    }
}

/// `BattleGfxPlaySound`: plays a sound of the battle's at a place between the
/// speakers.
pub fn battle_gfx_play_sound(host: &mut dyn SoundHost, sound: u8, place: u8) {
    host.request(SOUND_EFFECT, sound, place, 0);
}

/// `BattleGfxPlayAskedSound`: plays the sound that an effect has asked for,
/// if there is one.
pub fn battle_gfx_play_asked_sound(host: &mut dyn SoundHost, effect: &mut EffectState) {
    if !effect.sound_waits {
        return;
    }
    effect.sound_waits = false;
    battle_gfx_play_sound(host, effect.sound, effect.sound_place);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SoundHost for Recorder {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn battle_sounds_request_the_effect_line_and_clear_waits() {
        let mut recorder = Recorder::default();
        battle_gfx_play_sound(&mut recorder, 7, 0x80);
        assert_eq!(recorder.requests, vec![(SOUND_EFFECT, 7, 0x80, 0)]);
        let mut effect = EffectState::default();
        battle_gfx_play_asked_sound(&mut recorder, &mut effect);
        assert_eq!(recorder.requests.len(), 1);
        effect.sound_waits = true;
        effect.sound = 9;
        effect.sound_place = 0x40;
        battle_gfx_play_asked_sound(&mut recorder, &mut effect);
        assert!(!effect.sound_waits);
        assert_eq!(recorder.requests[1], (SOUND_EFFECT, 9, 0x40, 0));
    }
}
