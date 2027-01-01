//! Pure-Rust Linux gamepad discovery and reading.
//!
//! Modern Linux exposes gamepads through evdev (`/dev/input/event*`) with
//! sysfs capability flags; older or joydev-driven pads also appear as
//! `/dev/input/js*`. Both are read with safe `std::fs`/`std::thread` code: no
//! libudev, ioctl or C dependency is used. Evdev is preferred when a gamepad
//! event node is present, otherwise joydev is used. A controller slot is
//! marked connected only while its device is open, so disconnected pads are
//! ignored by the game's input layer.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;

use super::input::{ctl, set_controller, ControllerInput, CONTROLLERS};

const INPUT_DIR: &str = "/dev/input";
const SYS_INPUT_DIR: &str = "/sys/class/input";
const EVENT_NAMES: usize = 32;
const JS_EVENT_BYTES: usize = 8;
const EVDEV_EVENT_BYTES: usize = 24;
const JS_EVENT_BUTTON: u8 = 0x01;
const JS_EVENT_AXIS: u8 = 0x02;
const JS_EVENT_INIT: u8 = 0x80;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const BTN_GAMEPAD: u16 = 0x130;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Backend {
    #[default]
    None,
    Joydev,
    Evdev,
}

#[derive(Clone, Default)]
struct Slot {
    path: Option<PathBuf>,
    backend: Backend,
}

const SLOT_EMPTY: Slot = Slot {
    path: None,
    backend: Backend::None,
};

static SLOTS: Mutex<[Slot; CONTROLLERS]> = Mutex::new([SLOT_EMPTY; CONTROLLERS]);
static NEXT_SEQ: AtomicU32 = AtomicU32::new(1);
static STARTED: OnceLock<()> = OnceLock::new();

fn lock_slots() -> MutexGuard<'static, [Slot; CONTROLLERS]> {
    match SLOTS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn next_seq() -> u32 {
    NEXT_SEQ.fetch_add(1, Ordering::Relaxed)
}

/// The joydev path of a controller slot.
#[must_use]
pub fn js_path(index: usize) -> PathBuf {
    PathBuf::from(format!("{INPUT_DIR}/js{index}"))
}

/// The evdev path of an event node.
#[must_use]
pub fn evdev_path(number: usize) -> PathBuf {
    PathBuf::from(format!("{INPUT_DIR}/event{number}"))
}

/// Decodes one 8-byte Linux `js_event` (`u32 time`, `i16 value`, `u8 type`,
/// `u8 number`).
#[must_use]
pub fn decode_js_event(bytes: &[u8; JS_EVENT_BYTES]) -> (i16, u8, u8) {
    let value = i16::from_le_bytes([bytes[4], bytes[5]]);
    (value, bytes[6], bytes[7])
}

/// Decodes one 64-bit Linux `input_event` (`timeval`, `u16 type`, `u16 code`,
/// `i32 value`).
#[must_use]
pub fn decode_evdev_event(bytes: &[u8; EVDEV_EVENT_BYTES]) -> (u16, u16, i32) {
    let kind = u16::from_le_bytes([bytes[16], bytes[17]]);
    let code = u16::from_le_bytes([bytes[18], bytes[19]]);
    let value = i32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (kind, code, value)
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

fn evdev_button_bit(code: u16) -> Option<u32> {
    let bit = match code {
        0x130 => ctl::SOUTH,
        0x131 => ctl::EAST,
        0x132 => ctl::WEST,
        0x133 => ctl::NORTH,
        0x136 => ctl::LB,
        0x137 => ctl::RB,
        0x13a => ctl::BACK,
        0x13b => ctl::MENU,
        0x13d => ctl::LS,
        0x13e => ctl::RS,
        0x220 => ctl::UP,
        0x221 => ctl::DOWN,
        0x222 => ctl::LEFT,
        0x223 => ctl::RIGHT,
        _ => return None,
    };
    Some(bit)
}

fn axis_unit(value: i32, range: i32) -> f32 {
    if range <= 0 {
        0.0
    } else {
        (value as f32 / range as f32).clamp(-1.0, 1.0)
    }
}

/// Applies one evdev event to a controller snapshot. Only the standard Linux
/// gamepad key/abs codes are mapped; unrelated event nodes are filtered out
/// during discovery.
pub fn apply_evdev_event(input: &mut ControllerInput, kind: u16, code: u16, value: i32) {
    match kind {
        EV_KEY => {
            if let Some(bit) = evdev_button_bit(code) {
                if value != 0 {
                    input.buttons |= bit;
                } else {
                    input.buttons &= !bit;
                }
            }
        }
        EV_ABS => match code {
            ABS_X => input.lx = axis_unit(value, 32767),
            ABS_Y => input.ly = axis_unit(value, 32767),
            0x03 => input.rx = axis_unit(value, 32767),
            0x04 => input.ry = axis_unit(value, 32767),
            0x10 => set_direction(&mut input.buttons, ctl::LEFT, ctl::RIGHT, value as i16),
            0x11 => set_direction(&mut input.buttons, ctl::UP, ctl::DOWN, value as i16),
            0x09 => input.lt = axis_unit(value, if value > 255 { 32767 } else { 255 }).clamp(0.0, 1.0),
            0x0a => input.rt = axis_unit(value, if value > 255 { 32767 } else { 255 }).clamp(0.0, 1.0),
            _ => {}
        },
        _ => {}
    }
}

/// Parses a Linux sysfs bitmap (`capabilities/key` or `abs`) and checks one
/// bit. Sysfs prints the highest 64-bit word first and the lowest word last.
#[must_use]
pub fn bitmap_has_bit(text: &str, bit: usize) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let index = bit / 64;
    let shift = bit % 64;
    if words.is_empty() || words.len() <= index {
        return false;
    }
    let Some(token) = words.get(words.len() - 1 - index) else {
        return false;
    };
    u64::from_str_radix(token, 16).is_ok_and(|word| (word >> shift) & 1 != 0)
}

fn capability_file(number: usize, name: &str) -> Option<String> {
    let path = Path::new(SYS_INPUT_DIR)
        .join(format!("event{number}"))
        .join("device")
        .join("capabilities")
        .join(name);
    fs::read_to_string(path).ok()
}

fn is_evdev_gamepad(number: usize) -> bool {
    let Some(keys) = capability_file(number, "key") else {
        return false;
    };
    let Some(axes) = capability_file(number, "abs") else {
        return false;
    };
    bitmap_has_bit(&keys, usize::from(BTN_GAMEPAD))
        && bitmap_has_bit(&axes, usize::from(ABS_X))
        && bitmap_has_bit(&axes, usize::from(ABS_Y))
}

fn path_used(path: &Path) -> bool {
    lock_slots()
        .iter()
        .any(|slot| slot.path.as_deref() == Some(path))
}

fn free_slot() -> Option<usize> {
    lock_slots().iter().position(|slot| slot.path.is_none())
}

fn release_slot(index: usize, path: &Path) -> bool {
    let mut slots = lock_slots();
    let Some(slot) = slots.get_mut(index) else {
        return false;
    };
    if slot.path.as_deref() != Some(path) {
        return false;
    }
    *slot = Slot::default();
    true
}

fn open_device(index: usize, path: PathBuf, backend: Backend) -> bool {
    let Ok(file) = File::open(&path) else {
        return false;
    };
    {
        let mut slots = lock_slots();
        let Some(slot) = slots.get_mut(index) else {
            return false;
        };
        if slot.path.is_some() {
            return false;
        }
        *slot = Slot {
            path: Some(path.clone()),
            backend,
        };
    }
    let id = match backend {
        Backend::Evdev => 0x1000_0000,
        _ => 0,
    } | index as u64;
    let state = ControllerInput {
        on: true,
        seq: next_seq(),
        id,
        ..ControllerInput::default()
    };
    set_controller(index, state);
    let path_for_thread = path.clone();
    let spawned = thread::Builder::new()
        .name(format!("ct-gamepad-{index}"))
        .spawn(move || reader_loop(index, path_for_thread, file, state, backend))
        .is_ok();
    if !spawned && release_slot(index, &path) {
        set_controller(index, ControllerInput::default());
    }
    spawned
}

fn reader_loop(
    index: usize,
    path: PathBuf,
    mut file: File,
    mut state: ControllerInput,
    backend: Backend,
) {
    let size = match backend {
        Backend::Evdev => EVDEV_EVENT_BYTES,
        _ => JS_EVENT_BYTES,
    };
    let mut bytes = [0u8; EVDEV_EVENT_BYTES];
    loop {
        match file.read_exact(&mut bytes[..size]) {
            Ok(()) => {
                match backend {
                    Backend::Evdev => {
                        let mut event = [0u8; EVDEV_EVENT_BYTES];
                        event.copy_from_slice(&bytes[..EVDEV_EVENT_BYTES]);
                        let (kind, code, value) = decode_evdev_event(&event);
                        apply_evdev_event(&mut state, kind, code, value);
                    }
                    _ => {
                        let mut event = [0u8; JS_EVENT_BYTES];
                        event.copy_from_slice(&bytes[..JS_EVENT_BYTES]);
                        let (value, kind, number) = decode_js_event(&event);
                        apply_js_event(&mut state, value, kind, number);
                    }
                }
                state.on = true;
                set_controller(index, state);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    if release_slot(index, &path) {
        set_controller(index, ControllerInput::default());
    }
}

fn scan_once() {
    let mut found_evdev = lock_slots()
        .iter()
        .any(|slot| slot.backend == Backend::Evdev);
    for number in 0..EVENT_NAMES {
        if !is_evdev_gamepad(number) {
            continue;
        }
        let path = evdev_path(number);
        if path_used(&path) {
            found_evdev = true;
            continue;
        }
        if let Some(slot) = free_slot()
            && open_device(slot, path, Backend::Evdev)
        {
            found_evdev = true;
        }
    }
    if found_evdev {
        return;
    }
    for number in 0..CONTROLLERS {
        let path = js_path(number);
        if path_used(&path) {
            continue;
        }
        if let Some(slot) = free_slot() {
            open_device(slot, path, Backend::Joydev);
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
    fn joydev_axes_map_sticks_and_hat_directions() {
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

    #[test]
    fn evdev_events_map_buttons_sticks_and_hats() {
        let mut bytes = [0u8; EVDEV_EVENT_BYTES];
        bytes[16..18].copy_from_slice(&EV_KEY.to_le_bytes());
        bytes[18..20].copy_from_slice(&0x130u16.to_le_bytes());
        bytes[20..24].copy_from_slice(&1i32.to_le_bytes());
        assert_eq!(decode_evdev_event(&bytes), (EV_KEY, 0x130, 1));
        let mut input = ControllerInput::default();
        apply_evdev_event(&mut input, EV_KEY, 0x130, 1);
        assert_eq!(input.buttons & ctl::SOUTH, ctl::SOUTH);
        apply_evdev_event(&mut input, EV_KEY, 0x130, 0);
        assert_eq!(input.buttons & ctl::SOUTH, 0);
        for (code, expected) in [
            (0x131, ctl::EAST),
            (0x132, ctl::WEST),
            (0x133, ctl::NORTH),
            (0x136, ctl::LB),
            (0x137, ctl::RB),
            (0x13a, ctl::BACK),
            (0x13b, ctl::MENU),
            (0x13d, ctl::LS),
            (0x13e, ctl::RS),
            (0x220, ctl::UP),
            (0x221, ctl::DOWN),
            (0x222, ctl::LEFT),
            (0x223, ctl::RIGHT),
        ] {
            apply_evdev_event(&mut input, EV_KEY, code, 1);
            assert_eq!(input.buttons & expected, expected, "code {code:#x}");
            apply_evdev_event(&mut input, EV_KEY, code, 0);
            assert_eq!(input.buttons & expected, 0, "code {code:#x}");
        }
        apply_evdev_event(&mut input, EV_ABS, 0, 32767);
        assert!((input.lx - 1.0).abs() < 1e-6);
        apply_evdev_event(&mut input, EV_ABS, 1, -32767);
        assert!((input.ly + 1.0).abs() < 1e-6);
        apply_evdev_event(&mut input, EV_ABS, 3, 16384);
        assert!((input.rx - 0.5).abs() < 0.001);
        apply_evdev_event(&mut input, EV_ABS, 4, -16384);
        assert!((input.ry + 0.5).abs() < 0.001);
        apply_evdev_event(&mut input, EV_ABS, 0x10, -1);
        assert_eq!(input.buttons & ctl::LEFT, ctl::LEFT);
        apply_evdev_event(&mut input, EV_ABS, 0x10, 1);
        assert_eq!(input.buttons & ctl::RIGHT, ctl::RIGHT);
        apply_evdev_event(&mut input, EV_ABS, 0x10, 0);
        assert_eq!(input.buttons & (ctl::LEFT | ctl::RIGHT), 0);
        apply_evdev_event(&mut input, EV_ABS, 0x11, -1);
        assert_eq!(input.buttons & ctl::UP, ctl::UP);
        apply_evdev_event(&mut input, EV_ABS, 0x11, 1);
        assert_eq!(input.buttons & ctl::DOWN, ctl::DOWN);
        apply_evdev_event(&mut input, EV_ABS, 0x11, 0);
        assert_eq!(input.buttons & (ctl::UP | ctl::DOWN), 0);
        apply_evdev_event(&mut input, EV_ABS, 0x09, 255);
        assert!((input.lt - 1.0).abs() < 1e-6);
        apply_evdev_event(&mut input, EV_ABS, 0x0a, 0);
        assert_eq!(input.rt, 0.0);
    }

    #[test]
    fn sysfs_bitmap_parsing_uses_high_word_first_order() {
        // Highest word first, lowest word last.
        assert!(bitmap_has_bit("0 1", 0));
        assert!(!bitmap_has_bit("1 0", 0));
        assert!(bitmap_has_bit("1 0", 64));
        // A real keyboard capability line: no gamepad button bit 304, but
        // KEY_A (30) is set in the low word.
        let keyboard = "402000007 ff803078f800d001 feffffdfffcfffff fffffffffffffffe";
        assert!(!bitmap_has_bit(keyboard, usize::from(BTN_GAMEPAD)));
        assert!(bitmap_has_bit(keyboard, 30));
        let bit = usize::from(BTN_GAMEPAD);
        let word = bit / 64;
        let mut words = vec![String::from("0"); word + 1];
        if let Some(slot) = words.first_mut() {
            *slot = format!("{:x}", 1u64 << (bit % 64));
        }
        assert!(bitmap_has_bit(&words.join(" "), bit));
        assert!(!bitmap_has_bit("0", bit));
    }
}
