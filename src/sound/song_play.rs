//! Asking for a song, and for the same one anew (`song_play.c`).

use super::message::{
    SoundMessage, SoundMessageKind, asked_song, forget_asked_song, set_asked_song, sound_send,
};
use super::sound_request::{sound_request, sound_send_direct};
use super::{SOUND_FULL, SOUND_NO_SONG, SOUND_PAUSE, SOUND_STOP_ALL, SOUND_VOLUME};

/// `SoundForgetSong`: no song is asked for, as at power on.
pub fn sound_forget_song() {
    forget_asked_song();
}

/// `SoundPlaySong`: asks for a song. The sound program lets it go on if it is
/// playing already. One past the last does nothing.
///
/// The record has room for songs that always keep the one before them, and
/// names none.
pub fn sound_play_song(song: u8, second_part: bool, keep_before: bool) {
    let Some(count) = super::tables().map(|t| t.songs.len()) else {
        return;
    };
    if song as usize >= count {
        return;
    }
    set_asked_song(song, second_part);
    let mut message = SoundMessage::new(SoundMessageKind::Song);
    message.sound = song;
    message.second_part = second_part;
    message.keep_before = keep_before;
    sound_send(message);
}

/// `SoundPlayAnew`: the song last asked for begins anew, with nothing else
/// heard and no pause.
pub fn sound_play_anew() {
    let (song, second_part) = asked_song();
    sound_send_direct(SOUND_PAUSE, 0, 0, 0);
    sound_request(SOUND_STOP_ALL, 0, 0, 0);
    sound_request(SOUND_VOLUME, 0, SOUND_FULL, 0);
    if song != SOUND_NO_SONG {
        sound_play_song(song, second_part, false);
    }
}
