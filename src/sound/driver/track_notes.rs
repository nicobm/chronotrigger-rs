//! The commands that change how a track's notes are played: slides,
//! instrument and envelope (`driver/track_notes.c`).

use crate::data::sound_tables::{
    FIXED_INSTRUMENTS, INSTRUMENT_OF_SONG, INSTRUMENT_PULSE, SOUND_SAMPLES, SONG_SAMPLES,
    SoundInstrument,
};

use super::main::SoundDriver;
use super::{Envelope, Track};
use crate::sound::SOUND_NO_SONG;
use crate::sound::synth::synth_envelope_of;

/// Makes the next note or tie slide to another pitch, `semitones` off, over
/// one tick more than `ticks`.
pub fn set_slide(track: &mut Track, ticks: u8, semitones: i8) {
    track.slide_ticks = ticks as u16 + 1;
    track.slide_way = semitones;
}

fn own_envelope(instrument: &SoundInstrument) -> Envelope {
    Envelope {
        attack: instrument.attack,
        decay: instrument.decay,
        sustain_level: instrument.sustain_level,
        sustain_rate: instrument.sustain_rate,
    }
}

impl SoundDriver {
    /// One of the songs' samples, by its number from 1.
    fn sample_instrument(&self, sample: u8) -> Option<SoundInstrument> {
        if sample == 0 || sample as usize > SOUND_SAMPLES {
            return None;
        }
        super::super::tables()?
            .instrument(FIXED_INSTRUMENTS + sample as usize)
            .copied()
    }

    /// An effect can ask for the song's instruments as well, whichever these
    /// are.
    #[must_use]
    pub fn instrument_of(&self, number: u8) -> Option<SoundInstrument> {
        let own = number.wrapping_sub(INSTRUMENT_OF_SONG);
        if (number as usize) < FIXED_INSTRUMENTS {
            return super::super::tables()?
                .instrument(number as usize)
                .copied();
        }
        if number == INSTRUMENT_PULSE {
            return super::super::tables()?
                .instrument(FIXED_INSTRUMENTS)
                .copied();
        }
        if number < INSTRUMENT_OF_SONG
            || own as usize >= SONG_SAMPLES
            || self.song_loaded == SOUND_NO_SONG
        {
            return None;
        }
        if own == 0 && self.other_sample != 0 {
            return self.sample_instrument(self.other_sample);
        }
        let sample = super::super::tables()?
            .song(self.song_loaded as usize)?
            .samples
            .get(own as usize)
            .copied()?;
        self.sample_instrument(sample)
    }

    /// Puts another sample in the place of the song's first one, while the
    /// song plays on. Notes that sound go on with the one they were struck
    /// with.
    pub fn set_other_sample(&mut self, sample: u8) {
        if sample as usize <= SOUND_SAMPLES {
            self.other_sample = sample;
        }
    }

    /// Gives a track an instrument, with its tuning and its envelope. It is
    /// heard from the next note on.
    pub fn set_instrument(&self, track: &mut Track, number: u8) {
        let instrument = self.instrument_of(number);
        track.instrument = number;
        if let Some(instrument) = instrument {
            track.tuning = instrument.tuning;
            track.envelope = own_envelope(&instrument);
        }
    }

    /// Gives a track's instrument to its voice: the envelope at once, the
    /// sample as the note is struck.
    pub fn write_instrument(&mut self, track: &Track) {
        self.write_envelope(track);
    }

    /// Gives a track's envelope to its voice, where the note that sounds
    /// follows it at once.
    pub fn write_envelope(&mut self, track: &Track) {
        let envelope = &track.envelope;
        self.synth.synth_envelope(
            track.voice as usize,
            synth_envelope_of(
                envelope.attack,
                envelope.decay,
                envelope.sustain_level,
                envelope.sustain_rate,
            ),
        );
    }

    /// Gives a track its instrument's own envelope back.
    pub fn reset_envelope(&mut self, track: &mut Track) {
        if let Some(instrument) = self.instrument_of(track.instrument) {
            track.envelope = own_envelope(&instrument);
            self.write_envelope(track);
        }
    }
}
