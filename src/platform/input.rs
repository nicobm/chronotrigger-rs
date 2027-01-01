//! Input snapshot model and keyboard-controller text queue. Mirrors the
//! subset of `nshvc_input` the game reads, with Windows virtual-key numbers
//! preserved for the game's bindings (`controls.h` stores `nshvc_key`).

use std::sync::Mutex;

/// Windows virtual-key codes, the numbers `nshvc_key` uses on every host.
pub mod key {
    pub const BACKSPACE: u8 = 0x08;
    pub const TAB: u8 = 0x09;
    pub const RETURN: u8 = 0x0D;
    pub const SHIFT: u8 = 0x10;
    pub const ALT: u8 = 0x12;
    pub const CAPS_LOCK: u8 = 0x14;
    pub const ESCAPE: u8 = 0x1B;
    pub const SPACE: u8 = 0x20;
    pub const LEFT: u8 = 0x25;
    pub const UP: u8 = 0x26;
    pub const RIGHT: u8 = 0x27;
    pub const DOWN: u8 = 0x28;
    pub const F11: u8 = 0x7A;
    pub const F12: u8 = 0x7B;
}

pub mod ctl {
    pub const SOUTH: u32 = 1 << 0;
    pub const EAST: u32 = 1 << 1;
    pub const WEST: u32 = 1 << 2;
    pub const NORTH: u32 = 1 << 3;
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const BACK: u32 = 1 << 6;
    pub const MENU: u32 = 1 << 7;
    pub const LS: u32 = 1 << 8;
    pub const RS: u32 = 1 << 9;
    pub const LT: u32 = 1 << 10;
    pub const RT: u32 = 1 << 11;
    pub const UP: u32 = 1 << 12;
    pub const RIGHT: u32 = 1 << 13;
    pub const DOWN: u32 = 1 << 14;
    pub const LEFT: u32 = 1 << 15;
}

pub const KEY_WORDS: usize = 8;
pub const KEY_COUNT: usize = 256;
pub const CONTROLLERS: usize = 8;
pub const TOUCHES_MOST: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControllerInput {
    pub on: bool,
    pub buttons: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
    pub seq: u32,
    pub id: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchPoint {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Input {
    pub keys: [u32; KEY_WORDS],
    pub keys_pressed: [u32; KEY_WORDS],
    pub keys_released: [u32; KEY_WORDS],
    pub controllers: [ControllerInput; CONTROLLERS],
    pub touches: Vec<TouchPoint>,
    pub pointer: (f32, f32),
    pub pointer_inside: bool,
    pub returned: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            keys: [0; KEY_WORDS],
            keys_pressed: [0; KEY_WORDS],
            keys_released: [0; KEY_WORDS],
            controllers: [ControllerInput::default(); CONTROLLERS],
            touches: Vec::new(),
            pointer: (0.0, 0.0),
            pointer_inside: false,
            returned: false,
        }
    }
}

impl Input {
    #[must_use]
    pub fn key_held(&self, key: u8) -> bool {
        let word = usize::from(key >> 5);
        let bit = u32::from(key & 31);
        self.keys.get(word).is_some_and(|w| (w >> bit) & 1 != 0)
    }

    #[must_use]
    pub fn key_pressed(&self, key: u8) -> bool {
        let word = usize::from(key >> 5);
        let bit = u32::from(key & 31);
        self.keys_pressed
            .get(word)
            .is_some_and(|w| (w >> bit) & 1 != 0)
    }
}

/// Type alias matching the reference name for callers that mirror `nshvc_key`.
pub type Key = u8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayInfo {
    pub width: i32,
    pub height: i32,
    pub full_screen: bool,
    pub full_screen_switch: i32,
    pub keyboard: bool,
    pub scale: f32,
    pub safe_left: i32,
    pub safe_right: i32,
    pub safe_top: i32,
    pub safe_bottom: i32,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            full_screen: true,
            full_screen_switch: 1,
            keyboard: true,
            scale: 1.0,
            safe_left: 0,
            safe_right: 0,
            safe_top: 0,
            safe_bottom: 0,
        }
    }
}

struct InputQueue {
    keys_down: [bool; KEY_COUNT],
    keys_pressed: [u32; KEY_WORDS],
    keys_released: [u32; KEY_WORDS],
    controllers: [ControllerInput; CONTROLLERS],
    touches: Vec<TouchPoint>,
    pointer: (f32, f32),
    pointer_inside: bool,
    returned: bool,
    typed: Vec<u8>,
    characters: Vec<u8>,
    text_input_on: bool,
}

impl InputQueue {
    const fn new() -> Self {
        Self {
            keys_down: [false; KEY_COUNT],
            keys_pressed: [0; KEY_WORDS],
            keys_released: [0; KEY_WORDS],
            controllers: [ControllerInput {
                on: false,
                buttons: 0,
                lx: 0.0,
                ly: 0.0,
                rx: 0.0,
                ry: 0.0,
                lt: 0.0,
                rt: 0.0,
                seq: 0,
                id: 0,
            }; CONTROLLERS],
            touches: Vec::new(),
            pointer: (0.0, 0.0),
            pointer_inside: false,
            returned: false,
            typed: Vec::new(),
            characters: Vec::new(),
            // On desktop the keyboard itself is the text source. The native
            // host enables text input while a name can be entered; keeping it
            // on lets `take_typed` receive typed letters and Return.
            text_input_on: true,
        }
    }
}

static INPUT: Mutex<InputQueue> = Mutex::new(InputQueue::new());

/// Applies a keyboard transition. `vk` is a Windows virtual-key number.
pub fn push_key(vk: u8, down: bool) {
    let index = usize::from(vk);
    let Ok(mut queue) = INPUT.lock() else {
        return;
    };
    if index >= KEY_COUNT {
        return;
    }
    let word = index >> 5;
    let bit = 1u32 << (index & 31);
    if down && !queue.keys_down[index] {
        queue.keys_pressed[word] |= bit;
    }
    if !down && queue.keys_down[index] {
        queue.keys_released[word] |= bit;
    }
    queue.keys_down[index] = down;
    if down && queue.text_input_on
        && (vk == b' ' || vk == 0x08 || vk == 0x0D || vk.is_ascii_uppercase() || vk.is_ascii_digit())
    {
        queue.typed.push(vk);
    }
}

/// Drops every active raw touch. Used when touch input is disabled for a
/// launch (for example `--original`).
pub fn clear_touches() {
    if let Ok(mut queue) = INPUT.lock() {
        queue.touches.clear();
    }
}

/// Adds a character typed by the platform's text input (`nshvc_text_typed`).
pub fn push_typed(character: u8) {
    if let Ok(mut queue) = INPUT.lock()
        && queue.text_input_on
        && queue.characters.len() < 64
    {
        queue.characters.push(character);
    }
}

pub fn push_touch(id: i32, x: f32, y: f32, ended: bool) {
    if !crate::platform::window::touch_input_enabled() {
        return;
    }
    let Ok(mut queue) = INPUT.lock() else {
        return;
    };
    if ended {
        queue.touches.retain(|touch| touch.id != id);
    } else if let Some(touch) = queue.touches.iter_mut().find(|touch| touch.id == id) {
        touch.x = x;
        touch.y = y;
    } else {
        queue.touches.push(TouchPoint { id, x, y });
    }
}

pub fn push_pointer(x: f32, y: f32, inside: bool) {
    if let Ok(mut queue) = INPUT.lock() {
        queue.pointer = (x, y);
        queue.pointer_inside = inside;
    }
}

pub fn focus_lost() {
    if let Ok(mut queue) = INPUT.lock() {
        for index in 0..KEY_COUNT {
            if queue.keys_down[index] {
                let word = index >> 5;
                let bit = 1u32 << (index & 31);
                queue.keys_released[word] |= bit;
                queue.keys_down[index] = false;
            }
        }
    }
}

pub fn set_controller(index: usize, controller: ControllerInput) {
    if let Ok(mut queue) = INPUT.lock()
        && let Some(slot) = queue.controllers.get_mut(index)
    {
        *slot = controller;
    }
}

/// Number of controllers currently reported as connected by the input queue.
#[must_use]
pub fn connected_controller_count() -> usize {
    INPUT.lock().map_or(0, |queue| {
        queue
            .controllers
            .iter()
            .filter(|controller| controller.on)
            .count()
    })
}

/// Produces the update's input snapshot and clears the per-update edge sets.
#[must_use]
pub fn sample_input() -> Input {
    let Ok(mut queue) = INPUT.lock() else {
        return Input::default();
    };
    let mut keys = [0u32; KEY_WORDS];
    for (word, slot) in keys.iter_mut().enumerate() {
        let base = word * 32;
        for bit in 0..32 {
            let index = base + bit;
            if index < KEY_COUNT && queue.keys_down[index] {
                *slot |= 1u32 << bit;
            }
        }
    }
    let input = Input {
        keys,
        keys_pressed: queue.keys_pressed,
        keys_released: queue.keys_released,
        controllers: queue.controllers,
        touches: queue.touches.clone(),
        pointer: queue.pointer,
        pointer_inside: queue.pointer_inside,
        returned: queue.returned,
    };
    queue.keys_pressed = [0; KEY_WORDS];
    queue.keys_released = [0; KEY_WORDS];
    queue.returned = false;
    input
}

/// Returns the letters typed since the last call (`nshvc_text_read`).
pub fn take_typed() -> Vec<u8> {
    let Ok(mut queue) = INPUT.lock() else {
        return Vec::new();
    };
    std::mem::take(&mut queue.typed)
}

/// Returns characters typed on an on-screen keyboard (`nshvc_text_typed`).
pub fn take_characters() -> Vec<u8> {
    let Ok(mut queue) = INPUT.lock() else {
        return Vec::new();
    };
    std::mem::take(&mut queue.characters)
}

pub fn text_input(on: bool) {
    if let Ok(mut queue) = INPUT.lock() {
        queue.text_input_on = on;
    }
}

/// Virtual-key name, matching the English labels of `nshvc_key_name`.
#[must_use]
pub fn key_name(key: u8) -> &'static str {
    match key {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Return",
        0x10 => "Shift",
        0x12 => "Alt",
        0x14 => "Caps Lock",
        0x1B => "Escape",
        0x20 => "Space",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x30..=0x39 => "0-9",
        0x41..=0x5A => "A-Z",
        0x7A => "F11",
        0x7B => "F12",
        _ => "",
    }
}

/// Button label of a controller, matching `nshvc_controller_label`.
#[must_use]
pub fn controller_label(_controller: u32, control: u32) -> &'static str {
    match control {
        ctl::SOUTH => "A",
        ctl::EAST => "B",
        ctl::WEST => "X",
        ctl::NORTH => "Y",
        ctl::LB => "LB",
        ctl::RB => "RB",
        ctl::BACK => "Back",
        ctl::MENU => "Start",
        ctl::LS => "LS",
        ctl::RS => "RS",
        ctl::LT => "LT",
        ctl::RT => "RT",
        ctl::UP => "D-pad Up",
        ctl::RIGHT => "D-pad Right",
        ctl::DOWN => "D-pad Down",
        ctl::LEFT => "D-pad Left",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn key_edges_are_sampled_once() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = sample_input();
        let _ = take_typed();
        push_key(b'X', true);
        let first = sample_input();
        assert!(first.key_held(b'X'));
        assert!(first.key_pressed(b'X'));
        let second = sample_input();
        assert!(second.key_held(b'X'));
        assert!(!second.key_pressed(b'X'));
        push_key(b'X', false);
        let third = sample_input();
        assert!(!third.key_held(b'X'));
        assert!(!third.key_pressed(b'X'));
    }

    #[test]
    fn text_is_queued_only_while_asked() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_typed();
        let _ = sample_input();
        text_input(false);
        push_key(b'A', true);
        push_key(b'A', false);
        assert!(take_typed().is_empty());
        text_input(true);
        push_key(b'A', true);
        push_key(b'A', false);
        assert_eq!(take_typed(), vec![b'A']);
        text_input(true);
    }

    #[test]
    fn only_connected_controllers_are_counted_and_sampled() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = sample_input();
        set_controller(0, ControllerInput::default());
        assert_eq!(connected_controller_count(), 0);
        set_controller(
            0,
            ControllerInput {
                on: true,
                buttons: ctl::SOUTH,
                seq: 1,
                ..ControllerInput::default()
            },
        );
        assert_eq!(connected_controller_count(), 1);
        let sample = sample_input();
        assert!(sample.controllers[0].on);
        assert_eq!(sample.controllers[0].buttons, ctl::SOUTH);
        set_controller(0, ControllerInput::default());
        assert_eq!(connected_controller_count(), 0);
        let sample = sample_input();
        assert!(!sample.controllers[0].on);
    }

    #[test]
    fn key_names_match_controls_usage() {
        assert_eq!(key_name(b'X'), "A-Z");
        assert_eq!(key_name(key::ESCAPE), "Escape");
        assert_eq!(key_name(0xFE), "");
    }
}
