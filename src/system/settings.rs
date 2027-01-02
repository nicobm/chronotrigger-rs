//! `native/ct/src/system/settings.c`: program settings kept in `settings.sav`.

use crate::input::controls::Bindings;
use crate::platform;
use crate::system::types::Language;

const FILE_VERSION: u32 = 1;
const SETTINGS_FILE: &str = "settings.sav";
const SAVED_SETTINGS_BYTES: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SavedSettings {
    version: u32,
    size: u32,
    full_screen: bool,
    language: Language,
    bindings: Bindings,
    cathode_ray: bool,
}

impl SavedSettings {
    fn to_bytes(&self) -> [u8; SAVED_SETTINGS_BYTES] {
        let mut out = [0u8; SAVED_SETTINGS_BYTES];
        out[0..4].copy_from_slice(&self.version.to_le_bytes());
        out[4..8].copy_from_slice(&self.size.to_le_bytes());
        out[8] = u8::from(self.full_screen);
        out[9] = self.language.as_u8();
        out[10..46].copy_from_slice(&self.bindings.to_bytes());
        out[46] = u8::from(self.cathode_ray);
        out
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let head = bytes.get(0..8)?;
        let version = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        if version != FILE_VERSION || usize::try_from(size).ok() != Some(SAVED_SETTINGS_BYTES) {
            return None;
        }
        let full_screen = *bytes.get(8)? != 0;
        let language_raw = *bytes.get(9)?;
        let language = Language::from_u8(language_raw)?;
        let bindings = Bindings::from_bytes(bytes.get(10..46)?)?;
        let cathode_ray = *bytes.get(46)? != 0;
        Some(Self {
            version,
            size,
            full_screen,
            language,
            bindings,
            cathode_ray,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsState {
    wants_full_screen: bool,
    wants_language: Language,
    wants_cathode_ray: bool,
    loaded_from_file: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            wants_full_screen: true,
            wants_language: Language::Restored,
            wants_cathode_ray: false,
            loaded_from_file: false,
        }
    }
}

/// The resolved path of the settings file (`settings.sav`).
#[must_use]
pub fn settings_path() -> std::path::PathBuf {
    platform::saves::save_dir().join(SETTINGS_FILE)
}

/// `settings_has_window`: on a computer the window can be switched to full
/// screen; the Rust Linux target always reports a window.
#[must_use]
pub fn settings_has_window() -> bool {
    platform::display_info().full_screen_switch != 0
}

/// `settings_full_screen`: the window's state as the host reports it.
#[must_use]
pub fn settings_full_screen() -> bool {
    platform::display_info().full_screen
}

/// Whether the engine has the CRT display filter (the custom shader is part
/// of the renderer phase; the setting and flag exist from the start).
#[must_use]
pub fn settings_has_filter() -> bool {
    true
}

impl SettingsState {
    pub fn start(&mut self, bindings: &mut Bindings) {
        *bindings = Bindings::default();
        self.loaded_from_file = false;
        self.load(bindings);
        self.show_cathode_ray();
        if settings_has_window() && settings_full_screen() != self.wants_full_screen {
            platform::full_screen(self.wants_full_screen);
        }
    }

    fn load(&mut self, bindings: &mut Bindings) {
        let mut file = [0u8; SAVED_SETTINGS_BYTES];
        if platform::saves::save_read(SETTINGS_FILE, &mut file) != SAVED_SETTINGS_BYTES as i32 {
            return;
        }
        let Some(parsed) = SavedSettings::from_bytes(&file) else {
            return;
        };
        if !crate::input::controls::Controls::valid(&parsed.bindings) {
            return;
        }
        self.wants_full_screen = parsed.full_screen;
        self.wants_language = if parsed.language.as_u8() < Language::ALL.len() as u8 {
            parsed.language
        } else {
            Language::Restored
        };
        self.wants_cathode_ray = parsed.cathode_ray;
        self.loaded_from_file = true;
        if parsed.bindings.keys == crate::input::controls::LEGACY_DEFAULT_KEYS {
            let controls = parsed.bindings.controls;
            *bindings = Bindings::default();
            bindings.controls = controls;
        } else {
            *bindings = parsed.bindings;
        }
    }

    #[must_use]
    pub fn loaded_from_file(&self) -> bool {
        self.loaded_from_file
    }

    /// Overrides the opening fullscreen state without reading or rewriting
    /// the settings file; `--original` uses it to keep the 1024x768 window.
    pub fn force_full_screen(&mut self, on: bool) {
        self.wants_full_screen = on;
    }

    #[must_use]
    pub fn full_screen(&self) -> bool {
        self.wants_full_screen
    }

    pub fn save(&self, bindings: &Bindings) {
        let file = SavedSettings {
            version: FILE_VERSION,
            size: SAVED_SETTINGS_BYTES as u32,
            full_screen: self.wants_full_screen,
            language: self.wants_language,
            bindings: bindings.clone(),
            cathode_ray: self.wants_cathode_ray,
        };
        let _ = platform::saves::save_write(SETTINGS_FILE, &file.to_bytes());
    }

    fn show_cathode_ray(&self) {
        platform::display_filter(self.wants_cathode_ray);
    }

    pub fn update(&mut self, bindings: &Bindings) {
        if settings_has_window() && settings_full_screen() != self.wants_full_screen {
            self.wants_full_screen = !self.wants_full_screen;
            self.save(bindings);
        }
    }

    pub fn switch_full_screen(&mut self, bindings: &Bindings) {
        if settings_has_window() {
            self.wants_full_screen = !settings_full_screen();
            platform::full_screen(self.wants_full_screen);
            self.save(bindings);
        }
    }

    #[must_use]
    pub fn cathode_ray(&self) -> bool {
        self.wants_cathode_ray
    }

    pub fn switch_cathode_ray(&mut self, bindings: &Bindings) {
        self.wants_cathode_ray = !self.wants_cathode_ray;
        self.show_cathode_ray();
        self.save(bindings);
    }

    #[must_use]
    pub fn language(&self) -> Language {
        self.wants_language
    }

    pub fn choose_language(&mut self, of: Language, bindings: &Bindings) {
        self.wants_language = of;
        self.save(bindings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_record_is_exactly_48_bytes() {
        let file = SavedSettings {
            version: 1,
            size: 48,
            full_screen: true,
            language: Language::Japanese,
            bindings: Bindings::default(),
            cathode_ray: true,
        };
        let bytes = file.to_bytes();
        assert_eq!(bytes.len(), 48);
        assert_eq!(bytes[8], 1);
        assert_eq!(bytes[9], 1);
        assert_eq!(bytes[46], 1);
        let back = SavedSettings::from_bytes(&bytes);
        assert_eq!(back, Some(file));
    }

    #[test]
    fn invalid_saved_settings_are_ignored() {
        assert!(SavedSettings::from_bytes(&[0u8; 10]).is_none());
        let mut file = SavedSettings {
            version: 1,
            size: 48,
            full_screen: true,
            language: Language::English,
            bindings: Bindings::default(),
            cathode_ray: false,
        }
        .to_bytes();
        file[0] = 2;
        assert!(SavedSettings::from_bytes(&file).is_none());
    }

    #[test]
    fn defaults_match_settings_c() {
        let settings = SettingsState::default();
        assert!(settings.wants_full_screen);
        assert_eq!(settings.wants_language, Language::Restored);
        assert!(!settings.wants_cathode_ray);
        assert!(!settings.loaded_from_file());
    }
}
