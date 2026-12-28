//! Typed sound tables (`native/ct/src/data/sound_tables.h` and
//! `sound_tables.c`), parsed once from `game.dat`.

use super::cursor::{DataRecord, Reader};
use super::format::{Data, DataError};

pub const FIXED_INSTRUMENTS: usize = 9;
pub const INSTRUMENT_PULSE: u8 = 16;
pub const INSTRUMENT_OF_SONG: u8 = 32;
pub const SOUND_SAMPLES: usize = 62;
pub const SOUND_INSTRUMENTS: usize = FIXED_INSTRUMENTS + 1 + SOUND_SAMPLES;

pub const SONG_TRACKS: usize = 8;
pub const SONG_PARTS: usize = 2;
pub const SONG_SAMPLES: usize = 16;
pub const SONG_DRUMS: usize = 12;
pub const SOUND_EFFECT_SETS: usize = 2;
pub const SOUND_EFFECTS: usize = 256;
pub const EFFECT_PARTS: usize = 2;
pub const SEMITONES: usize = 12;
pub const ECHO_FILTERS: usize = 4;
pub const ECHO_TAPS: usize = 8;
pub const SHORT_SONG_REQUESTS: usize = 16;
pub const SAMPLE_BEFORE: usize = 1;
pub const SAMPLE_AFTER: usize = 3;
pub const NO_TRACK: u32 = 0xFFFF_FFFF;
pub const FIRST_EVENT_IS_AN_END: u32 = 0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SoundEventKind {
    #[default]
    Note = 0,
    Tie = 1,
    Rest = 2,
    End = 3,
    Volume = 4,
    VolumeFade = 5,
    Pan = 6,
    PanFade = 7,
    Slide = 8,
    Vibrato = 9,
    VibratoOff = 10,
    Tremolo = 11,
    TremoloOff = 12,
    PanLoop = 13,
    PanLoopOff = 14,
    NoiseRate = 15,
    NoiseRateStep = 16,
    Noise = 17,
    PitchMod = 18,
    Echo = 19,
    Octave = 20,
    OctaveStep = 21,
    Transpose = 22,
    TransposeStep = 23,
    Detune = 24,
    Instrument = 25,
    Attack = 26,
    Decay = 27,
    SustainLevel = 28,
    SustainRate = 29,
    EnvelopeReset = 30,
    LoopStart = 31,
    LoopEnd = 32,
    SlurOn = 33,
    SlurOff = 34,
    RollOn = 35,
    RollOff = 36,
    Length = 37,
    EffectTrack = 38,
    Tempo = 39,
    TempoFade = 40,
    EchoVolume = 41,
    EchoVolumeFade = 42,
    SongVolume = 43,
    JumpOnPass = 44,
    Jump = 45,
    EchoFeedback = 46,
    EchoFilter = 47,
    Mark = 48,
    JumpAtLevel = 49,
    Percussion = 50,
    Expression = 51,
}

impl SoundEventKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Note,
            1 => Self::Tie,
            2 => Self::Rest,
            3 => Self::End,
            4 => Self::Volume,
            5 => Self::VolumeFade,
            6 => Self::Pan,
            7 => Self::PanFade,
            8 => Self::Slide,
            9 => Self::Vibrato,
            10 => Self::VibratoOff,
            11 => Self::Tremolo,
            12 => Self::TremoloOff,
            13 => Self::PanLoop,
            14 => Self::PanLoopOff,
            15 => Self::NoiseRate,
            16 => Self::NoiseRateStep,
            17 => Self::Noise,
            18 => Self::PitchMod,
            19 => Self::Echo,
            20 => Self::Octave,
            21 => Self::OctaveStep,
            22 => Self::Transpose,
            23 => Self::TransposeStep,
            24 => Self::Detune,
            25 => Self::Instrument,
            26 => Self::Attack,
            27 => Self::Decay,
            28 => Self::SustainLevel,
            29 => Self::SustainRate,
            30 => Self::EnvelopeReset,
            31 => Self::LoopStart,
            32 => Self::LoopEnd,
            33 => Self::SlurOn,
            34 => Self::SlurOff,
            35 => Self::RollOn,
            36 => Self::RollOff,
            37 => Self::Length,
            38 => Self::EffectTrack,
            39 => Self::Tempo,
            40 => Self::TempoFade,
            41 => Self::EchoVolume,
            42 => Self::EchoVolumeFade,
            43 => Self::SongVolume,
            44 => Self::JumpOnPass,
            45 => Self::Jump,
            46 => Self::EchoFeedback,
            47 => Self::EchoFilter,
            48 => Self::Mark,
            49 => Self::JumpAtLevel,
            50 => Self::Percussion,
            51 => Self::Expression,
            _ => Self::End,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundEvent {
    pub target: u32,
    pub kind: u8,
    pub value: u8,
    pub ticks: u8,
    pub rate: u8,
    pub shape: u8,
}

impl SoundEvent {
    #[must_use]
    pub const fn kind(&self) -> SoundEventKind {
        SoundEventKind::from_u8(self.kind)
    }
}

impl DataRecord for SoundEvent {
    const SIZE: usize = 12;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let target = reader.u32()?;
        let kind = reader.u8()?;
        let value = reader.u8()?;
        let ticks = reader.u8()?;
        let rate = reader.u8()?;
        let shape = reader.u8()?;
        reader.skip(3)?;
        Some(Self {
            target,
            kind,
            value,
            ticks,
            rate,
            shape,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundDrum {
    pub instrument: u8,
    pub note: u8,
    pub pan: u8,
    pub placed: u8,
}

impl DataRecord for SoundDrum {
    const SIZE: usize = 4;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            instrument: reader.u8()?,
            note: reader.u8()?,
            pan: reader.u8()?,
            placed: reader.u8()?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundSong {
    pub tracks: [[u32; SONG_TRACKS]; SONG_PARTS],
    pub samples: [u8; SONG_SAMPLES],
    pub drums: [SoundDrum; SONG_DRUMS],
    pub volume: u8,
    pub echo_length: u8,
}

impl Default for SoundSong {
    fn default() -> Self {
        Self {
            tracks: [[NO_TRACK; SONG_TRACKS]; SONG_PARTS],
            samples: [0; SONG_SAMPLES],
            drums: [SoundDrum::default(); SONG_DRUMS],
            volume: 0,
            echo_length: 0,
        }
    }
}

impl DataRecord for SoundSong {
    const SIZE: usize = 132;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let mut tracks = [[NO_TRACK; SONG_TRACKS]; SONG_PARTS];
        for part in &mut tracks {
            for track in part {
                *track = reader.u32()?;
            }
        }
        let samples = reader.array::<SONG_SAMPLES>()?;
        let mut drums = [SoundDrum::default(); SONG_DRUMS];
        for drum in &mut drums {
            *drum = SoundDrum::read(reader)?;
        }
        let volume = reader.u8()?;
        let echo_length = reader.u8()?;
        reader.skip(2)?;
        Some(Self {
            tracks,
            samples,
            drums,
            volume,
            echo_length,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundEffect {
    pub tracks: [u32; EFFECT_PARTS],
    pub endless: u8,
}

impl DataRecord for SoundEffect {
    const SIZE: usize = 12;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let tracks = [reader.u32()?, reader.u32()?];
        let endless = reader.u8()?;
        reader.skip(3)?;
        Some(Self { tracks, endless })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundInstrument {
    pub start: u32,
    pub length: u32,
    pub loop_at: u32,
    pub tuning: u16,
    pub attack: u8,
    pub decay: u8,
    pub sustain_level: u8,
    pub sustain_rate: u8,
}

impl DataRecord for SoundInstrument {
    const SIZE: usize = 20;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let start = reader.u32()?;
        let length = reader.u32()?;
        let loop_at = reader.u32()?;
        let tuning = reader.u16()?;
        let attack = reader.u8()?;
        let decay = reader.u8()?;
        let sustain_level = reader.u8()?;
        let sustain_rate = reader.u8()?;
        reader.skip(2)?;
        Some(Self {
            start,
            length,
            loop_at,
            tuning,
            attack,
            decay,
            sustain_level,
            sustain_rate,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundRequestData {
    pub command: u8,
    pub values: [u8; 3],
}

impl DataRecord for SoundRequestData {
    const SIZE: usize = 4;

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let command = reader.u8()?;
        let values = reader.array::<3>()?;
        Some(Self { command, values })
    }
}

/// All tables used by the sound driver and synthesizer, loaded once at startup.
#[derive(Clone, Debug)]
pub struct SoundTables {
    pub events: Vec<SoundEvent>,
    pub songs: Vec<SoundSong>,
    pub effects: Vec<SoundEffect>,
    pub instruments: Vec<SoundInstrument>,
    pub sample_values: Vec<i16>,
    pub note_pitches: Vec<u16>,
    pub vibrato_ranges: Vec<u8>,
    pub echo_filters: [[i8; ECHO_TAPS]; ECHO_FILTERS],
    pub short_song_requests: Vec<SoundRequestData>,
}

impl SoundTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        let events = data.records::<SoundEvent>("sound_events", 0)?;
        let songs = data.records::<SoundSong>("sound_songs", 0)?;
        let effects = data.records::<SoundEffect>(
            "sound_effects",
            (SOUND_EFFECT_SETS * SOUND_EFFECTS) as u32,
        )?;
        let instruments = data.records::<SoundInstrument>(
            "sound_instruments",
            SOUND_INSTRUMENTS as u32,
        )?;
        let sample_values = data.records::<i16>("sound_sample_values", 0)?;
        let note_pitches = data.records::<u16>("note_pitches", SEMITONES as u32)?;
        let vibrato_ranges = data
            .section_bytes("vibrato_ranges", 1, SEMITONES as u32)?
            .0
            .to_vec();
        let (filter_bytes, _) = data.section_bytes(
            "sound_echo_filters",
            ECHO_TAPS,
            ECHO_FILTERS as u32,
        )?;
        let mut echo_filters = [[0i8; ECHO_TAPS]; ECHO_FILTERS];
        let mut reader = Reader::new(filter_bytes);
        for filter in &mut echo_filters {
            for tap in filter.iter_mut() {
                *tap = reader.i8().ok_or(DataError::WrongShape {
                    name: String::from("sound_echo_filters"),
                    expected: ECHO_TAPS,
                    found: ECHO_TAPS,
                    expected_count: ECHO_FILTERS as u32,
                    found_count: 0,
                })?;
            }
        }
        let short_song_requests =
            data.records::<SoundRequestData>("short_song_requests", SHORT_SONG_REQUESTS as u32)?;

        Ok(Self {
            events,
            songs,
            effects,
            instruments,
            sample_values,
            note_pitches,
            vibrato_ranges,
            echo_filters,
            short_song_requests,
        })
    }

    #[must_use]
    pub fn song(&self, number: usize) -> Option<&SoundSong> {
        self.songs.get(number)
    }

    #[must_use]
    pub fn effect(&self, set: usize, number: usize) -> Option<&SoundEffect> {
        self.effects.get(set * SOUND_EFFECTS + number)
    }

    #[must_use]
    pub fn event(&self, index: usize) -> Option<&SoundEvent> {
        self.events.get(index)
    }

    #[must_use]
    pub fn instrument(&self, index: usize) -> Option<&SoundInstrument> {
        self.instruments.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_file(sections: &[(&str, u32, u32, u32, &[u8])]) -> Vec<u8> {
        use super::super::format::{ALIGNMENT, FILE_HEADER_BYTES, FORMAT, MAGIC, NAME_BYTES, SECTION_HEADER_BYTES};
        let head = FILE_HEADER_BYTES + sections.len() * SECTION_HEADER_BYTES;
        let first = head.div_ceil(ALIGNMENT) * ALIGNMENT;
        let mut total = first;
        let mut body = Vec::new();
        let mut table = Vec::new();
        for &(name, language, element, count, data) in sections {
            let mut name_bytes = [0u8; NAME_BYTES];
            let n = name.len().min(NAME_BYTES - 1);
            name_bytes[..n].copy_from_slice(&name.as_bytes()[..n]);
            table.extend_from_slice(&name_bytes);
            table.extend_from_slice(&language.to_le_bytes());
            table.extend_from_slice(&element.to_le_bytes());
            table.extend_from_slice(&count.to_le_bytes());
            table.extend_from_slice(&(total as u32).to_le_bytes());
            table.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
            let pad = (ALIGNMENT - data.len() % ALIGNMENT) % ALIGNMENT;
            body.extend(std::iter::repeat_n(0u8, pad));
            total += data.len() + pad;
        }
        let mut file = Vec::new();
        file.extend_from_slice(&MAGIC);
        file.extend_from_slice(&FORMAT.to_le_bytes());
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        file.extend_from_slice(&(total as u32).to_le_bytes());
        file.extend_from_slice(&table);
        file.resize(first, 0);
        file.extend_from_slice(&body);
        file
    }

    fn sound_fixture() -> Vec<u8> {
        // Build all sections SoundTables::load expects with minimal counts.
        let event = [0u8; 12];
        let mut song = [0u8; 132];
        song[64..80].fill(0x11);
        for word in song[0..64].as_chunks_mut::<4>().0 {
            word.copy_from_slice(&NO_TRACK.to_le_bytes());
        }
        let effect = [0u8; 12];
        let effects = effect.repeat(SOUND_EFFECT_SETS * SOUND_EFFECTS);
        let mut instrument = [0u8; 20];
        instrument[12..14].copy_from_slice(&0x1234u16.to_le_bytes());
        let instruments = instrument.repeat(SOUND_INSTRUMENTS);
        let sample_values: Vec<u8> = [100i16, -100]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let note_pitches: Vec<u8> = [4096u16; SEMITONES]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect();
        let echo = [0u8; 32];
        let requests = [0u8; 64];
        // Leak the temporary buffers so the slice table can borrow them for the test.
        let leaked: &'static mut Vec<Vec<u8>> = Box::leak(Box::new(vec![
            event.to_vec(),
            song.to_vec(),
            effects,
            instruments,
            sample_values,
            note_pitches,
            vec![0u8; SEMITONES],
            echo.to_vec(),
            requests.to_vec(),
        ]));
        let names = [
            ("sound_events", 12u32, 1u32),
            ("sound_songs", 132, 1),
            ("sound_effects", 12, (SOUND_EFFECT_SETS * SOUND_EFFECTS) as u32),
            ("sound_instruments", 20, SOUND_INSTRUMENTS as u32),
            ("sound_sample_values", 2, 2),
            ("note_pitches", 2, SEMITONES as u32),
            ("vibrato_ranges", 1, SEMITONES as u32),
            ("sound_echo_filters", 8, ECHO_FILTERS as u32),
            ("short_song_requests", 4, SHORT_SONG_REQUESTS as u32),
        ];
        let sections: Vec<(&str, u32, u32, u32, &[u8])> = names
            .iter()
            .zip(leaked.iter())
            .map(|(&(name, element, count), data)| {
                (name, 0u32, element, count, data.as_slice())
            })
            .collect();
        build_file(&sections)
    }

    #[test]
    fn loads_sound_tables_from_fixture() {
        let data = Data::from_bytes(sound_fixture()).expect("fixture");
        let tables = SoundTables::load(&data).expect("sound tables");
        assert_eq!(tables.events.len(), 1);
        assert_eq!(tables.songs.len(), 1);
        assert_eq!(tables.effects.len(), SOUND_EFFECT_SETS * SOUND_EFFECTS);
        assert_eq!(tables.instruments.len(), SOUND_INSTRUMENTS);
        assert_eq!(tables.instruments[0].tuning, 0x1234);
        assert_eq!(tables.sample_values, vec![100, -100]);
        assert_eq!(tables.note_pitches, vec![4096; SEMITONES]);
    }

    #[test]
    fn record_sizes_match_c_static_asserts() {
        assert_eq!(SoundEvent::SIZE, 12);
        assert_eq!(SoundSong::SIZE, 132);
        assert_eq!(SoundEffect::SIZE, 12);
        assert_eq!(SoundInstrument::SIZE, 20);
        assert_eq!(SoundRequestData::SIZE, 4);
    }
}
