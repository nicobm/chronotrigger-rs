//! The commands that switch something on for a track's voice and do more than
//! that (`driver/track_switches.c`).

use super::main::SoundDriver;
use super::{Layer, Track};
use crate::sound::{SYNTH_EFFECT_VOICES, SYNTH_SONG_VOICES};

impl SoundDriver {
    /// Sets how high the noise is, 0 to 31, or adds to it: one rate for the
    /// song and one for each effect.
    ///
    /// What is added starts again from 0 after 31, which moves it down. An
    /// effect that does not say a rate has the last that any other has set.
    pub fn set_noise_frequency(&mut self, track: &Track, rate: u8, add: bool) {
        const RATES: u32 = 32;
        let apply = |now: u8| -> u8 {
            let sum = if add {
                now as u32 + rate as u32
            } else {
                rate as u32
            };
            (sum % RATES) as u8
        };
        if track.layer != Layer::Song {
            let index = (track.voice.wrapping_sub(SYNTH_SONG_VOICES as u16)
                / SYNTH_EFFECT_VOICES as u16) as usize;
            let Some(slot) = self.effect_slots.get(index) else {
                return;
            };
            let value = apply(slot.noise_rate);
            if let Some(slot) = self.effect_slots.get_mut(index) {
                slot.noise_rate = value;
            }
            self.effect_noise_rate = value;
        } else {
            self.song.noise_rate = apply(self.song.noise_rate);
        }
    }
}

/// Lets the voice below a track bend its pitch. Of an effect only the upper
/// voice can be bent.
pub fn pitch_mod_on(track: &mut Track) {
    if track.layer == Layer::Song
        || !track
            .voice
            .wrapping_sub(SYNTH_SONG_VOICES as u16)
            .is_multiple_of(SYNTH_EFFECT_VOICES as u16)
    {
        track.pitch_mod = true;
    }
}

/// Starts a slur: the notes run into each other and only the first is struck.
pub fn slur_on(track: &mut Track) {
    track.slur = true;
    track.slurred = false;
}

/// Ends a slur and a roll, so that the last note is let go.
pub fn end_slur_and_roll(track: &mut Track) {
    track.slur = false;
    track.roll = false;
}
