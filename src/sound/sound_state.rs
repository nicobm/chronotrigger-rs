//! The sound program's state on its way to the game and back
//! (`sound_state.h/.c`): pause bookkeeping and the quick-save snapshot of the
//! audio-thread driver and synthesizer.
//!
//! In the C native game the snapshot copies a linker memory group and packs
//! the pointers in it for a quick-save file. The safe Rust port owns the same
//! state in typed structs; [`SoundStateHost`] captures and restores the sound
//! program through `state_codec`, a deterministic typed byte encoding with no
//! pointers to relocate. The game-side orchestration below keeps the
//! reference's order, message numbering, outlook record and pause handshake.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::message::{
    SoundMessage, SoundMessageKind, SoundOutlook, sound_expect, sound_messages_sent,
    sound_outlook_now, sound_send,
};
use super::song_play::sound_play_anew;
use super::driver::SoundDriver;
use super::state_codec::{decode_driver, encode_driver};

/// No message has this number (`NEVER_HELD`).
pub const NEVER_HELD: u32 = 0x10000;

/// Bytes of the game-side [`SoundOutlook`] record in front of the snapshot.
pub const OUTLOOK_BYTES: usize = 16;

/// The audio-side sound program that a quick-save snapshot reads and writes.
///
/// The reference calls `state_group_read`/`state_group_write` and the pointer
/// pack/unpack helpers on the raw linker group. The Rust port passes the typed
/// driver and synthesizer state through this boundary instead.
pub trait SoundStateHost {
    /// Size in bytes of one packed sound-program snapshot.
    fn sound_state_group_size(&self) -> usize;
    /// Copies the current sound program state into `copy` in file form.
    fn sound_state_group_read(&mut self, copy: &mut [u8]);
    /// Restores the sound program state from packed `copy`; false if corrupt.
    fn sound_state_group_write(&mut self, copy: &[u8]) -> bool;
    /// Converts the snapshot for a file (`state_group_pack`).
    fn sound_state_group_pack(&mut self, copy: &mut [u8]) -> bool;
    /// Converts a file snapshot back (`state_group_unpack`); false if corrupt.
    fn sound_state_group_unpack(&mut self, copy: &mut [u8]) -> bool;
}

impl SoundStateHost for SoundDriver {
    fn sound_state_group_size(&self) -> usize {
        encode_driver(self).len()
    }

    fn sound_state_group_read(&mut self, copy: &mut [u8]) {
        let bytes = encode_driver(self);
        if copy.len() == bytes.len() {
            copy.copy_from_slice(&bytes);
        }
    }

    fn sound_state_group_write(&mut self, copy: &[u8]) -> bool {
        let Some(driver) = decode_driver(copy) else {
            return false;
        };
        *self = driver;
        true
    }

    fn sound_state_group_pack(&mut self, copy: &mut [u8]) -> bool {
        copy.len() == encode_driver(self).len()
    }

    fn sound_state_group_unpack(&mut self, copy: &mut [u8]) -> bool {
        decode_driver(copy).is_some()
    }
}

static HELD_FOR: AtomicU32 = AtomicU32::new(NEVER_HELD);
static WAITS: AtomicBool = AtomicBool::new(false);
static HELD: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static TO_TAKE_UP: Mutex<Option<Vec<u8>>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn outlook_bytes(outlook: &SoundOutlook) -> [u8; OUTLOOK_BYTES] {
    let answer = outlook.answer;
    [
        answer.taken as u8,
        (answer.taken >> 8) as u8,
        answer.song,
        answer.voices,
        answer.mark,
        answer.volume,
        answer.fade_left,
        answer.lines,
        outlook.loaded,
        outlook.kept,
        outlook.kept_mark,
        outlook.kept_voices,
        outlook.set,
        outlook.wanted_set,
        outlook.unused[0],
        outlook.unused[1],
    ]
}

fn outlook_from_bytes(bytes: &[u8]) -> Option<SoundOutlook> {
    let b = bytes.get(..OUTLOOK_BYTES)?;
    Some(SoundOutlook {
        answer: super::message::SoundAnswer {
            taken: u16::from_le_bytes([b[0], b[1]]),
            song: b[2],
            voices: b[3],
            mark: b[4],
            volume: b[5],
            fade_left: b[6],
            lines: b[7],
        },
        loaded: b[8],
        kept: b[9],
        kept_mark: b[10],
        kept_voices: b[11],
        set: b[12],
        wanted_set: b[13],
        unused: [b[14], b[15]],
    })
}

/// `sound_state_start`: clears both snapshot slots.
pub fn sound_state_start() {
    *lock(&HELD) = None;
    *lock(&TO_TAKE_UP) = None;
    HELD_FOR.store(NEVER_HELD, Ordering::SeqCst);
    WAITS.store(false, Ordering::SeqCst);
}

/// `sound_state_hold`: the sound program paused for this message; keep where
/// it stood until the game saves or takes it up.
pub fn sound_state_hold(host: &mut dyn SoundStateHost, number: u16) {
    HELD_FOR.store(NEVER_HELD, Ordering::SeqCst);
    let size = host.sound_state_group_size();
    let mut copy = vec![0u8; size];
    host.sound_state_group_read(&mut copy);
    *lock(&HELD) = Some(copy);
    HELD_FOR.store(u32::from(number), Ordering::SeqCst);
}

/// `sound_state_take_up`: the sound program goes back to the state the game
/// put in [`TO_TAKE_UP`], and no longer waits for it.
pub fn sound_state_take_up(host: &mut dyn SoundStateHost) {
    let copy = lock(&TO_TAKE_UP).clone();
    if let Some(copy) = copy {
        let _ = host.sound_state_group_write(&copy);
    }
    WAITS.store(false, Ordering::SeqCst);
}

/// `sound_state_size`: the game's outlook plus one sound-program snapshot.
#[must_use]
pub fn sound_state_size(host: &dyn SoundStateHost) -> usize {
    OUTLOOK_BYTES + host.sound_state_group_size()
}

/// `sound_state_copy`: writes the outlook and the held sound state into the
/// quick-save buffer. False when the held state is not for the last message
/// sent, or the packed state does not fit.
pub fn sound_state_copy(host: &mut dyn SoundStateHost, state: &mut [u8]) -> bool {
    let outlook = sound_outlook_now();
    if HELD_FOR.load(Ordering::SeqCst) != u32::from(sound_messages_sent()) {
        return false;
    }
    let size = sound_state_size(host);
    if state.len() < size {
        return false;
    }
    let Some(held) = lock(&HELD).as_ref().cloned() else {
        return false;
    };
    if held.len() != host.sound_state_group_size() {
        return false;
    }
    let Some(out_at) = state.get_mut(..OUTLOOK_BYTES) else {
        return false;
    };
    out_at.copy_from_slice(&outlook_bytes(&outlook));
    let Some(snapshot) = state.get_mut(OUTLOOK_BYTES..size) else {
        return false;
    };
    snapshot.copy_from_slice(&held);
    host.sound_state_group_pack(snapshot)
}

/// `sound_state_unpack`: converts a file's sound snapshot back for the current
/// build; false when the snapshot is not good.
pub fn sound_state_unpack(host: &mut dyn SoundStateHost, state: &mut [u8]) -> bool {
    let size = sound_state_size(host);
    let Some(snapshot) = state.get_mut(OUTLOOK_BYTES..size) else {
        return false;
    };
    host.sound_state_group_unpack(snapshot)
}

/// `sound_state_take`: gives the sound program a loaded snapshot to go on
/// from. With no state, or while one is still waiting to be taken up, the
/// last song simply begins anew.
pub fn sound_state_take(host: &mut dyn SoundStateHost, state: Option<&[u8]>) {
    if state.is_none() || WAITS.load(Ordering::SeqCst) {
        sound_play_anew();
        return;
    }
    let Some(state) = state else {
        sound_play_anew();
        return;
    };
    let size = sound_state_size(host);
    let Some(copy) = state.get(..size) else {
        sound_play_anew();
        return;
    };
    let Some(outlook) = outlook_from_bytes(copy) else {
        sound_play_anew();
        return;
    };
    let snapshot = copy.get(OUTLOOK_BYTES..size).map(<[u8]>::to_vec);
    let Some(snapshot) = snapshot else {
        sound_play_anew();
        return;
    };
    *lock(&TO_TAKE_UP) = Some(snapshot);
    WAITS.store(true, Ordering::SeqCst);
    sound_send(SoundMessage::new(SoundMessageKind::TakeUp));
    sound_expect(outlook);
}

/// The message number the held state belongs to (`NEVER_HELD` if none).
#[must_use]
pub fn held_for() -> u32 {
    HELD_FOR.load(Ordering::SeqCst)
}

/// Whether a taken-up state still waits for the sound program.
#[must_use]
pub fn waits() -> bool {
    WAITS.load(Ordering::SeqCst)
}

#[cfg(test)]
pub(crate) fn reset_for_test() {
    *lock(&HELD) = None;
    *lock(&TO_TAKE_UP) = None;
    HELD_FOR.store(NEVER_HELD, Ordering::SeqCst);
    WAITS.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::message::sound_bus;
    use crate::sound::test_support::{ensure_tables, serial};
    use crate::sound::{SOUND_FULL, SOUND_NO_SONG, sound_outlook_now, sound_send};

    fn driver_with_state() -> SoundDriver {
        ensure_tables();
        let mut driver = SoundDriver::new();
        driver.song.mark = 7;
        driver.song.volume = 0x40;
        driver.song.tracks[2].pitch = 0x12_3456;
        driver.song.tracks[2].noise = true;
        driver.mix.loud = true;
        driver.mix.volumes[0].level = 0x8000;
        driver.song_level = 9;
        driver.effect_noise_rate = 3;
        driver.pulse_wave[5] = 1234;
        driver.synth.synth_main_volume(0.375);
        driver.last_message = 12;
        driver.frames_left = 345;
        driver.news = true;
        driver
    }

    #[test]
    fn driver_state_codec_round_trips_and_rejects_corruption() {
        let _guard = serial();
        let driver = driver_with_state();
        let bytes = encode_driver(&driver);
        assert!(bytes.len() > 100_000);
        let decoded = decode_driver(&bytes).expect("round trip");
        assert_eq!(encode_driver(&decoded), bytes);
        assert_eq!(decoded.song.mark, 7);
        assert_eq!(decoded.song.tracks[2].pitch, 0x12_3456);
        assert_eq!(decoded.pulse_wave[5], 1234);
        assert!(decoded.mix.loud);
        assert!(decoded.news);
        assert!(decode_driver(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode_driver(&bytes[..10]).is_none());
    }

    #[test]
    fn hold_copy_and_take_up_follow_the_reference_handshake() {
        let _guard = serial();
        sound_state_start();
        let mut driver = driver_with_state();
        // One message sent, so the held state can belong to it.
        sound_send(SoundMessage::new(SoundMessageKind::Start));
        let sent = sound_messages_sent();
        sound_state_hold(&mut driver, sent);
        assert_eq!(held_for(), u32::from(sent));
        let size = sound_state_size(&driver);
        let mut file = vec![0u8; size];
        assert!(sound_state_copy(&mut driver, &mut file));
        let outlook = sound_outlook_now();
        assert_eq!(&file[..OUTLOOK_BYTES], &outlook_bytes(&outlook));
        assert!(sound_state_unpack(&mut driver, &mut file));

        // Change the live driver, take the snapshot, then take it up: the
        // audio side goes back to where it stood when it paused.
        driver.song.mark = 99;
        driver.mix.loud = false;
        let before = encode_driver(&driver);
        sound_state_take(&mut driver, Some(&file));
        assert!(waits());
        assert_eq!(driver.song.mark, 99);
        sound_state_take_up(&mut driver);
        assert_eq!(driver.song.mark, 7);
        assert!(driver.mix.loud);
        assert_ne!(encode_driver(&driver), before);
        assert!(!waits());

        // A newer message that has not paused the sound makes copy fail.
        sound_send(SoundMessage::new(SoundMessageKind::Start));
        let mut other = vec![0u8; size];
        assert!(!sound_state_copy(&mut driver, &mut other));
    }

    #[test]
    fn take_sends_take_up_expects_outlook_and_then_writes_on_take_up() {
        let _guard = serial();
        sound_state_start();
        let mut driver = driver_with_state();
        sound_send(SoundMessage::new(SoundMessageKind::Start));
        let sent = sound_messages_sent();
        sound_state_hold(&mut driver, sent);
        let size = sound_state_size(&driver);
        let mut file = vec![0u8; size];
        assert!(sound_state_copy(&mut driver, &mut file));
        let expected = sound_outlook_now();
        let saved_bytes = file.clone();
        sound_bus().clear_queue();

        driver.song.mark = 55;
        sound_state_take(&mut driver, Some(&saved_bytes));
        assert!(waits());
        assert_eq!(super::sound_outlook_now(), expected);
        let message = sound_bus().receive().expect("TakeUp message");
        assert_eq!(message.kind, SoundMessageKind::TakeUp);
        // Waiting state suppresses a second take: it restarts the song instead.
        sound_state_take(&mut driver, Some(&saved_bytes));
        let restart = sound_bus().receive().expect("restart messages");
        assert_eq!(restart.kind, SoundMessageKind::Pause);
        sound_state_take_up(&mut driver);
        assert!(!waits());
        assert_eq!(driver.song.mark, 7);
        assert_ne!(driver.song.mark, 55);

        // No state at all also plays the last song anew.
        sound_bus().clear_queue();
        sound_state_take(&mut driver, None);
        let first = sound_bus().receive().expect("pause off");
        assert_eq!(first.kind, SoundMessageKind::Pause);
        assert_eq!(first.value, 0);
    }

    #[test]
    fn unpack_rejects_truncated_and_corrupt_snapshots() {
        let _guard = serial();
        sound_state_start();
        let mut driver = driver_with_state();
        sound_send(SoundMessage::new(SoundMessageKind::Start));
        let sent = sound_messages_sent();
        sound_state_hold(&mut driver, sent);
        let size = sound_state_size(&driver);
        let mut valid = vec![0u8; size];
        assert!(sound_state_copy(&mut driver, &mut valid));
        assert!(sound_state_unpack(&mut driver, &mut valid));
        let mut short = vec![0u8; OUTLOOK_BYTES + 4];
        assert!(!sound_state_unpack(&mut driver, &mut short));
        let len = valid.len();
        let last = valid[len - 1];
        valid[len - 1] = 0xff;
        assert_ne!(last, 0xff);
        // The last encoded field is the driver's `news` bool; 0xff is not a bool.
        let mut driver2 = SoundDriver::new();
        assert!(!sound_state_unpack(&mut driver2, &mut valid));
        assert_eq!(SOUND_FULL, 0xFF);
        assert_eq!(SOUND_NO_SONG, 0xFF);
    }
}
