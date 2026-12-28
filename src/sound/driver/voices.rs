//! What a voice sounds like between its notes: volume, side and pitch as
//! fades, slides, vibrato, tremolo and wandering move them (`driver/voices.c`).

use super::main::SoundDriver;
use super::sound_fades::fade_tick;
use super::{LFO_BOTH, LFO_DOWN, Layer, Lfo, Track};

/// One tick of a pitch slide.
fn step_slide(track: &mut Track) {
    const PITCH_BITS: u32 = 0x00FF_FFFF;
    if track.slide_step == 0 {
        return;
    }
    track.pitch = track
        .pitch
        .wrapping_add(track.slide_step as u32)
        & PITCH_BITS;
    track.slide_ticks = track.slide_ticks.wrapping_sub(1);
    if track.slide_ticks == 0 {
        track.slide_step = 0;
    }
    track.pitch_changed = true;
}

/// One tick of a track that wanders, which turns round at the end of its time.
fn step_pan_loop(track: &mut Track) {
    let before = (track.pan_loop.level as i32) >> 8;
    if !track.pan_loop.on {
        return;
    }
    track.pan_loop.level = track.pan_loop.level.wrapping_add(track.pan_loop.step);
    if ((track.pan_loop.level as i32) >> 8) != before {
        track.volume_changed = true;
    }
    track.pan_loop.timer = track.pan_loop.timer.wrapping_sub(1);
    if track.pan_loop.timer == 0 {
        track.pan_loop.timer = track.pan_loop.rate;
        track.pan_loop.step = track.pan_loop.step.wrapping_neg();
    }
}

/// One tick of everything that moves in a track by itself: the delays of
/// vibrato and tremolo, the fades of volume and side, the pitch slide, the
/// wandering.
pub fn step_track_fades(track: &mut Track) {
    if track.vibrato.delay_left != 0 {
        track.vibrato.delay_left -= 1;
    }
    if track.tremolo.delay_left != 0 {
        track.tremolo.delay_left -= 1;
    }
    if fade_tick(&mut track.volume) {
        track.volume_changed = true;
    }
    if fade_tick(&mut track.pan) {
        track.volume_changed = true;
    }
    step_slide(track);
    step_pan_loop(track);
}

/// Turns a vibrato or tremolo round at the end of a swing, and lets one that
/// still grows get deeper.
///
/// The first two shapes swing up from the note and back, or down and back, and
/// grow by a quarter on the turns that leave the note. The third grows on every
/// turn, to twice its step, which takes it from one side of the note to the
/// other. Without a delay it has nothing to grow by, and swings like the first,
/// which can be heard and is kept.
pub fn turn_lfo(lfo: &mut Lfo) {
    let mut next = -(lfo.step_now as i32);
    let quarter = if next < 0 {
        -(lfo.step as i32 / 4)
    } else {
        lfo.step as i32 / 4
    };
    if lfo.growth != 0 {
        lfo.growth -= 1;
        if lfo.shape == LFO_BOTH || (next < 0) == (lfo.shape == LFO_DOWN) {
            next += quarter;
        }
    }
    lfo.step_now = next as i16;
}

/// One step of the vibrato and what it adds to the pitch: so many 256ths of
/// its range. At the very top of the full depth it turns over to as much below
/// the note, a snap that is part of how it sounds.
fn step_vibrato(track: &mut Track) {
    let mut vibrato = track.vibrato;
    let before = (vibrato.level as i32) >> 8;
    vibrato.level = vibrato.level.wrapping_add(vibrato.step_now);
    if ((vibrato.level as i32) >> 8) != before {
        let part = (vibrato.level.wrapping_mul(2) as i32) >> 8;
        track.vibrato_pitch = ((track.vibrato_range as i32 * part) >> 8) as i16;
        track.pitch_changed = true;
    }
    vibrato.timer = vibrato.timer.wrapping_sub(1);
    if vibrato.timer == 0 {
        vibrato.timer = vibrato.rate;
        turn_lfo(&mut vibrato);
    }
    track.vibrato = vibrato;
}

/// One step of the tremolo.
fn step_tremolo(track: &mut Track) {
    let mut tremolo = track.tremolo;
    let before = (tremolo.level as i32) >> 8;
    tremolo.level = tremolo.level.wrapping_add(tremolo.step_now);
    if ((tremolo.level as i32) >> 8) != before {
        track.volume_changed = true;
    }
    tremolo.timer = tremolo.timer.wrapping_sub(1);
    if tremolo.timer == 0 {
        tremolo.timer = tremolo.rate;
        turn_lfo(&mut tremolo);
    }
    track.tremolo = tremolo;
}

fn within(value: i32, most: i32) -> i32 {
    if value < 0 {
        0
    } else if value > most {
        most
    } else {
        value
    }
}

/// Where a track stands, from 0 left to 255 right: its own place, moved by its
/// wandering no further than the end.
fn add_pan(track: &Track) -> i32 {
    const RIGHT: i32 = 0xFF;
    within(
        track.pan.value() + ((track.pan_loop.level as i32) >> 8),
        RIGHT,
    )
}

/// How loud a track is: its volume, its tremolo, and the volumes over it. A
/// tremolo can take it past 127.
fn volume_of(driver: &SoundDriver, track: &Track) -> i32 {
    let mut volume = track.volume.value();
    let tremolo = (track.tremolo.level as i32) >> 8;
    if tremolo > 0 {
        volume += (2 * tremolo * volume) >> 8;
    } else if tremolo < 0 {
        volume = (volume * (256 + 2 * tremolo)) >> 8;
    }
    volume = (volume * driver.mix.volumes[track.layer as usize].value()) >> 8;
    if track.layer != Layer::Song {
        return volume;
    }
    if ((driver.mix.muted as u32) >> (track.voice as u32)) & 1 != 0 {
        return 0;
    }
    volume = (volume * track.expression as i32) >> 8;
    (volume * driver.song.volume as i32) >> 8
}

impl SoundDriver {
    /// Works out how loud a voice is on the left and on the right. Mono plays
    /// both sides alike.
    ///
    /// A side past 127 starts again from the other end: the voice is turned
    /// over there.
    fn write_voice(&mut self, track: &Track) {
        const WHOLE: i32 = 0xFF;
        const MONO: i32 = 0x80;
        let left = if self.mix.mono {
            MONO
        } else {
            WHOLE - add_pan(track)
        };
        let volume = volume_of(self, track);
        let left_volume = ((volume * left) >> 8) as i8;
        let right_volume = ((volume * (WHOLE - left)) >> 8) as i8;
        self.synth.synth_volume(
            track.voice as usize,
            left_volume as f32 / 128.0,
            right_volume as f32 / 128.0,
        );
    }

    /// One step of a sounding voice: moves its vibrato and tremolo once their
    /// delays are over, and works out its volume and pitch if they have
    /// changed.
    pub fn update_voice(&mut self, track: &mut Track) {
        if track.vibrato.depth != 0 && track.vibrato.delay_left == 0 {
            step_vibrato(track);
        }
        if track.tremolo.depth != 0 && track.tremolo.delay_left == 0 {
            step_tremolo(track);
        }
        if track.volume_changed {
            self.write_voice(track);
        }
        if track.pitch_changed {
            self.write_voice_pitch(track);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::driver::LFO_UP;

    #[test]
    fn turn_lfo_grows_by_quarter_on_leaving_turns() {
        let mut up = Lfo {
            shape: LFO_UP,
            growth: 2,
            step: 256,
            step_now: 256,
            ..Lfo::default()
        };
        // Turn from positive to negative: next < 0, matches LFO_UP? (next<0)==(shape==DOWN) is true==false -> false; no growth.
        turn_lfo(&mut up);
        assert_eq!(up.step_now, -256);
        assert_eq!(up.growth, 1);

        // Turn from negative to positive: next > 0, next<0 false == (shape==DOWN) false -> true; grows by step/4.
        turn_lfo(&mut up);
        assert_eq!(up.step_now, 256 + 64);
        assert_eq!(up.growth, 0);

        // Both swings grow on either turn.
        let mut both = Lfo {
            shape: LFO_BOTH,
            growth: 1,
            step: 400,
            step_now: 100,
            ..Lfo::default()
        };
        turn_lfo(&mut both);
        // next = -100, quarter = -(400/4) = -100, grows to -200.
        assert_eq!(both.step_now, -200);
    }

    #[test]
    fn step_pan_loop_turns_around_at_timer() {
        let mut track = Track {
            pan_loop: super::super::PanLoop {
                on: true,
                rate: 2,
                timer: 2,
                step: 128,
                level: 0,
            },
            ..Track::default()
        };
        let mut changes = 0;
        for _ in 0..2 {
            let before = track.pan_loop.step;
            step_pan_loop(&mut track);
            if track.pan_loop.step != before {
                changes += 1;
            }
            // Whole part 0 for half a step; check timer turn only.
            assert!(track.pan_loop.level != 0 || before == 0);
        }
        assert_eq!(changes, 1);
        assert_eq!(track.pan_loop.step, -128);
        assert_eq!(track.pan_loop.timer, 2);
    }
}
