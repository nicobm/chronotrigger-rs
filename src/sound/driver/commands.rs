//! What the game asks for, but for the songs, the effects and the settings
//! that fade (`driver/commands.c`).

use crate::data::sound_tables::{EFFECT_PARTS, SONG_TRACKS};
use crate::sound::message::{
    LAYER_EFFECTS, LAYER_LOWER_EFFECTS, LAYER_SONG, SoundMessage, SoundMessageKind,
};
use crate::sound::sound_state;

use super::main::SoundDriver;
use super::Layer;

impl SoundDriver {
    /// Stops the music. No song plays or is kept aside from here on.
    pub fn stop_music(&mut self) {
        self.stop_song();
        self.forget_songs();
    }

    /// Stops the music, the effects of either line, or more of them.
    pub fn stop_sounds(&mut self, layers: u8) {
        if layers & LAYER_SONG != 0 {
            self.stop_music();
        }
        if layers & LAYER_EFFECTS != 0 {
            self.stop_effects(Layer::UpperEffects);
        }
        if layers & LAYER_LOWER_EFFECTS != 0 {
            self.stop_effects(Layer::LowerEffects);
        }
    }

    /// The volumes of all voices are to be worked out again.
    fn change_all_volumes(&mut self) {
        for track in self.song.tracks.iter_mut().take(SONG_TRACKS) {
            track.volume_changed = true;
        }
        for slot in self.effect_slots.iter_mut() {
            for track in slot.tracks.iter_mut().take(EFFECT_PARTS) {
                track.volume_changed = true;
            }
        }
    }

    /// Holds all sound where it is, or lets it go on.
    ///
    /// No track moves, and every note, its sample and the echo stand still, to
    /// go on from the same place.
    fn pause_sounds(&mut self, on: bool) {
        self.mix.paused = on;
        self.synth.synth_hold(on);
    }

    /// Chooses mono or stereo sound, the player's setting.
    fn set_mono(&mut self, on: bool) {
        self.mix.mono = on;
        self.change_all_volumes();
    }

    /// Silences tracks of the song while they play on, or lets them be heard
    /// again.
    fn set_muted_voices(&mut self, muted: u8) {
        self.mix.muted = muted;
        for track in self.song.tracks.iter_mut().take(SONG_TRACKS) {
            track.volume_changed = true;
        }
    }

    /// Runs music and effects as fast as they will go, or at their own speed
    /// again.
    ///
    /// Each step is as short as its work, and a tick of both. A song that
    /// starts ends the second but not the first, so that the staff roll's music
    /// plays more than twice as fast as it is written.
    fn set_fast_forward(&mut self, on: bool) {
        self.mix.fast = on;
        self.mix.short_steps = on;
    }

    /// Carries out one message of the game's.
    pub fn run_message(&mut self, message: &SoundMessage) {
        match message.kind {
            SoundMessageKind::Start => self.driver_start(),
            SoundMessageKind::Song => {
                self.play_song(message.sound, message.second_part, message.keep_before);
            }
            SoundMessageKind::Effect => {
                let line = if message.layers & LAYER_EFFECTS != 0 {
                    Layer::UpperEffects
                } else {
                    Layer::LowerEffects
                };
                self.start_effect(message.sound, line, message.value);
            }
            SoundMessageKind::EffectSet => {
                self.mix.wanted_set = message.sound;
                if message.on {
                    self.change_effects(message.sound);
                }
            }
            SoundMessageKind::OtherSample => self.set_other_sample(message.sound),
            SoundMessageKind::Volume => {
                self.set_volumes(message.layers, message.ticks, message.value);
            }
            SoundMessageKind::Ratio => {
                if message.pitch {
                    self.set_pitch_scale(message.ticks, message.value as i8);
                }
                if message.tempo {
                    self.set_tempo_scale(message.ticks, message.value as i8);
                }
            }
            SoundMessageKind::Level => self.song_level = message.value,
            SoundMessageKind::EffectPitch => self.set_effect_pitch(message.value),
            SoundMessageKind::Loud => self.mix.loud = message.on,
            SoundMessageKind::Stop => self.stop_sounds(message.layers),
            SoundMessageKind::Mono => self.set_mono(message.on),
            SoundMessageKind::MuteOnly => self.set_muted_voices(message.value),
            SoundMessageKind::Mute => self.set_muted_voices(self.mix.muted | message.value),
            SoundMessageKind::Unmute => {
                self.set_muted_voices(self.mix.muted & !message.value);
            }
            SoundMessageKind::Pause => {
                self.pause_sounds(message.on);
                if message.on {
                    sound_state::sound_state_hold(self, message.number);
                }
            }
            SoundMessageKind::Fast => self.set_fast_forward(message.on),
            SoundMessageKind::EchoLength => self.set_echo_delay(message.value),
            SoundMessageKind::TakeUp => {
                sound_state::sound_state_take_up(self);
                self.synth.synth_shut();
            }
        }
    }
}
