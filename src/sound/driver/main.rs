//! The driver's start, its steps, and the clocks that make music and effect
//! ticks of them (`driver/main.c`).

use crate::data::sound_tables::{
    ECHO_TAPS, EFFECT_PARTS, FIXED_INSTRUMENTS, INSTRUMENT_PULSE, SAMPLE_AFTER, SAMPLE_BEFORE,
    SONG_TRACKS,
};

use super::sound_fades::fade_set;
use super::super::message::sound_bus;
use super::super::synth::{SYNTH_FINE, Synth, SynthSample};
use super::super::SOUND_FULL;
use super::voices::step_track_fades;
use super::{
    EFFECT_SLOTS, EffectSlot, Layer, LAYERS, Mix, Song, Track, TrackPlace, slot_plays,
};

pub const STEP_FRAMES: u32 = 168;
pub const FADE_STEPS: u8 = 7;
pub const EFFECT_TEMPO: u8 = 0x81;
pub const START_ECHO_LENGTH: u8 = 5;
pub const MAIN_VOLUME: f32 = 64.0 / 128.0;
pub const MAIN_VOLUME_LOUD: f32 = 127.0 / 128.0;

/// The pulse wave: silence, then two rounds of its period, the second of which
/// is gone round in.
pub const PULSE_LEAD: usize = 16;
pub const PULSE_PERIOD: usize = 64;
pub const PULSE_LENGTH: usize = PULSE_LEAD + 2 * PULSE_PERIOD;
pub const PULSE_MOVES: u8 = 32;
pub const PULSE_WAVE_LEN: usize = SAMPLE_BEFORE + PULSE_LENGTH + SAMPLE_AFTER;

pub const CLOCKS_OF_FRAME: u32 = 32;
pub const CLOCKS_OF_STEP: u32 = 1000;
pub const CLOCKS_OF_TICK: u32 = 80;
pub const CLOCKS_OF_TRACK: u32 = 172;
pub const CLOCKS_OF_FADE: u32 = 55;
pub const CLOCKS_OF_SLIDE: u32 = 65;
pub const CLOCKS_OF_PAN_LOOP: u32 = 80;
pub const CLOCKS_OF_VOICE: u32 = 90;
pub const CLOCKS_OF_NEWS: u32 = 40;
pub const CLOCKS_OF_VOLUME: u32 = 240;
pub const CLOCKS_OF_PITCH: u32 = 148;
pub const CLOCKS_OF_TREMOLO: u32 = 91;
pub const CLOCKS_OF_TREMOLO_VOLUME: u32 = 22;
pub const CLOCKS_OF_VIBRATO: u32 = 87;
pub const CLOCKS_OF_VIBRATO_PITCH: u32 = 97;
pub const CLOCKS_OF_TURN: u32 = 135;
const CLOCKS_OF_BEAT: u32 = STEP_FRAMES * CLOCKS_OF_FRAME;

/// The music and effects driver, owning all mutable state of the audio thread.
pub struct SoundDriver {
    pub song: Song,
    pub mix: Mix,
    pub effect_slots: Box<[EffectSlot]>,
    pub effect_noise_rate: u8,
    pub song_now: u8,
    pub song_loaded: u8,
    pub song_level: u8,
    pub pulse_wave: Box<[i16]>,
    pub synth: Synth,
    pub started: bool,
    pub last_message: u16,
    pub(crate) frames_left: u32,
    pub(crate) work: u32,
    pub(crate) below_a_frame: u32,
    pub(crate) late: u32,
    pub(crate) fade_divider: u8,
    pub(crate) effect_clock: u8,
    pub(crate) pulse_at: u8,
    pub(crate) song_number: u8,
    pub(crate) saved_song: Song,
    pub(crate) saved_number: u8,
    pub(crate) other_sample: u8,
    pub(crate) news: bool,
}

impl Default for SoundDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundDriver {
    /// Creates a driver in the power-on state (same as [`Self::driver_start`]).
    #[must_use]
    pub fn new() -> Self {
        let mut driver = Self {
            song: Song::default(),
            mix: Mix::default(),
            effect_slots: vec![EffectSlot::default(); EFFECT_SLOTS].into_boxed_slice(),
            effect_noise_rate: 0,
            song_now: 0,
            song_loaded: 0,
            song_level: 0,
            pulse_wave: vec![0i16; PULSE_WAVE_LEN].into_boxed_slice(),
            synth: Synth::new(),
            started: false,
            last_message: 0,
            frames_left: 0,
            work: 0,
            below_a_frame: 0,
            late: 0,
            fade_divider: 0,
            effect_clock: 0,
            pulse_at: 0,
            song_number: 0,
            saved_song: Song::default(),
            saved_number: 0,
            other_sample: 0,
            news: false,
        };
        driver.driver_start();
        driver
    }

    /// `DriverStart`: starts everything anew: no song playing or kept, all
    /// voices silent, all three volumes full.
    pub fn driver_start(&mut self) {
        self.song = Song::default();
        for (v, track) in self.song.tracks.iter_mut().enumerate().take(SONG_TRACKS) {
            track.voice = v as u16;
            track.layer = Layer::Song;
        }
        self.forget_songs();
        self.forget_effects();
        self.mix = Mix::default();
        self.mix.echo_length = START_ECHO_LENGTH;
        for volume in self.mix.volumes.iter_mut().take(LAYERS) {
            fade_set(volume, SOUND_FULL as i32);
        }
        self.pulse_wave.fill(0);
        if let Some(tables) = super::super::tables()
            && let Some(pulse) = tables.instrument(FIXED_INSTRUMENTS)
        {
            let start = (pulse.start as usize).saturating_sub(SAMPLE_BEFORE);
            for (i, slot) in self.pulse_wave.iter_mut().enumerate() {
                if let Some(value) = tables.sample_values.get(start.saturating_add(i)) {
                    *slot = *value;
                }
            }
        }
        self.pulse_at = 0;
        self.frames_left = 0;
        self.work = 0;
        self.below_a_frame = 0;
        self.late = 0;
        self.fade_divider = FADE_STEPS;
        self.effect_clock = 0;

        self.synth.synth_reset();
        self.synth
            .synth_echo_length(START_ECHO_LENGTH as u32 * 512);
        self.started = true;
    }

    /// What the game can ask about: how the song stands, and which lines have
    /// an effect.
    pub fn answer_game(&mut self) {
        let mut answer = super::super::message::SoundAnswer {
            taken: self.last_message,
            song: self.song_now,
            mark: self.song.mark,
            volume: self.mix.volumes[Layer::Song as usize].value() as u8,
            fade_left: self.mix.volumes[Layer::Song as usize].ticks_left,
            ..super::super::message::SoundAnswer::default()
        };
        for (v, track) in self.song.tracks.iter().enumerate().take(SONG_TRACKS) {
            if track.plays {
                answer.voices |= 1u8 << v;
            }
        }
        for slot in self.effect_slots.iter() {
            if slot_plays(slot) {
                answer.lines |= 1u8 << (slot.layer.as_u8());
            }
        }
        sound_bus().set_answer(answer);
    }

    /// The echo's volume. The loud mode doubles it. From 64 on that is more
    /// than a volume can be, and starts again from the other end: such an echo
    /// is turned over.
    fn echo_level(&self) -> i8 {
        const LOUDEST: i8 = 0x7F;
        let level = self.song.echo_volume.value() as i8;
        if !self.mix.loud {
            return level;
        }
        if level < 0 {
            LOUDEST
        } else {
            level.wrapping_mul(2)
        }
    }

    /// Hands a track's voice what the last step decided.
    fn play_track(&mut self, track: &mut Track) {
        self.synth.synth_route(
            track.voice as usize,
            track.noise,
            track.echo,
            track.pitch_mod,
        );
        if track.key_on {
            let sample = if let Some(instrument) = self.instrument_of(track.instrument) {
                if track.instrument == INSTRUMENT_PULSE {
                    SynthSample::from_pulse(instrument.length, instrument.loop_at)
                } else {
                    SynthSample::from_tables(instrument.start, instrument.length, instrument.loop_at)
                }
            } else {
                SynthSample::silence()
            };
            self.synth.synth_key_on(track.voice as usize, sample);
        }
        if track.key_off {
            self.synth.synth_key_off(track.voice as usize);
        }
        track.key_on = false;
        track.key_off = false;
    }

    /// Hands the synthesizer what the last step decided: the echo, what goes
    /// through it, the noise, the notes struck and the notes let go.
    ///
    /// The song has a noise of its own, and so has each effect.
    fn play_step(&mut self) {
        let mut taps = [0.0f32; ECHO_TAPS];
        for (tap, slot) in taps.iter_mut().enumerate() {
            *slot = (self.song.echo_filter[tap].value() as i8) as f32 / 128.0;
        }
        self.synth.synth_main_volume(if self.mix.loud {
            MAIN_VOLUME_LOUD
        } else {
            MAIN_VOLUME
        });
        let echo_volume = self.echo_level() as f32 / 128.0;
        let echo_feedback = (self.song.echo_feedback.value() as i8) as f32 / 128.0;
        self.synth
            .synth_echo(echo_volume, echo_feedback, &taps);

        self.synth.synth_noise_rate(0, self.song.noise_rate);
        for v in 0..SONG_TRACKS {
            let mut track = self.song.tracks[v];
            self.play_track(&mut track);
            self.song.tracks[v] = track;
        }
        for i in 0..EFFECT_SLOTS {
            if !self.effect_slots[i].active {
                continue;
            }
            self.synth
                .synth_noise_rate(1 + i, self.effect_slots[i].noise_rate);
            let mut slot = self.effect_slots[i];
            for track in slot.tracks.iter_mut().take(EFFECT_PARTS) {
                self.play_track(track);
            }
            slot.active = slot_plays(&slot);
            self.effect_slots[i] = slot;
        }
    }

    /// Adds the song's tempo to its clock; true when a music tick is due. The
    /// game can speed it up, to no more than 255, or slow it down, to no less
    /// than 1.
    fn music_tick_due(&mut self) -> bool {
        let mut tempo = self.song.tempo.value() as u8 as i32;
        let ratio = self.mix.tempo_ratio.value();
        if ratio > 0 {
            tempo += 2 * ((tempo * ratio) >> 8);
            if tempo > 0xFF {
                tempo = 0xFF;
            }
        } else if ratio < 0 {
            tempo = (tempo * (256 + ratio)) >> 8;
            if tempo == 0 {
                tempo = 1;
            }
        }
        tempo += self.song.clock as i32;
        self.song.clock = tempo as u8;
        tempo > 0xFF
    }

    /// One tick of one track: its next event when the wait is over. Two ticks
    /// before that the note is let go, unless it is held.
    fn tick_track(&mut self, place: TrackPlace) {
        const LAST_WAIT: u8 = 2;
        let mut track = self.track_at(place);
        if !track.plays {
            return;
        }
        self.count_work(&track, CLOCKS_OF_TRACK);
        track.wait = track.wait.wrapping_sub(1);
        if track.wait == 0 {
            self.step_track(place, &mut track);
            if !track.plays {
                self.set_track_at(place, track);
                return;
            }
        } else if track.wait == LAST_WAIT && !track.hold {
            track.sounds = false;
            track.key_off = true;
        }
        let mut clocks = 0u32;
        if track.volume.ticks_left != 0 {
            clocks += CLOCKS_OF_FADE;
        }
        if track.pan.ticks_left != 0 {
            clocks += CLOCKS_OF_FADE;
        }
        if track.slide_step != 0 {
            clocks += CLOCKS_OF_SLIDE;
        }
        if track.pan_loop.on {
            clocks += CLOCKS_OF_PAN_LOOP;
        }
        self.count_work(&track, clocks);
        step_track_fades(&mut track);
        self.set_track_at(place, track);
    }

    /// Makes music and effect ticks out of the steps: the song runs at its own
    /// tempo, the effects at a fixed one, about every second step. Fast forward
    /// makes every step a tick of both.
    pub fn tick_tracks(&mut self) {
        if self.mix.fast || self.music_tick_due() {
            self.work = self.work.wrapping_add(CLOCKS_OF_TICK);
            for v in 0..SONG_TRACKS {
                self.tick_track(TrackPlace::Song(v));
            }
            self.step_song_fades();
        }
        if !self.mix.fast {
            let clock = self.effect_clock as u32 + EFFECT_TEMPO as u32;
            self.effect_clock = clock as u8;
            if clock <= 0xFF {
                return;
            }
        }
        for i in 0..EFFECT_SLOTS {
            if !self.effect_slots[i].active {
                continue;
            }
            for part in 0..EFFECT_PARTS {
                if !self.effect_slots[i].active {
                    break;
                }
                self.tick_track(TrackPlace::Effect(i, part));
            }
        }
    }

    /// What it took to work out a voice of the song, and to send what is new of
    /// it.
    fn count_voice(&mut self, track: &Track) {
        let swings = track.vibrato.depth != 0 && track.vibrato.delay_left == 0;
        let trembles = track.tremolo.depth != 0 && track.tremolo.delay_left == 0;
        self.news = self.news || track.volume_changed || track.pitch_changed;
        let mut clocks = CLOCKS_OF_VOICE;
        if self.news {
            clocks += CLOCKS_OF_NEWS;
        }
        if track.volume_changed {
            clocks += CLOCKS_OF_VOLUME;
        }
        if track.pitch_changed {
            clocks += CLOCKS_OF_PITCH;
        }
        if trembles {
            clocks += CLOCKS_OF_TREMOLO;
        }
        if trembles && track.volume_changed {
            clocks += CLOCKS_OF_TREMOLO_VOLUME;
        }
        if trembles && track.tremolo.timer == track.tremolo.rate {
            clocks += CLOCKS_OF_TURN;
        }
        if swings {
            clocks += CLOCKS_OF_VIBRATO;
        }
        if swings && track.pitch_changed {
            clocks += CLOCKS_OF_VIBRATO_PITCH;
        }
        if swings && track.vibrato.timer == track.vibrato.rate {
            clocks += CLOCKS_OF_TURN;
        }
        self.count_work(track, clocks);
    }

    /// What a track's voice sounds like from now on. Changes on one that has no
    /// note are forgotten.
    fn update_track(&mut self, track: &mut Track) {
        if track.plays && track.sounds {
            self.update_voice(track);
            self.count_voice(track);
        }
        track.volume_changed = false;
        track.pitch_changed = false;
    }

    /// Turns one value of the pulse wave from high to low or back, in both
    /// rounds and where the second runs into the next.
    fn turn_pulse(&mut self, at: usize) {
        let places = [
            PULSE_LEAD + at,
            PULSE_LEAD + PULSE_PERIOD + at,
            PULSE_LENGTH + at,
        ];
        let high = self
            .pulse_wave
            .get(SAMPLE_BEFORE + PULSE_LENGTH - 1)
            .copied()
            .unwrap_or(0);
        for place in places {
            if place < PULSE_LENGTH + SAMPLE_AFTER {
                let index = SAMPLE_BEFORE + place;
                if let Some(value) = self.pulse_wave.get_mut(index) {
                    *value = high.wrapping_sub(*value);
                }
            }
        }
    }

    /// Changes the driver's own pulse wave a little every step, so that its
    /// instrument has a tone that moves by itself.
    ///
    /// Each step turns one of the first half of its values from high to low,
    /// one after the other, and the next time through back to high, so that the
    /// pulse grows narrower and wider. The last is done together with the first
    /// of the next round, which therefore starts at the second.
    pub fn step_pulse_wave(&mut self) {
        if self.pulse_at == PULSE_MOVES - 1 {
            self.turn_pulse(0);
        }
        self.turn_pulse(self.pulse_at as usize);
        self.pulse_at += 1;
        if self.pulse_at == PULSE_MOVES {
            self.pulse_at = 1;
        }
    }

    /// One step: hands the synthesizer what the step before decided, tells the
    /// game how the song stands, moves the tracks on and works out what the
    /// voices should sound like next.
    ///
    /// The game's fades go on every seventh step.
    pub fn main_loop(&mut self) {
        self.play_step();
        self.answer_game();
        self.work = self.work.wrapping_add(CLOCKS_OF_STEP);
        self.fade_divider = self.fade_divider.wrapping_sub(1);
        if self.fade_divider == 0 {
            self.fade_divider = FADE_STEPS;
            self.step_sound_fades();
        }
        self.tick_tracks();
        self.news = false;
        for v in 0..SONG_TRACKS {
            self.news = self.news
                || self.song.tracks[v].volume_changed
                || self.song.tracks[v].pitch_changed;
        }
        for v in 0..SONG_TRACKS {
            let mut track = self.song.tracks[v];
            self.update_track(&mut track);
            self.song.tracks[v] = track;
        }
        for i in 0..EFFECT_SLOTS {
            if !self.effect_slots[i].active {
                continue;
            }
            for part in 0..EFFECT_PARTS {
                let mut track = self.effect_slots[i].tracks[part];
                self.update_track(&mut track);
                self.effect_slots[i].tracks[part] = track;
            }
        }
        self.step_pulse_wave();
    }

    /// How long the step lasts that has just been worked out: to the next beat,
    /// or as long as its work if that is longer.
    fn step_frames(&mut self) -> u32 {
        let mut clocks = self.work;
        if !self.mix.short_steps {
            let end = self.late + self.work;
            clocks = if end < CLOCKS_OF_BEAT {
                CLOCKS_OF_BEAT - self.late
            } else {
                self.work
            };
            self.late = if end < CLOCKS_OF_BEAT {
                0
            } else {
                end % CLOCKS_OF_BEAT
            };
        }
        clocks += self.below_a_frame;
        let frames = clocks / CLOCKS_OF_FRAME;
        self.below_a_frame = clocks % CLOCKS_OF_FRAME;
        self.work = 0;
        frames
    }

    /// Carries out what the game has asked for since the last time, in order,
    /// and publishes the answer.
    pub fn sound_tick(&mut self) {
        while let Some(message) = sound_bus().receive() {
            self.run_message(&message);
            self.last_message = message.number;
        }
        if self.started {
            self.answer_game();
        }
    }

    /// The rules and the synthesizer they play, added into the engine's fine
    /// stream (`fine_frames` is a multiple of [`SYNTH_FINE`]).
    pub fn sound_mix(&mut self, lr: &mut [f32], fine_frames: u32) {
        let mut frames = fine_frames / SYNTH_FINE as u32;
        if !self.started {
            return;
        }
        if self.mix.paused {
            self.play_step();
            self.synth
                .synth_render(lr, frames, super::super::tables(), &self.pulse_wave);
            return;
        }
        let mut offset = 0usize;
        while frames != 0 {
            if self.frames_left == 0 {
                self.main_loop();
                self.frames_left = self.step_frames();
            }
            let part = if frames < self.frames_left {
                frames
            } else {
                self.frames_left
            };
            let tables = super::super::tables();
            if let Some(slice) = lr.get_mut(offset..) {
                self.synth
                    .synth_render(slice, part, tables, &self.pulse_wave);
            } else {
                self.synth
                    .synth_render(&mut [], part, tables, &self.pulse_wave);
            }
            offset = offset.saturating_add(2 * SYNTH_FINE * part as usize);
            frames -= part;
            self.frames_left -= part;
        }
    }

    fn track_at(&self, place: TrackPlace) -> Track {
        match place {
            TrackPlace::Song(v) => self.song.tracks.get(v).copied().unwrap_or_default(),
            TrackPlace::Effect(slot, part) => self
                .effect_slots
                .get(slot)
                .and_then(|slot| slot.tracks.get(part))
                .copied()
                .unwrap_or_default(),
        }
    }

    fn set_track_at(&mut self, place: TrackPlace, track: Track) {
        match place {
            TrackPlace::Song(v) => {
                if let Some(slot) = self.song.tracks.get_mut(v) {
                    *slot = track;
                }
            }
            TrackPlace::Effect(slot, part) => {
                if let Some(target) = self
                    .effect_slots
                    .get_mut(slot)
                    .and_then(|slot| slot.tracks.get_mut(part))
                {
                    *target = track;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::message::{
        LAYER_EFFECTS, SoundMessage, SoundMessageKind, sound_answer, sound_bus,
        sound_messages_sent, sound_outlook_now, sound_send,
    };
    use crate::sound::sound_request::sound_request;
    use crate::sound::test_support;
    use crate::sound::{
        LAYER_SONG, SOUND_MIDDLE, SOUND_NO_SONG, SOUND_SONG, sound_start,
    };

    fn setup() -> (std::sync::MutexGuard<'static, ()>, &'static crate::data::sound_tables::SoundTables) {
        let guard = test_support::serial();
        let tables = test_support::ensure_tables();
        (guard, tables)
    }

    #[test]
    fn driver_start_initial_state() {
        let (_guard, _tables) = setup();
        let driver = SoundDriver::new();
        assert!(driver.started);
        assert_eq!(driver.song_now, SOUND_NO_SONG);
        assert_eq!(driver.song_number, SOUND_NO_SONG);
        assert_eq!(driver.saved_number, SOUND_NO_SONG);
        assert_eq!(driver.mix.echo_length, START_ECHO_LENGTH);
        for volume in driver.mix.volumes.iter().take(LAYERS) {
            assert_eq!(volume.value(), SOUND_FULL as i32);
            assert_eq!(volume.ticks_left, 0);
        }
        assert_eq!(driver.pulse_wave.len(), PULSE_WAVE_LEN);
        assert!(driver.pulse_wave.iter().any(|v| *v != 0));
        assert_eq!(driver.effect_slots.len(), EFFECT_SLOTS);
        assert_eq!(driver.effect_slots[0].layer, Layer::UpperEffects);
        assert_eq!(driver.effect_slots[0].tracks[0].voice, 8);
        assert_eq!(driver.effect_slots[0].tracks[1].voice, 9);
        assert_eq!(driver.effect_slots[256].layer, Layer::LowerEffects);
        assert_eq!(driver.effect_slots[256].tracks[0].voice, 8 + 256 * 2);
        assert_eq!(driver.effect_slots[511].tracks[1].voice, 8 + 511 * 2 + 1);
        assert_eq!(driver.fade_divider, FADE_STEPS);
        assert_eq!(driver.frames_left, 0);
    }

    #[test]
    fn step_frames_matches_beat_catch_up_and_short_steps() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();
        driver.mix.short_steps = false;

        // Short work fills to the next beat: 168 frames exactly.
        driver.work = 5000;
        driver.late = 0;
        driver.below_a_frame = 0;
        assert_eq!(driver.step_frames(), 168);
        assert_eq!(driver.late, 0);
        assert_eq!(driver.below_a_frame, 0);
        assert_eq!(driver.work, 0);

        // Long work overruns the beat, carries the remainder as lateness.
        driver.work = 6000;
        driver.late = 0;
        driver.below_a_frame = 0;
        assert_eq!(driver.step_frames(), 6000 / CLOCKS_OF_FRAME);
        assert_eq!(driver.late, 6000 % CLOCKS_OF_BEAT);
        assert_eq!(driver.below_a_frame, 6000 % CLOCKS_OF_FRAME);

        // Next step catches up to the beat minus the lateness.
        driver.work = 4000;
        let clocks = CLOCKS_OF_BEAT - driver.late + driver.below_a_frame;
        assert_eq!(driver.step_frames(), clocks / CLOCKS_OF_FRAME);
        assert_eq!(driver.late, 0);
        assert_eq!(driver.below_a_frame, clocks % CLOCKS_OF_FRAME);

        // Short steps skip the beat logic and keep `late` untouched.
        driver.mix.short_steps = true;
        driver.work = 1000;
        driver.late = 999;
        driver.below_a_frame = 0;
        assert_eq!(driver.step_frames(), 31);
        assert_eq!(driver.below_a_frame, 8);
        assert_eq!(driver.late, 999);
    }

    #[test]
    fn frames_into_step_song_and_effect_voice_offsets() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();
        driver.work = 64;
        let mut track = Track {
            layer: Layer::Song,
            ..Track::default()
        };
        assert_eq!(driver.frames_into_step(&track), 2);

        track.layer = Layer::UpperEffects;
        track.voice = 8;
        let one_voice = CLOCKS_OF_VOICE + CLOCKS_OF_NEWS + CLOCKS_OF_VOLUME + CLOCKS_OF_PITCH;
        assert_eq!(driver.frames_into_step(&track), one_voice / CLOCKS_OF_FRAME);
        track.voice = 9;
        assert_eq!(driver.frames_into_step(&track), 0);
        track.voice = 10;
        assert_eq!(driver.frames_into_step(&track), one_voice / CLOCKS_OF_FRAME);
    }

    #[test]
    fn bus_send_tick_answer_and_sound_mix_are_deterministic() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();
        sound_start();
        sound_request(SOUND_SONG, 0, 0, 0);
        let sent = sound_messages_sent();
        assert_eq!(sent, 2);
        assert_eq!(sound_bus().queued(), 2);
        driver.sound_tick();
        assert_eq!(sound_bus().queued(), 0);
        assert_eq!(driver.last_message, sent);
        let answer = sound_answer();
        assert_eq!(answer.taken, sent);
        assert_eq!(answer.song, 0);
        assert_eq!(answer.voices, 0b11);
        assert_eq!(answer.volume, SOUND_FULL);
        assert_eq!(answer.fade_left, 0);
        assert_eq!(answer.lines, 0);
        assert_eq!(sound_outlook_now().answer, answer);
        assert!(driver.song.tracks[0].plays);
        assert!(driver.song.tracks[1].plays);
        assert_eq!(driver.song_loaded, 0);

        // Two fresh drivers playing song 0 produce identical audio.
        let mut a = SoundDriver::new();
        let mut b = SoundDriver::new();
        a.play_song(0, false, false);
        b.play_song(0, false, false);
        let frames = 1200u32;
        let mut lr_a = vec![0.0f32; 2 * SYNTH_FINE * frames as usize];
        let mut lr_b = vec![0.0f32; 2 * SYNTH_FINE * frames as usize];
        a.sound_mix(&mut lr_a, frames * SYNTH_FINE as u32);
        b.sound_mix(&mut lr_b, frames * SYNTH_FINE as u32);
        assert_eq!(lr_a, lr_b);
        assert!(lr_a.iter().any(|v| *v != 0.0), "song should be audible");
        assert!(lr_a.iter().all(|v| v.is_finite()));

        // Non-multiple fine_frames: only whole frames are rendered, the rest of
        // the slice is untouched.
        let mut c = SoundDriver::new();
        c.play_song(0, false, false);
        let mut lr = vec![0.777f32; 2 * SYNTH_FINE * 4 + 2];
        c.sound_mix(&mut lr, 4 * SYNTH_FINE as u32 + 2);
        assert_eq!(lr[lr.len() - 1], 0.777);
        assert_eq!(lr[lr.len() - 2], 0.777);
    }

    #[test]
    fn main_loop_reads_track_events_and_updates_song_tracks() {
        let (_guard, tables) = setup();
        let mut driver = SoundDriver::new();
        driver.play_song(0, false, false);
        driver.main_loop();

        // Track 0 played its Note event (program 1).
        let track0 = driver.song.tracks[0];
        assert!(track0.sounds);
        assert!(track0.key_on);
        assert_eq!(track0.wait, 4);
        assert_eq!(track0.note, 0u8.wrapping_sub(10));
        assert!(track0.plays);

        // Track 1 executed its command prologue (program 4) and started a note.
        let track1 = driver.song.tracks[1];
        assert_eq!(track1.volume.value(), 100);
        assert_eq!(track1.pan.value(), 128);
        assert_eq!(track1.octave, 48);
        assert_eq!(track1.instrument, 0);
        assert_eq!(track1.envelope.attack, 15);
        assert_eq!(track1.envelope.decay, 0);
        assert_eq!(track1.envelope.sustain_level, 7);
        assert_eq!(track1.envelope.sustain_rate, 31);
        assert_eq!(track1.note, 38);
        assert_eq!(track1.wait, 4);
        assert_eq!(track1.loop_index, 0);
        assert_eq!(track1.loops[0].passes_left, 2);
        assert_eq!(
            track1.loops[0].start,
            tables.songs[0].tracks[0][1] + 9
        );
        assert!(track1.sounds);
        assert!(track1.key_on);
        assert_eq!(track1.tremolo.timer, 0);
        // Update track cleared the pending flags at the end of the step.
        assert!(!track1.volume_changed);
        assert!(!track1.pitch_changed);
        assert_eq!(driver.song.clock, 0);
        assert!(driver.work > 0);

        // The next step's play_step hands key_on to the synth and clears flags.
        driver.main_loop();
        assert!(driver.synth.synth_sounds(0));
        assert!(driver.synth.synth_sounds(1));
        assert!(!driver.song.tracks[0].key_on);
        assert!(!driver.song.tracks[1].key_on);
    }

    #[test]
    fn start_effect_slots_voices_lines_and_endless_override() {
        let (_guard, tables) = setup();
        let mut driver = SoundDriver::new();
        let prog_note = tables.songs[0].tracks[0][0];
        let prog_rich = tables.songs[0].tracks[0][1];

        // Effect 1 has two tracks: tracks[1] gets upper voice, tracks[0] lower.
        driver.start_effect(1, Layer::UpperEffects, SOUND_MIDDLE);
        let slot = driver.effect_slots[1];
        assert!(slot.active);
        assert_eq!(slot.layer, Layer::UpperEffects);
        assert!(!slot.endless);
        assert!(slot.tracks[0].plays);
        assert!(slot.tracks[1].plays);
        assert_eq!(slot.tracks[0].next, prog_note);
        assert_eq!(slot.tracks[1].next, prog_rich);
        assert_eq!(slot.tracks[0].octave, 72);
        assert_eq!(slot.tracks[0].volume.value(), 0x46);
        assert_eq!(slot.tracks[0].pan.value(), SOUND_MIDDLE as i32);
        assert_eq!(slot.tracks[0].instrument, 2);
        assert_eq!(slot.tracks[1].voice, 11);
        driver.answer_game();
        assert_eq!(sound_answer().lines & LAYER_EFFECTS, LAYER_EFFECTS);

        // Effect 2 has only track 0: it goes into the upper voice slot tracks[1].
        driver.start_effect(2, Layer::LowerEffects, SOUND_MIDDLE);
        let lower = driver.effect_slots[256 + 2];
        assert!(lower.active);
        assert!(!lower.tracks[0].plays);
        assert!(lower.tracks[1].plays);
        assert_eq!(lower.tracks[1].next, prog_note);
        assert_eq!(lower.tracks[1].voice, 8 + (256 + 2) * 2 + 1);
        driver.answer_game();
        assert_eq!(
            sound_answer().lines & crate::sound::LAYER_LOWER_EFFECTS,
            crate::sound::LAYER_LOWER_EFFECTS
        );

        // Effect 3 is empty: starting it ends everything on its line.
        driver.start_effect(3, Layer::UpperEffects, SOUND_MIDDLE);
        assert!(!driver.effect_slots[1].tracks[0].plays);
        assert!(!driver.effect_slots[1].tracks[1].plays);
        assert!(!driver.effect_slots[3].active);

        // Endless effect 4 is ended by starting effect 5 on the same line.
        driver.start_effect(4, Layer::UpperEffects, SOUND_MIDDLE);
        assert!(driver.effect_slots[4].active);
        assert!(driver.effect_slots[4].endless);
        driver.start_effect(5, Layer::UpperEffects, SOUND_MIDDLE);
        assert!(!driver.effect_slots[4].tracks[0].plays);
        assert!(!driver.effect_slots[4].tracks[1].plays);
        assert!(driver.effect_slots[5].tracks[0].plays);
        assert!(driver.effect_slots[5].tracks[1].plays);

        // StopEffects schedules the end event two ticks later.
        driver.stop_effects(Layer::UpperEffects);
        let stopped = driver.effect_slots[5];
        assert!(stopped.tracks[0].plays);
        assert!(stopped.tracks[0].key_off);
        assert_eq!(stopped.tracks[0].next, 0);
        assert_eq!(stopped.tracks[0].wait, 2);
    }

    #[test]
    fn song_keep_and_restore_fades_in_from_sixteenth() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();
        driver.play_song(0, false, false);
        driver.main_loop();
        assert_eq!(driver.song_now, 0);

        driver.play_song(1, false, true);
        assert_eq!(driver.song_now, 1);
        assert_eq!(driver.saved_number, 0);
        assert_eq!(driver.song_loaded, 1);
        assert_eq!(driver.mix.echo_length, 1);

        driver.play_song(0, false, false);
        assert_eq!(driver.song_now, 0);
        assert_eq!(driver.saved_number, SOUND_NO_SONG);
        assert_eq!(driver.song_loaded, 0);
        assert_eq!(driver.mix.echo_length, 3);
        assert_eq!(driver.mix.volumes[Layer::Song as usize].value(), 0x10);
        assert_eq!(driver.mix.volumes[Layer::Song as usize].ticks_left, 16);
        assert!(driver.song.tracks[0].plays);
        assert!(driver.song.tracks[1].plays);
        // Resumed tracks are restruck and wait one extra tick.
        assert_eq!(driver.song.tracks[0].key_on, driver.song.tracks[0].sounds);
        assert_eq!(driver.song.tracks[1].wait, 5);
    }

    #[test]
    fn volume_fades_step_and_stop_song_at_silence() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();
        driver.play_song(0, false, false);

        driver.set_volumes(LAYER_SONG, 2, 0);
        assert_eq!(driver.mix.volumes[Layer::Song as usize].ticks_left, 2);
        driver.step_sound_fades();
        assert_eq!(driver.mix.volumes[Layer::Song as usize].ticks_left, 1);
        assert!(driver.mix.volumes[Layer::Song as usize].value() > 0);
        assert_eq!(driver.song_now, 0);
        driver.step_sound_fades();
        assert_eq!(driver.mix.volumes[Layer::Song as usize].ticks_left, 0);
        assert_eq!(driver.mix.volumes[Layer::Song as usize].value(), 0);
        // Faded to silence -> the song is stopped.
        assert_eq!(driver.song_now, SOUND_NO_SONG);
        assert!(!driver.song.tracks[0].plays);
        assert!(driver.song.tracks[0].key_off);

        // Lower/upper effect layer changes mark their song tracks (4,5 / 6,7).
        let mut driver = SoundDriver::new();
        driver.set_volumes(crate::sound::LAYER_EFFECTS, 0, 0x80);
        assert!(driver.song.tracks[6].volume_changed);
        assert!(driver.song.tracks[7].volume_changed);
        assert!(!driver.song.tracks[4].volume_changed);
        driver.set_volumes(crate::sound::LAYER_LOWER_EFFECTS, 0, 0x80);
        assert!(driver.song.tracks[4].volume_changed);
        assert!(driver.song.tracks[5].volume_changed);
    }

    #[test]
    fn run_message_commands_and_pause_take_up() {
        let (_guard, _tables) = setup();
        let mut driver = SoundDriver::new();

        let mut message = SoundMessage::new(SoundMessageKind::Level);
        message.value = 7;
        driver.run_message(&message);
        assert_eq!(driver.song_level, 7);

        let mut message = SoundMessage::new(SoundMessageKind::Loud);
        message.on = true;
        driver.run_message(&message);
        assert!(driver.mix.loud);

        let mut message = SoundMessage::new(SoundMessageKind::Mono);
        message.on = true;
        driver.run_message(&message);
        assert!(driver.mix.mono);
        assert!(driver.song.tracks[0].volume_changed);

        let mut message = SoundMessage::new(SoundMessageKind::MuteOnly);
        message.value = 0b101;
        driver.run_message(&message);
        assert_eq!(driver.mix.muted, 0b101);
        let mut message = SoundMessage::new(SoundMessageKind::Unmute);
        message.value = 0b001;
        driver.run_message(&message);
        assert_eq!(driver.mix.muted, 0b100);
        let mut message = SoundMessage::new(SoundMessageKind::Mute);
        message.value = 0b010;
        driver.run_message(&message);
        assert_eq!(driver.mix.muted, 0b110);

        let mut message = SoundMessage::new(SoundMessageKind::Pause);
        message.on = true;
        message.number = 42;
        driver.run_message(&message);
        assert!(driver.mix.paused);
        assert_eq!(crate::sound::sound_state::held_for(), 42);
        let mut message = SoundMessage::new(SoundMessageKind::Pause);
        message.on = false;
        driver.run_message(&message);
        assert!(!driver.mix.paused);

        let mut message = SoundMessage::new(SoundMessageKind::EchoLength);
        message.value = 9;
        driver.run_message(&message);
        assert_eq!(driver.mix.echo_length, 9);

        let mut message = SoundMessage::new(SoundMessageKind::Fast);
        message.on = true;
        driver.run_message(&message);
        assert!(driver.mix.fast);
        assert!(driver.mix.short_steps);
        let mut message = SoundMessage::new(SoundMessageKind::Fast);
        message.on = false;
        driver.run_message(&message);
        assert!(!driver.mix.fast);
        assert!(!driver.mix.short_steps);

        // Start resets driver state; TakeUp releases synth hold fade.
        sound_send(SoundMessage::new(SoundMessageKind::Start));
        let msg = sound_bus().receive().unwrap_or_default();
        assert_eq!(msg.kind, SoundMessageKind::Start);
        driver.run_message(&msg);
        assert!(!driver.mix.loud);
        assert!(!driver.mix.mono);
        assert_eq!(driver.mix.echo_length, START_ECHO_LENGTH);
        assert_eq!(driver.song_now, SOUND_NO_SONG);
        let take_up = SoundMessage::new(SoundMessageKind::TakeUp);
        driver.run_message(&take_up);
        assert_eq!(driver.song_now, SOUND_NO_SONG);
    }
}
