//! `native/ct/src/input/controls.c`: the player's keys and controllers.

use crate::input::touch::TouchState;
use crate::input::typing::TypingState;
use crate::platform::input::ctl;
use crate::platform::{self, Input};
use crate::system::settings::settings_has_window;

pub const ACTIONS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Confirm = 4,
    Cancel = 5,
    Menu = 6,
    Exchange = 7,
    Previous = 8,
    Next = 9,
    Map = 10,
    Pause = 11,
}

impl Action {
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Up),
            1 => Some(Self::Down),
            2 => Some(Self::Left),
            3 => Some(Self::Right),
            4 => Some(Self::Confirm),
            5 => Some(Self::Cancel),
            6 => Some(Self::Menu),
            7 => Some(Self::Exchange),
            8 => Some(Self::Previous),
            9 => Some(Self::Next),
            10 => Some(Self::Map),
            11 => Some(Self::Pause),
            _ => None,
        }
    }
}

pub const ACTION_UP: usize = Action::Up as usize;
pub const ACTION_DOWN: usize = Action::Down as usize;
pub const ACTION_LEFT: usize = Action::Left as usize;
pub const ACTION_RIGHT: usize = Action::Right as usize;
pub const ACTION_CONFIRM: usize = Action::Confirm as usize;
pub const ACTION_CANCEL: usize = Action::Cancel as usize;
pub const ACTION_MENU: usize = Action::Menu as usize;
pub const ACTION_EXCHANGE: usize = Action::Exchange as usize;
pub const ACTION_PREVIOUS: usize = Action::Previous as usize;
pub const ACTION_NEXT: usize = Action::Next as usize;
pub const ACTION_MAP: usize = Action::Map as usize;
pub const ACTION_PAUSE: usize = Action::Pause as usize;

pub const PAUSE_UP: u8 = 1;
pub const PAUSE_DOWN: u8 = 2;
pub const PAUSE_LEFT: u8 = 4;
pub const PAUSE_RIGHT: u8 = 8;
pub const PAUSE_CHOOSE: u8 = 16;
pub const PAUSE_BACK: u8 = 32;
pub const PAUSE_DIRECTIONS: u8 = 15;

pub const NO_CONTROLLER: i32 = -1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    pub keys: [u8; ACTIONS],
    pub controls: [u16; ACTIONS],
}

/// The keyboard layout used before the face buttons and Select moved to
/// J/K/L/I, Z/X/C/V, Enter and Shift; loaded settings with exactly this
/// layout migrate to the new defaults.
pub(crate) const LEGACY_DEFAULT_KEYS: [u8; ACTIONS] = [
    0x26, 0x28, 0x25, 0x27, b'X', b'Z', b'S', b'A', b'Q', b'W', 0x09, 0x0D,
];

/// Fixed keyboard aliases always available beside the rebindable layout:
/// both arrow keys and WASD move, J/K/L/I and Z/X/C/V are the four face
/// buttons, Enter is Start and Shift is Select.
const KEY_ALIASES: &[(u8, usize)] = &[
    (0x26, ACTION_UP),
    (b'W', ACTION_UP),
    (0x28, ACTION_DOWN),
    (b'S', ACTION_DOWN),
    (0x25, ACTION_LEFT),
    (b'A', ACTION_LEFT),
    (0x27, ACTION_RIGHT),
    (b'D', ACTION_RIGHT),
    (b'J', ACTION_CONFIRM),
    (b'Z', ACTION_CONFIRM),
    (b'K', ACTION_CANCEL),
    (b'X', ACTION_CANCEL),
    (b'L', ACTION_EXCHANGE),
    (b'C', ACTION_EXCHANGE),
    (b'I', ACTION_MENU),
    (b'V', ACTION_MENU),
    (KEY_RETURN, ACTION_PAUSE),
    (KEY_SHIFT, ACTION_MAP),
];

impl Default for Bindings {
    fn default() -> Self {
        Self {
            keys: [
                0x26, 0x28, 0x25, 0x27, b'J', b'K', b'I', b'L', b'Q', b'E', KEY_SHIFT, KEY_RETURN,
            ],
            controls: [
                ctl::UP as u16,
                ctl::DOWN as u16,
                ctl::LEFT as u16,
                ctl::RIGHT as u16,
                ctl::SOUTH as u16,
                ctl::EAST as u16,
                ctl::NORTH as u16,
                ctl::WEST as u16,
                ctl::LB as u16,
                ctl::RB as u16,
                ctl::BACK as u16,
                ctl::MENU as u16,
            ],
        }
    }
}

impl Bindings {
    pub fn defaults() -> Self {
        Self::default()
    }

    /// Serialize the 36-byte C `Bindings` layout (12 key bytes, 24 control bytes).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 36] {
        let mut out = [0u8; 36];
        out[..ACTIONS].copy_from_slice(&self.keys);
        for (index, control) in self.controls.iter().enumerate() {
            let at = ACTIONS + index * 2;
            out[at..at + 2].copy_from_slice(&control.to_le_bytes());
        }
        out
    }

    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let keys_slice = bytes.get(..ACTIONS)?;
        let mut keys = [0u8; ACTIONS];
        keys.copy_from_slice(keys_slice);
        let mut controls = [0u16; ACTIONS];
        for (index, slot) in controls.iter_mut().enumerate() {
            let at = ACTIONS + index * 2;
            let pair = bytes.get(at..at + 2)?;
            *slot = u16::from_le_bytes([pair[0], pair[1]]);
        }
        Some(Self { keys, controls })
    }
}

const STICK_UP: u32 = 1 << 16;
const STICK_DOWN: u32 = 1 << 17;
const STICK_LEFT: u32 = 1 << 18;
const STICK_RIGHT: u32 = 1 << 19;
const STICK_ON: f32 = 0.5;
const STICK_OFF: f32 = 0.35;
const CONTROLLERS: usize = 8;
const KEY_WORDS: usize = 8;
const KEYS: usize = 256;
const CONTROLS: usize = 16;
const KEY_TAB: u8 = 0x09;
const KEY_RETURN: u8 = 0x0D;
const KEY_SHIFT: u8 = 0x10;
const KEY_ALT: u8 = 0x12;
const KEY_ESCAPE: u8 = 0x1B;
const KEY_SPACE: u8 = 0x20;
const KEY_LEFT: u8 = 0x25;
const KEY_UP: u8 = 0x26;
const KEY_RIGHT: u8 = 0x27;
const KEY_DOWN: u8 = 0x28;
const KEY_F11: u8 = 0x7A;
const KEY_F12: u8 = 0x7B;

const SCREEN_CONTROLS: [(u8, u32, u8); 6] = [
    (KEY_UP, ctl::UP | STICK_UP, PAUSE_UP),
    (KEY_DOWN, ctl::DOWN | STICK_DOWN, PAUSE_DOWN),
    (KEY_LEFT, ctl::LEFT | STICK_LEFT, PAUSE_LEFT),
    (KEY_RIGHT, ctl::RIGHT | STICK_RIGHT, PAUSE_RIGHT),
    (KEY_RETURN, ctl::SOUTH, PAUSE_CHOOSE),
    (KEY_ESCAPE, ctl::EAST | ctl::MENU, PAUSE_BACK),
];

const TYPING_KEYS: [(u8, usize); 6] = [
    (KEY_UP, ACTION_UP),
    (KEY_DOWN, ACTION_DOWN),
    (KEY_LEFT, ACTION_LEFT),
    (KEY_RIGHT, ACTION_RIGHT),
    (KEY_SPACE, ACTION_CONFIRM),
    (KEY_TAB, ACTION_NEXT),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Controller {
    on: bool,
    is_new: bool,
    seq: u32,
    stick: u32,
    down: u32,
    before: u32,
    rest: u32,
}

#[derive(Clone, Debug)]
pub struct Controls {
    pub bindings: Bindings,
    keys_down: [u32; KEY_WORDS],
    keys_before: [u32; KEY_WORDS],
    keys_rest: [u32; KEY_WORDS],
    controllers: [Controller; CONTROLLERS],
    last_used: i32,
    held: u16,
    held_before: u16,
    pause_touched: bool,
    pause_touched_before: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            bindings: Bindings::default(),
            keys_down: [0; KEY_WORDS],
            keys_before: [0; KEY_WORDS],
            keys_rest: [0; KEY_WORDS],
            controllers: [Controller::default(); CONTROLLERS],
            last_used: NO_CONTROLLER,
            held: 0,
            held_before: 0,
            pause_touched: false,
            pause_touched_before: false,
        }
    }
}

impl Controls {
    fn key_down(&self, key: u8) -> bool {
        let word = usize::from(key >> 5);
        let bit = key & 31;
        self.keys_down
            .get(word)
            .is_some_and(|value| (value >> bit) & 1 != 0)
    }

    fn key_pressed(&self, key: u8) -> bool {
        let word = usize::from(key >> 5);
        let bit = key & 31;
        self.key_down(key)
            && !self
                .keys_before
                .get(word)
                .is_some_and(|value| (value >> bit) & 1 != 0)
    }

    fn keep_letters(&mut self, typing_letters: bool) {
        if !typing_letters {
            return;
        }
        let mut still = [0u32; KEY_WORDS];
        let escape_word = usize::from(KEY_ESCAPE >> 5);
        if let Some(word) = still.get_mut(escape_word) {
            *word |= 1u32 << (KEY_ESCAPE & 31);
        }
        for &(key, _) in &TYPING_KEYS {
            if let Some(word) = still.get_mut(usize::from(key >> 5)) {
                *word |= 1u32 << (key & 31);
            }
        }
        for word in 0..KEY_WORDS {
            let down = self.keys_down.get(word).copied().unwrap_or(0);
            let still_word = still.get(word).copied().unwrap_or(0);
            if let Some(rest) = self.keys_rest.get_mut(word) {
                *rest |= down & !still_word;
            }
            if let Some(current) = self.keys_down.get_mut(word) {
                *current = down & still_word;
            }
        }
    }

    fn follow_keys(&mut self, input: &Input, typing_letters: bool) {
        for word in 0..KEY_WORDS {
            let now = input.keys.get(word).copied().unwrap_or(0)
                | input.keys_pressed.get(word).copied().unwrap_or(0);
            if let Some(rest) = self.keys_rest.get_mut(word) {
                *rest &= now;
            }
            if let Some(before) = self.keys_before.get_mut(word) {
                *before = self.keys_down.get(word).copied().unwrap_or(0);
            }
            let rest = self.keys_rest.get(word).copied().unwrap_or(0);
            if let Some(current) = self.keys_down.get_mut(word) {
                *current = now & !rest;
            }
        }
        if self.key_down(KEY_ALT) {
            let word = usize::from(KEY_RETURN >> 5);
            if let Some(current) = self.keys_down.get_mut(word) {
                *current &= !(1u32 << (KEY_RETURN & 31));
            }
        }
        self.keep_letters(typing_letters);
    }

    fn stick_way(value: f32, before: u32, low: u32, high: u32) -> u32 {
        if value <= -(if before & low != 0 { STICK_OFF } else { STICK_ON }) {
            return low;
        }
        if value >= (if before & high != 0 { STICK_OFF } else { STICK_ON }) {
            return high;
        }
        0
    }

    fn follow_controller(&mut self, input: &Input, index: usize) {
        let Some(incoming) = input.controllers.get(index).copied() else {
            return;
        };
        let Some(controller) = self.controllers.get_mut(index) else {
            return;
        };
        if !incoming.on {
            *controller = Controller::default();
            return;
        }
        controller.is_new = !controller.on || controller.seq != incoming.seq;
        if controller.is_new {
            *controller = Controller {
                on: true,
                is_new: true,
                seq: incoming.seq,
                ..Controller::default()
            };
        }
        controller.stick = Self::stick_way(incoming.lx, controller.stick, STICK_LEFT, STICK_RIGHT)
            | Self::stick_way(incoming.ly, controller.stick, STICK_UP, STICK_DOWN);
        let now = incoming.buttons | controller.stick;
        if controller.is_new {
            controller.rest = now;
        }
        controller.rest &= now;
        controller.before = controller.down;
        controller.down = now & !controller.rest;
    }

    fn first_controller(&self) -> i32 {
        for (index, controller) in self.controllers.iter().enumerate() {
            if controller.on {
                return index as i32;
            }
        }
        NO_CONTROLLER
    }

    fn find_controller(&mut self) {
        if self.last_used != NO_CONTROLLER {
            let index = self.last_used as usize;
            if !self
                .controllers
                .get(index)
                .is_some_and(|controller| controller.on)
            {
                self.last_used = self.first_controller();
            }
        }
        for index in 0..CONTROLLERS {
            if let Some(controller) = self.controllers.get(index)
                && controller.on
                && controller.is_new
            {
                self.last_used = index as i32;
            }
        }
    }

    fn controller_actions(&self, down: u32) -> u16 {
        const STICK: [u32; 4] = [STICK_UP, STICK_DOWN, STICK_LEFT, STICK_RIGHT];
        let mut on = 0u16;
        for action in 0..ACTIONS {
            if let Some(&control) = self.bindings.controls.get(action)
                && down & u32::from(control) != 0
            {
                on |= 1u16 << action;
            }
        }
        for (way, &stick) in STICK.iter().enumerate() {
            if down & stick != 0 {
                on |= 1u16 << (ACTION_UP + way);
            }
        }
        on
    }

    fn key_actions(&self, typing: &TypingState, japanese: bool) -> u16 {
        let mut on = 0u16;
        let typing_on = typing.on();
        let typing_letters = typing.letters(japanese);
        if typing_on {
            for &(key, action) in &TYPING_KEYS {
                if self.key_down(key) {
                    on |= 1u16 << action;
                }
            }
        }
        if !typing_letters {
            for action in 0..ACTIONS {
                let key = self.bindings.keys.get(action).copied().unwrap_or(0xFF);
                if self.key_down(key)
                    && !(typing_on && TypingState::is_typing_key(key))
                {
                    on |= 1u16 << action;
                }
            }
            for &(key, action) in KEY_ALIASES {
                if self.key_down(key)
                    && !(typing_on && TypingState::is_typing_key(key))
                {
                    on |= 1u16 << action;
                }
            }
        }
        on
    }

    fn note_device(&mut self, device: i32, touch: &mut TouchState) {
        self.last_used = device;
        touch.put_away();
    }

    fn note_devices(&mut self, touch: &mut TouchState) {
        for &(key, _, _) in &SCREEN_CONTROLS {
            if self.key_pressed(key) {
                self.note_device(NO_CONTROLLER, touch);
            }
        }
        for action in 0..ACTIONS {
            let key = self.bindings.keys.get(action).copied().unwrap_or(0xFF);
            if self.key_pressed(key) {
                self.note_device(NO_CONTROLLER, touch);
            }
        }
        for index in 0..CONTROLLERS {
            let pressed = self
                .controllers
                .get(index)
                .map_or(0, |c| c.down & !c.before);
            if pressed != 0 {
                self.note_device(index as i32, touch);
            }
        }
    }

    /// `controls_read`: once an update, before all else.
    pub fn read(
        &mut self,
        input: &Input,
        typing: &mut TypingState,
        touch: &mut TouchState,
        japanese: bool,
    ) {
        typing.read(input, japanese);
        let typing_letters = typing.letters(japanese);
        self.follow_keys(input, typing_letters);
        for index in 0..CONTROLLERS {
            self.follow_controller(input, index);
        }
        self.find_controller();
        touch.read_with_typing(input, typing);
        self.note_devices(touch);
        self.held_before = self.held;
        self.held = self.key_actions(typing, japanese);
        for controller in &self.controllers {
            self.held |= self.controller_actions(controller.down);
        }
        self.pause_touched_before = self.pause_touched;
        self.pause_touched = touch.holds_pause();
    }

    pub fn let_go(&mut self, touch: &mut TouchState) {
        for word in 0..KEY_WORDS {
            let down = self.keys_down.get(word).copied().unwrap_or(0);
            if let Some(rest) = self.keys_rest.get_mut(word) {
                *rest |= down;
            }
            if let Some(current) = self.keys_down.get_mut(word) {
                *current = 0;
            }
        }
        for controller in &mut self.controllers {
            controller.rest |= controller.down;
            controller.down = 0;
        }
        touch.let_go();
        self.held = 0;
        self.pause_touched = false;
    }

    #[must_use]
    pub fn held(&self) -> u16 {
        self.held
    }

    #[must_use]
    pub fn escape_pressed(&self) -> bool {
        self.key_pressed(KEY_ESCAPE)
    }

    #[must_use]
    pub fn pause_pressed(&self, typing: &TypingState) -> bool {
        let pressed = self.held & !self.held_before;
        self.escape_pressed()
            || (pressed >> ACTION_PAUSE & 1 != 0 && !typing.on())
            || (self.pause_touched && !self.pause_touched_before)
    }

    fn key_can_be_used(key: u8) -> bool {
        key > 0x07
            && key < 0xFF
            && key != KEY_ALT
            && key != KEY_ESCAPE
            && key != KEY_F11
            && key != KEY_F12
    }

    pub fn bind_key(&mut self, action: Action, key: u8) {
        let Some(slot) = self.bindings.keys.get(action.index()).copied() else {
            return;
        };
        for index in 0..ACTIONS {
            if self.bindings.keys.get(index).copied() == Some(key)
                && let Some(entry) = self.bindings.keys.get_mut(index)
            {
                *entry = slot;
            }
        }
        if let Some(entry) = self.bindings.keys.get_mut(action.index()) {
            *entry = key;
        }
        self.last_used = NO_CONTROLLER;
    }

    pub fn bind_control(&mut self, action: Action, control: u16) {
        let Some(slot) = self.bindings.controls.get(action.index()).copied() else {
            return;
        };
        for index in 0..ACTIONS {
            if self.bindings.controls.get(index).copied() == Some(control)
                && let Some(entry) = self.bindings.controls.get_mut(index)
            {
                *entry = slot;
            }
        }
        if let Some(entry) = self.bindings.controls.get_mut(action.index()) {
            *entry = control;
        }
    }

    pub fn defaults(&mut self) {
        self.bindings = Bindings::default();
    }

    #[must_use]
    pub fn valid(of: &Bindings) -> bool {
        let mut taken = [false; KEYS];
        let mut buttons_taken = 0u16;
        for action in 0..ACTIONS {
            let key = of.keys.get(action).copied().unwrap_or(0);
            let control = of.controls.get(action).copied().unwrap_or(0);
            if !Self::key_can_be_used(key)
                || taken.get(usize::from(key)).copied().unwrap_or(true)
            {
                return false;
            }
            if control == 0 || (control & (control - 1)) != 0 || buttons_taken & control != 0 {
                return false;
            }
            if let Some(slot) = taken.get_mut(usize::from(key)) {
                *slot = true;
            }
            buttons_taken |= control;
        }
        true
    }

    pub fn caught(&mut self) -> (u8, u16) {
        if settings_has_window() {
            for key in 0..KEYS {
                let key_u8 = key as u8;
                if Self::key_can_be_used(key_u8) && self.key_pressed(key_u8) {
                    return (key_u8, 0);
                }
            }
        }
        for index in 0..CONTROLLERS {
            let pressed = self
                .controllers
                .get(index)
                .map_or(0, |c| c.down & !c.before);
            for button in 0..CONTROLS {
                if pressed >> button & 1 != 0 {
                    self.last_used = index as i32;
                    return (0, 1u16 << button);
                }
            }
        }
        (0, 0)
    }

    #[must_use]
    pub fn screen_held(&self) -> u8 {
        const BY_BINDING: [(usize, u8); 3] = [
            (ACTION_CONFIRM, PAUSE_CHOOSE),
            (ACTION_CANCEL, PAUSE_BACK),
            (ACTION_PAUSE, PAUSE_BACK),
        ];
        let mut down = 0u32;
        let mut on = 0u8;
        for controller in &self.controllers {
            down |= controller.down;
        }
        for &(key, control, does) in &SCREEN_CONTROLS {
            if self.key_down(key) || down & control != 0 {
                on |= does;
            }
        }
        for &(action, does) in &BY_BINDING {
            let key = self.bindings.keys.get(action).copied().unwrap_or(0xFF);
            if !SCREEN_CONTROLS.iter().any(|&(fixed, _, _)| fixed == key) && self.key_down(key) {
                on |= does;
            }
        }
        on
    }

    pub fn can_change(&self) -> bool {
        settings_has_window() || self.first_controller() != NO_CONTROLLER
    }

    #[must_use]
    pub fn controller(&self) -> i32 {
        if !settings_has_window() && self.last_used == NO_CONTROLLER {
            return self.first_controller();
        }
        self.last_used
    }

    pub fn name(&self, action: Action, out: &mut String) {
        let key = self.bindings.keys.get(action.index()).copied().unwrap_or(0);
        let device = self.controller();
        if device != NO_CONTROLLER {
            let control = u32::from(self.bindings.controls.get(action.index()).copied().unwrap_or(0));
            let label = platform::controller_label(device as u32, control);
            if !label.is_empty() {
                out.push_str(label);
            } else {
                let mut number = 1u32;
                while control >> number != 0 {
                    number += 1;
                }
                out.push_str(&format!("Button {number}"));
            }
        } else {
            let label = platform::key_name(key);
            if !label.is_empty() {
                out.push_str(label);
            } else {
                out.push_str(&format!("Key {key}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::input::Input;

    #[test]
    fn bindings_serialize_to_36_bytes() {
        let bindings = Bindings::default();
        let bytes = bindings.to_bytes();
        assert_eq!(bytes.len(), 36);
        assert_eq!(Bindings::from_bytes(&bytes), Some(bindings));
    }

    #[test]
    fn default_bindings_are_valid_and_unique_swap_works() {
        assert!(Controls::valid(&Bindings::default()));
        let mut controls = Controls::default();
        let old = controls.bindings.keys[ACTION_CONFIRM];
        let cancel = controls.bindings.keys[ACTION_CANCEL];
        controls.bind_key(Action::Cancel, old);
        assert_eq!(controls.bindings.keys[ACTION_CANCEL], old);
        assert_eq!(controls.bindings.keys[ACTION_CONFIRM], cancel);
        assert!(Controls::valid(&controls.bindings));
    }

    #[test]
    fn opposite_stick_edges_have_hysteresis() {
        assert_eq!(Controls::stick_way(0.5, 0, STICK_LEFT, STICK_RIGHT), STICK_RIGHT);
        assert_eq!(Controls::stick_way(0.4, STICK_RIGHT, STICK_LEFT, STICK_RIGHT), STICK_RIGHT);
        assert_eq!(Controls::stick_way(0.3, STICK_RIGHT, STICK_LEFT, STICK_RIGHT), 0);
    }

    fn read_key(controls: &mut Controls, key: u8) -> u16 {
        let mut input = Input::default();
        input.keys[usize::from(key >> 5)] = 1u32 << (key & 31);
        let mut typing = TypingState::default();
        let mut touch = TouchState::default();
        controls.read(&input, &mut typing, &mut touch, false);
        controls.held()
    }

    #[test]
    fn movement_face_buttons_start_and_select_map_as_requested() {
        let mut controls = Controls::default();
        for (key, action) in [
            (b'W', ACTION_UP),
            (b'S', ACTION_DOWN),
            (b'A', ACTION_LEFT),
            (b'D', ACTION_RIGHT),
            (0x26, ACTION_UP),
            (0x28, ACTION_DOWN),
            (0x25, ACTION_LEFT),
            (0x27, ACTION_RIGHT),
        ] {
            assert_eq!(read_key(&mut controls, key) >> action & 1, 1);
        }
        for (key, action) in [
            (b'J', ACTION_CONFIRM),
            (b'Z', ACTION_CONFIRM),
            (b'K', ACTION_CANCEL),
            (b'X', ACTION_CANCEL),
            (b'L', ACTION_EXCHANGE),
            (b'C', ACTION_EXCHANGE),
            (b'I', ACTION_MENU),
            (b'V', ACTION_MENU),
            (KEY_RETURN, ACTION_PAUSE),
            (KEY_SHIFT, ACTION_MAP),
        ] {
            assert_eq!(read_key(&mut controls, key) >> action & 1, 1);
        }
        let mut typing = TypingState::default();
        controls.read(&Input::default(), &mut typing, &mut TouchState::default(), false);
        assert_eq!(controls.held(), 0);
    }

    #[test]
    fn keyboard_always_works_and_disconnected_gamepad_is_ignored() {
        let mut input = Input::default();
        // A gamepad slot that reports buttons while disconnected must not act.
        input.controllers[0] = crate::platform::ControllerInput {
            on: false,
            buttons: ctl::SOUTH | ctl::EAST,
            lx: 1.0,
            ..Default::default()
        };
        let mut typing = TypingState::default();
        let mut touch = TouchState::default();
        let mut controls = Controls::default();
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held(), 0);
        assert_eq!(controls.controller(), -1);

        // Keyboard input is active with no gamepad connected.
        input.keys[usize::from(b'J' >> 5)] = 1u32 << (b'J' & 31);
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);

        // It stays active when a connected gamepad is also reporting.
        input.controllers[0] = crate::platform::ControllerInput {
            on: true,
            buttons: ctl::EAST,
            seq: 1,
            ..Default::default()
        };
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);

        // Without the keyboard, only a connected controller contributes.
        input.keys[usize::from(b'J' >> 5)] = 0;
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 0);
        assert_eq!(controls.held() >> ACTION_CANCEL & 1, 0);
        input.controllers[0] = crate::platform::ControllerInput {
            on: true,
            buttons: 0,
            seq: 1,
            ..Default::default()
        };
        controls.read(&input, &mut typing, &mut touch, false);
        input.controllers[0].buttons = ctl::SOUTH;
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);
    }

    #[test]
    fn gamepad_disconnect_and_reconnect_release_held_actions() {
        let mut input = Input::default();
        input.controllers[0] = crate::platform::ControllerInput {
            on: true,
            buttons: 0,
            seq: 1,
            ..Default::default()
        };
        let mut typing = TypingState::default();
        let mut touch = TouchState::default();
        let mut controls = Controls::default();
        // First report after connect is a connection hold.
        controls.read(&input, &mut typing, &mut touch, false);
        input.controllers[0].buttons = ctl::SOUTH;
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);

        // Disconnecting immediately clears the held button and forgets the
        // device; keyboard input is unaffected.
        input.controllers[0] = crate::platform::ControllerInput::default();
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held(), 0);
        assert_eq!(controls.controller(), -1);
        input.keys[usize::from(b'J' >> 5)] = 1u32 << (b'J' & 31);
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);

        // A new connection with seq 2 is another hold until buttons release.
        input.keys[usize::from(b'J' >> 5)] = 0;
        input.controllers[0] = crate::platform::ControllerInput {
            on: true,
            buttons: ctl::SOUTH,
            seq: 2,
            ..Default::default()
        };
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held(), 0);
        input.controllers[0].buttons = 0;
        controls.read(&input, &mut typing, &mut touch, false);
        input.controllers[0].buttons = ctl::EAST;
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CANCEL & 1, 1);
        assert_ne!(controls.controller(), -1);
    }

    #[test]
    fn controller_connection_holds_do_not_count_until_released() {
        let mut input = Input::default();
        input.controllers[0] = crate::platform::ControllerInput {
            on: true,
            buttons: ctl::SOUTH,
            seq: 1,
            ..Default::default()
        };
        let mut typing = TypingState::default();
        let mut touch = TouchState::default();
        let mut controls = Controls::default();
        controls.read(&input, &mut typing, &mut touch, false);
        assert_eq!(controls.held(), 0);
        let mut second = input.clone();
        second.controllers[0].buttons = 0;
        controls.read(&second, &mut typing, &mut touch, false);
        let mut third = input.clone();
        third.controllers[0].seq = 1;
        controls.read(&third, &mut typing, &mut touch, false);
        assert_eq!(controls.held() >> ACTION_CONFIRM & 1, 1);
    }
}
