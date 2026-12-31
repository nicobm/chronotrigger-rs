//! The game's own data (`native/ct/src/data`). No game data is committed: the
//! player supplies `game.dat` made from their own cartridges by the Rust
//! converter in `tools/convert` (phase 2), or a reference `game.dat`.

pub mod cursor;
pub mod format;
pub mod own_files;
pub mod sound_tables;
pub mod tables;

use std::path::Path;
use std::sync::OnceLock;

use crate::system::print::print_of;
use crate::system::types::Language;

pub use format::{BlockSet, Data, DataError, FOR_BOTH, FOR_ENGLISH, FOR_JAPANESE, FOR_RESTORED};
pub use sound_tables::SoundTables;
pub use tables::GameTables;

static DATA: OnceLock<Data> = OnceLock::new();

/// Installs the process-wide game data. Called once at startup after reading
/// `game.dat`.
pub fn install_data(data: Data) -> Result<&'static Data, DataError> {
    let _ = DATA.set(data);
    DATA.get().ok_or(DataError::Missing)
}

/// Installs data from raw bytes. The first successful install wins; a second
/// call returns the already installed data.
pub fn install_bytes(bytes: Vec<u8>) -> Result<&'static Data, DataError> {
    if let Some(existing) = DATA.get() {
        return Ok(existing);
    }
    let data = Data::from_bytes(bytes)?;
    install_data(data)
}

/// Reads and installs `game.dat` from a directory (`<dir>/game.dat`) or from
/// an explicit file path.
pub fn load_data_from(path: &Path) -> Result<&'static Data, DataError> {
    let file_path = if path.is_dir() {
        path.join("game.dat")
    } else {
        path.to_path_buf()
    };
    let bytes = std::fs::read(&file_path).map_err(|_| DataError::Missing)?;
    install_bytes(bytes)
}

/// Candidate locations for `game.dat` in search order:
/// `$CT_ASSETS_DIR/game.dat`, `assets/game.dat`, `./game.dat`, then
/// `${XDG_DATA_HOME:-$HOME/.local/share}/chrono-trigger/game.dat`.
#[must_use]
pub fn default_data_candidates() -> Vec<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("CT_ASSETS_DIR")
        && !dir.is_empty()
    {
        candidates.push(std::path::PathBuf::from(dir).join("game.dat"));
    }
    candidates.push(std::path::PathBuf::from("assets/game.dat"));
    candidates.push(std::path::PathBuf::from("game.dat"));
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(
            std::path::PathBuf::from(xdg)
                .join("chrono-trigger")
                .join("game.dat"),
        );
    }
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(
            std::path::PathBuf::from(home)
                .join(".local/share/chrono-trigger")
                .join("game.dat"),
        );
    }
    candidates
}

/// The first existing default `game.dat` path, if any.
#[must_use]
pub fn default_data_path() -> Option<std::path::PathBuf> {
    default_data_candidates().into_iter().find(|path| path.is_file())
}

/// Loads from the default locations: `$CT_ASSETS_DIR/game.dat`,
/// `assets/game.dat`, `./game.dat`, then
/// `${XDG_DATA_HOME:-$HOME/.local/share}/chrono-trigger/game.dat`.
pub fn load_data_default() -> Result<&'static Data, DataError> {
    if let Some(data) = DATA.get() {
        return Ok(data);
    }
    let Some(candidate) = default_data_path() else {
        return Err(DataError::Missing);
    };
    let bytes = std::fs::read(candidate).map_err(|_| DataError::Missing)?;
    install_bytes(bytes)
}

/// The installed data, or `None` before `data_load`.
#[must_use]
pub fn data() -> Option<&'static Data> {
    DATA.get()
}

/// The installed data; callers that rely on startup ordering can use this.
pub fn expect_data() -> Result<&'static Data, DataError> {
    DATA.get().ok_or(DataError::Missing)
}

/// Whether a language is available in the loaded data (`data_has`).
#[must_use]
pub fn data_has(of: Language) -> bool {
    DATA.get().is_some_and(|data| data.has(of))
}

/// Selects the current language (`data_language`).
pub fn data_language(of: Language) {
    if let Some(data) = DATA.get() {
        data.set_language(of);
    }
}

/// Selects the current language and swaps the cached sound table view.
pub fn data_size() -> u32 {
    DATA.get().map_or(0, Data::size)
}

/// Bytes at a file offset, for quick-save identity tests.
#[must_use]
pub fn data_print() -> u32 {
    DATA.get().map_or(0, Data::print)
}

/// Parse all fixed sound tables once (they are shared by both languages).
pub fn load_sound_tables() -> Result<SoundTables, DataError> {
    let data = expect_data()?;
    SoundTables::load(data)
}

/// FNV-1a print of arbitrary bytes, re-exported for callers mirroring
/// `system/print.h`.
#[must_use]
pub fn print_bytes(bytes: &[u8]) -> u32 {
    print_of(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_helpers_match_fnv1a() {
        assert_eq!(print_bytes(b""), 0x4FD0_BFC1);
    }

    #[test]
    fn missing_data_is_reported_without_panicking() {
        let _ = data();
        assert!(Data::from_bytes(Vec::new()).is_err());
    }
}
