//! The audio thread side of the runtime.
//!
//! `RuntimeAudio` owns the shared [`SoundDriver`] that the game thread reaches
//! through the message bus and that `platform::audio` mixes to the device. It
//! also implements [`SoundStateHost`] so quick-save snapshots can read and
//! restore the driver state safely.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::platform::audio::{self, AudioSource};
use crate::sound::driver::SoundDriver;
use crate::sound::sound_state::SoundStateHost;

fn lock_driver(driver: &Mutex<SoundDriver>) -> MutexGuard<'_, SoundDriver> {
    match driver.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

struct AudioSourceHandle(Arc<Mutex<SoundDriver>>);

impl AudioSource for AudioSourceHandle {
    fn mix_fine(&mut self, lr: &mut [f32]) {
        let fine_frames = (lr.len() / 2) as u32;
        lock_driver(&self.0).sound_mix(lr, fine_frames);
    }

    fn tick(&mut self) {
        lock_driver(&self.0).sound_tick();
    }
}

/// The owned sound driver and the audio-thread controls.
pub struct RuntimeAudio {
    driver: Arc<Mutex<SoundDriver>>,
    paused: Arc<AtomicBool>,
    started: bool,
}

impl Default for RuntimeAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeAudio {
    #[must_use]
    pub fn new() -> Self {
        Self {
            driver: Arc::new(Mutex::new(SoundDriver::new())),
            paused: Arc::new(AtomicBool::new(false)),
            started: false,
        }
    }

    /// Starts the PulseAudio/PipeWire output thread if it is not already
    /// running. Returns false when audio is disabled or the device failed.
    pub fn start(&mut self) -> bool {
        if self.started {
            return true;
        }
        let started = audio::start_audio(
            Box::new(AudioSourceHandle(self.driver.clone())),
            self.paused.clone(),
        );
        self.started = started;
        started
    }

    #[must_use]
    pub fn started(&self) -> bool {
        self.started
    }

    /// Sets the audio-thread hold without stopping the device.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    /// One music-code tick. This is used in silent mode or by tests; the
    /// audio thread ticks the driver itself once started. Without an output
    /// device the driver still advances one silent 60 Hz frame so fades,
    /// scripted waits and music state do not stall.
    pub fn tick(&self) {
        const FINE_PER_FRAME: usize = crate::platform::audio::SOUND_FINE_HZ as usize / 60;
        let mut driver = lock_driver(&self.driver);
        driver.sound_tick();
        let mut silent = [0.0f32; 2 * FINE_PER_FRAME];
        driver.sound_mix(&mut silent, FINE_PER_FRAME as u32);
    }

    /// Mixes fine frames into `lr` in silent mode or for a headless mix.
    pub fn mix_fine(&self, lr: &mut [f32]) {
        let fine_frames = (lr.len() / 2) as u32;
        lock_driver(&self.driver).sound_mix(lr, fine_frames);
    }

    /// Locks the driver for a subsystem that needs its state directly.
    pub fn lock_driver(&self) -> MutexGuard<'_, SoundDriver> {
        lock_driver(&self.driver)
    }
}

impl SoundStateHost for RuntimeAudio {
    fn sound_state_group_size(&self) -> usize {
        lock_driver(&self.driver).sound_state_group_size()
    }

    fn sound_state_group_read(&mut self, copy: &mut [u8]) {
        lock_driver(&self.driver).sound_state_group_read(copy);
    }

    fn sound_state_group_write(&mut self, copy: &[u8]) -> bool {
        lock_driver(&self.driver).sound_state_group_write(copy)
    }

    fn sound_state_group_pack(&mut self, copy: &mut [u8]) -> bool {
        lock_driver(&self.driver).sound_state_group_pack(copy)
    }

    fn sound_state_group_unpack(&mut self, copy: &mut [u8]) -> bool {
        lock_driver(&self.driver).sound_state_group_unpack(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_mixes_ticks_and_round_trips_sound_state() {
        let mut audio = RuntimeAudio::new();
        audio.tick();
        let mut lr = [0.0f32; 64];
        audio.mix_fine(&mut lr);
        assert!(lr.iter().all(|value| value.is_finite()));
        audio.set_paused(true);
        assert!(!audio.started());
        let size = audio.sound_state_group_size();
        assert!(size > 0);
        let mut copy = vec![0u8; size];
        audio.sound_state_group_read(&mut copy);
        assert!(audio.sound_state_group_pack(&mut copy));
        assert!(audio.sound_state_group_unpack(&mut copy));
        assert!(audio.sound_state_group_write(&copy));
        let mut reread = vec![0u8; size];
        audio.sound_state_group_read(&mut reread);
        assert_eq!(reread, copy);
    }
}
