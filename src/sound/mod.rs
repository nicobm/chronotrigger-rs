//! The Chrono Trigger sound stack (`native/ct/src/sound/`): the game-side
//! requests, the message bridge to the audio side, the music/effect driver,
//! and the synthesizer it plays.
//!
//! The module layout mirrors the reference:
//! - `message`: `message.h` (messages, answers and the outlook)
//! - `sound_start`, `song_play`, `sound_request`: the game-side API
//! - `sound_state`: pause bookkeeping and typed quick-save snapshots of the driver and synth
//! - `synth` and `curve`: the synthesizer and its sample curves
//! - `driver`: the music and effects rules (`driver/*.c`)

use std::sync::OnceLock;

use crate::data::sound_tables::{SoundTables, SHORT_SONG_REQUESTS};

pub mod curve;
pub mod driver;
pub mod message;
pub mod song_play;
pub mod sound_request;
pub mod sound_start;
pub mod sound_state;
pub mod synth;
mod state_codec;

pub use message::{
    ALL_LAYERS, LAYER_EFFECTS, LAYER_LOWER_EFFECTS, LAYER_SONG, SoundAnswer, SoundBus,
    SoundMessage, SoundMessageKind, SoundOutlook, sound_answer, sound_expect, sound_messages_sent,
    sound_outlook_now, sound_send,
};
pub use song_play::{sound_forget_song, sound_play_anew, sound_play_song};
pub use sound_request::{
    sound_effect_lines, sound_fade_left, sound_request, sound_send_direct, sound_song_mark,
    sound_song_plays, sound_song_voices, sound_want_effect_set,
};
pub use sound_start::sound_start;
pub use curve::{CURVE_BEFORE, CURVE_TAPS};
pub use synth::{
    SYNTH_EFFECTS, SYNTH_EFFECT_VOICES, SYNTH_FINE, SYNTH_GROUPS, SYNTH_HZ, SYNTH_SONG_VOICES,
    SYNTH_VOICES, Synth, SynthEnvelope, SynthSample,
};

/* ---- commands (sound.h) ---- */

/// A song plays from its beginning, unless it is the one already playing.
pub const SOUND_SONG: u8 = 0x10;
/// The same, by the song's second set of tracks.
pub const SOUND_SONG_SECOND_PART: u8 = 0x11;
/// A song that keeps the one playing aside.
pub const SOUND_SONG_KEEP: u8 = 0x14;
/// A song that keeps the one playing aside, by its second set of tracks.
pub const SOUND_SONG_SECOND_PART_KEEP: u8 = 0x15;
/// An effect on the upper line: effect, side.
pub const SOUND_EFFECT: u8 = 0x18;
/// An effect on the lower line.
pub const SOUND_EFFECT_LOWER: u8 = 0x19;
/// Commands from here to [`SHORT_SONGS_END`] stand for whole requests.
pub const SOUND_SONG_SHORT: u8 = 0x30;
/// Which set of effects the numbers mean from now on.
pub const SOUND_EFFECT_SET: u8 = 0x70;
/// Sample, from 1, that takes the place of the song's first one.
pub const SOUND_OTHER_SAMPLE: u8 = 0x71;
/// Time, volume of song and both lines of effects.
pub const SOUND_VOLUME: u8 = 0x80;
/// Time, volume of the song.
pub const SOUND_SONG_VOLUME: u8 = 0x81;
/// Time, volume of the upper line of effects.
pub const SOUND_EFFECT_VOLUME: u8 = 0x82;
/// Time, volume of the lower line of effects.
pub const SOUND_EFFECT_LOWER_VOLUME: u8 = 0x83;
/// Time, ratio for both tempo and pitch.
pub const SOUND_TEMPO_AND_PITCH: u8 = 0x85;
/// Time, ratio for tempo.
pub const SOUND_TEMPO: u8 = 0x86;
/// Time, ratio for pitch.
pub const SOUND_PITCH: u8 = 0x87;
/// 0 to 15: how far things have come, for the songs that follow.
pub const SOUND_SONG_LEVEL: u8 = 0x88;
/// Pitch ratio of the upper effects' line.
pub const SOUND_EFFECT_PITCH: u8 = 0x89;
/// Not 0: about twice as loud.
pub const SOUND_LOUD: u8 = 0x8E;
/// Stop everything.
pub const SOUND_STOP_ALL: u8 = 0xF0;
/// Stop the song.
pub const SOUND_STOP_SONG: u8 = 0xF1;
/// Stop the effects of one line (0 upper, 1 lower).
pub const SOUND_STOP_EFFECTS: u8 = 0xF2;
/// 0 stereo, else mono.
pub const SOUND_MONO: u8 = 0xF3;
/// Mute only these song tracks (a bit each).
pub const SOUND_MUTE_ONLY: u8 = 0xF4;
/// Pause everything, or go on.
pub const SOUND_PAUSE: u8 = 0xF5;
/// Fast forward everything.
pub const SOUND_FAST: u8 = 0xF6;
/// Unmute these song tracks.
pub const SOUND_UNMUTE: u8 = 0xF8;
/// Mute these song tracks too.
pub const SOUND_MUTE: u8 = 0xF9;
/// Echo length: 0 to 15 times 16 ms.
pub const SOUND_ECHO_LENGTH: u8 = 0xFC;

/// One past the last `SOUND_SONG_SHORT` command.
pub const SHORT_SONGS_END: u8 = SOUND_SONG_SHORT + SHORT_SONG_REQUESTS as u8;
/// A half: masks of four bits used by level and echo length.
pub const HALF: u8 = 0x0F;

/// No song loaded/playing/kept.
pub const SOUND_NO_SONG: u8 = 0xFF;
/// No effect.
pub const SOUND_NO_EFFECT: u8 = 0xFF;
/// Middle pan.
pub const SOUND_MIDDLE: u8 = 0x80;
/// Full volume.
pub const SOUND_FULL: u8 = 0xFF;

/// The game has two sets of effects under the same numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundEffectSet {
    /// Effects of the places (set 0).
    #[default]
    SetOfPlaces = 0,
    /// Effects of the battles (set 1).
    SetOfBattles = 1,
}

impl SoundEffectSet {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::SetOfPlaces),
            1 => Some(Self::SetOfBattles),
            _ => None,
        }
    }
}

/// The rules run a step every 5.25 ms, 190.5 times a second.
pub const SOUND_TICK_HZ: u32 = 190;
/// Room in the message queue between game and audio threads.
pub const SOUND_QUEUE_BYTES: usize = 65536;

/// The process-wide sound tables, installed once at startup. Driver and
/// synthesizer code read them through [`tables`] without threading the tables
/// through every call.
static TABLES: OnceLock<SoundTables> = OnceLock::new();

/// Installs the process-wide sound tables. Returns `true` if installed; a
/// second install leaves the first tables in place and returns `false`.
pub fn install_tables(tables: SoundTables) -> bool {
    TABLES.set(tables).is_ok()
}

/// The installed sound tables, or `None` before [`install_tables`].
#[must_use]
pub fn tables() -> Option<&'static SoundTables> {
    TABLES.get()
}

#[cfg(test)]
pub(crate) mod test_support;
