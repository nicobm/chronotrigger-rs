//! From a semitone to the speed at which a voice plays its sample
//! (`driver/pitch.c`). A pitch of 4096 is one value of the sample a frame.

use crate::data::sound_tables::SEMITONES;

use super::main::SoundDriver;
use super::{Layer, Track};

/// Works out the pitch of a track's note for its instrument.
///
/// The semitone's pitch is multiplied by the instrument's tuning, moved by the
/// track's detune in 256ths; a tuning below one half stands for one and that
/// much. The result is doubled or halved from octave 4, the table's, to the
/// note's. Far above that it runs over the top and starts again from below.
#[must_use]
pub fn work_out_pitch(track: &Track) -> u16 {
    const OCTAVE_AS_TABLED: i32 = 4;
    const HALF: i32 = 0x80;
    const SEMI: u8 = SEMITONES as u8;
    let base = super::super::tables()
        .and_then(|t| t.note_pitches.get((track.note % SEMI) as usize))
        .copied()
        .unwrap_or(0) as i32;
    let mut octave = (track.note / SEMI) as i32;
    let coarse = ((track.tuning >> 8) as i32 + track.detune as i32) & 0xFF;
    let fine = (track.tuning & 0xFF) as i32;
    let mut pitch = (coarse * base) >> 8;
    pitch += ((pitch >> 8) * fine) >> 8;
    if coarse < HALF {
        pitch += base;
    }
    while octave > OCTAVE_AS_TABLED {
        pitch = (pitch * 2) & 0xFFFF;
        octave -= 1;
    }
    (pitch >> (OCTAVE_AS_TABLED - octave)) as u16
}

impl SoundDriver {
    /// Gives a voice its pitch: the track's, bent by its vibrato, and as the
    /// game has it raised or lowered for the song, or raised for the upper line
    /// of effects.
    ///
    /// The fastest a voice can go is four values a frame; beyond that it starts
    /// again from standing still. The voices get their pitches one after the
    /// other, some half a millisecond apart. That is heard: where several play
    /// the same in different octaves, each change of pitch moves them a little
    /// against each other, so that they do not all add up.
    pub fn write_voice_pitch(&mut self, track: &Track) {
        const ONE_VALUE: i32 = 4096;
        const TOP: i32 = 4 * ONE_VALUE;
        let mut pitch = ((track.pitch >> 8) & 0xFFFF) as i32 + track.vibrato_pitch as i32;
        pitch &= 0xFFFF;
        if track.layer == Layer::Song {
            let ratio = self.mix.pitch_ratio.value();
            if ratio >= 0 {
                pitch += 2 * ((pitch * ratio) >> 8);
            } else {
                pitch = (pitch * (256 + ratio)) >> 8;
            }
        } else if track.layer == Layer::UpperEffects {
            pitch += 2 * ((pitch * self.mix.effect_pitch as i32) >> 8);
        }
        let rate = (pitch % TOP) as f32 / ONE_VALUE as f32;
        let after = self.frames_into_step(track);
        self.synth.synth_rate(track.voice as usize, rate, after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::test_support;

    fn base(note: u8) -> i32 {
        let table = test_support::ensure_tables();
        table.note_pitches[(note % 12) as usize] as i32
    }

    #[test]
    fn work_out_pitch_octaves_semitones_tuning_and_detune() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();

        // Octave 4 semitone 0, tuning 0 (1.0x): the exact table base.
        let mut track = Track {
            note: 48,
            tuning: 0,
            ..Track::default()
        };
        assert_eq!(work_out_pitch(&track) as i32, base(48));

        // Semitone within the octave selects another entry.
        track.note = 49;
        assert_eq!(work_out_pitch(&track) as i32, base(49));

        // Octave 3 halves, octave 5 doubles.
        track.note = 36;
        assert_eq!(work_out_pitch(&track) as i32, base(36) >> 1);
        track.note = 60;
        assert_eq!(work_out_pitch(&track) as i32, base(60) << 1);

        // Tuning 0x1000 is coarse 16/256 above one (plus the base addition),
        // tuning 0x20FF adds a fine 255/256 step of the coarse pitch.
        let base48 = base(48);
        track.note = 48;
        track.tuning = 0x1000;
        let expected = ((16 * base48) >> 8) + base48;
        assert_eq!(work_out_pitch(&track) as i32, expected);
        track.tuning = 0x20FF;
        let coarse_pitch = (32 * base48) >> 8;
        let expected_fine =
            coarse_pitch + (((coarse_pitch >> 8) * 0xFF) >> 8) + base48;
        assert_eq!(work_out_pitch(&track) as i32, expected_fine);
        assert!(expected_fine > ((32 * base48) >> 8) + base48);

        // Detune +16 gives coarse 16 with the base addition; -16 wraps to 240.
        track.tuning = 0;
        track.detune = 16;
        assert_eq!(
            work_out_pitch(&track) as i32,
            ((16 * base(48)) >> 8) + base(48)
        );
        track.detune = -16;
        assert_eq!(
            work_out_pitch(&track) as i32,
            (240 * base(48)) >> 8
        );
    }

    #[test]
    fn work_out_pitch_high_notes_wrap_at_16_bits() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();
        // Note 240 is octave 20, 16 octaves above the table's octave 4:
        // each doubled octave is masked to 16 bits and the final shift is 0.
        let track = Track {
            note: 240,
            tuning: 0,
            ..Track::default()
        };
        let mut expected = base(240);
        for _ in 0..16 {
            expected = (expected * 2) & 0xFFFF;
        }
        assert_eq!(work_out_pitch(&track) as i32, expected);
    }
}
