//! `quick_save.c`: the quick save file and bringing it back.
//!
//! The file layout matches the reference: a [`QuickSave`] header with the saved
//! game, a [`StateHead`] with build/data prints and byte counts, then at the
//! next 16-byte boundary the build-specific game state and the sound state.
//! The snapshots themselves are supplied by [`QuickSaveHost`], mirroring the
//! `state_copy`/`state_take` boundary of `system/state.c`.

use crate::menu::save_files::{GAME_BYTES, bytes_to_game, game_to_bytes};
use crate::system::game::Game;
use crate::system::print::print_of;

pub const FILE_VERSION: u32 = 1;
pub const QUICKSAVE_BYTES: usize = 16 + GAME_BYTES;
pub const STATE_HEAD_BYTES: usize = 20;
pub const FILE_HEAD_BYTES: usize = QUICKSAVE_BYTES + STATE_HEAD_BYTES;
pub const STATE_AT: usize = FILE_HEAD_BYTES.div_ceil(16) * 16;
pub const QUICK_FILE: &str = "quick.sav";

const CHECK_AT: usize = 12;
const GAME_AT: usize = 16;
const FNV_OFFSET: u32 = 2_166_136_261;
const FNV_PRIME: u32 = 16_777_619;

/// What the quick-save orchestration asks of the running game.
pub trait QuickSaveHost {
    fn program_print(&self) -> u32;
    fn data_print(&self) -> u32;
    fn save_read(&mut self, name: &str, buffer: &mut [u8]) -> i32;
    fn save_write(&mut self, name: &str, data: &[u8]) -> bool;
    fn state_copy_size(&self) -> usize;
    fn state_copy(&mut self, copy: &mut [u8]) -> bool;
    fn state_take(&mut self, copy: &[u8]) -> bool;
    fn sound_state_size(&self) -> usize;
    fn sound_state_copy(&mut self, copy: &mut [u8]) -> bool;
    fn sound_state_unpack(&mut self, copy: &mut [u8]) -> bool;
    fn sound_state_take(&mut self, copy: Option<&[u8]>);
    fn current_game(&self) -> &Game;
    fn last_saved_place(&self) -> u8;
    /// Whether the party stands free and the place was noted into `game`.
    fn quick_note_place(&mut self, game: &mut Game) -> bool;
    fn data_language_now(&mut self);
    fn picture_came_back(&mut self);
    fn saved_games_read_again(&mut self);
    fn system_restart(&mut self);
    fn language_names_fit(&mut self, game: &mut Game);
    fn replace_game(&mut self, game: Game);
    fn set_last_saved_place(&mut self, place: u8);
    fn set_play_time_stopped(&mut self, stopped: bool);
    fn sound_mono(&mut self, mono: bool);
}

/// `QuickSave`: the saved game and its checksum.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickSave {
    pub version: u32,
    pub size: u32,
    pub check: u32,
    pub has_place: bool,
    pub last_saved_place: u8,
    pub game: Game,
}


/// `StateHead`: build identity and the snapshot sizes/checksum behind the header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StateHead {
    pub program: u32,
    pub data: u32,
    pub state_bytes: u32,
    pub sound_bytes: u32,
    pub print: u32,
}

/// `FileHead`: the quick save header and the snapshot head.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileHead {
    pub quick: QuickSave,
    pub state: StateHead,
}

fn put_u32(out: &mut [u8], at: usize, value: u32) {
    if let Some(slot) = out.get_mut(at..at + 4) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}

fn get_u32(bytes: &[u8], at: usize) -> u32 {
    let mut raw = [0u8; 4];
    if let Some(slot) = bytes.get(at..at + 4) {
        raw.copy_from_slice(slot);
    }
    u32::from_le_bytes(raw)
}

fn fnv_of(bytes: &[u8]) -> u32 {
    let mut sum = FNV_OFFSET;
    for &byte in bytes {
        sum = (sum ^ u32::from(byte)).wrapping_mul(FNV_PRIME);
    }
    sum
}

impl QuickSave {
    /// `sum_of`: the checksum covers the bytes behind `check`.
    #[must_use]
    pub fn sum_of(&self) -> u32 {
        let record = self.record_bytes();
        fnv_of(&record[CHECK_AT..])
    }

    #[must_use]
    pub fn record_bytes(&self) -> [u8; QUICKSAVE_BYTES] {
        let mut out = [0u8; QUICKSAVE_BYTES];
        put_u32(&mut out, 0, self.version);
        put_u32(&mut out, 4, self.size);
        put_u32(&mut out, 8, self.check);
        if let Some(slot) = out.get_mut(12) {
            *slot = u8::from(self.has_place);
        }
        if let Some(slot) = out.get_mut(13) {
            *slot = self.last_saved_place;
        }
        let game = game_to_bytes(&self.game);
        if let Some(slot) = out.get_mut(GAME_AT..GAME_AT + GAME_BYTES) {
            slot.copy_from_slice(&game);
        }
        out
    }
}

impl FileHead {
    #[must_use]
    pub fn head_bytes(&self) -> [u8; FILE_HEAD_BYTES] {
        let mut out = [0u8; FILE_HEAD_BYTES];
        let record = self.quick.record_bytes();
        out[..QUICKSAVE_BYTES].copy_from_slice(&record);
        put_u32(&mut out, QUICKSAVE_BYTES, self.state.program);
        put_u32(&mut out, QUICKSAVE_BYTES + 4, self.state.data);
        put_u32(&mut out, QUICKSAVE_BYTES + 8, self.state.state_bytes);
        put_u32(&mut out, QUICKSAVE_BYTES + 12, self.state.sound_bytes);
        put_u32(&mut out, QUICKSAVE_BYTES + 16, self.state.print);
        out
    }

    fn quick_sum(bytes: &[u8]) -> u32 {
        fnv_of(&bytes[CHECK_AT..QUICKSAVE_BYTES])
    }

    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != FILE_HEAD_BYTES {
            return None;
        }
        let quick = QuickSave {
            version: get_u32(bytes, 0),
            size: get_u32(bytes, 4),
            check: get_u32(bytes, 8),
            has_place: bytes.get(12).copied().unwrap_or(0) != 0,
            last_saved_place: bytes.get(13).copied().unwrap_or(0),
            game: bytes_to_game(bytes.get(GAME_AT..GAME_AT + GAME_BYTES)?)?,
        };
        let state = StateHead {
            program: get_u32(bytes, QUICKSAVE_BYTES),
            data: get_u32(bytes, QUICKSAVE_BYTES + 4),
            state_bytes: get_u32(bytes, QUICKSAVE_BYTES + 8),
            sound_bytes: get_u32(bytes, QUICKSAVE_BYTES + 12),
            print: get_u32(bytes, QUICKSAVE_BYTES + 16),
        };
        Some(Self { quick, state })
    }
}

/// The quick save manager: what is on disk, what is wanted, and the build prints.
#[derive(Clone, Debug)]
pub struct QuickSaveState {
    head: FileHead,
    head_raw: [u8; FILE_HEAD_BYTES],
    there: bool,
    same_build: bool,
    wanted: bool,
    program: u32,
    game_data: u32,
}

impl Default for QuickSaveState {
    fn default() -> Self {
        Self {
            head: FileHead::default(),
            head_raw: [0u8; FILE_HEAD_BYTES],
            there: false,
            same_build: false,
            wanted: false,
            program: 0,
            game_data: 0,
        }
    }
}

impl QuickSaveState {
    fn read_head(&mut self, host: &mut dyn QuickSaveHost) {
        self.head = FileHead::default();
        self.head_raw = [0u8; FILE_HEAD_BYTES];
        let mut buffer = [0u8; FILE_HEAD_BYTES];
        let bytes = host.save_read(QUICK_FILE, &mut buffer);
        self.there = false;
        self.same_build = false;
        if bytes == FILE_HEAD_BYTES as i32 {
            let valid = buffer.get(0..4).and_then(|_| FileHead::parse(&buffer)).is_some_and(|head| {
                head.quick.version == FILE_VERSION
                    && head.quick.size == QUICKSAVE_BYTES as u32
                    && head.quick.check == FileHead::quick_sum(&buffer)
            });
            if valid
                && let Some(head) = FileHead::parse(&buffer)
            {
                self.same_build = head.state.state_bytes != 0
                    && head.state.program == self.program
                    && head.state.data == self.game_data;
                self.head = head;
                self.head_raw = buffer;
                self.there = true;
            }
        }
    }

    /// `quick_save_start`: reads the file once and notes this build's prints.
    pub fn quick_save_start(&mut self, host: &mut dyn QuickSaveHost) {
        self.program = host.program_print();
        self.game_data = host.data_print();
        self.read_head(host);
    }

    /// `quick_save_game`: the saved game in the file, if there is a good one.
    #[must_use]
    pub fn quick_save_game(&self) -> Option<&Game> {
        if self.there { Some(&self.head.quick.game) } else { None }
    }

    fn note_game(&self, host: &mut dyn QuickSaveHost, quick: &mut QuickSave) {
        quick.version = FILE_VERSION;
        quick.size = QUICKSAVE_BYTES as u32;
        quick.last_saved_place = host.last_saved_place();
        quick.game = host.current_game().clone();
        quick.has_place = host.quick_note_place(&mut quick.game);
        quick.check = quick.sum_of();
    }

    fn make_file(&self, host: &mut dyn QuickSaveHost) -> Option<Vec<u8>> {
        let state = host.state_copy_size();
        let sound = host.sound_state_size();
        let mut file = vec![0u8; STATE_AT + state + sound];
        if !host.state_copy(file.get_mut(STATE_AT..STATE_AT + state)?) {
            return None;
        }
        let sound_written = if let Some(slot) = file.get_mut(STATE_AT + state..STATE_AT + state + sound) {
            host.sound_state_copy(slot)
        } else {
            false
        };
        let sound_bytes = if sound_written {
            sound
        } else {
            eprintln!("quick save: made without the sound");
            0
        };
        let mut quick = QuickSave::default();
        self.note_game(host, &mut quick);
        let state_head = StateHead {
            program: self.program,
            data: self.game_data,
            state_bytes: state as u32,
            sound_bytes: sound_bytes as u32,
            print: print_of(file.get(STATE_AT..STATE_AT + state + sound_bytes)?),
        };
        let head = FileHead {
            quick,
            state: state_head,
        };
        let head_bytes = head.head_bytes();
        file.get_mut(..FILE_HEAD_BYTES)?.copy_from_slice(&head_bytes);
        file.truncate(STATE_AT + state + sound_bytes);
        Some(file)
    }

    /// `quick_save_make`: writes the whole file over the one that is there.
    pub fn quick_save_make(&mut self, host: &mut dyn QuickSaveHost) -> bool {
        let Some(file) = self.make_file(host) else {
            eprintln!("quick save: {QUICK_FILE} could not be written");
            return false;
        };
        let mut written = host.save_write(QUICK_FILE, &file);
        if written {
            self.read_head(host);
            written = self.there && self.head_raw == file[..FILE_HEAD_BYTES];
        }
        if !written {
            eprintln!("quick save: {QUICK_FILE} could not be written");
        }
        written
    }

    /// `quick_save_can_load`.
    #[must_use]
    pub fn quick_save_can_load(&self) -> bool {
        self.there && (self.same_build || self.head.quick.has_place)
    }

    fn take_state(&self, host: &mut dyn QuickSaveHost, state: &[u8], mut sound: Option<&mut [u8]>) -> bool {
        if let Some(sound) = sound.as_deref_mut()
            && !host.sound_state_unpack(sound)
        {
            return false;
        }
        if !host.state_take(state) {
            return false;
        }
        host.data_language_now();
        host.picture_came_back();
        host.saved_games_read_again();
        host.sound_state_take(sound.map(|bytes| &*bytes));
        true
    }

    fn load_state(&self, host: &mut dyn QuickSaveHost) -> bool {
        let state = self.head.state.state_bytes as usize;
        let sound = self.head.state.sound_bytes as usize;
        let bytes = STATE_AT + state + sound;
        if sound != 0 && sound != host.sound_state_size() {
            return false;
        }
        let mut file = vec![0u8; bytes];
        let read = host.save_read(QUICK_FILE, &mut file);
        if read != bytes as i32
            || file.get(..FILE_HEAD_BYTES) != Some(&self.head_raw[..])
            || print_of(file.get(STATE_AT..STATE_AT + state + sound).unwrap_or(&[])) != self.head.state.print
        {
            return false;
        }
        let state_bytes = file.get(STATE_AT..STATE_AT + state).unwrap_or(&[]).to_vec();
        let sound_bytes = if sound != 0 {
            file.get_mut(STATE_AT + state..STATE_AT + state + sound)
        } else {
            None
        };
        self.take_state(host, &state_bytes, sound_bytes)
    }

    /// `quick_save_load`: loads the whole state, or asks for a restart at the saved place.
    pub fn quick_save_load(&mut self, host: &mut dyn QuickSaveHost) -> bool {
        if self.same_build && self.load_state(host) {
            return true;
        }
        if !self.there || !self.head.quick.has_place {
            return false;
        }
        self.wanted = true;
        host.system_restart();
        true
    }

    /// `quick_save_return`: once after the restart, puts the saved game in place.
    pub fn quick_save_return(&mut self, host: &mut dyn QuickSaveHost) -> bool {
        if !self.wanted {
            return false;
        }
        self.wanted = false;
        let mut game = self.head.quick.game.clone();
        host.language_names_fit(&mut game);
        let mono = game.settings.mono;
        host.replace_game(game);
        host.set_last_saved_place(self.head.quick.last_saved_place);
        host.set_play_time_stopped(false);
        host.sound_mono(mono);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Host {
        files: BTreeMap<String, Vec<u8>>,
        game: Game,
        last_saved: u8,
        has_place: bool,
        state: Vec<u8>,
        sound: Vec<u8>,
        sound_copy_ok: bool,
        sound_unpack_ok: bool,
        program: u32,
        data: u32,
        restarts: usize,
        calls: Vec<&'static str>,
        took_sound: bool,
    }

    impl Default for Host {
        fn default() -> Self {
            Self {
                files: BTreeMap::new(),
                game: Game {
                    money: 42,
                    ..Game::default()
                },
                last_saved: 1,
                has_place: true,
                state: vec![1, 2, 3, 4],
                sound: vec![5, 6],
                sound_copy_ok: true,
                sound_unpack_ok: true,
                program: 0x1234,
                data: 0x5678,
                restarts: 0,
                calls: Vec::new(),
                took_sound: false,
            }
        }
    }

    impl QuickSaveHost for Host {
        fn program_print(&self) -> u32 {
            self.program
        }
        fn data_print(&self) -> u32 {
            self.data
        }
        fn save_read(&mut self, name: &str, buffer: &mut [u8]) -> i32 {
            let Some(bytes) = self.files.get(name) else {
                return -1;
            };
            let count = bytes.len().min(buffer.len());
            buffer[..count].copy_from_slice(&bytes[..count]);
            count as i32
        }
        fn save_write(&mut self, name: &str, data: &[u8]) -> bool {
            self.files.insert(name.to_owned(), data.to_vec());
            true
        }
        fn state_copy_size(&self) -> usize {
            self.state.len()
        }
        fn state_copy(&mut self, copy: &mut [u8]) -> bool {
            copy.copy_from_slice(&self.state);
            self.calls.push("state_copy");
            true
        }
        fn state_take(&mut self, copy: &[u8]) -> bool {
            if copy != self.state.as_slice() {
                return false;
            }
            self.calls.push("state_take");
            true
        }
        fn sound_state_size(&self) -> usize {
            self.sound.len()
        }
        fn sound_state_copy(&mut self, copy: &mut [u8]) -> bool {
            if !self.sound_copy_ok {
                return false;
            }
            copy.copy_from_slice(&self.sound);
            true
        }
        fn sound_state_unpack(&mut self, copy: &mut [u8]) -> bool {
            if !self.sound_unpack_ok || copy != self.sound.as_slice() {
                return false;
            }
            self.calls.push("sound_unpack");
            true
        }
        fn sound_state_take(&mut self, copy: Option<&[u8]>) {
            self.calls.push("sound_take");
            self.took_sound = copy.is_some();
        }
        fn current_game(&self) -> &Game {
            &self.game
        }
        fn last_saved_place(&self) -> u8 {
            self.last_saved
        }
        fn quick_note_place(&mut self, game: &mut Game) -> bool {
            if self.has_place {
                game.arrival.x = 7;
                game.arrival.y = 9;
            }
            self.has_place
        }
        fn data_language_now(&mut self) {
            self.calls.push("data_language");
        }
        fn picture_came_back(&mut self) {
            self.calls.push("picture");
        }
        fn saved_games_read_again(&mut self) {
            self.calls.push("saved_games");
        }
        fn system_restart(&mut self) {
            self.restarts += 1;
        }
        fn language_names_fit(&mut self, game: &mut Game) {
            game.names[0][0] = b'A';
        }
        fn replace_game(&mut self, game: Game) {
            self.game = game;
        }
        fn set_last_saved_place(&mut self, place: u8) {
            self.last_saved = place;
        }
        fn set_play_time_stopped(&mut self, stopped: bool) {
            if !stopped {
                self.calls.push("play_time");
            }
        }
        fn sound_mono(&mut self, mono: bool) {
            self.calls.push(if mono { "mono_on" } else { "mono_off" });
        }
    }

    #[test]
    fn missing_file_and_bad_checksum_are_absent() {
        let mut state = QuickSaveState::default();
        let mut host = Host::default();
        state.quick_save_start(&mut host);
        assert!(state.quick_save_game().is_none());
        assert!(!state.quick_save_can_load());
        assert!(!state.quick_save_load(&mut host));

        let mut bad = vec![0u8; FILE_HEAD_BYTES];
        bad[0..4].copy_from_slice(&FILE_VERSION.to_le_bytes());
        bad[4..8].copy_from_slice(&(QUICKSAVE_BYTES as u32).to_le_bytes());
        host.files.insert(QUICK_FILE.to_owned(), bad);
        state.quick_save_start(&mut host);
        assert!(state.quick_save_game().is_none());
    }

    #[test]
    fn make_load_fallback_and_return_follow_the_reference() {
        let mut state = QuickSaveState::default();
        let mut host = Host::default();
        state.quick_save_start(&mut host);
        assert!(state.quick_save_make(&mut host));
        let file = host.files.get(QUICK_FILE).cloned().expect("file");
        assert_eq!(file.len(), STATE_AT + host.state.len() + host.sound.len());
        assert_eq!(file.len(), 1856 + 4 + 2);
        let head = FileHead::parse(&file[..FILE_HEAD_BYTES]).expect("head");
        assert_eq!(head.quick.version, FILE_VERSION);
        assert_eq!(head.quick.size, QUICKSAVE_BYTES as u32);
        assert_eq!(head.quick.check, head.quick.sum_of());
        assert!(head.quick.has_place);
        assert_eq!(head.quick.game.arrival.x, 7);
        assert_eq!(head.state.state_bytes, 4);
        assert_eq!(head.state.sound_bytes, 2);
        assert_eq!(head.state.program, 0x1234);
        assert_eq!(state.quick_save_game().map(|game| game.money), Some(42));
        assert!(state.quick_save_can_load());
        assert!(state.quick_save_load(&mut host));
        assert!(host.calls.contains(&"sound_unpack"));
        assert!(host.calls.contains(&"state_take"));
        assert!(host.calls.contains(&"sound_take"));
        assert!(host.took_sound);

        host.program = 9;
        state.quick_save_start(&mut host);
        assert!(state.quick_save_can_load());
        assert!(state.quick_save_load(&mut host));
        assert_eq!(host.restarts, 1);
        assert!(state.quick_save_return(&mut host));
        assert_eq!(host.game.names[0][0], b'A');
        assert_eq!(host.last_saved, 1);
        assert!(host.calls.contains(&"play_time"));
        assert!(!state.quick_save_return(&mut host));
        assert!(state.quick_save_load(&mut host));
        host.sound_unpack_ok = false;
        assert!(state.quick_save_load(&mut host));
        assert_eq!(host.restarts, 3);

        host.has_place = false;
        state.quick_save_start(&mut host);
        assert!(state.quick_save_make(&mut host));
        host.program = 10;
        state.quick_save_start(&mut host);
        assert!(!state.quick_save_can_load());
        assert!(!state.quick_save_load(&mut host));
    }

    #[test]
    fn sound_copy_failure_keeps_state_only_file() {
        let mut state = QuickSaveState::default();
        let mut host = Host {
            sound_copy_ok: false,
            ..Host::default()
        };
        state.quick_save_start(&mut host);
        assert!(state.quick_save_make(&mut host));
        let file = host.files.get(QUICK_FILE).cloned().expect("file");
        assert_eq!(file.len(), STATE_AT + host.state.len());
        let head = FileHead::parse(&file[..FILE_HEAD_BYTES]).expect("head");
        assert_eq!(head.state.sound_bytes, 0);
    }
}
