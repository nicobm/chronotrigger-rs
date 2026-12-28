//! What a song sets for itself as a whole and fades in music ticks: its tempo
//! and the echo (`driver/song_fades.c`).

use crate::data::sound_tables::{ECHO_TAPS, SONG_TRACKS};

use super::main::SoundDriver;
use super::sound_fades::{fade_start, fade_start_from_whole, fade_tick};

impl SoundDriver {
    /// One music tick of the song's fades: tempo, echo volume, echo feedback,
    /// echo filter.
    pub fn step_song_fades(&mut self) {
        fade_tick(&mut self.song.tempo);
        fade_tick(&mut self.song.echo_volume);
        fade_tick(&mut self.song.echo_feedback);
        for filter in self.song.echo_filter.iter_mut().take(ECHO_TAPS) {
            fade_tick(filter);
        }
    }

    /// Sets the volume of the whole song, in place of the one it was started
    /// with.
    pub fn set_song_volume(&mut self, volume: u8) {
        self.song.volume = volume;
        for track in self.song.tracks.iter_mut().take(SONG_TRACKS) {
            track.volume_changed = true;
        }
    }

    /// Sets how much of the echo comes back into it, over some ticks or at once
    /// for 0.
    ///
    /// Set at once, it keeps what it had below a whole, which a later fade
    /// goes on from.
    pub fn fade_echo_feedback(&mut self, ticks: u8, value: i8) {
        const BELOW_WHOLE: i32 = 0xFF;
        let below = self.song.echo_feedback.level & BELOW_WHOLE;
        fade_start(&mut self.song.echo_feedback, value as i32, ticks);
        if ticks == 0 {
            self.song.echo_feedback.level += below;
        }
    }

    /// Chooses one of the four echo filters, over some ticks from the one
    /// before, or at once for 0.
    pub fn fade_echo_filter(&mut self, ticks: u8, filter: u8) {
        let taps = super::super::tables()
            .and_then(|t| t.echo_filters.get(filter as usize))
            .copied()
            .unwrap_or([0i8; ECHO_TAPS]);
        for tap in 0..ECHO_TAPS {
            fade_start_from_whole(
                &mut self.song.echo_filter[tap],
                taps[tap] as i32,
                ticks,
            );
        }
    }
}
