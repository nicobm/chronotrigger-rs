//! Starting a song, and keeping one aside to go back to (`driver/songs.c`).

use crate::data::sound_tables::{NO_TRACK, SONG_TRACKS};

use super::main::SoundDriver;
use super::sound_fades::{fade_set, fade_start};
use super::track_lfo::stop_pan_loop;
use super::{Layer, LOOP_SLOTS, Loop, Track};
use crate::sound::{SOUND_FULL, SOUND_NO_SONG};

/// Makes a track ready for new events: no loops, slides, vibrato, tremolo or
/// wandering, no detune or transposition. The next tick reads its first event.
///
/// An end of a loop without a start is passed over: there is a loop on its last
/// pass in every place for one. Volume, side, octave and instrument stay what
/// they were.
pub fn reset_track(track: &mut Track, first_event: u32) {
    const RANGE_BEFORE_A_NOTE: u16 = 0x1000;
    track.next = first_event;
    track.wait = 1;
    track.loop_index = (LOOP_SLOTS - 1) as u8;
    for slot in track.loops.iter_mut() {
        *slot = Loop {
            start: first_event,
            passes_left: 1,
            pass: 1,
        };
    }
    track.slide_way = 0;
    track.slide_step = 0;
    track.vibrato.depth = 0;
    track.tremolo.depth = 0;
    stop_pan_loop(track);
    track.detune = 0;
    track.transpose = 0;
    track.vibrato_range = RANGE_BEFORE_A_NOTE;
}

impl SoundDriver {
    pub fn forget_songs(&mut self) {
        self.song_now = SOUND_NO_SONG;
        self.song_number = SOUND_NO_SONG;
        self.saved_number = SOUND_NO_SONG;
    }

    /// The song's voices are let go. The one kept aside stays kept, and so does
    /// what can be kept.
    pub fn stop_song(&mut self) {
        for track in self.song.tracks.iter_mut().take(SONG_TRACKS) {
            track.plays = false;
            track.key_off = true;
            track.key_on = false;
            track.echo = false;
            track.noise = false;
            track.pitch_mod = false;
        }
        self.song_now = SOUND_NO_SONG;
    }

    /// Keeps the song now playing aside, so that the one about to start, a
    /// battle's, can give way to it again. Any song kept before is lost.
    fn save_song(&mut self) {
        self.saved_number = self.song_number;
        self.saved_song = self.song;
    }

    /// Brings back the song that was kept, and fades it in from a sixteenth of
    /// the full volume.
    fn restore_song(&mut self) {
        const FADE_FROM: i32 = 0x10;
        const FADE_STEPS: u8 = 16;
        self.saved_number = SOUND_NO_SONG;
        self.song = self.saved_song;
        let volume = &mut self.mix.volumes[Layer::Song as usize];
        fade_set(volume, FADE_FROM);
        fade_start(volume, SOUND_FULL as i32, FADE_STEPS);
    }

    fn song_plays(&self) -> bool {
        self.song
            .tracks
            .iter()
            .take(SONG_TRACKS)
            .any(|track| track.plays)
    }

    /// A song goes on where it was kept. It was kept in the middle of a tick,
    /// so every wait is one longer. The notes that sounded are struck again;
    /// their volumes come up with the first step of the fade.
    fn resume_song(&mut self) {
        for v in 0..SONG_TRACKS {
            let mut track = self.song.tracks[v];
            track.wait = track.wait.wrapping_add(1);
            self.write_instrument(&track);
            self.synth.synth_volume(track.voice as usize, 0.0, 0.0);
            self.write_voice_pitch(&track);
            track.key_on = track.sounds;
            track.key_off = false;
            track.volume_changed = track.plays;
            self.song.tracks[v] = track;
        }
    }

    /// A song from its beginning. What it does not set itself is as the song
    /// before left it: the volumes and sides of its tracks, the echo, and the
    /// fades of these.
    fn begin_song(&mut self, number: u8, second_part: bool) {
        const START_TEMPO: i32 = 1;
        const CLOCK_ABOUT_TO_TICK: u8 = 0xFF;
        const BELOW_WHOLE: i32 = 0xFF;
        let first_events = super::super::tables()
            .and_then(|t| t.song(number as usize))
            .map(|song| song.tracks[if second_part { 1 } else { 0 }])
            .unwrap_or([NO_TRACK; SONG_TRACKS]);

        self.song.tempo.level = (START_TEMPO * 256) | (self.song.tempo.level & BELOW_WHOLE);
        self.song.clock = CLOCK_ABOUT_TO_TICK;
        self.song.mark = 0;
        for v in 0..SONG_TRACKS {
            let mut track = self.song.tracks[v];
            let first_event = first_events[v];
            track.plays = first_event != NO_TRACK;
            track.sounds = false;
            track.hold = false;
            track.slur = false;
            track.roll = false;
            track.percussion = false;
            track.noise = false;
            track.pitch_mod = false;
            track.echo = false;
            track.volume_changed = false;
            if track.plays {
                reset_track(&mut track, first_event);
                track.expression = SOUND_FULL;
            }
            self.song.tracks[v] = track;
        }
    }

    /// Silences everything and starts a song, or goes on with the one kept
    /// aside when that is the one asked for.
    ///
    /// Effects and fast forward are over, and the set of effects is the one the
    /// game wanted last. A kept song that had no track left starts anew. The
    /// volume the game has set stays, and so does a pause.
    fn start_song(&mut self, number: u8, second_part: bool) {
        let data = super::super::tables()
            .and_then(|t| t.song(number as usize))
            .copied()
            .unwrap_or_default();

        for v in 0..SONG_TRACKS {
            let voice = self.song.tracks[v].voice;
            self.synth.synth_key_off(voice as usize);
            let track = &mut self.song.tracks[v];
            track.key_on = false;
            track.key_off = false;
            track.pitch_changed = false;
        }
        self.end_effects();
        self.mix.effect_set = self.mix.wanted_set;
        self.mix.fast = false;
        self.song_level = 0;
        self.song_number = number;
        self.song_loaded = number;
        self.set_other_sample(0);
        self.song.volume = data.volume;
        self.set_echo_delay(data.echo_length);

        let mut resumed = false;
        if self.saved_number == number {
            self.restore_song();
            resumed = self.song_plays();
        }
        if resumed {
            self.resume_song();
        } else {
            self.begin_song(number, second_part);
        }
    }

    /// Starts a song from its first or its second set of tracks, and before
    /// that keeps the one now playing aside if asked to. When it is playing
    /// already it goes on where it is, and nothing else happens.
    pub fn play_song(&mut self, number: u8, second_part: bool, keep_before: bool) {
        if number == self.song_now {
            return;
        }
        self.song_now = number;
        if keep_before {
            self.save_song();
        }
        self.start_song(number, second_part);
    }
}
