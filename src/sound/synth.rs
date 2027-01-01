//! The game's own synthesizer (`native/ct/src/sound/synth.c` and `synth.h`):
//! voices that play 16-bit samples at a rate, shaped by an envelope and a
//! volume for each side, and an echo. It is all on the audio thread and mixes
//! into the engine's stream.

use crate::data::sound_tables::{SAMPLE_BEFORE, SoundTables};

use super::curve::{CURVE_TAPS, curve_flat, curve_soft};

/// Frames per second of the synthesizer's clock.
pub const SYNTH_HZ: u32 = 32040;
/// Fine stream samples per synthesizer frame.
pub const SYNTH_FINE: usize = 3;
/// Voices of the song.
pub const SYNTH_SONG_VOICES: usize = 8;
/// Effect slots: 256 effects on each of the two lines.
pub const SYNTH_EFFECTS: usize = 2 * 256;
/// Voices in each effect's group.
pub const SYNTH_EFFECT_VOICES: usize = 2;
/// Voice groups: the song's, then one per effect slot.
pub const SYNTH_GROUPS: usize = 1 + SYNTH_EFFECTS;
/// All voices: the song's eight plus two per effect slot.
pub const SYNTH_VOICES: usize = SYNTH_SONG_VOICES + SYNTH_EFFECTS * SYNTH_EFFECT_VOICES;

const AROUND: usize = CURVE_TAPS;
const AROUND_BEFORE: usize = super::curve::CURVE_BEFORE;
const ECHO_LONGEST: u32 = 15 * 512;
const ECHO_ROOM: usize = ECHO_LONGEST as usize + 1;
const ECHO_TAPPED: usize = 8;
const LET_GO_STEP: f32 = 1.0 / 256.0;
const HOLD_STEP: f32 = LET_GO_STEP;
const FASTEST_ATTACK: u8 = 15;

/// How many frames lie between two steps of an envelope or of the noise, by
/// rate; 0 for never.
const RATE_FRAMES: [u16; 32] = [
    0, 2048, 1536, 1280, 1024, 768, 640, 512, 384, 320, 256, 192, 160, 128, 96, 80, 64, 48,
    40, 32, 24, 20, 16, 12, 10, 8, 6, 5, 4, 3, 2, 1,
];

fn rate_frames_of(rate: usize) -> u32 {
    RATE_FRAMES.get(rate).copied().unwrap_or(0) as u32
}

/// A fall takes a 256th of the level at each step of its rate.
fn fall_at(rate: u32) -> f32 {
    let frames = rate_frames_of(rate as usize);
    if frames == 0 {
        0.0
    } else {
        1.0 / (256.0 * frames as f32)
    }
}

/// Where a sample's values come from. The reference holds a raw pointer; the
/// safe port keeps a source tag instead, so the driver's mutable pulse wave
/// and the static sample table are both reachable without raw pointers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SampleSource {
    /// No sample: silence.
    #[default]
    None,
    /// `sound_sample_values` starting at this offset.
    Tables { start: usize },
    /// The driver's pulse wave (starting after its one-value lead-in).
    Pulse,
}

/// Sound values. The end goes back to `loop_at`, or, when that is `length`,
/// stops the voice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SynthSample {
    pub source: SampleSource,
    pub length: u32,
    pub loop_at: u32,
}

impl SynthSample {
    #[must_use]
    pub const fn silence() -> Self {
        Self {
            source: SampleSource::None,
            length: 0,
            loop_at: 0,
        }
    }

    #[must_use]
    pub const fn from_tables(start: u32, length: u32, loop_at: u32) -> Self {
        Self {
            source: SampleSource::Tables {
                start: start as usize,
            },
            length,
            loop_at,
        }
    }

    #[must_use]
    pub const fn from_pulse(length: u32, loop_at: u32) -> Self {
        Self {
            source: SampleSource::Pulse,
            length,
            loop_at,
        }
    }

    #[must_use]
    pub const fn has_values(&self) -> bool {
        !matches!(self.source, SampleSource::None)
    }
}

/// How a note's level moves, from 0 to 1: up to the top, down to `sustain`,
/// then on down more slowly until it is let go. `rise` is added each frame; a
/// fall takes its part of the level each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SynthEnvelope {
    pub rise: f32,
    pub fall: f32,
    pub sustain: f32,
    pub held_fall: f32,
}

/// The envelope that an instrument's four numbers stand for: 0 to 15, 0 to
/// 7, 0 to 7, 0 to 31.
#[must_use]
pub fn synth_envelope_of(attack: u8, decay: u8, sustain_level: u8, sustain_rate: u8) -> SynthEnvelope {
    let rise = if attack == FASTEST_ATTACK {
        0.5
    } else {
        let frames = rate_frames_of(attack as usize * 2 + 1);
        1.0 / (64.0 * frames as f32)
    };
    let fall = fall_at(decay as u32 * 2 + 16);
    let sustain = (sustain_level as f32 + 1.0) / 8.0;
    let held_fall = fall_at(sustain_rate as u32);
    SynthEnvelope {
        rise,
        fall,
        sustain,
        held_fall,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Silent,
    Rising,
    Falling,
    Sustained,
    LetGo,
}

#[derive(Clone, Copy, Debug)]
struct SynthVoice {
    sample: SynthSample,
    /// The place in the sample, and how far on to the next value.
    at: u32,
    between: f32,
    /// It has been round: what lies before the loop is its end.
    looped: bool,
    /// How far it is past the start of the last four values it took.
    ahead: f32,
    rate: f32,
    next_rate: f32,
    /// Frames until the next rate takes the place of this one; 0: none.
    rate_after: u32,
    volume: [f32; 2],
    envelope: SynthEnvelope,
    /// The envelope's now.
    level: f32,
    stage: Stage,
    noise: bool,
    echo: bool,
    bent: bool,
}

impl Default for SynthVoice {
    fn default() -> Self {
        Self {
            sample: SynthSample::default(),
            at: 0,
            between: 0.0,
            looped: false,
            ahead: 0.0,
            rate: 0.0,
            next_rate: 0.0,
            rate_after: 0,
            volume: [0.0; 2],
            envelope: SynthEnvelope::default(),
            level: 0.0,
            stage: Stage::Silent,
            noise: false,
            echo: false,
            bent: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Noise {
    /// 15 bits that feed on themselves.
    bits: u32,
    step: f32,
    due: f32,
    /// Its values, twice over, the oldest from `newest` on.
    past: [f32; 2 * AROUND],
    newest: usize,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            bits: 0,
            step: 0.0,
            due: 0.0,
            past: [0.0; 2 * AROUND],
            newest: 0,
        }
    }
}

fn next_noise_bits(bits: u32) -> u32 {
    (bits >> 1) | (((bits ^ (bits >> 1)) & 1) << 14)
}

fn first_voice(group: usize) -> usize {
    if group == 0 {
        0
    } else {
        SYNTH_SONG_VOICES + (group - 1) * SYNTH_EFFECT_VOICES
    }
}

fn group_of(v: usize) -> usize {
    if v < SYNTH_SONG_VOICES {
        0
    } else {
        1 + (v - SYNTH_SONG_VOICES) / SYNTH_EFFECT_VOICES
    }
}

/// The next rate becomes the present one, if there is one.
fn take_next_rate(voice: &mut SynthVoice) {
    if voice.rate_after != 0 {
        voice.rate_after = 0;
        voice.rate = voice.next_rate;
    }
}

fn within_one(value: f32) -> f32 {
    value.clamp(-1.0, 1.0)
}

/// The next value of the noise, or the same one again until its rate asks
/// for another.
fn next_noise(noise: &mut Noise) {
    noise.due += noise.step;
    if noise.due >= 1.0 {
        noise.due -= 1.0;
        noise.bits = next_noise_bits(noise.bits);
    }
    let value = if noise.bits >= 0x4000 {
        (noise.bits as i32 - 0x8000) as f32 / 0x4000 as f32
    } else {
        noise.bits as i32 as f32 / 0x4000 as f32
    };
    let newest = noise.newest % AROUND;
    noise.past[newest] = value;
    noise.past[newest + AROUND] = value;
    noise.newest = (newest + 1) % AROUND;
}

/// The noise in this frame. There is nothing between two of its values to
/// find: this is a wave through them, half a millisecond behind.
fn noise_now(noise: &Noise, fine: &mut [f32; SYNTH_FINE]) {
    for (part, fine_value) in fine.iter_mut().enumerate().take(SYNTH_FINE) {
        let weight = curve_flat(part as f32 / SYNTH_FINE as f32);
        let mut value = 0.0f32;
        for (i, &w) in weight.iter().enumerate() {
            let index = noise.newest + i;
            let past = noise.past.get(index).copied().unwrap_or(0.0);
            value += w * past;
        }
        *fine_value = value;
    }
}

/// What a fall takes off a level in one frame. The quieter a note, the more
/// even its fall, so that it does end.
fn fallen(level: f32, part: f32) -> f32 {
    level - (level + 1.0 / 16.0) * part
}

/// One frame of a voice's envelope.
fn step_envelope(voice: &mut SynthVoice) {
    if voice.stage == Stage::LetGo {
        voice.level -= LET_GO_STEP;
        if voice.level <= 0.0 {
            voice.level = 0.0;
            voice.stage = Stage::Silent;
        }
        return;
    }
    match voice.stage {
        Stage::Rising => {
            voice.level += voice.envelope.rise;
            if voice.level >= 1.0 {
                voice.level = 1.0;
                voice.stage = Stage::Falling;
            }
        }
        Stage::Falling => {
            if voice.level <= voice.envelope.sustain {
                voice.stage = Stage::Sustained;
            }
            let fall = if voice.stage == Stage::Falling {
                voice.envelope.fall
            } else {
                voice.envelope.held_fall
            };
            voice.level = fallen(voice.level, fall);
        }
        _ => {
            voice.level = fallen(voice.level, voice.envelope.held_fall);
        }
    }
    if voice.level < 0.0 {
        voice.level = 0.0;
    }
}

/// Moves a voice on in its sample; one that does not loop falls silent at its
/// end, noise or not.
fn step_place(voice: &mut SynthVoice, rate: f32) {
    let sample = voice.sample;
    voice.between += rate;
    let whole = voice.between as u32;
    voice.between -= whole as f32;
    voice.at = voice.at.wrapping_add(whole);
    if voice.at < sample.length {
        return;
    }
    if sample.loop_at < sample.length {
        voice.looped = true;
        let round = sample.length - sample.loop_at;
        voice.at = sample.loop_at + (voice.at - sample.length) % round;
    } else {
        voice.at = 0;
        voice.stage = Stage::Silent;
    }
}

/// The rate of a voice bent by what the one below gives: as far down as to
/// stand still, and up to twice as fast. The bend goes in steps, each rounded
/// down.
fn bent_rate(rate: f32, below: f32) -> f32 {
    const BEND_STEPS: f32 = 1024.0;
    const RATE_STEPS: f32 = 4096.0;
    let bend = (below * BEND_STEPS).floor() / BEND_STEPS;
    rate + (rate * bend * RATE_STEPS).floor() / RATE_STEPS
}

/// How far a voice goes on in this frame. Its sample came in fours, one four a
/// frame at the most, and it could run ahead into the next: so a bend may take
/// it past four values in a frame, but not for long.
fn held_rate(voice: &mut SynthVoice, rate: f32) -> f32 {
    const FOUR: f32 = 4.0;
    const MOST: f32 = 8.0 - 1.0 / 4096.0;
    let from = if voice.ahead >= FOUR {
        voice.ahead - FOUR
    } else {
        voice.ahead
    };
    voice.ahead = if from + rate > MOST {
        MOST
    } else {
        from + rate
    };
    voice.ahead - from
}

fn raw_sample_value(
    sample: &SynthSample,
    index: i32,
    tables: Option<&SoundTables>,
    pulse: &[i16],
) -> f32 {
    if index < 0 {
        return 0.0;
    }
    let index = index as usize;
    match sample.source {
        SampleSource::None => 0.0,
        SampleSource::Tables { start } => tables
            .and_then(|t| t.sample_values.get(start.saturating_add(index)))
            .copied()
            .unwrap_or(0) as f32,
        SampleSource::Pulse => pulse
            .get(SAMPLE_BEFORE.saturating_add(index))
            .copied()
            .unwrap_or(0) as f32,
    }
}

/// A sample's value so far from its start as the voice comes by there: round
/// its loop, and nothing beyond its ends.
fn value_by(
    voice: &SynthVoice,
    at: i32,
    tables: Option<&SoundTables>,
    pulse: &[i16],
) -> f32 {
    let sample = &voice.sample;
    let length = sample.length as i32;
    let loop_at = sample.loop_at as i32;
    let round = length - loop_at;

    if at >= length {
        if round > 0 {
            return raw_sample_value(
                sample,
                loop_at + (at - length) % round,
                tables,
                pulse,
            );
        }
        return 0.0;
    }
    if voice.looped && at < loop_at {
        if round > 0 {
            return raw_sample_value(
                sample,
                length - 1 - (loop_at - 1 - at) % round,
                tables,
                pulse,
            );
        }
        return 0.0;
    }
    raw_sample_value(sample, at, tables, pulse)
}

/// What a voice gives so far on from its place.
fn value_on(
    voice: &SynthVoice,
    rate: f32,
    on: f32,
    tables: Option<&SoundTables>,
    pulse: &[i16],
) -> f32 {
    let place = voice.between + on;
    let whole = place as u32;
    let weight = curve_soft(rate, place - whole as f32);
    let first = (voice.at as i32)
        .wrapping_add(whole as i32)
        .wrapping_sub(AROUND_BEFORE as i32);
    let mut values = [0.0f32; AROUND];
    let floor = if voice.looped {
        voice.sample.loop_at as i32
    } else {
        0
    };
    if first >= floor
        && first.wrapping_add(AROUND as i32) <= voice.sample.length as i32
    {
        for (i, value) in values.iter_mut().enumerate() {
            *value = raw_sample_value(
                &voice.sample,
                first + i as i32,
                tables,
                pulse,
            );
        }
    } else {
        for (i, value) in values.iter_mut().enumerate() {
            *value = value_by(voice, first + i as i32, tables, pulse);
        }
    }
    let mut sums = [0.0f32; 4];
    let mut i = 0;
    while i < AROUND {
        for k in 0..4 {
            sums[k] += weight[i + k] * values[i + k];
        }
        i += 4;
    }
    (sums[0] + sums[1] + sums[2] + sums[3]) / 32768.0
}

/// One frame of a voice before its volumes. `below` is what the voice below
/// gave at the start of this frame.
fn step_voice(
    voice: &mut SynthVoice,
    noise: &[f32; SYNTH_FINE],
    below: f32,
    out: &mut [f32; SYNTH_FINE],
    tables: Option<&SoundTables>,
    pulse: &[i16],
) {
    if voice.rate_after == 1 {
        take_next_rate(voice);
    } else if voice.rate_after != 0 {
        voice.rate_after -= 1;
    }
    step_envelope(voice);
    let raw_rate = if voice.bent {
        bent_rate(voice.rate, below)
    } else {
        voice.rate
    };
    let rate = held_rate(voice, raw_rate);
    for part in 0..SYNTH_FINE {
        let value = if voice.noise {
            noise[part]
        } else {
            value_on(
                voice,
                rate,
                rate * part as f32 / SYNTH_FINE as f32,
                tables,
                pulse,
            )
        };
        out[part] = voice.level * value;
    }
    step_place(voice, rate);
}

type Frame = [[f32; 2]; SYNTH_FINE];

/// The synthesizer: all voices, noise generators, echo line and settings.
pub struct Synth {
    voices: Box<[SynthVoice]>,
    group_sounds: Box<[bool]>,
    main_volume: f32,
    held: bool,
    /// 1, or on the way to 0 when it is held and back.
    open: f32,
    noises: Box<[Noise]>,
    /// What is to be heard, a ring from `echo_at` on.
    echo_line: Box<[Frame]>,
    echo_frames: u32,
    echo_at: u32,
    /// The line's last eight frames, from `echo_newest` back.
    echo_heard: Box<[Frame]>,
    echo_newest: usize,
    echo_taps: [f32; ECHO_TAPPED],
    echo_volume: f32,
    echo_feedback: f32,
    sounding: Box<[u16]>,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    #[must_use]
    pub fn new() -> Self {
        let mut synth = Self {
            voices: vec![SynthVoice::default(); SYNTH_VOICES].into_boxed_slice(),
            group_sounds: vec![false; SYNTH_GROUPS].into_boxed_slice(),
            main_volume: 0.0,
            held: false,
            open: 1.0,
            noises: vec![Noise::default(); SYNTH_GROUPS].into_boxed_slice(),
            echo_line: vec![[[0.0; 2]; SYNTH_FINE]; ECHO_ROOM].into_boxed_slice(),
            echo_frames: 1,
            echo_at: 0,
            echo_heard: vec![[[0.0; 2]; SYNTH_FINE]; ECHO_TAPPED].into_boxed_slice(),
            echo_newest: 0,
            echo_taps: [0.0; ECHO_TAPPED],
            echo_volume: 0.0,
            echo_feedback: 0.0,
            sounding: vec![0u16; SYNTH_GROUPS].into_boxed_slice(),
        };
        synth.synth_reset();
        synth
    }

    /// Starts each group's noise at another place of the long row all of them
    /// go round, none at its beginning.
    fn start_noises(&mut self) {
        const APART: usize = 61;
        let mut bits = 0x4000u32;
        for group in 0..SYNTH_GROUPS {
            for _ in 0..APART {
                bits = next_noise_bits(bits);
            }
            self.noises[group] = Noise {
                bits,
                ..Noise::default()
            };
        }
    }

    /// All voices silent, no echo, every setting 0.
    pub fn synth_reset(&mut self) {
        for voice in self.voices.iter_mut() {
            *voice = SynthVoice::default();
        }
        self.group_sounds.fill(false);
        self.main_volume = 0.0;
        self.held = false;
        self.open = 1.0;
        self.start_noises();
        self.echo_volume = 0.0;
        self.echo_feedback = 0.0;
        self.echo_taps = [0.0; ECHO_TAPPED];
        for frame in self.echo_line.iter_mut() {
            *frame = [[0.0; 2]; SYNTH_FINE];
        }
        for frame in self.echo_heard.iter_mut() {
            *frame = [[0.0; 2]; SYNTH_FINE];
        }
        self.echo_at = 0;
        self.synth_echo_length(0);
    }

    /// A note from its start; no values: silence.
    pub fn synth_key_on(&mut self, v: usize, sample: SynthSample) {
        let Some(voice) = self.voices.get_mut(v) else {
            return;
        };
        voice.sample = sample;
        voice.at = if sample.length > 1 { 1 } else { 0 };
        voice.between = 0.0;
        voice.looped = false;
        voice.ahead = 0.0;
        take_next_rate(voice);
        voice.level = 0.0;
        voice.stage = if sample.has_values() {
            Stage::Rising
        } else {
            Stage::Silent
        };
        if let Some(sound) = self.group_sounds.get_mut(group_of(v)) {
            *sound = true;
        }
    }

    /// The note is let go: 8 ms from full to nothing.
    pub fn synth_key_off(&mut self, v: usize) {
        if let Some(voice) = self.voices.get_mut(v)
            && voice.stage != Stage::Silent
        {
            voice.stage = Stage::LetGo;
        }
    }

    pub fn synth_envelope(&mut self, v: usize, envelope: SynthEnvelope) {
        if let Some(voice) = self.voices.get_mut(v) {
            voice.envelope = envelope;
        }
    }

    /// Its note has not died away.
    #[must_use]
    pub fn synth_sounds(&self, v: usize) -> bool {
        self.voices
            .get(v)
            .is_some_and(|voice| voice.stage != Stage::Silent)
    }

    /// Sample values a frame, so many frames from now; at once when the voice
    /// is silent.
    pub fn synth_rate(&mut self, v: usize, rate: f32, after: u32) {
        let Some(voice) = self.voices.get_mut(v) else {
            return;
        };
        take_next_rate(voice);
        if after == 0 || voice.stage == Stage::Silent {
            voice.rate = rate;
        } else {
            voice.next_rate = rate;
            voice.rate_after = after;
        }
    }

    pub fn synth_volume(&mut self, v: usize, left: f32, right: f32) {
        if let Some(voice) = self.voices.get_mut(v) {
            voice.volume[0] = left;
            voice.volume[1] = right;
        }
    }

    /// Noise in place of the sample; into the echo; its rate bent by the voice
    /// below.
    pub fn synth_route(&mut self, v: usize, noise: bool, echo: bool, bent: bool) {
        if let Some(voice) = self.voices.get_mut(v) {
            voice.noise = noise;
            voice.echo = echo;
            voice.bent = bent;
        }
    }

    pub fn synth_main_volume(&mut self, volume: f32) {
        self.main_volume = volume;
    }

    /// 0 to 31, from standing still to a new value every frame.
    pub fn synth_noise_rate(&mut self, group: usize, rate: u8) {
        if let Some(noise) = self.noises.get_mut(group) {
            let frames = rate_frames_of(rate as usize);
            noise.step = if frames == 0 {
                0.0
            } else {
                1.0 / frames as f32
            };
        }
    }

    /// For what goes in from now on; what is in it is still heard.
    pub fn synth_echo_length(&mut self, frames: u32) {
        self.echo_frames = frames.clamp(1, ECHO_LONGEST);
    }

    /// The filter's taps, the oldest sound first.
    pub fn synth_echo(&mut self, volume: f32, feedback: f32, taps: &[f32; 8]) {
        self.echo_volume = volume;
        self.echo_feedback = feedback;
        self.echo_taps = *taps;
    }

    /// All of it stands still, faded out and in within 8 ms.
    pub fn synth_hold(&mut self, on: bool) {
        self.held = on;
    }

    /// It was held long ago: nothing is left to fade out.
    pub fn synth_shut(&mut self) {
        self.open = 0.0;
    }

    fn still_sounds(&self, group: usize) -> bool {
        let first = first_voice(group);
        let end = first_voice(group + 1);
        for v in first..end {
            if self
                .voices
                .get(v)
                .is_some_and(|voice| voice.stage != Stage::Silent)
            {
                return true;
            }
        }
        false
    }

    fn step_echo(&mut self, part: usize, side: usize, input: f32) -> f32 {
        let at = (self.echo_at as usize) % ECHO_ROOM;
        let later =
            ((self.echo_at.wrapping_add(self.echo_frames)) % ECHO_ROOM as u32) as usize;
        let current = self.echo_line[at][part][side];
        let newest = self.echo_newest % ECHO_TAPPED;
        self.echo_heard[newest][part][side] = current;
        self.echo_line[at][part][side] = 0.0;
        let mut heard = 0.0f32;
        for (tap, &coefficient) in self.echo_taps.iter().enumerate() {
            let index = (self.echo_newest + 1 + tap) % ECHO_TAPPED;
            heard += self.echo_heard[index][part][side] * coefficient;
        }
        heard = within_one(heard);
        let old = self.echo_line[later][part][side];
        self.echo_line[later][part][side] = within_one(old + input + heard * self.echo_feedback);
        heard
    }

    fn step_group(
        &mut self,
        group: usize,
        mix: &mut Frame,
        into_echo: &mut Frame,
        tables: Option<&SoundTables>,
        pulse: &[i16],
    ) {
        let mut dry = [[0.0f32; 2]; SYNTH_FINE];
        let mut wet = [[0.0f32; 2]; SYNTH_FINE];
        let mut noise = [0.0f32; SYNTH_FINE];
        let mut out = [0.0f32; SYNTH_FINE];
        let mut below = 0.0f32;

        if let Some(noise_state) = self.noises.get_mut(group) {
            next_noise(noise_state);
        }
        let first = first_voice(group);
        let end = first_voice(group + 1);
        for v in first..end {
            let Some(voice) = self.voices.get_mut(v) else {
                continue;
            };
            if voice.stage == Stage::Silent {
                below = 0.0;
                continue;
            }
            if voice.noise
                && let Some(noise_state) = self.noises.get(group)
            {
                noise_now(noise_state, &mut noise);
            }
            step_voice(voice, &noise, below, &mut out, tables, pulse);
            below = out[0];
            for part in 0..SYNTH_FINE {
                for side in 0..2 {
                    let add = out[part] * voice.volume[side];
                    dry[part][side] = within_one(dry[part][side] + add);
                    if voice.echo {
                        wet[part][side] = within_one(wet[part][side] + add);
                    }
                }
            }
        }
        for part in 0..SYNTH_FINE {
            for side in 0..2 {
                mix[part][side] += dry[part][side];
                into_echo[part][side] += wet[part][side];
            }
        }
    }

    /// One frame of the fade that holds it or lets it go on. False when all
    /// stands still.
    fn step_hold(&mut self) -> bool {
        if self.held {
            self.open = if self.open > HOLD_STEP {
                self.open - HOLD_STEP
            } else {
                0.0
            };
            return self.open > 0.0;
        }
        self.open = if self.open < 1.0 {
            self.open + HOLD_STEP
        } else {
            1.0
        };
        true
    }

    /// `SYNTH_FINE` times as many values as `frames`, added to `lr`.
    pub fn synth_render(
        &mut self,
        lr: &mut [f32],
        frames: u32,
        tables: Option<&SoundTables>,
        pulse: &[i16],
    ) {
        let mut count = 0usize;
        for group in 0..SYNTH_GROUPS {
            let sounds = self.group_sounds[group] && self.still_sounds(group);
            self.group_sounds[group] = sounds;
            if sounds {
                self.sounding[count] = group as u16;
                count += 1;
            }
        }
        let mut out_at = 0usize;
        for _frame in 0..frames {
            let mut mix = [[0.0f32; 2]; SYNTH_FINE];
            let mut into_echo = [[0.0f32; 2]; SYNTH_FINE];

            if !self.step_hold() {
                return;
            }
            for i in 0..count {
                let group = self.sounding[i] as usize;
                self.step_group(group, &mut mix, &mut into_echo, tables, pulse);
            }
            self.echo_newest = (self.echo_newest + 1) % ECHO_TAPPED;
            for part in 0..SYNTH_FINE {
                for side in 0..2 {
                    let heard = self.step_echo(part, side, into_echo[part][side]);
                    let value =
                        mix[part][side] * self.main_volume + heard * self.echo_volume;
                    if let Some(slot) = lr.get_mut(out_at) {
                        *slot += value * self.open;
                    }
                    out_at += 1;
                }
            }
            self.echo_at = (self.echo_at + 1) % ECHO_ROOM as u32;
        }
    }
}

impl Synth {
    pub(crate) fn encode_state(&self, w: &mut super::state_codec::Writer) {
        for voice in self.voices.iter() {
            encode_voice(w, voice);
        }
        for &on in self.group_sounds.iter() {
            w.bool(on);
        }
        w.f32(self.main_volume);
        w.bool(self.held);
        w.f32(self.open);
        for noise in self.noises.iter() {
            encode_noise(w, noise);
        }
        for frame in self.echo_line.iter() {
            for part in frame.iter() {
                w.f32(part[0]);
                w.f32(part[1]);
            }
        }
        w.u32(self.echo_frames);
        w.u32(self.echo_at);
        for frame in self.echo_heard.iter() {
            for part in frame.iter() {
                w.f32(part[0]);
                w.f32(part[1]);
            }
        }
        w.usize_u32(self.echo_newest);
        for tap in self.echo_taps.iter() {
            w.f32(*tap);
        }
        w.f32(self.echo_volume);
        w.f32(self.echo_feedback);
        for &group in self.sounding.iter() {
            w.u16(group);
        }
    }

    pub(crate) fn decode_state(r: &mut super::state_codec::Reader<'_>) -> Option<Self> {
        let mut voices = Vec::with_capacity(SYNTH_VOICES);
        for _ in 0..SYNTH_VOICES {
            voices.push(decode_voice(r)?);
        }
        let mut group_sounds = Vec::with_capacity(SYNTH_GROUPS);
        for _ in 0..SYNTH_GROUPS {
            group_sounds.push(r.bool()?);
        }
        let main_volume = r.f32()?;
        let held = r.bool()?;
        let open = r.f32()?;
        let mut noises = Vec::with_capacity(SYNTH_GROUPS);
        for _ in 0..SYNTH_GROUPS {
            noises.push(decode_noise(r)?);
        }
        let mut echo_line = Vec::with_capacity(ECHO_ROOM);
        for _ in 0..ECHO_ROOM {
            let mut frame = [[0.0f32; 2]; SYNTH_FINE];
            for part in &mut frame {
                part[0] = r.f32()?;
                part[1] = r.f32()?;
            }
            echo_line.push(frame);
        }
        let echo_frames = r.u32()?;
        let echo_at = r.u32()?;
        let mut echo_heard = Vec::with_capacity(ECHO_TAPPED);
        for _ in 0..ECHO_TAPPED {
            let mut frame = [[0.0f32; 2]; SYNTH_FINE];
            for part in &mut frame {
                part[0] = r.f32()?;
                part[1] = r.f32()?;
            }
            echo_heard.push(frame);
        }
        let echo_newest = r.usize_u32()?;
        let mut echo_taps = [0.0f32; ECHO_TAPPED];
        for tap in &mut echo_taps {
            *tap = r.f32()?;
        }
        let echo_volume = r.f32()?;
        let echo_feedback = r.f32()?;
        let mut sounding = Vec::with_capacity(SYNTH_GROUPS);
        for _ in 0..SYNTH_GROUPS {
            sounding.push(r.u16()?);
        }
        Some(Synth {
            voices: voices.into_boxed_slice(),
            group_sounds: group_sounds.into_boxed_slice(),
            main_volume,
            held,
            open,
            noises: noises.into_boxed_slice(),
            echo_line: echo_line.into_boxed_slice(),
            echo_frames,
            echo_at,
            echo_heard: echo_heard.into_boxed_slice(),
            echo_newest,
            echo_taps,
            echo_volume,
            echo_feedback,
            sounding: sounding.into_boxed_slice(),
        })
    }
}

fn encode_voice(w: &mut super::state_codec::Writer, voice: &SynthVoice) {
    match voice.sample.source {
        SampleSource::None => w.u8(0),
        SampleSource::Tables { start } => {
            w.u8(1);
            w.u32(start as u32);
        }
        SampleSource::Pulse => w.u8(2),
    }
    w.u32(voice.sample.length);
    w.u32(voice.sample.loop_at);
    w.u32(voice.at);
    w.f32(voice.between);
    w.bool(voice.looped);
    w.f32(voice.ahead);
    w.f32(voice.rate);
    w.f32(voice.next_rate);
    w.u32(voice.rate_after);
    w.f32(voice.volume[0]);
    w.f32(voice.volume[1]);
    w.f32(voice.envelope.rise);
    w.f32(voice.envelope.fall);
    w.f32(voice.envelope.sustain);
    w.f32(voice.envelope.held_fall);
    w.f32(voice.level);
    w.u8(match voice.stage {
        Stage::Silent => 0,
        Stage::Rising => 1,
        Stage::Falling => 2,
        Stage::Sustained => 3,
        Stage::LetGo => 4,
    });
    w.bool(voice.noise);
    w.bool(voice.echo);
    w.bool(voice.bent);
}

fn decode_voice(r: &mut super::state_codec::Reader<'_>) -> Option<SynthVoice> {
    let source = match r.u8()? {
        0 => SampleSource::None,
        1 => SampleSource::Tables {
            start: r.usize_u32()?,
        },
        2 => SampleSource::Pulse,
        _ => return None,
    };
    let sample = SynthSample {
        source,
        length: r.u32()?,
        loop_at: r.u32()?,
    };
    let at = r.u32()?;
    let between = r.f32()?;
    let looped = r.bool()?;
    let ahead = r.f32()?;
    let rate = r.f32()?;
    let next_rate = r.f32()?;
    let rate_after = r.u32()?;
    let left = r.f32()?;
    let right = r.f32()?;
    let envelope = SynthEnvelope {
        rise: r.f32()?,
        fall: r.f32()?,
        sustain: r.f32()?,
        held_fall: r.f32()?,
    };
    let level = r.f32()?;
    let stage = match r.u8()? {
        0 => Stage::Silent,
        1 => Stage::Rising,
        2 => Stage::Falling,
        3 => Stage::Sustained,
        4 => Stage::LetGo,
        _ => return None,
    };
    Some(SynthVoice {
        sample,
        at,
        between,
        looped,
        ahead,
        rate,
        next_rate,
        rate_after,
        volume: [left, right],
        envelope,
        level,
        stage,
        noise: r.bool()?,
        echo: r.bool()?,
        bent: r.bool()?,
    })
}

fn encode_noise(w: &mut super::state_codec::Writer, noise: &Noise) {
    w.u32(noise.bits);
    w.f32(noise.step);
    w.f32(noise.due);
    for value in noise.past.iter() {
        w.f32(*value);
    }
    w.usize_u32(noise.newest);
}

fn decode_noise(r: &mut super::state_codec::Reader<'_>) -> Option<Noise> {
    let bits = r.u32()?;
    let step = r.f32()?;
    let due = r.f32()?;
    let mut past = [0.0f32; 2 * AROUND];
    for value in &mut past {
        *value = r.f32()?;
    }
    let newest = r.usize_u32()?;
    Some(Noise {
        bits,
        step,
        due,
        past,
        newest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_voice(synth: &mut Synth, sample: SynthSample) {
        synth.synth_reset();
        synth.synth_main_volume(1.0);
        let env = synth_envelope_of(15, 0, 7, 31);
        synth.synth_envelope(0, env);
        synth.synth_volume(0, 1.0, 1.0);
        synth.synth_rate(0, 1.0, 0);
        synth.synth_key_on(0, sample);
    }

    fn pulse_wave(level: i16, length: usize) -> Vec<i16> {
        let mut v = vec![level; SAMPLE_BEFORE + length + 3];
        v[SAMPLE_BEFORE + length - 1] = -level;
        v
    }

    #[test]
    fn envelope_of_matches_reference_numbers() {
        let env = synth_envelope_of(0, 0, 0, 0);
        assert!((env.rise - 1.0 / (64.0 * 2048.0)).abs() < 1e-7);
        assert!((env.fall - 1.0 / (256.0 * 64.0)).abs() < 1e-7);
        assert!((env.sustain - 0.125).abs() < 1e-6);
        assert_eq!(env.held_fall, 0.0);

        let fast = synth_envelope_of(15, 7, 7, 31);
        assert_eq!(fast.rise, 0.5);
        // decay 7 -> rate 7*2+16 = 30 -> 2 frames between steps.
        assert!((fast.fall - 1.0 / (256.0 * 2.0)).abs() < 1e-7);
        assert!((fast.sustain - 1.0).abs() < 1e-6);
        assert!((fast.held_fall - 1.0 / 256.0).abs() < 1e-7);
    }

    #[test]
    fn key_on_off_and_envelope_reach_silence() {
        let mut synth = Synth::new();
        let sample = SynthSample::from_pulse(8, 8);
        setup_voice(&mut synth, sample);
        assert!(synth.synth_sounds(0));
        let pulse = pulse_wave(16384, 8);
        let mut lr = vec![0.0f32; 2 * SYNTH_FINE * 4];
        synth.synth_render(&mut lr, 4, None, &pulse);
        assert!(lr.iter().any(|v| *v != 0.0), "voice should sound");

        synth.synth_key_off(0);
        let mut total = 0.0f32;
        for _ in 0..300 {
            let mut block = vec![0.0f32; 2 * SYNTH_FINE];
            synth.synth_render(&mut block, 1, None, &pulse);
            total += block.iter().map(|v| v.abs()).sum::<f32>();
        }
        assert!(!synth.synth_sounds(0));
        assert!(total > 0.0);
    }

    #[test]
    fn looping_sample_wraps_and_non_looping_stops() {
        let pulse = pulse_wave(8192, 4);
        let mut synth = Synth::new();
        // Loop of length 4 back to 2: stays sounding.
        let looping = SynthSample::from_pulse(4, 2);
        setup_voice(&mut synth, looping);
        let mut block = vec![0.0f32; 2 * SYNTH_FINE];
        for _ in 0..20 {
            synth.synth_render(&mut block, 1, None, &pulse);
        }
        assert!(synth.synth_sounds(0));

        // Loop at length: stops at the end.
        let once = SynthSample::from_pulse(4, 4);
        setup_voice(&mut synth, once);
        for _ in 0..10 {
            synth.synth_render(&mut block, 1, None, &pulse);
        }
        assert!(!synth.synth_sounds(0));
    }

    #[test]
    fn silent_sample_does_not_sound() {
        let mut synth = Synth::new();
        setup_voice(&mut synth, SynthSample::silence());
        assert!(!synth.synth_sounds(0));
        let mut block = vec![0.0f32; 2 * SYNTH_FINE];
        synth.synth_render(&mut block, 1, None, &[]);
        assert!(block.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn render_is_deterministic_and_echo_returns_non_silent_signal() {
        let pulse = pulse_wave(12000, 16);
        let render = |with_echo: bool| -> Vec<f32> {
            let mut synth = Synth::new();
            setup_voice(&mut synth, SynthSample::from_pulse(16, 16));
            if with_echo {
                synth.synth_route(0, false, true, false);
                synth.synth_echo(0.5, 0.75, &[0.75, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
                synth.synth_echo_length(32);
            } else {
                synth.synth_echo_length(32);
            }
            let mut lr = vec![0.0f32; 2 * SYNTH_FINE * 80];
            synth.synth_render(&mut lr, 80, None, &pulse);
            lr
        };
        let a = render(true);
        let b = render(true);
        assert_eq!(a, b, "synth rendering must be deterministic");
        assert!(a.iter().any(|v| *v != 0.0));
        let dry = render(false);
        assert_ne!(a, dry, "echo should change the output");
    }

    #[test]
    fn echo_longest_length_and_noise_do_not_panic() {
        let mut synth = Synth::new();
        setup_voice(&mut synth, SynthSample::from_pulse(32, 32));
        synth.synth_route(0, true, false, false);
        synth.synth_noise_rate(0, 31);
        synth.synth_echo(0.5, 0.5, &[1.0; 8]);
        synth.synth_echo_length(u32::MAX);
        let mut lr = vec![0.0f32; 2 * SYNTH_FINE * 16];
        synth.synth_render(&mut lr, 16, None, &[]);
        assert!(lr.iter().any(|v| *v != 0.0), "noise should sound");
    }

    #[test]
    fn hold_fades_out_and_shut_stays_closed_until_released_fade() {
        let mut synth = Synth::new();
        let pulse = pulse_wave(16384, 16);
        setup_voice(&mut synth, SynthSample::from_pulse(16, 8));
        synth.synth_hold(true);
        let mut lr = vec![0.0f32; 2 * SYNTH_FINE * 300];
        synth.synth_render(&mut lr, 300, None, &pulse);
        // The first frames fade out over 8 ms (256 frames); the 256th frame
        // and everything after it stand still.
        assert!(lr[..2 * SYNTH_FINE].iter().any(|v| *v != 0.0));
        let tail_start = 2 * SYNTH_FINE * 255;
        assert!(lr[tail_start..].iter().all(|v| *v == 0.0));
        synth.synth_hold(false);
        let mut lr2 = vec![0.0f32; 2 * SYNTH_FINE * 4];
        synth.synth_render(&mut lr2, 4, None, &pulse);
        assert!(lr2.iter().any(|v| *v != 0.0));
    }

    #[test]
    fn tables_sample_source_renders_from_installed_tables() {
        let tables = crate::sound::test_support::ensure_tables();
        let instrument = match tables.instrument(0) {
            Some(instrument) => *instrument,
            None => return,
        };
        let mut synth = Synth::new();
        setup_voice(
            &mut synth,
            SynthSample::from_tables(instrument.start, instrument.length, instrument.loop_at),
        );
        let mut lr = vec![0.0f32; 2 * SYNTH_FINE * 8];
        synth.synth_render(&mut lr, 8, Some(tables), &[]);
        assert!(lr.iter().any(|v| *v != 0.0));
    }

    #[test]
    fn rate_after_delays_new_rate() {
        let mut synth = Synth::new();
        setup_voice(&mut synth, SynthSample::from_pulse(16, 16));
        synth.synth_rate(0, 2.0, 3);
        // Present rate stays 1 until three frames have passed.
        assert_eq!(synth.voices[0].rate, 1.0);
        assert_eq!(synth.voices[0].rate_after, 3);
        let pulse = pulse_wave(16384, 16);
        let mut block = vec![0.0f32; 2 * SYNTH_FINE];
        synth.synth_render(&mut block, 1, None, &pulse);
        assert_eq!(synth.voices[0].rate_after, 2);
        synth.synth_render(&mut block, 1, None, &pulse);
        assert_eq!(synth.voices[0].rate_after, 1);
        synth.synth_render(&mut block, 1, None, &pulse);
        assert_eq!(synth.voices[0].rate, 2.0);
        assert_eq!(synth.voices[0].rate_after, 0);
    }
}
