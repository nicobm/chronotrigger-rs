//! The game's effects. Each has a slot with two tracks and voices of its own,
//! on each of the two lines that the game has for them (`driver/effects.c`).
//!
//! An effect that comes to an end by itself is left to it, whatever starts
//! after it. One that would go on for ever is ended by the next one on its line,
//! which is what the game counts on, and one that is started again starts anew.

use crate::data::sound_tables::{
    EFFECT_PARTS, FIRST_EVENT_IS_AN_END, NO_TRACK, SEMITONES, SOUND_EFFECTS,
};

use super::main::SoundDriver;
use super::sound_fades::fade_set;
use super::songs::reset_track;
use super::{EffectSlot, Layer, Track};
use crate::sound::{SYNTH_EFFECT_VOICES, SYNTH_SONG_VOICES};

/// The slots of the upper line's effects by their numbers, then those of the
/// lower line's.
fn slots_of(line: Layer) -> usize {
    (line as usize).saturating_sub(1) * SOUND_EFFECTS
}

/// Ends an effect at once and lets its voices go.
fn end_effect(slot: &mut EffectSlot) {
    for track in slot.tracks.iter_mut() {
        if track.plays {
            // StopTrack on an effect track clears these four and returns.
            track.plays = false;
            track.noise = false;
            track.pitch_mod = false;
            track.echo = false;
            track.sounds = false;
            track.hold = false;
            track.slur = false;
            track.roll = false;
            track.volume_changed = false;
            track.pitch_changed = false;
            track.key_on = false;
            track.key_off = true;
        }
    }
}

impl SoundDriver {
    pub fn forget_effects(&mut self) {
        for (i, slot) in self.effect_slots.iter_mut().enumerate() {
            let layer = if i < SOUND_EFFECTS {
                Layer::UpperEffects
            } else {
                Layer::LowerEffects
            };
            let mut fresh = EffectSlot {
                layer,
                ..EffectSlot::default()
            };
            for (part, track) in fresh.tracks.iter_mut().enumerate() {
                track.voice = (SYNTH_SONG_VOICES + i * SYNTH_EFFECT_VOICES + part) as u16;
                track.layer = layer;
            }
            *slot = fresh;
        }
        self.effect_noise_rate = 0;
    }

    pub fn end_effects(&mut self) {
        for slot in self.effect_slots.iter_mut() {
            end_effect(slot);
        }
    }

    /// A track of an effect from its first event: a little over half its
    /// volume, on the side given, in octave 6 with instrument 2.
    fn begin_track(&mut self, track: &mut Track, first_event: u32, wait: u8, side: u8) {
        const VOLUME: i32 = 0x46;
        const OCTAVE: u8 = 6 * SEMITONES as u8;
        const INSTRUMENT: u8 = 2;

        reset_track(track, first_event);
        track.wait = wait;
        fade_set(&mut track.volume, VOLUME);
        fade_set(&mut track.pan, side as i32);
        track.octave = OCTAVE;
        self.set_instrument(track, INSTRUMENT);
        track.plays = true;
    }

    /// Starts an effect on one of the two lines. One without tracks ends all
    /// that sound on its line.
    ///
    /// The second track gets the upper voice of the slot, which the first can
    /// bend. A track without a second one gets the upper voice itself. It
    /// begins with the next tick, or, when its own voices still sound, one
    /// later, by which they have fallen silent. One that starts while the sound
    /// is paused is heard when that goes on.
    pub fn start_effect(&mut self, number: u8, line: Layer, side: u8) {
        let Some(effect) = super::super::tables().and_then(|t| {
            t.effect(self.mix.effect_set as usize, number as usize)
        }).copied() else {
            return;
        };
        let none = effect.tracks[0] == NO_TRACK && effect.tracks[1] == NO_TRACK;
        let base = slots_of(line);
        let slot_index = base + number as usize;
        let mut wait = 1u8;

        for i in 0..SOUND_EFFECTS {
            let other_index = base + i;
            let end_this = none
                || self
                    .effect_slots
                    .get(other_index)
                    .is_some_and(|other| other.endless);
            if end_this && let Some(other) = self.effect_slots.get_mut(other_index) {
                end_effect(other);
            }
        }
        if none {
            return;
        }
        let Some(mut slot) = self.effect_slots.get(slot_index).copied() else {
            return;
        };
        end_effect(&mut slot);
        for track in slot.tracks.iter_mut().take(EFFECT_PARTS) {
            if self.synth.synth_sounds(track.voice as usize) {
                track.key_off = true;
                wait = 2;
            }
        }
        slot.active = true;
        slot.endless = effect.endless != 0;
        slot.noise_rate = self.effect_noise_rate;
        let mut upper = EFFECT_PARTS - 1;
        if effect.tracks[1] != NO_TRACK {
            let first_event = effect.tracks[1];
            self.begin_track(&mut slot.tracks[upper], first_event, wait, side);
            upper = upper.saturating_sub(1);
        }
        if effect.tracks[0] != NO_TRACK {
            let first_event = effect.tracks[0];
            self.begin_track(&mut slot.tracks[upper], first_event, wait, side);
        }
        if let Some(target) = self.effect_slots.get_mut(slot_index) {
            *target = slot;
        }
    }

    /// Stops the effects of a line: their voices are let go, and their tracks
    /// come to their end two ticks later.
    pub fn stop_effects(&mut self, line: Layer) {
        const LAST_WAIT: u8 = 2;
        let base = slots_of(line);
        for i in 0..SOUND_EFFECTS {
            let Some(slot) = self.effect_slots.get_mut(base + i) else {
                continue;
            };
            for track in slot.tracks.iter_mut() {
                if track.plays {
                    track.key_off = true;
                    track.key_on = false;
                    track.sounds = false;
                    track.volume_changed = false;
                    track.pitch_changed = false;
                    track.next = FIRST_EVENT_IS_AN_END;
                    track.wait = LAST_WAIT;
                }
            }
        }
    }

    /// The other set of effects takes the place of this one, whose effects are
    /// over.
    pub fn change_effects(&mut self, set: u8) {
        self.end_effects();
        self.mix.effect_set = set;
    }
}
