//! Pure-Rust Linux gamepad discovery and reading through the joydev
//! interface (`/dev/input/js*`). No libudev, evdev ioctl or C dependency is
//! used: devices are discovered by opening the standard js nodes and their
//! `js_event` stream is decoded safely. A controller slot is marked connected
//! only while its device is open, so the game's input layer ignores
//! disconnected controllers entirely.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use super::input::{ctl, set_controller, ControllerInput, CONTROLLERS};

const JS_DIR: &str = "/dev/input";
const EVENT_BYTES: usize = 8;
const JS_EVENT_BUTTON: u8 = 0x01;
const JS_EVENT_AXIS: u8 = 0x02;
const JS_EVENT_INIT: u8 = 0x80;

static ACTIVE: Mutex<[bool; CONTROLLERS]> = Mutex::new([false; CONTROLLERS]);
static NEXT_SEQ: AtomicU32 = AtomicU32::new(1);
static STARTED: OnceLock<()> = OnceLock::new();

fn next_seq() -> u32 {
    NEXT_SEQ.fetch_add(1, Ordering::Relaxed)
}

/// The joydev path of a controller slot.
#[must_use]
pub fn js_path(index: usize) -> PathBuf {
    PathBuf::from(format!("{JS_DIR}/js{index}"))
}

/// Decodes one 8-byte Linux `js_event` (`u32 time`, `i16 value`, `u8 type`,
/// `u8 number`).
#[must_use]
pub fn decode_js_event(bytes: &[u8; EVENT_BYTES]) -> (i16, u8, u8) {
    let value = i16::from_le_bytes([bytes[4], bytes[5]]);
    (value, bytes[6], bytes[7])
}

fn button_bit(number: u8) -> Option<u32> {
    let bit = match number {
        0 => ctl::SOUTH,
        1 => ctl::EAST,
        2 => ctl::WEST,
        3 => ctl::NORTH,
        4 => ctl::LB,
        5 => ctl::RB,
        6 => ctl::BACK,
        7 => ctl::MENU,
        9 => ctl::LS,
        10 => ctl::RS,
        _ => return None,
    };
    Some(bit)
}

fn set_direction(buttons: &mut u32, negative: u32, positive: u32, value: i16) {
    *buttons &= !(negative | positive);
    if value < 0 {
        *buttons |= negative;
    } else if value > 0 {
        *buttons |= positive;
    }
}

/// Applies one `js_event` to a controller snapshot. The init flag is treated
/// like a normal state report; button numbers follow Linux joydev ordering
/// for pads, and hat axes 6/7 become the four directions.
pub fn apply_js_event(input: &mut ControllerInput, value: i16, kind: u8, number: u8) {
    let event_type = kind & !JS_EVENT_INIT;
    match event_type {
        JS_EVENT_BUTTON => {
            if let Some(bit) = button_bit(number) {
                if value != 0 {
                    input.buttons |= bit;
                } else {
                    input.buttons &= !bit;
                }
            }
        }
        JS_EVENT_AXIS => {
            let axis = (value as f32 / 32767.0).clamp(-1.0, 1.0);
            match number {
                0 => input.lx = axis,
                1 => input.ly = axis,
                2 => input.rx = axis,
                3 => input.ry = axis,
                6 => set_direction(&mut input.buttons, ctl::LEFT, ctl::RIGHT, value),
                7 => set_direction(&mut input.buttons, ctl::UP, ctl::DOWN, value),
                _ => {}
            }
        }
        _ => {}
    }
}

fn lock_active() -> std::sync::MutexGuard<'static, [bool; CONTROLLERS]> {
    match ACTIVE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn reader_loop(index: usize, mut file: File, mut state: ControllerInput) {
    let mut bytes = [0u8; EVENT_BYTES];
    loop {
        match file.read_exact(&mut bytes) {
            Ok(()) => {
                let (value, kind, number) = decode_js_event(&bytes);
                apply_js_event(&mut state, value, kind, number);
                state.on = true;
                set_controller(index, state);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    if let Some(slot) = lock_active().get_mut(index) {
        *slot = false;
    }
    set_controller(index, ControllerInput::default());
}

fn scan_once() {
    for index in 0..CONTROLLERS {
        if lock_active().get(index).copied().unwrap_or(true) {
            continue;
        }
        let path = js_path(index);
        let Ok(file) = File::open(&path) else {
            continue;
        };
        {
            let mut active = lock_active();
            let Some(slot) = active.get_mut(index) else {
                continue;
            };
            if *slot {
                continue;
            }
            *slot = true;
        }
        let state = ControllerInput {
            on: true,
            seq: next_seq(),
            id: index as u64,
            ..ControllerInput::default()
        };
        set_controller(index, state);
        if thread::Builder::new()
            .name(format!("ct-gamepad-{index}"))
            .spawn(move || reader_loop(index, file, state))
            .is_err()
        {
            if let Some(slot) = lock_active().get_mut(index) {
                *slot = false;
            }
            set_controller(index, ControllerInput::default());
        }
    }
}

/// Starts gamepad discovery once. Devices already present are opened
/// immediately and hot-plugged devices are picked up by a small polling
/// thread. Set `CT_NO_GAMEPAD` to disable hardware discovery.
pub fn start() {
    STARTED.get_or_init(|| {
        if std::env::var_os("CT_NO_GAMEPAD").is_some() {
            return;
        }
        scan_once();
        let _ = thread::Builder::new()
            .name(String::from("ct-gamepad-scan"))
            .spawn(|| loop {
                thread::sleep(Duration::from_millis(300));
                scan_once();
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_event_bytes_decode_and_buttons_map() {
        let bytes = [0, 0, 0, 0, 1, 0, JS_EVENT_BUTTON, 0];
        assert_eq!(decode_js_event(&bytes), (1, JS_EVENT_BUTTON, 0));
        let mut input = ControllerInput::default();
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 0);
        assert_eq!(input.buttons & ctl::SOUTH, ctl::SOUTH);
        apply_js_event(&mut input, 0, JS_EVENT_BUTTON | JS_EVENT_INIT, 0);
        assert_eq!(input.buttons & ctl::SOUTH, 0);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 1);
        assert_eq!(input.buttons & ctl::EAST, ctl::EAST);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 2);
        assert_eq!(input.buttons & ctl::WEST, ctl::WEST);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 3);
        assert_eq!(input.buttons & ctl::NORTH, ctl::NORTH);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 4);
        assert_eq!(input.buttons & ctl::LB, ctl::LB);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 5);
        assert_eq!(input.buttons & ctl::RB, ctl::RB);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 6);
        assert_eq!(input.buttons & ctl::BACK, ctl::BACK);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 7);
        assert_eq!(input.buttons & ctl::MENU, ctl::MENU);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 9);
        assert_eq!(input.buttons & ctl::LS, ctl::LS);
        apply_js_event(&mut input, 1, JS_EVENT_BUTTON, 10);
        assert_eq!(input.buttons & ctl::RS, ctl::RS);
    }

    #[test]
    fn axes_map_sticks_and_hat_directions() {
        let mut input = ControllerInput::default();
        apply_js_event(&mut input, 32767, JS_EVENT_AXIS, 0);
        assert!((input.lx - 1.0).abs() < 1e-6);
        apply_js_event(&mut input, -32767, JS_EVENT_AXIS, 1);
        assert!((input.ly + 1.0).abs() < 1e-6);
        apply_js_event(&mut input, 16384, JS_EVENT_AXIS, 2);
        assert!((input.rx - 0.5).abs() < 0.001);
        apply_js_event(&mut input, -16384, JS_EVENT_AXIS, 3);
        assert!((input.ry + 0.5).abs() < 0.001);

        apply_js_event(&mut input, -32767, JS_EVENT_AXIS, 6);
        assert_eq!(input.buttons & ctl::LEFT, ctl::LEFT);
        assert_eq!(input.buttons & ctl::RIGHT, 0);
        apply_js_event(&mut input, 32767, JS_EVENT_AXIS, 6);
        assert_eq!(input.buttons & ctl::LEFT, 0);
        assert_eq!(input.buttons & ctl::RIGHT, ctl::RIGHT);
        apply_js_event(&mut input, 0, JS_EVENT_AXIS, 6);
        assert_eq!(input.buttons & (ctl::LEFT | ctl::RIGHT), 0);

        apply_js_event(&mut input, -32767, JS_EVENT_AXIS, 7);
        assert_eq!(input.buttons & ctl::UP, ctl::UP);
        apply_js_event(&mut input, 32767, JS_EVENT_AXIS, 7);
        assert_eq!(input.buttons & ctl::DOWN, ctl::DOWN);
        apply_js_event(&mut input, 0, JS_EVENT_AXIS, 7);
        assert_eq!(input.buttons & (ctl::UP | ctl::DOWN), 0);
    }
}
