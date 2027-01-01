//! The sound at power on (`sound_start.c`).

use super::message::{
    SoundMessage, SoundMessageKind, forget_asked_song, sound_send,
};

/// `SoundStart`: starts the sound anew: silent, no song playing or kept, and
/// the effects of the places.
pub fn sound_start() {
    forget_asked_song();
    sound_send(SoundMessage::new(SoundMessageKind::Start));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::message::{asked_song, set_asked_song, sound_bus};
    use crate::sound::test_support::serial;
    use crate::sound::SOUND_NO_SONG;

    #[test]
    fn sound_start_forgets_the_asked_song_and_sends_start() {
        let _guard = serial();
        set_asked_song(3, true);
        assert_eq!(asked_song(), (3, true));
        sound_start();
        // `SoundForgetSong` clears only the song number; the second-part
        // flag is replaced when another song is asked for.
        assert_eq!(asked_song(), (SOUND_NO_SONG, true));
        let message = sound_bus().receive().expect("Start message");
        assert_eq!(message.kind, SoundMessageKind::Start);
        assert_eq!(message.number, 1);
        assert!(sound_bus().receive().is_none());
    }
}
