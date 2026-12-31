//! Pure-Rust real-time audio output over `oxisound-pulse` (PulseAudio or
//! PipeWire's pipewire-pulse). The game's sound driver runs at the native
//! `NSHVC_SOUND_FINE_HZ` stream rate (96,120 Hz, 3 fine frames per 32,040 Hz
//! frame) and the server resamples to the device rate, as the native engine
//! does.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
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

/// Recent audio diagnostic lines kept in memory for startup failure reports.
const AUDIO_DEBUG_HISTORY_LIMIT: usize = 96;

static AUDIO_DEBUG_HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
static AUDIO_STATUS: OnceLock<Mutex<Option<Result<String, String>>>> = OnceLock::new();

/// Records an audio diagnostic line for the startup failure report and, when
/// `CT_AUDIO_DEBUG` is set, also prints it to `stderr`.
pub(crate) fn audio_debug(args: std::fmt::Arguments<'_>) {
    let line = args.to_string();
    if let Ok(mut history) = AUDIO_DEBUG_HISTORY.lock() {
        if history.len() >= AUDIO_DEBUG_HISTORY_LIMIT {
            history.remove(0);
        }
        history.push(line.clone());
    }
    if std::env::var_os("CT_AUDIO_DEBUG").is_some() {
        eprintln!("[audio] {line}");
    }
}

/// Returns the recent audio diagnostic history (oldest first, bounded).
pub(crate) fn recent_audio_debug() -> Vec<String> {
    AUDIO_DEBUG_HISTORY
        .lock()
        .map_or_else(|_| Vec::new(), |history| history.clone())
}

fn audio_status_cell() -> &'static Mutex<Option<Result<String, String>>> {
    AUDIO_STATUS.get_or_init(|| Mutex::new(None))
}

fn store_audio_status(status: Result<String, String>) -> Result<String, String> {
    if let Ok(mut cell) = audio_status_cell().lock() {
        *cell = Some(status.clone());
    }
    status
}

fn audio_description() -> String {
    format!(
        "PipeWire/PulseAudio via oxisound-pulse ({} Hz stereo)",
        SOUND_FINE_HZ
    )
}

/// Result of opening the pure-Rust PulseAudio output, cached after the first
/// probe or start. `Err("disabled by CT_NO_AUDIO")` means audio was turned off
/// by the environment; any other error is the concrete backend failure.
pub fn audio_status() -> Result<String, String> {
    if let Ok(cell) = audio_status_cell().lock()
        && let Some(status) = cell.as_ref()
    {
        return status.clone();
    }
    if std::env::var_os("CT_NO_AUDIO").is_some() {
        return store_audio_status(Err(String::from("disabled by CT_NO_AUDIO")));
    }
    audio_debug(format_args!(
        "audio open: XDG_RUNTIME_DIR={} PULSE_SERVER={}",
        std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("<unset>")),
        std::env::var("PULSE_SERVER").unwrap_or_else(|_| String::from("<unset>"))
    ));
    match open_stream() {
        Ok(stream) => {
            drop(stream);
            audio_debug(format_args!("audio probe: stream opened at {} Hz", SOUND_FINE_HZ));
            store_audio_status(Ok(audio_description()))
        }
        Err(error) => {
            audio_debug(format_args!("audio probe failed: {error}"));
            store_audio_status(Err(format!("oxisound-pulse: {error}")))
        }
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

/// Starts the pure-Rust PulseAudio output thread. Returns false when audio is
/// disabled or no server is reachable; the game then runs silently without
/// losing its message queue (callers still tick the source themselves if
/// needed).
pub fn start_audio(mut source: Box<dyn AudioSource>, paused: Arc<AtomicBool>) -> bool {
    if std::env::var_os("CT_NO_AUDIO").is_some() {
        audio_debug(format_args!("audio disabled by CT_NO_AUDIO"));
        let _ = store_audio_status(Err(String::from("disabled by CT_NO_AUDIO")));
        return false;
    }
    audio_debug(format_args!(
        "audio start: opening default PulseAudio/PipeWire sink (XDG_RUNTIME_DIR={})",
        std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("<unset>"))
    ));
    let mut stream = match open_stream() {
        Ok(stream) => stream,
        Err(error) => {
            audio_debug(format_args!("audio open failed: {error}"));
            let _ = store_audio_status(Err(format!("oxisound-pulse: {error}")));
            return false;
        }
    };
    let spawned = std::thread::Builder::new()
        .name(String::from("chrono-trigger-audio"))
        .spawn(move || {
            audio_debug(format_args!("audio thread started"));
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
                        Err(error) => {
                            audio_debug(format_args!("audio stream write failed: {error}"));
                            return;
                        }
                    }
                }
            }
        });
    match spawned {
        Ok(_) => {
            let _ = store_audio_status(Ok(audio_description()));
            true
        }
        Err(error) => {
            audio_debug(format_args!("audio thread spawn failed: {error}"));
            let _ = store_audio_status(Err(format!("audio thread: {error}")));
            false
        }
    }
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
