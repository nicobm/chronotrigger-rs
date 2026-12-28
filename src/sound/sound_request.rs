//! The game's requests for sound, and what it is told of the song that plays
//! (`sound_request.c`).

use super::message::{
    ALL_LAYERS, LAYER_EFFECTS, LAYER_LOWER_EFFECTS, LAYER_SONG, SoundMessage, SoundMessageKind,
    sound_outlook_now, sound_send,
};
use super::song_play::{sound_forget_song, sound_play_song};
use super::{
    HALF, SHORT_SONGS_END, SOUND_ECHO_LENGTH, SOUND_EFFECT, SOUND_EFFECT_LOWER,
    SOUND_EFFECT_LOWER_VOLUME, SOUND_EFFECT_PITCH, SOUND_EFFECT_SET, SOUND_EFFECT_VOLUME,
    SOUND_FAST, SOUND_LOUD, SOUND_MONO, SOUND_MUTE, SOUND_MUTE_ONLY, SOUND_OTHER_SAMPLE,
    SOUND_PAUSE, SOUND_PITCH, SOUND_SONG, SOUND_SONG_KEEP, SOUND_SONG_LEVEL,
    SOUND_SONG_SECOND_PART, SOUND_SONG_SECOND_PART_KEEP, SOUND_SONG_SHORT, SOUND_SONG_VOLUME,
    SOUND_STOP_ALL, SOUND_STOP_EFFECTS, SOUND_STOP_SONG, SOUND_TEMPO, SOUND_TEMPO_AND_PITCH,
    SOUND_UNMUTE, SOUND_VOLUME, SoundEffectSet,
};

/// Takes the other set of effects, if it is not there already, while the
/// music plays on.
fn sound_change_effects(set: SoundEffectSet) {
    if set.as_u8() != sound_outlook_now().set {
        let mut message = SoundMessage::new(SoundMessageKind::EffectSet);
        message.sound = set.as_u8();
        message.on = true;
        sound_send(message);
    }
}

/// The set of effects that comes with the next song that starts
/// (`song_change_mark`). `SOUND_EFFECT_SET` changes it at once.
pub fn sound_want_effect_set(set: SoundEffectSet) {
    if set.as_u8() != sound_outlook_now().wanted_set {
        let mut message = SoundMessage::new(SoundMessageKind::EffectSet);
        message.sound = set.as_u8();
        message.on = false;
        sound_send(message);
    }
}

/// The message that a command stands for which needs nothing but its values.
/// Numbers without a meaning have none.
fn message_of(command: u8, value_1: u8, value_2: u8) -> Option<SoundMessage> {
    let mut message = SoundMessage {
        value: value_1,
        on: value_1 != 0,
        ..SoundMessage::default()
    };
    match command {
        SOUND_EFFECT | SOUND_EFFECT_LOWER => {
            message.kind = SoundMessageKind::Effect;
            message.layers = if command == SOUND_EFFECT {
                LAYER_EFFECTS
            } else {
                LAYER_LOWER_EFFECTS
            };
            message.sound = value_1;
            message.value = value_2;
        }
        SOUND_VOLUME
        | SOUND_SONG_VOLUME
        | SOUND_EFFECT_VOLUME
        | SOUND_EFFECT_LOWER_VOLUME => {
            message.kind = SoundMessageKind::Volume;
            message.layers = if command == SOUND_VOLUME {
                ALL_LAYERS
            } else if command == SOUND_SONG_VOLUME {
                LAYER_SONG
            } else if command == SOUND_EFFECT_VOLUME {
                LAYER_EFFECTS
            } else {
                LAYER_LOWER_EFFECTS
            };
            message.ticks = value_1;
            message.value = value_2;
        }
        SOUND_TEMPO_AND_PITCH | SOUND_TEMPO | SOUND_PITCH => {
            message.kind = SoundMessageKind::Ratio;
            message.tempo = command != SOUND_PITCH;
            message.pitch = command != SOUND_TEMPO;
            message.ticks = value_1;
            message.value = value_2;
        }
        SOUND_SONG_LEVEL => {
            message.kind = SoundMessageKind::Level;
            message.value = value_1 & HALF;
        }
        SOUND_EFFECT_PITCH => {
            message.kind = SoundMessageKind::EffectPitch;
        }
        SOUND_LOUD => {
            message.kind = SoundMessageKind::Loud;
        }
        SOUND_STOP_ALL => {
            message.kind = SoundMessageKind::Stop;
            message.layers = ALL_LAYERS;
        }
        SOUND_STOP_SONG => {
            message.kind = SoundMessageKind::Stop;
            message.layers = LAYER_SONG;
        }
        SOUND_STOP_EFFECTS => {
            message.kind = SoundMessageKind::Stop;
            message.layers = if value_1 & 1 != 0 {
                LAYER_LOWER_EFFECTS
            } else {
                LAYER_EFFECTS
            };
        }
        SOUND_MONO => message.kind = SoundMessageKind::Mono,
        SOUND_MUTE_ONLY => message.kind = SoundMessageKind::MuteOnly,
        SOUND_PAUSE => message.kind = SoundMessageKind::Pause,
        SOUND_FAST => message.kind = SoundMessageKind::Fast,
        SOUND_UNMUTE => message.kind = SoundMessageKind::Unmute,
        SOUND_MUTE => message.kind = SoundMessageKind::Mute,
        SOUND_ECHO_LENGTH => {
            message.kind = SoundMessageKind::EchoLength;
            message.value = value_1 & HALF;
        }
        _ => return None,
    }
    Some(message)
}

/// `SoundSendDirect`: sends a command that needs nothing of the game's own
/// records: an effect, a fade, a setting. It takes no song, no set of effects
/// and no sample: those do nothing here.
pub fn sound_send_direct(command: u8, value_1: u8, value_2: u8, value_3: u8) {
    let _ = value_3; // part of every request, without a meaning
    let Some(message) = message_of(command, value_1, value_2) else {
        return;
    };
    if message.kind == SoundMessageKind::Stop && message.layers & LAYER_SONG != 0 {
        sound_forget_song();
    }
    sound_send(message);
}

/// `SoundDoorRequest` / `SoundRequest`: carries out a request for sound.
///
/// The commands from `SOUND_SONG_SHORT` on stand for whole requests of a
/// table, for the first sixteen songs.
pub fn sound_request(command: u8, value_1: u8, value_2: u8, value_3: u8) {
    let mut command = command;
    let mut value_1 = value_1;
    let mut value_2 = value_2;
    let mut value_3 = value_3;
    while (SOUND_SONG_SHORT..SHORT_SONGS_END).contains(&command) {
        let index = (command - SOUND_SONG_SHORT) as usize;
        let Some(request) = super::tables()
            .and_then(|t| t.short_song_requests.get(index))
            .copied()
        else {
            return;
        };
        command = request.command;
        value_1 = request.values[0];
        value_2 = request.values[1];
        value_3 = request.values[2];
    }
    match command {
        SOUND_SONG | SOUND_SONG_SECOND_PART | SOUND_SONG_KEEP | SOUND_SONG_SECOND_PART_KEEP => {
            sound_play_song(
                value_1,
                command == SOUND_SONG_SECOND_PART || command == SOUND_SONG_SECOND_PART_KEEP,
                command == SOUND_SONG_KEEP || command == SOUND_SONG_SECOND_PART_KEEP,
            );
        }
        SOUND_EFFECT_SET => {
            sound_change_effects(if value_1 != 0 {
                SoundEffectSet::SetOfBattles
            } else {
                SoundEffectSet::SetOfPlaces
            });
        }
        SOUND_OTHER_SAMPLE => {
            let mut message = SoundMessage::new(SoundMessageKind::OtherSample);
            message.sound = value_1;
            sound_send(message);
        }
        _ => sound_send_direct(command, value_1, value_2, value_3),
    }
}

/// Steps left of a fade of the song's volume, 0 when there is none (APUIO1).
#[must_use]
pub fn sound_fade_left() -> u8 {
    sound_outlook_now().answer.fade_left
}

/// The last mark the song has passed, 0 to 15 (APUIO2).
#[must_use]
pub fn sound_song_mark() -> u8 {
    sound_outlook_now().answer.mark
}

/// A bit for each track of the song that still plays.
#[must_use]
pub fn sound_song_voices() -> u8 {
    sound_outlook_now().answer.voices
}

/// A song has a track that still plays (APUIO3, its low half not 0).
#[must_use]
pub fn sound_song_plays() -> bool {
    sound_song_voices() != 0
}

/// Bit 0: an effect sounds on `SOUND_EFFECT`'s line, bit 1: on the lower one
/// (APUIO3, its high half).
#[must_use]
pub fn sound_effect_lines() -> u8 {
    let lines = sound_outlook_now().answer.lines;
    (lines & (LAYER_EFFECTS | LAYER_LOWER_EFFECTS)) / LAYER_EFFECTS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::message::{SoundMessageKind, sound_bus};
    use crate::sound::sound_start::sound_start;
    use crate::sound::{
        SOUND_FULL, SOUND_MIDDLE, SOUND_PAUSE, SOUND_SONG_SECOND_PART, SOUND_SONG_KEEP,
        SOUND_SONG_SHORT, SOUND_STOP_SONG, SOUND_VOLUME, SOUND_EFFECT, SOUND_EFFECT_LOWER,
        SOUND_EFFECT_SET, SOUND_SONG, test_support, sound_play_anew,
    };

    #[test]
    fn start_and_song_outlook_transitions() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();

        sound_start();
        let outlook = sound_outlook_now();
        assert_eq!(outlook.answer.song, crate::sound::SOUND_NO_SONG);
        assert_eq!(outlook.answer.volume, SOUND_FULL);
        assert_eq!(outlook.loaded, crate::sound::SOUND_NO_SONG);
        assert_eq!(outlook.kept, crate::sound::SOUND_NO_SONG);
        assert_eq!(crate::sound::sound_messages_sent(), 1);
        let message = sound_bus().receive().unwrap_or_default();
        assert_eq!(message.number, 1);
        assert_eq!(message.kind, SoundMessageKind::Start);
        assert!(sound_bus().receive().is_none());

        // Song 0 part 0 has tracks 0 and 1 -> voices = 0b11.
        sound_request(SOUND_SONG, 0, 0, 0);
        let outlook = sound_outlook_now();
        assert_eq!(outlook.answer.song, 0);
        assert_eq!(outlook.loaded, 0);
        assert_eq!(outlook.answer.voices, 0b11);
        assert_eq!(outlook.answer.mark, 0);
        assert_eq!(outlook.answer.lines, 0);
        assert!(sound_song_plays());
        assert_eq!(sound_song_voices(), 0b11);
        assert_eq!(sound_song_mark(), 0);
        let message = sound_bus().receive().unwrap_or_default();
        assert_eq!(message.kind, SoundMessageKind::Song);
        assert_eq!(message.sound, 0);
        assert_eq!(message.number, 2);

        // Asking for the same song again is a no-op to the expected state, but
        // still queues a message.
        sound_request(SOUND_SONG, 0, 0, 0);
        assert_eq!(crate::sound::sound_messages_sent(), 3);
        assert_eq!(sound_outlook_now().answer.voices, 0b11);
        assert_eq!(sound_bus().receive().map(|m| m.number), Some(3));

        // Song 1 part 0 has tracks 0 and 3 -> 0b1001.
        sound_request(SOUND_SONG, 1, 0, 0);
        assert_eq!(sound_outlook_now().answer.song, 1);
        assert_eq!(sound_outlook_now().answer.voices, 0b1001);
        assert_eq!(sound_outlook_now().loaded, 1);
        let _ = sound_bus().receive();

        // Play song 0 keeping song 1 aside.
        sound_request(SOUND_SONG_KEEP, 0, 0, 0);
        let outlook = sound_outlook_now();
        assert_eq!(outlook.answer.song, 0);
        assert_eq!(outlook.kept, 1);
        assert_eq!(outlook.kept_voices, 0b1001);
        assert_eq!(outlook.kept_mark, 0);
        assert_eq!(outlook.answer.voices, 0b11);
        assert_eq!(outlook.loaded, 0);
        let _ = sound_bus().receive();

        // Now play song 1 keeping song 0 aside, then bring song 0 back.
        sound_request(SOUND_SONG_KEEP, 1, 0, 0);
        assert_eq!(sound_outlook_now().kept, 0);
        assert_eq!(sound_outlook_now().answer.song, 1);
        sound_request(SOUND_SONG, 0, 0, 0);
        let outlook = sound_outlook_now();
        assert_eq!(outlook.answer.song, 0);
        assert_eq!(outlook.kept, crate::sound::SOUND_NO_SONG);
        assert_eq!(outlook.answer.volume, 0x10);
        assert_eq!(outlook.answer.fade_left, 16);
        assert_eq!(outlook.answer.voices, 0b11);
        assert_eq!(sound_fade_left(), 16);

        while sound_bus().receive().is_some() {}

        // Stopping the song clears song/voices/loaded/kept and asks the driver.
        sound_request(SOUND_STOP_SONG, 0, 0, 0);
        let outlook = sound_outlook_now();
        assert_eq!(outlook.answer.song, crate::sound::SOUND_NO_SONG);
        assert_eq!(outlook.answer.voices, 0);
        assert_eq!(outlook.loaded, crate::sound::SOUND_NO_SONG);
        assert_eq!(outlook.kept, crate::sound::SOUND_NO_SONG);
        assert!(!sound_song_plays());
        let message = sound_bus().receive().unwrap_or_default();
        assert_eq!(message.kind, SoundMessageKind::Stop);
        assert_eq!(message.layers, LAYER_SONG);
    }

    #[test]
    fn volume_fades_effect_lines_and_effect_sets() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();
        sound_start();
        let _ = sound_bus().receive();

        // Volume fade: expected fade_left is ticks while volume stays old until
        // the fade lands; a same-value request collapses to 0 immediately.
        sound_request(SOUND_VOLUME, 10, 0x40, 0);
        assert_eq!(sound_fade_left(), 10);
        assert_eq!(sound_outlook_now().answer.volume, SOUND_FULL);
        sound_request(SOUND_SONG_VOLUME, 7, SOUND_FULL, 0);
        assert_eq!(sound_fade_left(), 0);
        assert_eq!(sound_outlook_now().answer.volume, SOUND_FULL);
        sound_request(SOUND_SONG_VOLUME, 0, 0x20, 0);
        assert_eq!(sound_fade_left(), 0);
        assert_eq!(sound_outlook_now().answer.volume, 0x20);
        let _ = sound_bus().receive();
        let _ = sound_bus().receive();
        let _ = sound_bus().receive();

        // Effects: effect 1 has both tracks (upper line), effect 2 one track
        // on the lower line. Lines are reported as two bits.
        sound_request(SOUND_EFFECT, 1, SOUND_MIDDLE, 0);
        assert_eq!(sound_effect_lines(), 1);
        sound_request(SOUND_EFFECT_LOWER, 2, SOUND_MIDDLE, 0);
        assert_eq!(sound_effect_lines(), 3);
        let _ = sound_bus().receive();
        let _ = sound_bus().receive();

        // Effect sets: SOUND_EFFECT_SET changes both wanted and present set;
        // SoundWantEffectSet only changes wanted set.
        sound_request(SOUND_EFFECT_SET, 1, 0, 0);
        assert_eq!(sound_outlook_now().set, 1);
        assert_eq!(sound_outlook_now().wanted_set, 1);
        let msg = sound_bus().receive().unwrap_or_default();
        assert_eq!(msg.kind, SoundMessageKind::EffectSet);
        assert!(msg.on);
        sound_want_effect_set(crate::sound::SoundEffectSet::SetOfPlaces);
        assert_eq!(sound_outlook_now().wanted_set, 0);
        assert_eq!(sound_outlook_now().set, 1);
        let msg = sound_bus().receive().unwrap_or_default();
        assert_eq!(msg.kind, SoundMessageKind::EffectSet);
        assert!(!msg.on);
        // Asking again for the same wanted set sends nothing.
        let before = crate::sound::sound_messages_sent();
        sound_want_effect_set(crate::sound::SoundEffectSet::SetOfPlaces);
        assert_eq!(crate::sound::sound_messages_sent(), before);
    }

    #[test]
    fn play_anew_sequences_pause_stop_volume_and_song() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();
        sound_start();
        let _ = sound_bus().receive();

        sound_request(SOUND_SONG_SECOND_PART, 1, 0, 0);
        let _ = sound_bus().receive();

        let before = crate::sound::sound_messages_sent();
        sound_play_anew();
        assert_eq!(crate::sound::sound_messages_sent(), before + 4);
        let pause = sound_bus().receive().unwrap_or_default();
        assert_eq!(pause.kind, SoundMessageKind::Pause);
        assert!(!pause.on);
        assert_eq!(pause.number, before + 1);
        let stop = sound_bus().receive().unwrap_or_default();
        assert_eq!(stop.kind, SoundMessageKind::Stop);
        assert_eq!(stop.layers, ALL_LAYERS);
        let volume = sound_bus().receive().unwrap_or_default();
        assert_eq!(volume.kind, SoundMessageKind::Volume);
        assert_eq!(volume.value, SOUND_FULL);
        assert_eq!(volume.ticks, 0);
        let song = sound_bus().receive().unwrap_or_default();
        assert_eq!(song.kind, SoundMessageKind::Song);
        assert_eq!(song.sound, 1);
        assert!(song.second_part);
        assert!(!song.keep_before);
        // The direct pause command is the on=false variant; make sure it is
        // the same kind the driver handles.
        assert_eq!(pause.kind, SoundMessageKind::Pause);
        let _ = SOUND_PAUSE;
    }

    #[test]
    fn short_song_request_table_is_followed() {
        let _guard = test_support::serial();
        let _ = test_support::ensure_tables();
        sound_start();
        let _ = sound_bus().receive();
        sound_request(SOUND_SONG_SHORT, 0, 0, 0);
        let message = sound_bus().receive().unwrap_or_default();
        assert_eq!(message.kind, SoundMessageKind::Song);
        assert_eq!(message.sound, 0);
        // A request past the table area with an unknown command does nothing.
        let before = crate::sound::sound_messages_sent();
        sound_request(0xFE, 1, 2, 3);
        assert_eq!(crate::sound::sound_messages_sent(), before);
    }
}
