//! Pure-Rust Linux/Wayland platform backend replacing the nativeshvc host.
//! Window/renderer live in [`window`]; this module owns the shared display
//! flags, save-folder I/O, input sampling and typed-text queue used by the
//! game's system and input modules.

pub mod audio;
pub mod gamepad;
pub mod input;
pub mod saves;

use std::sync::Mutex;

pub use input::{
    ControllerInput, DisplayInfo, Input, Key, TouchPoint, controller_label, key_name, push_key,
    push_touch, push_typed, sample_input, take_characters, take_typed, text_input,
};

/// Shared display state, read by `settings.c` equivalents. Values are updated
/// by the Wayland loop in [`window`] or by headless tests.
static DISPLAY: Mutex<DisplayInfo> = Mutex::new(DisplayInfo {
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
});

static FILTER_CRT: Mutex<bool> = Mutex::new(false);

#[must_use]
pub fn display_info() -> DisplayInfo {
    match DISPLAY.lock() {
        Ok(guard) => *guard,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

pub fn set_display_size(width: i32, height: i32) {
    if let Ok(mut guard) = DISPLAY.lock() {
        guard.width = width;
        guard.height = height;
    }
}

pub fn set_full_screen_state(full_screen: bool) {
    if let Ok(mut guard) = DISPLAY.lock() {
        guard.full_screen = full_screen;
    }
}

/// Requests full screen on/off. The Wayland event loop applies the request
/// and calls [`set_full_screen_state`].
pub fn full_screen(on: bool) {
    if let Ok(mut guard) = DISPLAY.lock() {
        guard.full_screen = on;
    }
    crate::platform::window::request_full_screen(on);
}

#[must_use]
pub fn take_full_screen_request() -> Option<bool> {
    crate::platform::window::take_full_screen_request()
}

pub fn display_filter(crt: bool) {
    if let Ok(mut guard) = FILTER_CRT.lock() {
        *guard = crt;
    }
}

#[must_use]
pub fn crt_filter_on() -> bool {
    match FILTER_CRT.lock() {
        Ok(guard) => *guard,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

/// The names the game's `own_file_open` uses for game data files. The Rust
/// data loader reads `game.dat` from the configured assets directory.
pub mod files {
    use std::path::PathBuf;

    use crate::data::DataError;

    /// The first existing asset file in the game's data search path.
    #[must_use]
    pub fn asset_path(name: &str) -> Option<PathBuf> {
        let mut candidates = Vec::new();
        if let Ok(dir) = std::env::var("CT_ASSETS_DIR") {
            candidates.push(PathBuf::from(dir).join(name));
        }
        candidates.push(PathBuf::from("assets").join(name));
        candidates.push(PathBuf::from(name));
        candidates.into_iter().find(|path| path.is_file())
    }

    pub fn read_asset(name: &str) -> Result<Vec<u8>, DataError> {
        let path = asset_path(name).ok_or(DataError::Missing)?;
        std::fs::read(&path).map_err(|_| DataError::Missing)
    }
}

pub mod window;
