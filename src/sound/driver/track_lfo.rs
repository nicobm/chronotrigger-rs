//! The commands for vibrato, tremolo and the wandering from side to side
//! (`driver/track_lfo.c`).

use crate::data::sound_tables::{SEMITONES as TABLE_SEMITONES, SoundEvent};

use super::{LFO_DOWN, Layer, Lfo, PanLoop, Track};

const GROWTH: u8 = 7;
const SEMITONES: u8 = TABLE_SEMITONES as u8;

/// Takes over what an event says of a vibrato or tremolo, and works out what
/// it moves by each step.
///
/// Its depth is covered from one turn to the next. The step can be quartered
/// and is never 0.
pub fn work_out_lfo_step(lfo: &mut Lfo, event: &SoundEvent) {
    let steps = if event.rate == 0 {
        256
    } else {
        event.rate as i32
    };
    let quarter = event.value as i32 * 256 / steps / 4;

    lfo.depth = event.value;
    lfo.shape = event.shape;
    lfo.delay = event.ticks;
    lfo.rate = event.rate;
    lfo.step = (4 * if quarter == 0 { 1 } else { quarter }) as i16;
}

/// Starts a vibrato or tremolo from the note, once its delay is over,
/// downwards if that is its shape. One with a delay sets in with a quarter of
/// its step, and grows over its first turns.
pub fn start_lfo(lfo: &mut Lfo) {
    lfo.level = 0;
    lfo.timer = lfo.rate;
    lfo.delay_left = lfo.delay;
    lfo.growth = if lfo.delay == 0 { 0 } else { GROWTH };
    let mut step_now = if lfo.delay == 0 {
        lfo.step
    } else {
        lfo.step / 4
    };
    if lfo.shape == LFO_DOWN {
        step_now = step_now.wrapping_neg();
    }
    lfo.step_now = step_now;
}

/// Starts a track's vibrato from the note, as every new note does.
pub fn restart_vibrato(track: &mut Track) {
    track.vibrato_pitch = 0;
    start_lfo(&mut track.vibrato);
}

/// Gives a track's notes a vibrato, from now on.
///
/// The song's is a semitone wide at the most and has a delay. An effect's sets
/// in at once, and what is the delay of the others says how far it reaches.
pub fn set_vibrato(track: &mut Track, event: &SoundEvent) {
    work_out_lfo_step(&mut track.vibrato, event);
    if track.layer != Layer::Song {
        track.vibrato.delay = 0;
        track.vibrato_reach = event.ticks % SEMITONES;
    }
    restart_vibrato(track);
}

/// Ends a track's vibrato.
pub fn stop_vibrato(track: &mut Track) {
    track.vibrato.depth = 0;
    track.vibrato_pitch = 0;
}

/// Starts a track's tremolo from the full volume, as every new note does.
pub fn restart_tremolo(track: &mut Track) {
    start_lfo(&mut track.tremolo);
}

/// Gives a track's notes a tremolo, from now on.
pub fn set_tremolo(track: &mut Track, event: &SoundEvent) {
    work_out_lfo_step(&mut track.tremolo, event);
    restart_tremolo(track);
}

/// Ends a track's tremolo.
pub fn stop_tremolo(track: &mut Track) {
    track.tremolo.depth = 0;
    track.tremolo.level = 0;
}

/// Makes a track wander from side to side: a swing takes about one tick more
/// than `ticks`, an even number.
///
/// The first swing sets out from the middle and is half as long. A negative
/// depth starts it to the left. The longest swing, of 256 ticks, goes half as
/// far as the others.
pub fn set_pan_loop(track: &mut Track, ticks: u8, depth: i8) {
    const LONGEST: i32 = 256;
    let swing_base = (ticks as i32 + 1) & !1;
    let swing = if swing_base == 0 { 2 } else { swing_base };
    let far = if depth < 0 {
        -(depth as i32) - 1
    } else {
        depth as i32
    };
    let mut step = if swing == LONGEST {
        far
    } else {
        let value = far * 256 / (swing / 2);
        if value == 0 { 1 } else { value }
    };
    if depth < 0 {
        step = -step;
    }
    track.pan_loop = PanLoop {
        on: depth != 0,
        rate: swing as u8,
        timer: (swing / 2) as u8,
        step: step as i16,
        level: 0,
    };
}

/// Brings a wandering track back to its place, which is heard with its next
/// change of volume.
pub fn stop_pan_loop(track: &mut Track) {
    track.pan_loop.on = false;
    track.pan_loop.level = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(value: u8, ticks: u8, rate: u8, shape: u8) -> SoundEvent {
        SoundEvent {
            target: 0,
            kind: 9,
            value,
            ticks,
            rate,
            shape,
        }
    }

    #[test]
    fn work_out_lfo_step_matches_reference_math() {
        let mut lfo = Lfo::default();
        work_out_lfo_step(&mut lfo, &event(8, 0, 8, 0));
        assert_eq!(lfo.depth, 8);
        assert_eq!(lfo.rate, 8);
        // quarter = 8*256/8/4 = 64; step = 4*64 = 256.
        assert_eq!(lfo.step, 256);

        // Rate 0 counts as 256 steps.
        work_out_lfo_step(&mut lfo, &event(8, 0, 0, 0));
        assert_eq!(lfo.step, 4 * (8 * 256 / 256 / 4));

        // Tiny values never make a zero step.
        work_out_lfo_step(&mut lfo, &event(1, 0, 255, 0));
        assert_eq!(lfo.step, 4);
    }

    #[test]
    fn start_lfo_delay_growth_and_shape() {
        let mut lfo = Lfo {
            step: 256,
            delay: 5,
            rate: 10,
            shape: 0,
            ..Lfo::default()
        };
        start_lfo(&mut lfo);
        assert_eq!(lfo.growth, 7);
        assert_eq!(lfo.step_now, 64);
        assert_eq!(lfo.delay_left, 5);
        assert_eq!(lfo.timer, 10);
        assert_eq!(lfo.level, 0);

        let mut down = Lfo {
            step: 256,
            delay: 0,
            rate: 10,
            shape: LFO_DOWN,
            ..Lfo::default()
        };
        start_lfo(&mut down);
        assert_eq!(down.growth, 0);
        assert_eq!(down.step_now, -256);
    }

    #[test]
    fn pan_loop_directions_and_longest() {
        let mut track = Track::default();
        set_pan_loop(&mut track, 7, 10); // (7+1)&~1 = 8
        assert!(track.pan_loop.on);
        assert_eq!(track.pan_loop.rate, 8);
        assert_eq!(track.pan_loop.timer, 4);
        assert_eq!(track.pan_loop.step, 10 * 256 / 4);

        set_pan_loop(&mut track, 0, -5);
        assert_eq!(track.pan_loop.rate, 2);
        assert_eq!(track.pan_loop.timer, 1);
        assert_eq!(track.pan_loop.step, -4 * 256);

        set_pan_loop(&mut track, 255, 3);
        assert_eq!(track.pan_loop.rate, 0); // 256 wraps to 0 in u8
        assert_eq!(track.pan_loop.step, 3);

        set_pan_loop(&mut track, 8, 0);
        assert!(!track.pan_loop.on);
    }
}
