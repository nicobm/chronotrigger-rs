//! Pause bookkeeping for the sound program (`sound_state.h/.c`).
//!
//! The reference serializes the sound program's memory group into quick saves
//! through `system/state.c`. That memory-group bridge is not ported yet; this
//! module keeps the atomic pause bookkeeping used by the driver
//! (`sound_state_hold` / `sound_state_take_up`) and documents the deferred
//! snapshot part rather than faking it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// No message has this number.
pub const NEVER_HELD: u32 = 0x10000;

static HELD_FOR: AtomicU32 = AtomicU32::new(NEVER_HELD);
static WAITS: AtomicBool = AtomicBool::new(false);

/// The message that has paused the sound program (`sound_state_hold`).
pub fn sound_state_hold(number: u16) {
    HELD_FOR.store(NEVER_HELD, Ordering::SeqCst);
    // The driver's snapshot copy belongs to the deferred quick-save bridge.
    HELD_FOR.store(number as u32, Ordering::SeqCst);
}

/// The sound program has taken up the state (`sound_state_take_up`).
pub fn sound_state_take_up() {
    WAITS.store(false, Ordering::SeqCst);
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
    HELD_FOR.store(NEVER_HELD, Ordering::SeqCst);
    WAITS.store(false, Ordering::SeqCst);
}
