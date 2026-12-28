//! Reading a track's events: notes, rests, ties and commands, and whether a
//! note is held into the next (`driver/tracks.c`).

use crate::data::sound_tables::{SONG_TRACKS, SoundEvent, SoundEventKind};

use super::main::{
    CLOCKS_OF_FRAME, CLOCKS_OF_NEWS, CLOCKS_OF_PITCH, CLOCKS_OF_VOLUME, CLOCKS_OF_VOICE,
};
use super::main::SoundDriver;
use super::pitch::work_out_pitch;
use super::sound_fades::fade_start;
use super::track_jumps::{end_loop, jump_on_pass, start_loop};
use super::track_levels::{fade_track_pan, fade_track_volume, set_expression};
use super::track_lfo::{
    restart_tremolo, restart_vibrato, set_pan_loop, set_tremolo, set_vibrato, stop_pan_loop,
    stop_tremolo, stop_vibrato,
};
use super::track_notes::set_slide;
use super::track_switches::{end_slur_and_roll, pitch_mod_on, slur_on};
use super::{Layer, Track, TrackPlace};
use crate::sound::SOUND_NO_SONG;

// What the original took over an event (`count_work`): any, what comes with a
// note, and each command before it.
pub const CLOCKS_OF_EVENT: u32 = 95;
pub const CLOCKS_OF_NOTE: u32 = 520;
pub const CLOCKS_OF_LOOK_AHEAD: u32 = 105;
pub const CLOCKS_OF_COMMAND: u32 = 140;
pub const CLOCKS_OF_DRUM: u32 = 115;
pub const CLOCKS_OF_VIBRATO_START: u32 = 175;
pub const CLOCKS_OF_TREMOLO_START: u32 = 100;
pub const CLOCKS_OF_SLIDE_START: u32 = 400;

/// True when the note under way in a slur goes on into this one, which is then
/// not struck. The slur's first note is struck; in a roll all are.
fn slurred_on(track: &mut Track) -> bool {
    let under_way = track.slurred;
    if track.roll || !track.slur {
        return false;
    }
    track.slurred = true;
    under_way
}

/// Whether the note in hand is held into the next event: a tie holds it, a
/// note does in a slur or a roll, and a rest or the track's end puts an end to
/// both.
fn hold_note(track: &mut Track, next: SoundEventKind) {
    if next == SoundEventKind::Tie {
        track.hold = true;
    } else if next == SoundEventKind::Note {
        track.hold = track.slur || track.roll;
    } else {
        end_slur_and_roll(track);
        track.hold = false;
    }
}

/// How far the vibrato moves the note's pitch at its full depth.
fn set_vibrato_range(track: &mut Track) {
    let pitch = (track.pitch >> 8) as u16;
    let part = super::super::tables()
        .and_then(|t| t.vibrato_ranges.get(track.vibrato_reach as usize))
        .copied()
        .unwrap_or(0);
    track.vibrato_range = if part == 0 {
        pitch
    } else {
        (((pitch as u32) * part as u32) >> 8) as u16
    };
}

impl SoundDriver {
    /// Turns a track's voice into one of the song's twelve drums, so that one
    /// track can play them all: its instrument, the note it is played at, and
    /// for most the place where it stands. Gives back the note.
    fn set_drum(&self, track: &mut Track, number: u8) -> u8 {
        let drum = super::super::tables()
            .and_then(|t| t.song(self.song_loaded as usize))
            .and_then(|song| song.drums.get(number as usize))
            .copied()
            .unwrap_or_default();
        if drum.placed != 0 {
            track.pan.level = ((drum.pan as i32) * 256) | (track.pan.level & 0xFF);
        }
        self.set_instrument(track, drum.instrument);
        drum.note
    }

    /// A new note: its pitch, its vibrato and tremolo from the start, and the
    /// voice struck, unless a slur carries it.
    fn start_note(&mut self, track: &mut Track, semitone: u8) {
        const NOTE_OF_OCTAVE_0: i32 = -10;
        let note = if track.percussion {
            self.set_drum(track, semitone) as i32
        } else {
            track.octave as i32 + semitone as i32
        };

        let mut clocks = CLOCKS_OF_NOTE;
        if track.percussion {
            clocks += CLOCKS_OF_DRUM;
        }
        if track.vibrato.depth != 0 {
            clocks += CLOCKS_OF_VIBRATO_START;
        }
        if track.tremolo.depth != 0 {
            clocks += CLOCKS_OF_TREMOLO_START;
        }
        self.count_work(track, clocks);
        // Beyond the highest notes the count starts again from the lowest.
        track.note = (note + track.transpose as i32 + NOTE_OF_OCTAVE_0) as u8;
        track.pitch = (work_out_pitch(track) as u32) << 8;
        if track.vibrato.depth != 0 {
            restart_vibrato(track);
            set_vibrato_range(track);
        }
        if track.tremolo.depth != 0 {
            restart_tremolo(track);
        }
        track.vibrato_pitch = 0;
        track.tremolo.level = 0;
        track.slide_step = 0;

        track.sounds = true;
        if !slurred_on(track) {
            track.key_on = true;
        }
        track.volume_changed = true;
        track.pitch_changed = true;
        self.write_instrument(track);
    }

    /// Starts the slide the track has asked for, from the pitch now to that of
    /// the note some semitones off.
    fn start_slide(&mut self, track: &mut Track) {
        if track.slide_way == 0 {
            return;
        }
        self.count_work(track, CLOCKS_OF_SLIDE_START);
        track.note = (track.note as i32 + track.slide_way as i32) as u8;
        let way = work_out_pitch(track) as i32 - (track.pitch >> 8) as i32;
        let ticks = track.slide_ticks.max(1) as i32;
        track.slide_step = way * 256 / ticks;
        track.slide_way = 0;
        track.pitch &= !0xFF_u32;
    }

    /// Carries out an event that is not a note, tie or rest. False when it was
    /// the end of the track.
    fn run_track_command(
        &mut self,
        place: TrackPlace,
        track: &mut Track,
        event: &SoundEvent,
    ) -> bool {
        if event.kind > SoundEventKind::Expression as u8 {
            return true;
        }
        match event.kind() {
            SoundEventKind::Note
            | SoundEventKind::Tie
            | SoundEventKind::Rest
            | SoundEventKind::SlurOff
            | SoundEventKind::RollOff => {}
            SoundEventKind::End => {
                self.stop_track(place, track);
                return false;
            }
            SoundEventKind::Volume | SoundEventKind::VolumeFade => {
                fade_track_volume(track, event.ticks, event.value);
            }
            SoundEventKind::Expression => set_expression(track, event.value),
            SoundEventKind::Pan | SoundEventKind::PanFade => {
                fade_track_pan(track, event.ticks, event.value);
            }
            SoundEventKind::PanLoop => {
                set_pan_loop(track, event.ticks, event.value as i8);
            }
            SoundEventKind::PanLoopOff => stop_pan_loop(track),
            SoundEventKind::Slide => set_slide(track, event.ticks, event.value as i8),
            SoundEventKind::Vibrato => set_vibrato(track, event),
            SoundEventKind::VibratoOff => stop_vibrato(track),
            SoundEventKind::Tremolo => set_tremolo(track, event),
            SoundEventKind::TremoloOff => stop_tremolo(track),
            SoundEventKind::NoiseRate => {
                self.set_noise_frequency(track, event.value, false);
            }
            SoundEventKind::NoiseRateStep => {
                self.set_noise_frequency(track, event.value, true);
            }
            SoundEventKind::Noise => track.noise = event.value != 0,
            SoundEventKind::PitchMod => {
                if event.value != 0 {
                    pitch_mod_on(track);
                } else {
                    track.pitch_mod = false;
                }
            }
            SoundEventKind::Echo => track.echo = event.value != 0,
            SoundEventKind::Percussion => track.percussion = event.value != 0,
            SoundEventKind::Octave => track.octave = event.value,
            SoundEventKind::OctaveStep => {
                track.octave = track.octave.wrapping_add(event.value);
            }
            SoundEventKind::Transpose => track.transpose = event.value as i8,
            SoundEventKind::TransposeStep => {
                track.transpose = track.transpose.wrapping_add(event.value as i8);
            }
            SoundEventKind::Detune => track.detune = event.value as i8,
            SoundEventKind::Length => track.wait = event.ticks,
            SoundEventKind::Instrument => self.set_instrument(track, event.value),
            SoundEventKind::Attack => {
                track.envelope.attack = event.value;
                self.write_envelope(track);
            }
            SoundEventKind::Decay => {
                track.envelope.decay = event.value;
                self.write_envelope(track);
            }
            SoundEventKind::SustainLevel => {
                track.envelope.sustain_level = event.value;
                self.write_envelope(track);
            }
            SoundEventKind::SustainRate => {
                track.envelope.sustain_rate = event.value;
                self.write_envelope(track);
            }
            SoundEventKind::EnvelopeReset => self.reset_envelope(track),
            SoundEventKind::SlurOn => slur_on(track),
            SoundEventKind::RollOn => track.roll = true,
            SoundEventKind::LoopStart => start_loop(track, event.value),
            SoundEventKind::LoopEnd => end_loop(track),
            SoundEventKind::Jump | SoundEventKind::EffectTrack => {
                track.next = event.target;
            }
            SoundEventKind::JumpOnPass => jump_on_pass(track, event),
            SoundEventKind::JumpAtLevel => self.jump_at_level(track, event),
            SoundEventKind::Tempo | SoundEventKind::TempoFade => {
                fade_start(&mut self.song.tempo, event.value as i32, event.ticks);
            }
            SoundEventKind::EchoVolume | SoundEventKind::EchoVolumeFade => {
                fade_start(
                    &mut self.song.echo_volume,
                    event.value as i8 as i32,
                    event.ticks,
                );
            }
            SoundEventKind::EchoFeedback => {
                self.fade_echo_feedback(event.ticks, event.value as i8);
            }
            SoundEventKind::EchoFilter => {
                self.fade_echo_filter(event.ticks, event.value);
            }
            SoundEventKind::SongVolume => {
                self.set_song_volume(event.value);
                if track.layer == Layer::Song {
                    track.volume_changed = true;
                }
            }
            SoundEventKind::Mark => self.song.mark = event.value,
        }
        true
    }

    /// Reads a track on when its last event has run out: carries out every
    /// command up to the next note, tie or rest and starts that.
    ///
    /// A note's own length counts unless a command has just set one.
    pub(crate) fn step_track(&mut self, place: TrackPlace, track: &mut Track) {
        loop {
            let Some(event) = super::super::tables()
                .and_then(|t| t.event(track.next as usize))
                .copied()
            else {
                self.stop_track(place, track);
                return;
            };
            track.next = track.next.wrapping_add(1);
            if event.kind <= SoundEventKind::Rest as u8 {
                if track.wait == 0 {
                    track.wait = event.ticks;
                }
                self.count_work(track, CLOCKS_OF_EVENT);
                if event.kind == SoundEventKind::Rest as u8 {
                    return;
                }
                self.count_work(track, CLOCKS_OF_LOOK_AHEAD);
                if event.kind == SoundEventKind::Note as u8 {
                    self.start_note(track, event.value);
                }
                let next = self.find_next_note(track);
                hold_note(track, next);
                self.start_slide(track);
                return;
            }
            self.count_work(track, CLOCKS_OF_COMMAND);
            if !self.run_track_command(place, track, &event) {
                return;
            }
        }
    }

    /// Takes a track out of play. With the song's last one no song is playing
    /// any more, and the same one can be started again.
    fn stop_track(&mut self, place: TrackPlace, track: &mut Track) {
        track.plays = false;
        track.noise = false;
        track.pitch_mod = false;
        track.echo = false;
        if track.layer != Layer::Song {
            return;
        }
        let mut any = false;
        match place {
            TrackPlace::Song(current) => {
                let stopped_plays = track.plays;
                for (v, other) in self.song.tracks.iter().enumerate().take(SONG_TRACKS) {
                    let plays = if v == current { stopped_plays } else { other.plays };
                    any = any || plays;
                }
            }
            TrackPlace::Effect(..) => {
                for other in self.song.tracks.iter().take(SONG_TRACKS) {
                    any = any || other.plays;
                }
            }
        }
        if !any {
            self.song_now = SOUND_NO_SONG;
        }
    }

    pub fn count_work(&mut self, track: &Track, clocks: u32) {
        if track.layer == Layer::Song {
            self.work = self.work.wrapping_add(clocks);
        }
    }

    /// When in a step the original came to the track's voice.
    pub fn frames_into_step(&self, track: &Track) -> u32 {
        const ONE_VOICE: u32 =
            CLOCKS_OF_VOICE + CLOCKS_OF_NEWS + CLOCKS_OF_VOLUME + CLOCKS_OF_PITCH;
        if track.layer == Layer::Song {
            return self.work / CLOCKS_OF_FRAME;
        }
        if track
            .voice
            .wrapping_sub(crate::sound::SYNTH_SONG_VOICES as u16)
            .is_multiple_of(crate::sound::SYNTH_EFFECT_VOICES as u16)
        {
            ONE_VOICE / CLOCKS_OF_FRAME
        } else {
            0
        }
    }
}
