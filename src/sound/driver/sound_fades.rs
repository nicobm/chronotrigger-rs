//! How a level fades, and what the game itself sets and fades: the three
//! volumes, and the song's speed and pitch (`driver/sound_fades.c`).

use crate::data::sound_tables::SONG_TRACKS;

use super::main::SoundDriver;
use super::{Fade, Layer, LAYERS};
use crate::sound::{LAYER_EFFECTS, LAYER_LOWER_EFFECTS, LAYER_SONG};

pub fn fade_set(fade: &mut Fade, value: i32) {
    fade.level = value * 256;
    fade.ticks_left = 0;
}

/// Starts a fade from where a level is now. One that would end where it
/// stands is dropped.
///
/// Each tick adds the way over the time, rounded towards nothing in 256ths. So
/// a fade upwards can end one short of the value asked for, and stays there.
pub fn fade_start(fade: &mut Fade, value: i32, ticks: u8) {
    let way = value - fade.value();
    if ticks == 0 {
        fade_set(fade, value);
        return;
    }
    fade.ticks_left = if way == 0 { 0 } else { ticks };
    fade.step = way * 256 / ticks as i32;
}

pub fn fade_start_from_whole(fade: &mut Fade, value: i32, ticks: u8) {
    fade.level = fade.value() * 256;
    fade_start(fade, value, ticks);
}

pub fn fade_tick(fade: &mut Fade) -> bool {
    let before = fade.value();
    if fade.ticks_left == 0 {
        return false;
    }
    fade.ticks_left -= 1;
    fade.level += fade.step;
    fade.value() != before
}

impl SoundDriver {
    /// The volumes of a line's effects are to be worked out again, and those
    /// of the song's tracks from one on: the last two of the eight with the
    /// upper line, the two before them with the lower.
    fn change_effect_volumes(&mut self, line: Layer) {
        const UPPER_TRACK: usize = 6;
        const LOWER_TRACK: usize = 4;
        const OF_A_LINE: usize = 2;
        let first = if line == Layer::UpperEffects {
            UPPER_TRACK
        } else {
            LOWER_TRACK
        };
        for track in self
            .song
            .tracks
            .iter_mut()
            .skip(first)
            .take(OF_A_LINE)
        {
            track.volume_changed = true;
        }
        for slot in self.effect_slots.iter_mut() {
            if slot.layer == line {
                for track in slot.tracks.iter_mut() {
                    track.volume_changed = true;
                }
            }
        }
    }

    /// Brings the volume of the song, of either line of effects, or of more of
    /// them to a new one, over some steps or at once for 0.
    ///
    /// The song's last track hears of a volume set at once only with its next
    /// change, or when the upper line's volume is set with it: an original
    /// slip that can be heard.
    pub fn set_volumes(&mut self, layers: u8, ticks: u8, value: u8) {
        for (layer, volume) in self.mix.volumes.iter_mut().enumerate().take(LAYERS) {
            if (layers >> layer) & 1 != 0 {
                fade_start_from_whole(volume, value as i32, ticks);
            }
        }
        if layers & LAYER_SONG != 0 {
            for track in self.song.tracks.iter_mut().take(SONG_TRACKS - 1) {
                track.volume_changed = true;
            }
        }
        if layers & LAYER_EFFECTS != 0 {
            self.change_effect_volumes(Layer::UpperEffects);
        }
        if layers & LAYER_LOWER_EFFECTS != 0 {
            self.change_effect_volumes(Layer::LowerEffects);
        }
    }

    /// Speeds the song up or slows it down, from half to nearly double.
    pub fn set_tempo_scale(&mut self, ticks: u8, ratio: i8) {
        fade_start_from_whole(&mut self.mix.tempo_ratio, ratio as i32, ticks);
    }

    fn change_song_pitches(&mut self) {
        for track in self.song.tracks.iter_mut() {
            track.pitch_changed = true;
        }
    }

    /// Raises or lowers the pitch of the whole song, up to an octave either
    /// way.
    pub fn set_pitch_scale(&mut self, ticks: u8, ratio: i8) {
        fade_start_from_whole(&mut self.mix.pitch_ratio, ratio as i32, ticks);
        self.change_song_pitches();
    }

    /// Raises the pitch of the upper line's effects, for a sound that follows
    /// something in the game.
    pub fn set_effect_pitch(&mut self, ratio: u8) {
        if ratio == self.mix.effect_pitch {
            return;
        }
        self.mix.effect_pitch = ratio;
        for slot in self.effect_slots.iter_mut() {
            if slot.layer == Layer::UpperEffects {
                for track in slot.tracks.iter_mut() {
                    track.pitch_changed = true;
                }
            }
        }
    }

    /// One step of a layer's fade. True when it has just come to its end in
    /// silence.
    fn step_layer(&mut self, layer: Layer) -> bool {
        let index = layer as usize;
        if self.mix.volumes[index].ticks_left == 0 {
            return false;
        }
        if fade_tick(&mut self.mix.volumes[index]) {
            if layer == Layer::Song {
                for track in self.song.tracks.iter_mut() {
                    track.volume_changed = true;
                }
            } else {
                self.change_effect_volumes(layer);
            }
        }
        let volume = self.mix.volumes[index];
        volume.ticks_left == 0 && volume.value() == 0
    }

    /// One step of every fade the game has started.
    ///
    /// What has faded to silence is stopped, and its volume stays there. A
    /// song kept aside stays kept.
    pub fn step_sound_fades(&mut self) {
        if self.step_layer(Layer::Song) {
            self.stop_song();
        }
        if self.step_layer(Layer::UpperEffects) {
            self.stop_effects(Layer::UpperEffects);
        }
        if self.step_layer(Layer::LowerEffects) {
            self.stop_effects(Layer::LowerEffects);
        }
        fade_tick(&mut self.mix.tempo_ratio);
        if fade_tick(&mut self.mix.pitch_ratio) {
            self.change_song_pitches();
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_set_start_and_tick_semantics() {
        let mut fade = Fade::default();
        fade_set(&mut fade, 0x80);
        assert_eq!(fade.level, 0x80 * 256);
        assert_eq!(fade.value(), 0x80);
        assert_eq!(fade.ticks_left, 0);
        assert!(!fade_tick(&mut fade));

        // Start a fade from 0x80 down to 0 over 8 ticks.
        fade_start(&mut fade, 0, 8);
        assert_eq!(fade.ticks_left, 8);
        assert_eq!(fade.step, -0x80 * 256 / 8);
        let mut changed_ticks = 0;
        for _ in 0..8 {
            if fade_tick(&mut fade) {
                changed_ticks += 1;
            }
        }
        assert_eq!(fade.value(), 0);
        assert_eq!(fade.ticks_left, 0);
        assert_eq!(changed_ticks, 8);
        assert!(!fade_tick(&mut fade));
    }

    #[test]
    fn fade_up_rounding_stays_short_and_zero_ticks_is_immediate() {
        let mut fade = Fade::default();
        fade_set(&mut fade, 0);
        fade_start(&mut fade, 5, 3);
        // Integer division truncates toward zero in 256ths, so it can land short.
        assert_eq!(fade.step, 5 * 256 / 3);
        for _ in 0..3 {
            fade_tick(&mut fade);
        }
        assert_eq!(fade.ticks_left, 0);

        // A fade to the same whole value is dropped.
        let mut same = Fade {
            level: 10 * 256 + 200,
            step: 99,
            ticks_left: 5,
        };
        fade_start(&mut same, 10, 4);
        assert_eq!(same.ticks_left, 0);

        // Zero ticks changes at once.
        fade_start(&mut same, 20, 0);
        assert_eq!(same.value(), 20);
        assert_eq!(same.ticks_left, 0);
    }

    #[test]
    fn fade_start_from_whole_drops_fraction() {
        let mut fade = Fade {
            level: 10 * 256 + 255,
            step: 0,
            ticks_left: 0,
        };
        fade_start_from_whole(&mut fade, 20, 10);
        // Whole part was 10, so the 255 below the whole is discarded.
        assert_eq!(fade.step, (20 - 10) * 256 / 10);
        assert_eq!(fade.ticks_left, 10);
    }
}
