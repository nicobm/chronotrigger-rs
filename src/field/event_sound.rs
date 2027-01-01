//! `event_sound.c`: event commands for music and sound effects.

use crate::field::{event_byte, event_stop, EventNext, FieldState};
use crate::sound::{
    SOUND_EFFECT, SOUND_EFFECT_LOWER_VOLUME, SOUND_EFFECT_VOLUME, SOUND_FULL, SOUND_MIDDLE,
    SOUND_SONG, SOUND_SONG_VOLUME,
};
use crate::system::game::Game;

/// What the event sound commands ask of the sound module.
pub trait FieldSoundHost {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
    fn sound_fade_left(&self) -> u8;
    fn sound_song_voices(&self) -> u8;
}

/// `EventPlayEffect`: plays a sound effect in the middle between left and right.
pub fn event_play_effect(state: &FieldState, host: &mut dyn FieldSoundHost, at: u16) -> EventNext {
    let effect = event_byte(state, at.wrapping_add(1));
    host.sound_request(SOUND_EFFECT, effect, SOUND_MIDDLE, 0);
    event_stop(at.wrapping_add(2))
}

/// `EventPlayMusic`: starts a piece of music.
pub fn event_play_music(
    state: &FieldState,
    game: &mut Game,
    host: &mut dyn FieldSoundHost,
    at: u16,
) -> EventNext {
    game.song = event_byte(state, at.wrapping_add(1));
    host.sound_request(SOUND_SONG, game.song, SOUND_FULL, 0);
    event_stop(at.wrapping_add(2))
}

/// `EventMusicVolume`: changes the music volume over the time of the first byte.
pub fn event_music_volume(state: &FieldState, host: &mut dyn FieldSoundHost, at: u16) -> EventNext {
    host.sound_request(
        SOUND_SONG_VOLUME,
        event_byte(state, at.wrapping_add(1)),
        event_byte(state, at.wrapping_add(2)),
        0xFF,
    );
    host.sound_request(SOUND_EFFECT_VOLUME, 0, SOUND_FULL, 0);
    host.sound_request(SOUND_EFFECT_LOWER_VOLUME, 0, SOUND_FULL, 0);
    event_stop(at.wrapping_add(3))
}

/// `EventSoundCommand`: any SoundCommand, with its first two values.
pub fn event_sound_command(state: &FieldState, host: &mut dyn FieldSoundHost, at: u16) -> EventNext {
    host.sound_request(
        event_byte(state, at.wrapping_add(1)),
        event_byte(state, at.wrapping_add(2)),
        event_byte(state, at.wrapping_add(3)),
        0,
    );
    event_stop(at.wrapping_add(4))
}

/// `EventWaitMusicFade`: waits until the music's volume change is over.
pub fn event_wait_music_fade(host: &dyn FieldSoundHost, at: u16) -> EventNext {
    event_stop(if host.sound_fade_left() == 0 {
        at.wrapping_add(1)
    } else {
        at
    })
}

/// `EventWaitMusic`: waits until the song's first four tracks are silent.
pub fn event_wait_music(host: &dyn FieldSoundHost, at: u16) -> EventNext {
    const FIRST_FOUR: u8 = 0x0F;
    event_stop(if host.sound_song_voices() & FIRST_FOUR == 0 {
        at.wrapping_add(1)
    } else {
        at
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::Game;

    struct Host {
        requests: Vec<(u8, u8, u8, u8)>,
        fade: u8,
        voices: u8,
    }
    impl FieldSoundHost for Host {
        fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
        fn sound_fade_left(&self) -> u8 {
            self.fade
        }
        fn sound_song_voices(&self) -> u8 {
            self.voices
        }
    }

    #[test]
    fn sound_commands_request_and_wait() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut host = Host {
            requests: Vec::new(),
            fade: 1,
            voices: 1,
        };
        state.script_data[1] = 0x12;
        state.script_data[2] = 0x34;
        state.script_data[3] = 0x56;
        let next = event_play_effect(&state, &mut host, 0);
        assert_eq!(next.at, 2);
        assert!(!next.more);
        event_play_music(&state, &mut game, &mut host, 0);
        assert_eq!(game.song, 0x12);
        event_music_volume(&state, &mut host, 0);
        event_sound_command(&state, &mut host, 0);
        assert_eq!(host.requests[0], (SOUND_EFFECT, 0x12, SOUND_MIDDLE, 0));
        assert_eq!(host.requests[1], (SOUND_SONG, 0x12, SOUND_FULL, 0));
        assert_eq!(event_wait_music_fade(&host, 10).at, 10);
        assert_eq!(event_wait_music(&host, 10).at, 10);
        host.fade = 0;
        host.voices = 0;
        assert_eq!(event_wait_music_fade(&host, 10).at, 11);
        assert_eq!(event_wait_music(&host, 10).at, 11);
    }
}
