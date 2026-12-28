//! Synthetic, data-free sound tables shared by the unit tests.

use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::data::sound_tables::{
    ECHO_FILTERS, ECHO_TAPS, EFFECT_PARTS, FIXED_INSTRUMENTS, NO_TRACK, SHORT_SONG_REQUESTS,
    SOUND_EFFECTS, SOUND_EFFECT_SETS, SOUND_INSTRUMENTS, SoundDrum, SoundEffect, SoundEvent,
    SoundEventKind, SoundInstrument, SoundRequestData, SoundSong, SoundTables,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());
static INSTALLED: OnceLock<()> = OnceLock::new();
static FALLBACK: OnceLock<SoundTables> = OnceLock::new();

/// Serializes tests that use the process-wide message bridge or driver tables,
/// and resets the game-side sound state at the start of each.
pub(crate) fn serial() -> MutexGuard<'static, ()> {
    let guard = match TEST_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    super::message::reset_game_for_test();
    super::sound_state::reset_for_test();
    guard
}

/// Installs the synthetic tables once and returns them.
pub(crate) fn ensure_tables() -> &'static SoundTables {
    INSTALLED.get_or_init(|| {
        let _ = super::install_tables(build_tables());
    });
    match super::tables() {
        Some(tables) => tables,
        None => FALLBACK.get_or_init(build_tables),
    }
}

fn event(
    kind: SoundEventKind,
    target: u32,
    value: u8,
    ticks: u8,
    rate: u8,
    shape: u8,
) -> SoundEvent {
    SoundEvent {
        target,
        kind: kind as u8,
        value,
        ticks,
        rate,
        shape,
    }
}

fn empty_effect() -> SoundEffect {
    SoundEffect {
        tracks: [NO_TRACK; EFFECT_PARTS],
        endless: 0,
    }
}

fn build_tables() -> SoundTables {
    // ---- events ----
    let mut events = Vec::new();
    // Index 0: the first event is an end.
    events.push(event(SoundEventKind::End, 0, 0, 0, 0, 0));
    // Program 1: a simple looping note/rest for driver and effect tests.
    let prog_note = events.len() as u32;
    events.push(event(SoundEventKind::Note, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Rest, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Jump, prog_note, 0, 0, 0, 0));
    // Program 4: commands, a two-pass loop, tie and notes.
    let prog_rich = events.len() as u32;
    events.push(event(SoundEventKind::Volume, 0, 100, 0, 0, 0));
    events.push(event(SoundEventKind::Pan, 0, 128, 0, 0, 0));
    events.push(event(SoundEventKind::Instrument, 0, 0, 0, 0, 0));
    events.push(event(SoundEventKind::Octave, 0, 48, 0, 0, 0));
    events.push(event(SoundEventKind::Attack, 0, 15, 0, 0, 0));
    events.push(event(SoundEventKind::Decay, 0, 0, 0, 0, 0));
    events.push(event(SoundEventKind::SustainLevel, 0, 7, 0, 0, 0));
    events.push(event(SoundEventKind::SustainRate, 0, 31, 0, 0, 0));
    events.push(event(SoundEventKind::LoopStart, 0, 2, 0, 0, 0));
    let loop_start = events.len() as u32;
    debug_assert_eq!(loop_start, prog_rich + 9);
    events.push(event(SoundEventKind::Note, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Tie, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Note, 0, 2, 4, 0, 0));
    events.push(event(SoundEventKind::Rest, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::LoopEnd, 0, 0, 0, 0, 0));
    events.push(event(SoundEventKind::End, 0, 0, 0, 0, 0));
    // Program for a short look-ahead test: note, tie, end.
    let prog_tie = events.len() as u32;
    events.push(event(SoundEventKind::Note, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Tie, 0, 0, 4, 0, 0));
    events.push(event(SoundEventKind::Jump, prog_tie, 0, 0, 0, 0));
    // Program that only ends.
    let prog_end = events.len() as u32;
    events.push(event(SoundEventKind::End, 0, 0, 0, 0, 0));

    // ---- songs ----
    let mut songs = vec![SoundSong::default(); 4];
    songs[0].tracks[0][0] = prog_note;
    songs[0].tracks[0][1] = prog_rich;
    songs[0].tracks[1][2] = prog_note;
    songs[0].samples[0] = 1;
    songs[0].drums[0] = SoundDrum {
        instrument: 0,
        note: 7,
        pan: 128,
        placed: 1,
    };
    songs[0].drums[1] = SoundDrum {
        instrument: 1,
        note: 2,
        pan: 64,
        placed: 0,
    };
    songs[0].volume = 0x60;
    songs[0].echo_length = 3;

    songs[1].tracks[0][0] = prog_note;
    songs[1].tracks[0][3] = prog_tie;
    songs[1].tracks[1][1] = prog_rich;
    songs[1].samples[0] = 2;
    songs[1].volume = 0x40;
    songs[1].echo_length = 1;

    // Song 2 has no tracks in either part.
    songs[2].volume = 0x50;
    songs[2].echo_length = 0;

    songs[3].tracks[0][0] = prog_note;
    songs[3].tracks[1][0] = prog_end;
    songs[3].volume = 0x60;
    songs[3].echo_length = 2;

    // ---- effects ----
    let mut effects = vec![empty_effect(); SOUND_EFFECT_SETS * SOUND_EFFECTS];
    effects[1] = SoundEffect {
        tracks: [prog_note, prog_rich],
        endless: 0,
    };
    effects[2] = SoundEffect {
        tracks: [prog_note, NO_TRACK],
        endless: 0,
    };
    effects[3] = empty_effect();
    effects[4] = SoundEffect {
        tracks: [prog_note, NO_TRACK],
        endless: 1,
    };
    effects[5] = SoundEffect {
        tracks: [prog_note, prog_tie],
        endless: 0,
    };
    // Battle set.
    effects[SOUND_EFFECTS + 1] = SoundEffect {
        tracks: [prog_note, NO_TRACK],
        endless: 0,
    };
    effects[SOUND_EFFECTS + 2] = SoundEffect {
        tracks: [prog_note, prog_note],
        endless: 0,
    };

    // ---- instruments and sample values ----
    let mut sample_values = vec![0i16; 400];
    // Pulse wave region starts at sample_values[0] so `start - SAMPLE_BEFORE`
    // points at the beginning; fill the 148-value pulse window with a pattern.
    for (i, value) in sample_values.iter_mut().take(148).enumerate() {
        *value = if (i % 64) < 32 { 12000 } else { -12000 };
    }
    for (i, value) in sample_values.iter_mut().skip(200).take(64).enumerate() {
        let wave = (i as i32 * 131) % 8000 - 4000;
        *value = wave as i16;
    }

    let mut instruments = vec![SoundInstrument::default(); SOUND_INSTRUMENTS];
    for instrument in instruments.iter_mut().take(FIXED_INSTRUMENTS) {
        instrument.start = 200;
        instrument.length = 32;
        instrument.loop_at = 16;
        instrument.tuning = 0;
        instrument.attack = 15;
        instrument.decay = 0;
        instrument.sustain_level = 7;
        instrument.sustain_rate = 31;
    }
    // Pulse instrument at FIXED_INSTRUMENTS.
    instruments[FIXED_INSTRUMENTS] = SoundInstrument {
        start: 1, // DriverStart copies from start - SAMPLE_BEFORE = 0
        length: super::driver::main::PULSE_LENGTH as u32,
        loop_at: 0,
        tuning: 0,
        attack: 15,
        decay: 0,
        sustain_level: 7,
        sustain_rate: 31,
    };
    for (index, instrument) in instruments
        .iter_mut()
        .enumerate()
        .skip(FIXED_INSTRUMENTS + 1)
    {
        instrument.start = 200 + ((index % 4) * 8) as u32;
        instrument.length = 16;
        instrument.loop_at = 8;
        instrument.tuning = 0;
        instrument.attack = 15;
        instrument.decay = 0;
        instrument.sustain_level = 7;
        instrument.sustain_rate = 31;
    }

    let note_pitches = vec![4096u16, 4340, 4598, 4871, 5162, 5470, 5795, 6140, 6505, 6890, 7300, 7733];
    let vibrato_ranges = vec![0u8, 0x20, 0x40, 0x60, 0x80, 0x20, 0x40, 0x60, 0x80, 0x20, 0x40, 0x60];
    let mut echo_filters = [[0i8; ECHO_TAPS]; ECHO_FILTERS];
    echo_filters[0] = [127, 0, 0, 0, 0, 0, 0, 0];
    echo_filters[1] = [64, 32, 16, 8, 4, 2, 1, 0];
    echo_filters[2] = [0, 0, 0, 0, 0, 0, 0, 0];
    echo_filters[3] = [-128, 0, 0, 0, 0, 0, 0, 0];

    let mut short_song_requests = vec![
        SoundRequestData {
            command: 0xFE,
            values: [0; 3],
        };
        SHORT_SONG_REQUESTS
    ];
    short_song_requests[0] = SoundRequestData {
        command: super::SOUND_SONG,
        values: [0, 0, 0],
    };

    SoundTables {
        events,
        songs,
        effects,
        instruments,
        sample_values,
        note_pitches,
        vibrato_ranges,
        echo_filters,
        short_song_requests,
    }
}
