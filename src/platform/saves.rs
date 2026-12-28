//! Save-folder I/O replacing `nshvc_save_read`, `_write` and `_delete`.
//! Saves live in `save/` beside the program (`save_in_game_folder`), with
//! `CT_SAVE_DIR` as an override for tests and custom installs.

use std::path::PathBuf;

#[must_use]
pub fn save_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CT_SAVE_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        return parent.join("save");
    }
    PathBuf::from("save")
}

fn save_path(name: &str) -> PathBuf {
    save_dir().join(name)
}

/// Reads up to `buffer.len()` bytes of a save file. Returns the number of
/// bytes read, or `-1` when the file is missing/unreadable.
pub fn save_read(name: &str, buffer: &mut [u8]) -> i32 {
    let Ok(bytes) = std::fs::read(save_path(name)) else {
        return -1;
    };
    let count = bytes.len().min(buffer.len());
    buffer[..count].copy_from_slice(&bytes[..count]);
    count as i32
}

/// Writes a save file; returns 0 on success, -1 on failure.
pub fn save_write(name: &str, data: &[u8]) -> i32 {
    let dir = save_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return -1;
    }
    let tmp = dir.join(format!("{name}.tmp"));
    let target = dir.join(name);
    if std::fs::write(&tmp, data).is_err() || std::fs::rename(&tmp, &target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return -1;
    }
    0
}

pub fn save_delete(name: &str) {
    let _ = std::fs::remove_file(save_path(name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_save_reads_as_minus_one() {
        let _ = save_dir();
        assert_eq!(save_read("chrono-trigger-does-not-exist.sav", &mut []), -1);
    }
}
