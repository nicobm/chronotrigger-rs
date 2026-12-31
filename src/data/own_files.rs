//! `own_files.c`: the files made of the player's own copies of the game.
//!
//! On the Linux desktop release the files (`game.dat`, movies) live in the
//! data search path; the packaged-setup branch from phones/tablets is not
//! used. `own_files_can_be_added` and `own_files_ask` therefore answer false.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::platform::files::asset_path;

/// An open file from the player's data (`OwnFile`).
#[derive(Debug)]
pub struct OwnFile {
    file: File,
}

impl OwnFile {
    /// `own_file_open`: NULL/None when the file is not there.
    #[must_use]
    pub fn open(name: &str) -> Option<Self> {
        let path = asset_path(name)?;
        Self::open_path(&path)
    }

    fn open_path(path: &Path) -> Option<Self> {
        File::open(path).ok().map(|file| Self { file })
    }

    /// `own_file_read`: reads onwards only; returns the bytes read (fewer at
    /// the end).
    pub fn read(&mut self, to: &mut [u8]) -> usize {
        let mut total = 0usize;
        while total < to.len() {
            match self.file.read(&mut to[total..]) {
                Ok(0) | Err(_) => break,
                Ok(got) => total += got,
            }
        }
        total
    }
}

/// Whether the player can add files this game was not given. On a release
/// build without the packaged setup this is false.
#[must_use]
pub const fn own_files_can_be_added() -> bool {
    false
}

/// Whether files are asked for at the next start. False without the setup
/// screen.
#[must_use]
pub const fn own_files_ask() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sequentially_and_stops_at_the_end() {
        let dir = std::env::temp_dir().join(format!(
            "chronotrigger-rs-own-files-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("sample.bin");
        std::fs::write(&path, [1u8, 2, 3, 4]).expect("write");
        let mut file = OwnFile::open_path(&path).expect("open");
        let mut first = [0u8; 3];
        assert_eq!(file.read(&mut first), 3);
        assert_eq!(first, [1, 2, 3]);
        let mut second = [0u8; 3];
        assert_eq!(file.read(&mut second), 1);
        assert_eq!(second[0], 4);
        assert_eq!(file.read(&mut second), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn release_cannot_add_or_ask_for_own_files() {
        assert!(!own_files_can_be_added());
        assert!(!own_files_ask());
        assert!(OwnFile::open("a-file-that-does-not-exist-here.dat").is_none());
    }
}
