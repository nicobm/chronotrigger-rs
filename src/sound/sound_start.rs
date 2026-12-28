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
