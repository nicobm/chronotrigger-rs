//! The rules of the music and effects, on the audio thread
//! (`native/ct/src/sound/driver/`).
//!
//! A song has eight tracks, each with a voice of its own. An effect has two,
//! with voices of its own as well: no effect takes one from the song or from
//! another effect. The game starts them on two lines, the upper and the lower,
//! that have a volume each.
//!
//! Everything runs in steps of 5.25 ms. Music ticks and effect ticks are
//! counted out of them, each at a tempo of its own.

use crate::data::sound_tables::{ECHO_TAPS, SOUND_EFFECTS, SONG_TRACKS};

pub mod commands;
pub mod echo_delay;
pub mod effects;
pub mod main;
pub mod pitch;
pub mod song_fades;
pub mod songs;
pub mod sound_fades;
pub mod track_jumps;
pub mod track_levels;
pub mod track_lfo;
pub mod track_notes;
pub mod track_switches;
pub mod tracks;
pub mod voices;

pub use main::SoundDriver;

/// `SOUND_EFFECTS` and the two lines.
pub use crate::data::sound_tables::SOUND_EFFECTS as EFFECTS_PER_LINE;
/// Number of tracks in a song.
pub use crate::data::sound_tables::SONG_TRACKS as SONG_TRACK_COUNT;

/// A level in 256ths and what a fade adds to it each tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fade {
    pub level: i32,
    pub step: i32,
    pub ticks_left: u8,
}

impl Fade {
    /// The whole part, rounded down.
    #[must_use]
    pub const fn value(&self) -> i32 {
        self.level >> 8
    }
}

/// A track's envelope, as in `SoundInstrument`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Envelope {
    pub attack: u8,
    pub decay: u8,
    pub sustain_level: u8,
    pub sustain_rate: u8,
}

/// A place the track goes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loop {
    pub start: u32,
    /// 0: for ever.
    pub passes_left: u8,
    /// The one it is in, from 1.
    pub pass: u8,
}

/// How many loop slots a track has, used in a ring.
pub const LOOP_SLOTS: usize = 4;

/// Which way a vibrato or tremolo swings from the note.
pub const LFO_UP: u8 = 0;
pub const LFO_DOWN: u8 = 1;
pub const LFO_BOTH: u8 = 2;

/// A vibrato or tremolo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lfo {
    /// 1 to 64; 0: none.
    pub depth: u8,
    /// `LfoShape`.
    pub shape: u8,
    /// Ticks from a note until it sets in.
    pub delay: u8,
    pub delay_left: u8,
    /// Steps from one turn to the next; 0 counts as 256.
    pub rate: u8,
    pub timer: u8,
    /// Turns until it is at its full depth.
    pub growth: u8,
    /// What a step moves it by at full depth, and now; in 256ths.
    pub step: i16,
    pub step_now: i16,
    /// In 256ths.
    pub level: i16,
}

/// A track's wandering between left and right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanLoop {
    pub on: bool,
    /// Ticks from one turn to the next; 0 counts as 256.
    pub rate: u8,
    pub timer: u8,
    /// In 256ths.
    pub step: i16,
    pub level: i16,
}

/// What a track belongs to; each has a volume the game sets. The bits of
/// `message.h` are these, in the same order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Layer {
    /// The song.
    #[default]
    Song = 0,
    /// The upper line of effects.
    UpperEffects = 1,
    /// The lower line of effects.
    LowerEffects = 2,
}

impl Layer {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Number of mixable layers (song and the two effect lines).
pub const LAYERS: usize = 3;

/// One of the eight song tracks or two effect tracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Track {
    /// Of the synthesizer.
    pub voice: u16,
    pub layer: Layer,
    pub plays: bool,

    /// Its next event.
    pub next: u32,
    /// Ticks to that.
    pub wait: u8,
    /// The loop it is in; the four are used in a ring.
    pub loop_index: u8,
    pub loops: [Loop; LOOP_SLOTS],

    /// Its first semitone.
    pub octave: u8,
    pub transpose: i8,
    pub detune: i8,
    /// As tracks count them.
    pub instrument: u8,
    pub tuning: u16,
    pub envelope: Envelope,

    /// The semitone that sounds.
    pub note: u8,
    /// Its pitch in 256ths, 24 bits.
    pub pitch: u32,
    /// Semitones that the next note slides by; 0: none.
    pub slide_way: i8,
    /// The time of the slide.
    pub slide_ticks: u16,
    /// What it adds to the pitch each tick.
    pub slide_step: i32,

    pub volume: Fade,
    pub pan: Fade,
    /// A second volume, of a song's track.
    pub expression: u8,
    pub pan_loop: PanLoop,
    pub vibrato: Lfo,
    pub tremolo: Lfo,
    /// Semitones it swings by at the most, less one.
    pub vibrato_reach: u8,
    /// The same as a part of the note's pitch.
    pub vibrato_range: u16,
    /// What the vibrato adds to the pitch.
    pub vibrato_pitch: i16,

    /// It has a note under way that has not been let go.
    pub sounds: bool,
    /// The note goes on into the next event.
    pub hold: bool,
    /// Notes run into each other; the first of them has been struck.
    pub slur: bool,
    pub slurred: bool,
    /// Notes are struck but not let go.
    pub roll: bool,
    /// Its notes are the song's drums.
    pub percussion: bool,
    pub noise: bool,
    pub pitch_mod: bool,
    pub echo: bool,

    /// Its voice's work until the next step.
    pub key_on: bool,
    pub key_off: bool,
    pub volume_changed: bool,
    pub pitch_changed: bool,
}

/// All that is kept when a song is put aside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Song {
    pub tracks: [Track; SONG_TRACKS],
    /// What a step adds to the clock.
    pub tempo: Fade,
    /// A music tick each time it runs over 255.
    pub clock: u8,
    pub volume: u8,
    pub noise_rate: u8,
    /// Tells the game that the song has come to a place.
    pub mark: u8,
    /// 128 is all of the sound.
    pub echo_volume: Fade,
    pub echo_feedback: Fade,
    pub echo_filter: [Fade; ECHO_TAPS],
}

/// Every effect has a slot on each line, so that none ever waits for one or
/// gives way for want of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectSlot {
    /// The second can be bent by the first.
    pub tracks: [Track; 2],
    /// Its line.
    pub layer: Layer,
    /// A track plays, or its end is still to be handed to the voices.
    pub active: bool,
    pub endless: bool,
    pub noise_rate: u8,
}

/// Whether either track of the slot still plays.
#[must_use]
pub fn slot_plays(slot: &EffectSlot) -> bool {
    slot.tracks[0].plays || slot.tracks[1].plays
}

/// What the game sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mix {
    pub volumes: [Fade; LAYERS],
    pub tempo_ratio: Fade,
    pub pitch_ratio: Fade,
    /// What is added to the upper effects' pitch, in 128ths of it.
    pub effect_pitch: u8,
    /// `SoundEffectSet`: the present one, and the one that comes with the next song.
    pub effect_set: u8,
    pub wanted_set: u8,
    /// A bit for each silent track of the song.
    pub muted: u8,
    /// Times 16 ms.
    pub echo_length: u8,
    pub mono: bool,
    pub loud: bool,
    /// Nothing moves.
    pub paused: bool,
    /// Every step is a tick of the music and of the effects.
    pub fast: bool,
    /// Steps are as short as their work lets them be.
    pub short_steps: bool,
}

/// Which track a helper is working on, so it can write back into the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrackPlace {
    Song(usize),
    Effect(usize, usize),
}

/// Total effect slots across both lines.
pub const EFFECT_SLOTS: usize = SOUND_EFFECTS * 2;
