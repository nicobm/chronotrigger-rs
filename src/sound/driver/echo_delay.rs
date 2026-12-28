//! How long the echo takes to come back (`driver/echo_delay.c`).

use super::main::SoundDriver;

impl SoundDriver {
    /// Gives the echo another length, 0 to 15 times 16 ms; 0 is a single frame.
    ///
    /// What is on its way in it is still heard, at its own time.
    pub fn set_echo_delay(&mut self, length: u8) {
        const FRAMES: u32 = 512;
        if length != self.mix.echo_length {
            self.mix.echo_length = length;
            self.synth.synth_echo_length(length as u32 * FRAMES);
        }
    }
}
