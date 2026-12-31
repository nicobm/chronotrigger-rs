//! `movie_sound.c`: a movie's stereo 37800 Hz sound, unpacked and mixed.

#![allow(clippy::needless_range_loop)]

use crate::movie::FADE_UPDATES;
use crate::platform::audio::{SOUND_FINE, SOUND_FINE_HZ};
use crate::sound::curve::{CURVE_BEFORE, CURVE_TAPS, curve_flat};

const MOVIE_HZ: u32 = 37_800;
const UPDATE_FRAMES: u32 = MOVIE_HZ / 60;
const GROUPS: usize = 18;
const GROUP_BYTES: usize = 128;
const GROUP_HEAD: usize = 16;
const PARTS: usize = 8;
const PART_VALUES: usize = 28;
const SIDES: usize = 2;
const SECTOR_FRAMES: u32 = (GROUPS * PARTS / SIDES * PART_VALUES) as u32;
const RING_FRAMES: usize = 1 << 16;
const STRAYS_MOST: u32 = 8 * UPDATE_FRAMES;
const FADE_FRAMES: u32 = 256;
const TAPS: usize = CURVE_TAPS;
const LAST_COUNTS: [i32; 4] = [0, 60, 115, 98];
const OLDER_COUNTS: [i32; 4] = [0, 0, -52, -55];
/// A sector's sound lasts this many frames, the length of eight sectors.
pub const SECTOR_MOVIE_FRAMES: u32 = 2016;

/// The movie sound ring and playback state.
#[derive(Clone)]
pub struct MovieSound {
    ring: Vec<[i16; SIDES]>,
    before: [[i32; 2]; SIDES],
    there_until: u32,
    due: Option<u32>,
    fades_out: bool,
    place: f64,
    plays: bool,
    stands: bool,
    swell: f32,
}

impl Default for MovieSound {
    fn default() -> Self {
        Self::new()
    }
}

impl MovieSound {
    #[must_use]
    pub fn new() -> Self {
        Self {
            ring: vec![[0; SIDES]; RING_FRAMES],
            before: [[0; 2]; SIDES],
            there_until: 0,
            due: None,
            fades_out: false,
            place: 0.0,
            plays: false,
            stands: false,
            swell: 0.0,
        }
    }

    /// `movie_sound_begin`: another movie or another place; nothing is there.
    pub fn begin(&mut self) {
        self.off();
        self.ring.fill([0; SIDES]);
        self.before = [[0; 2]; SIDES];
        self.there_until = 0;
    }

    fn unpack_part(&mut self, group: &[u8], part: usize, first: u32) {
        let side = part % SIDES;
        let header = group.get(4 + part).copied().unwrap_or(0);
        let kind = usize::from((header >> 4) & 3);
        let finer = u32::from(header & 15);
        let mut last = self.before[side];
        for n in 0..PART_VALUES {
            let Some(byte) = group.get(GROUP_HEAD + n * 4 + part / 2).copied() else {
                break;
            };
            let bits = u32::from(byte >> ((part % 2) * 4) & 15);
            let step = (bits as i32 - if bits >= 8 { 16 } else { 0 }) * 4096;
            let guess = (last[0] * LAST_COUNTS[kind] + last[1] * OLDER_COUNTS[kind] + 32) >> 6;
            let value = (step >> finer) + guess;
            let value = value.clamp(-32768, 32767);
            last[1] = last[0];
            last[0] = value;
            let at = ((first + n as u32) as usize) % RING_FRAMES;
            if let Some(frame) = self.ring.get_mut(at) {
                frame[side] = value as i16;
            }
        }
        self.before[side] = last;
    }

    /// `movie_sound_add`: a sector of sound, the movie's so many.
    pub fn add(&mut self, number: u32, groups: &[u8]) {
        let first = number * SECTOR_FRAMES;
        for group_index in 0..GROUPS {
            let Some(group) =
                groups.get(group_index * GROUP_BYTES..(group_index + 1) * GROUP_BYTES)
            else {
                continue;
            };
            for part in 0..PARTS {
                let at = first
                    + ((group_index * PARTS + part) / SIDES * PART_VALUES) as u32;
                self.unpack_part(group, part, at);
            }
        }
        self.there_until = first + SECTOR_FRAMES;
    }

    /// `movie_sound_at`: the movie's update time and whether it fades out.
    pub fn at(&mut self, update: u32, fades: bool) {
        let frames = update.saturating_mul(UPDATE_FRAMES);
        self.fades_out = fades;
        self.due = if frames < SECTOR_MOVIE_FRAMES {
            None
        } else {
            Some(frames - SECTOR_MOVIE_FRAMES)
        };
    }

    /// `movie_sound_off`: nothing is to be heard.
    pub fn off(&mut self) {
        self.due = None;
    }

    #[must_use]
    pub fn is_due(&self) -> Option<u32> {
        self.due
    }

    #[must_use]
    pub fn there_until(&self) -> u32 {
        self.there_until
    }

    #[must_use]
    pub fn ring_value(&self, frame: usize, side: usize) -> i16 {
        self.ring
            .get(frame % RING_FRAMES)
            .and_then(|value| value.get(side).copied())
            .unwrap_or(0)
    }

    fn value_at(&self, place: f64, side: usize) -> f32 {
        let whole = place as u32;
        let weight = curve_flat((place - whole as f64) as f32);
        let mut sum = 0.0f32;
        for tap in 0..TAPS {
            let index = whole
                .wrapping_add(tap as u32)
                .wrapping_sub(CURVE_BEFORE as u32) as usize
                % RING_FRAMES;
            let value = self
                .ring
                .get(index)
                .and_then(|frame| frame.get(side).copied())
                .unwrap_or(0);
            sum += weight[tap] * f32::from(value);
        }
        sum / 32768.0f32
    }

    /// `movie_mix`: adds the movie's sound into the engine's stereo stream.
    pub fn mix(&mut self, lr: &mut [f32]) {
        let Some(now) = self.due else {
            self.plays = false;
            return;
        };
        let now_f = f64::from(now);
        let mut until = f64::from(self.there_until) - TAPS as f64;
        if !self.plays
            || (self.place - now_f).abs() > 2.0 * f64::from(STRAYS_MOST)
            || self.place + f64::from(STRAYS_MOST) < now_f
        {
            self.place = now_f;
            self.plays = true;
            self.stands = false;
            self.swell = 0.0;
        }
        if self.stands && self.place > now_f {
            return;
        }
        if until > now_f + f64::from(STRAYS_MOST) {
            until = now_f + f64::from(STRAYS_MOST);
        }
        self.stands = false;
        let frames = lr.len() / SIDES;
        for frame in 0..frames {
            let mut volume = ((until - self.place) as f32) / FADE_FRAMES as f32;
            if volume <= 0.0 {
                self.stands = true;
                self.swell = 0.0;
                return;
            }
            self.swell += if self.fades_out {
                -60.0f32 / (f64::from(FADE_UPDATES) * f64::from(SOUND_FINE_HZ)) as f32
            } else {
                1.0f32 / (FADE_FRAMES * SOUND_FINE) as f32
            };
            self.swell = self.swell.clamp(0.0, 1.0);
            if volume > self.swell {
                volume = self.swell;
            }
            for side in 0..SIDES {
                let value = self.value_at(self.place, side) * volume;
                if let Some(slot) = lr.get_mut(2 * frame + side) {
                    *slot += value;
                }
            }
            self.place += f64::from(MOVIE_HZ) / f64::from(SOUND_FINE_HZ);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_part_decodes_first_value_and_keeps_the_filter() {
        let mut sound = MovieSound::new();
        let mut groups = vec![0u8; GROUPS * GROUP_BYTES];
        // group 0, part 0: kind 0, finer 0, first nibble 1 -> step 4096.
        groups[GROUP_HEAD] = 1;
        sound.add(0, &groups);
        assert_eq!(sound.there_until(), SECTOR_FRAMES);
        assert_eq!(sound.ring_value(0, 0), 4096);
        assert_eq!(sound.ring_value(1, 0), 0);
        sound.begin();
        assert_eq!(sound.there_until(), 0);
        assert_eq!(sound.ring_value(0, 0), 0);
    }

    #[test]
    fn off_and_zero_ring_mix_silently() {
        let mut sound = MovieSound::new();
        let groups = vec![0u8; GROUPS * GROUP_BYTES];
        sound.add(0, &groups);
        let mut lr = [0.3f32; 8];
        sound.mix(&mut lr);
        assert_eq!(lr, [0.3f32; 8]);
        sound.at(4, false);
        assert_eq!(sound.is_due(), Some(4 * UPDATE_FRAMES - SECTOR_FRAMES));
        sound.mix(&mut lr);
        assert_eq!(lr, [0.3f32; 8]);
        sound.off();
        assert_eq!(sound.is_due(), None);
    }

    #[test]
    fn flat_ring_is_audible_after_swell_starts() {
        let mut sound = MovieSound::new();
        sound.ring.fill([16384; SIDES]);
        sound.there_until = 100_000;
        sound.at(10, false);
        let mut lr = [0.0f32; 16 * SIDES];
        sound.mix(&mut lr);
        assert!(lr.iter().any(|sample| *sample != 0.0));
    }
}
