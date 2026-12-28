//! Pure-Rust real-time audio output over `oxisound-pulse` (PulseAudio or
//! PipeWire's pipewire-pulse). The game's sound driver runs at the native
//! `NSHVC_SOUND_FINE_HZ` stream rate (96,120 Hz, 3 fine frames per 32,040 Hz
//! frame) and the server resamples to the device rate, as the native engine
//! does.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use oxisound::{OutputStream, OxiSoundError, StreamConfig};
use oxisound_pulse::{PulseDevice, PulseDeviceRole};

use crate::GAME_TITLE;

pub const SOUND_HZ: u32 = 32_040;
pub const SOUND_FINE: u32 = 3;
pub const SOUND_FINE_HZ: u32 = SOUND_HZ * SOUND_FINE;
pub const SOUND_TICK_HZ: u32 = 190;
/// Frames of 32,040 Hz between music-code ticks (190.5 ticks/s rounded like
/// the engine's audio-thread cadence).
const FRAMES_PER_TICK: f64 = SOUND_HZ as f64 / 190.5;
/// 128 native frames per mix call, the engine's largest chunk.
const MIX_FRAMES: usize = 128;
const FINE_CHUNK: usize = MIX_FRAMES * SOUND_FINE as usize;

/// Source of the game's sound on the audio thread.
pub trait AudioSource: Send + 'static {
    /// `mix_fine` from `sound.h`: adds stereo fine frames (`lr.len()/2`).
    fn mix_fine(&mut self, lr: &mut [f32]);
    /// `sound_tick`: receives game messages and updates the answer.
    fn tick(&mut self);
}

impl AudioSource for crate::sound::driver::SoundDriver {
    fn mix_fine(&mut self, lr: &mut [f32]) {
        let fine_frames = (lr.len() / 2) as u32;
        self.sound_mix(lr, fine_frames);
    }

    fn tick(&mut self) {
        self.sound_tick();
    }
}

fn open_stream() -> Result<oxisound_pulse::PulseOutputStream, OxiSoundError> {
    let device = PulseDevice::open_default(PulseDeviceRole::Sink, GAME_TITLE)?;
    let config = StreamConfig::builder()
        .sample_rate(SOUND_FINE_HZ)
        .channels(2)
        .buffer_size(512)
        .buffer_capacity_secs(0.08)
        .build();
    device.open_output_concrete(config)
}

/// Starts the pure-Rust PulseAudio output thread. Returns false (silently)
/// when audio is disabled or no server is reachable; the game then runs
/// silently without losing its message queue (callers still tick the source
/// themselves if needed).
pub fn start_audio(mut source: Box<dyn AudioSource>, paused: Arc<AtomicBool>) -> bool {
    if std::env::var_os("CT_NO_AUDIO").is_some() {
        return false;
    }
    let Ok(mut stream) = open_stream() else {
        return false;
    };
    let _ = std::thread::Builder::new()
        .name(String::from("chrono-trigger-audio"))
        .spawn(move || {
            let mut buf = [0.0f32; FINE_CHUNK * 2];
            let mut tick_accum = 0.0f64;
            loop {
                if paused.load(Ordering::Relaxed) {
                    buf.fill(0.0);
                } else {
                    buf.fill(0.0);
                    source.mix_fine(&mut buf);
                }
                // Run the music-code tick at its cadence, independent of the
                // server ring so a slow device never loses requests.
                tick_accum += MIX_FRAMES as f64;
                while tick_accum >= FRAMES_PER_TICK {
                    tick_accum -= FRAMES_PER_TICK;
                    source.tick();
                }
                loop {
                    match stream.write(&buf) {
                        Ok(()) => break,
                        Err(OxiSoundError::Overrun(_)) => {
                            std::thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => return,
                    }
                }
            }
        });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_rates_match_native_engine_constants() {
        assert_eq!(SOUND_HZ, 32_040);
        assert_eq!(SOUND_FINE, 3);
        assert_eq!(SOUND_FINE_HZ, 96_120);
        assert_eq!(FINE_CHUNK, 384);
    }
}
