//! Stable, portable byte encoding for the sound program state that
//! `sound_state.c` snapshots into quick saves.
//!
//! The reference copies the raw memory group and then rewrites the pointers
//! inside it. The safe Rust port owns the same state in typed structs, so
//! every field is written and read explicitly instead; there are no pointers
//! to relocate and no raw bytes are interpreted as memory.

use crate::data::sound_tables::SONG_TRACKS;

use super::driver::{
    EFFECT_SLOTS, EffectSlot, Envelope, Fade, Layer, Lfo, Loop, LOOP_SLOTS, Mix, PanLoop, Song,
    Track, SoundDriver,
};
use super::driver::main::PULSE_WAVE_LEN;

/// Byte writer used by the typed state snapshot.
pub(crate) struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    pub(crate) fn new(with_capacity: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(with_capacity),
        }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.bytes
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    pub(crate) fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    pub(crate) fn i8(&mut self, value: i8) {
        self.u8(value as u8);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn i16(&mut self, value: i16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn i32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn usize_u32(&mut self, value: usize) {
        // All serialized indices are bounded by the fixed sound tables and
        // array lengths, which fit in 32 bits.
        self.u32(value as u32);
    }

    pub(crate) fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

}

/// Byte reader used by the typed state snapshot.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub(crate) fn at_end(&self) -> bool {
        self.at == self.bytes.len()
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    pub(crate) fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub(crate) fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub(crate) fn i8(&mut self) -> Option<i8> {
        Some(self.u8()? as i8)
    }

    pub(crate) fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    pub(crate) fn i16(&mut self) -> Option<i16> {
        let b = self.take(2)?;
        Some(i16::from_le_bytes([b[0], b[1]]))
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn i32(&mut self) -> Option<i32> {
        let b = self.take(4)?;
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn f32(&mut self) -> Option<f32> {
        let b = self.take(4)?;
        Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn usize_u32(&mut self) -> Option<usize> {
        usize::try_from(self.u32()?).ok()
    }
}

fn write_fade(w: &mut Writer, fade: &Fade) {
    w.i32(fade.level);
    w.i32(fade.step);
    w.u8(fade.ticks_left);
}

fn read_fade(r: &mut Reader<'_>) -> Option<Fade> {
    Some(Fade {
        level: r.i32()?,
        step: r.i32()?,
        ticks_left: r.u8()?,
    })
}

fn write_envelope(w: &mut Writer, envelope: &Envelope) {
    w.u8(envelope.attack);
    w.u8(envelope.decay);
    w.u8(envelope.sustain_level);
    w.u8(envelope.sustain_rate);
}

fn read_envelope(r: &mut Reader<'_>) -> Option<Envelope> {
    Some(Envelope {
        attack: r.u8()?,
        decay: r.u8()?,
        sustain_level: r.u8()?,
        sustain_rate: r.u8()?,
    })
}

fn write_loop(w: &mut Writer, there: &Loop) {
    w.u32(there.start);
    w.u8(there.passes_left);
    w.u8(there.pass);
}

fn read_loop(r: &mut Reader<'_>) -> Option<Loop> {
    Some(Loop {
        start: r.u32()?,
        passes_left: r.u8()?,
        pass: r.u8()?,
    })
}

fn write_lfo(w: &mut Writer, lfo: &Lfo) {
    w.u8(lfo.depth);
    w.u8(lfo.shape);
    w.u8(lfo.delay);
    w.u8(lfo.delay_left);
    w.u8(lfo.rate);
    w.u8(lfo.timer);
    w.u8(lfo.growth);
    w.i16(lfo.step);
    w.i16(lfo.step_now);
    w.i16(lfo.level);
}

fn read_lfo(r: &mut Reader<'_>) -> Option<Lfo> {
    Some(Lfo {
        depth: r.u8()?,
        shape: r.u8()?,
        delay: r.u8()?,
        delay_left: r.u8()?,
        rate: r.u8()?,
        timer: r.u8()?,
        growth: r.u8()?,
        step: r.i16()?,
        step_now: r.i16()?,
        level: r.i16()?,
    })
}

fn write_pan_loop(w: &mut Writer, pan: &PanLoop) {
    w.bool(pan.on);
    w.u8(pan.rate);
    w.u8(pan.timer);
    w.i16(pan.step);
    w.i16(pan.level);
}

fn read_pan_loop(r: &mut Reader<'_>) -> Option<PanLoop> {
    Some(PanLoop {
        on: r.bool()?,
        rate: r.u8()?,
        timer: r.u8()?,
        step: r.i16()?,
        level: r.i16()?,
    })
}

fn write_layer(w: &mut Writer, layer: Layer) {
    w.u8(layer.as_u8());
}

fn read_layer(r: &mut Reader<'_>) -> Option<Layer> {
    match r.u8()? {
        0 => Some(Layer::Song),
        1 => Some(Layer::UpperEffects),
        2 => Some(Layer::LowerEffects),
        _ => None,
    }
}

fn write_track(w: &mut Writer, track: &Track) {
    w.u16(track.voice);
    write_layer(w, track.layer);
    w.bool(track.plays);
    w.u32(track.next);
    w.u8(track.wait);
    w.u8(track.loop_index);
    for place in &track.loops {
        write_loop(w, place);
    }
    w.u8(track.octave);
    w.i8(track.transpose);
    w.i8(track.detune);
    w.u8(track.instrument);
    w.u16(track.tuning);
    write_envelope(w, &track.envelope);
    w.u8(track.note);
    w.u32(track.pitch);
    w.i8(track.slide_way);
    w.u16(track.slide_ticks);
    w.i32(track.slide_step);
    write_fade(w, &track.volume);
    write_fade(w, &track.pan);
    w.u8(track.expression);
    write_pan_loop(w, &track.pan_loop);
    write_lfo(w, &track.vibrato);
    write_lfo(w, &track.tremolo);
    w.u8(track.vibrato_reach);
    w.u16(track.vibrato_range);
    w.i16(track.vibrato_pitch);
    w.bool(track.sounds);
    w.bool(track.hold);
    w.bool(track.slur);
    w.bool(track.slurred);
    w.bool(track.roll);
    w.bool(track.percussion);
    w.bool(track.noise);
    w.bool(track.pitch_mod);
    w.bool(track.echo);
    w.bool(track.key_on);
    w.bool(track.key_off);
    w.bool(track.volume_changed);
    w.bool(track.pitch_changed);
}

fn read_track(r: &mut Reader<'_>) -> Option<Track> {
    let voice = r.u16()?;
    let layer = read_layer(r)?;
    let plays = r.bool()?;
    let next = r.u32()?;
    let wait = r.u8()?;
    let loop_index = r.u8()?;
    let mut loops = [Loop::default(); LOOP_SLOTS];
    for place in &mut loops {
        *place = read_loop(r)?;
    }
    let octave = r.u8()?;
    let transpose = r.i8()?;
    let detune = r.i8()?;
    let instrument = r.u8()?;
    let tuning = r.u16()?;
    let envelope = read_envelope(r)?;
    let note = r.u8()?;
    let pitch = r.u32()?;
    let slide_way = r.i8()?;
    let slide_ticks = r.u16()?;
    let slide_step = r.i32()?;
    let volume = read_fade(r)?;
    let pan = read_fade(r)?;
    let expression = r.u8()?;
    let pan_loop = read_pan_loop(r)?;
    let vibrato = read_lfo(r)?;
    let tremolo = read_lfo(r)?;
    let vibrato_reach = r.u8()?;
    let vibrato_range = r.u16()?;
    let vibrato_pitch = r.i16()?;
    Some(Track {
        voice,
        layer,
        plays,
        next,
        wait,
        loop_index,
        loops,
        octave,
        transpose,
        detune,
        instrument,
        tuning,
        envelope,
        note,
        pitch,
        slide_way,
        slide_ticks,
        slide_step,
        volume,
        pan,
        expression,
        pan_loop,
        vibrato,
        tremolo,
        vibrato_reach,
        vibrato_range,
        vibrato_pitch,
        sounds: r.bool()?,
        hold: r.bool()?,
        slur: r.bool()?,
        slurred: r.bool()?,
        roll: r.bool()?,
        percussion: r.bool()?,
        noise: r.bool()?,
        pitch_mod: r.bool()?,
        echo: r.bool()?,
        key_on: r.bool()?,
        key_off: r.bool()?,
        volume_changed: r.bool()?,
        pitch_changed: r.bool()?,
    })
}

fn write_song(w: &mut Writer, song: &Song) {
    for track in &song.tracks {
        write_track(w, track);
    }
    write_fade(w, &song.tempo);
    w.u8(song.clock);
    w.u8(song.volume);
    w.u8(song.noise_rate);
    w.u8(song.mark);
    write_fade(w, &song.echo_volume);
    write_fade(w, &song.echo_feedback);
    for fade in &song.echo_filter {
        write_fade(w, fade);
    }
}

fn read_song(r: &mut Reader<'_>) -> Option<Song> {
    let mut tracks = [Track::default(); SONG_TRACKS];
    for track in &mut tracks {
        *track = read_track(r)?;
    }
    let tempo = read_fade(r)?;
    let clock = r.u8()?;
    let volume = r.u8()?;
    let noise_rate = r.u8()?;
    let mark = r.u8()?;
    let echo_volume = read_fade(r)?;
    let echo_feedback = read_fade(r)?;
    let mut echo_filter = [Fade::default(); 8];
    for fade in &mut echo_filter {
        *fade = read_fade(r)?;
    }
    Some(Song {
        tracks,
        tempo,
        clock,
        volume,
        noise_rate,
        mark,
        echo_volume,
        echo_feedback,
        echo_filter,
    })
}

fn write_effect_slot(w: &mut Writer, slot: &EffectSlot) {
    for track in &slot.tracks {
        write_track(w, track);
    }
    write_layer(w, slot.layer);
    w.bool(slot.active);
    w.bool(slot.endless);
    w.u8(slot.noise_rate);
}

fn read_effect_slot(r: &mut Reader<'_>) -> Option<EffectSlot> {
    let first = read_track(r)?;
    let second = read_track(r)?;
    Some(EffectSlot {
        tracks: [first, second],
        layer: read_layer(r)?,
        active: r.bool()?,
        endless: r.bool()?,
        noise_rate: r.u8()?,
    })
}

fn write_mix(w: &mut Writer, mix: &Mix) {
    for fade in &mix.volumes {
        write_fade(w, fade);
    }
    write_fade(w, &mix.tempo_ratio);
    write_fade(w, &mix.pitch_ratio);
    w.u8(mix.effect_pitch);
    w.u8(mix.effect_set);
    w.u8(mix.wanted_set);
    w.u8(mix.muted);
    w.u8(mix.echo_length);
    w.bool(mix.mono);
    w.bool(mix.loud);
    w.bool(mix.paused);
    w.bool(mix.fast);
    w.bool(mix.short_steps);
}

fn read_mix(r: &mut Reader<'_>) -> Option<Mix> {
    let mut volumes = [Fade::default(); 3];
    for fade in &mut volumes {
        *fade = read_fade(r)?;
    }
    Some(Mix {
        volumes,
        tempo_ratio: read_fade(r)?,
        pitch_ratio: read_fade(r)?,
        effect_pitch: r.u8()?,
        effect_set: r.u8()?,
        wanted_set: r.u8()?,
        muted: r.u8()?,
        echo_length: r.u8()?,
        mono: r.bool()?,
        loud: r.bool()?,
        paused: r.bool()?,
        fast: r.bool()?,
        short_steps: r.bool()?,
    })
}

/// Encodes every mutable field of the sound driver and synthesizer.
#[must_use]
pub(crate) fn encode_driver(driver: &SoundDriver) -> Vec<u8> {
    let mut w = Writer::new(512 * 1024);
    write_song(&mut w, &driver.song);
    write_mix(&mut w, &driver.mix);
    for slot in driver.effect_slots.iter() {
        write_effect_slot(&mut w, slot);
    }
    w.u8(driver.effect_noise_rate);
    w.u8(driver.song_now);
    w.u8(driver.song_loaded);
    w.u8(driver.song_level);
    w.u32(driver.pulse_wave.len() as u32);
    for value in driver.pulse_wave.iter() {
        w.i16(*value);
    }
    driver.synth.encode_state(&mut w);
    w.bool(driver.started);
    w.u16(driver.last_message);
    w.u32(driver.frames_left);
    w.u32(driver.work);
    w.u32(driver.below_a_frame);
    w.u32(driver.late);
    w.u8(driver.fade_divider);
    w.u8(driver.effect_clock);
    w.u8(driver.pulse_at);
    w.u8(driver.song_number);
    write_song(&mut w, &driver.saved_song);
    w.u8(driver.saved_number);
    w.u8(driver.other_sample);
    w.bool(driver.news);
    w.finish()
}

/// Decodes a sound driver snapshot; refuses malformed or truncated data.
#[must_use]
pub(crate) fn decode_driver(bytes: &[u8]) -> Option<SoundDriver> {
    let mut r = Reader::new(bytes);
    let song = read_song(&mut r)?;
    let mix = read_mix(&mut r)?;
    let mut effect_slots = Vec::with_capacity(EFFECT_SLOTS);
    for _ in 0..EFFECT_SLOTS {
        effect_slots.push(read_effect_slot(&mut r)?);
    }
    let effect_noise_rate = r.u8()?;
    let song_now = r.u8()?;
    let song_loaded = r.u8()?;
    let song_level = r.u8()?;
    let pulse_count = r.usize_u32()?;
    if pulse_count != PULSE_WAVE_LEN {
        return None;
    }
    let mut pulse_wave = Vec::with_capacity(pulse_count);
    for _ in 0..pulse_count {
        pulse_wave.push(r.i16()?);
    }
    let synth = super::synth::Synth::decode_state(&mut r)?;
    let started = r.bool()?;
    let last_message = r.u16()?;
    let frames_left = r.u32()?;
    let work = r.u32()?;
    let below_a_frame = r.u32()?;
    let late = r.u32()?;
    let fade_divider = r.u8()?;
    let effect_clock = r.u8()?;
    let pulse_at = r.u8()?;
    let song_number = r.u8()?;
    let saved_song = read_song(&mut r)?;
    let saved_number = r.u8()?;
    let other_sample = r.u8()?;
    let news = r.bool()?;
    if !r.at_end() {
        return None;
    }
    Some(SoundDriver {
        song,
        mix,
        effect_slots: effect_slots.into_boxed_slice(),
        effect_noise_rate,
        song_now,
        song_loaded,
        song_level,
        pulse_wave: pulse_wave.into_boxed_slice(),
        synth,
        started,
        last_message,
        frames_left,
        work,
        below_a_frame,
        late,
        fade_divider,
        effect_clock,
        pulse_at,
        song_number,
        saved_song,
        saved_number,
        other_sample,
        news,
    })
}
