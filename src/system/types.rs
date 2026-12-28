//! Common scalar aliases helpers and language selection, translated from
//! `native/ct/src/system/types.h`.

/// The three languages of the one game (`system/language.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    English = 0,
    Japanese = 1,
    Restored = 2,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::Japanese, Self::Restored];

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::English),
            1 => Some(Self::Japanese),
            2 => Some(Self::Restored),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// The language the game is in, and whether that is Japanese. They change
/// between frames, so they are kept in the runtime state rather than as a
/// compile-time constant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LanguageState {
    pub now: Language,
    pub japanese: bool,
}

impl LanguageState {
    #[must_use]
    pub const fn is_japanese(&self) -> bool {
        self.japanese
    }

    /// `VER(english, japanese)`.
    #[must_use]
    pub fn ver<T>(&self, english: T, japanese: T) -> T {
        if self.japanese { japanese } else { english }
    }
}

/// Bit `n` of a byte set, lowest bit first (`bit_get` in `types.h`).
#[must_use]
pub fn bit_get(set: &[u8], n: usize) -> bool {
    set.get(n >> 3)
        .is_some_and(|byte| (byte >> (n & 7)) & 1 != 0)
}

/// Set or clear bit `n` of a byte set (`bit_put` in `types.h`).
pub fn bit_put(set: &mut [u8], n: usize, on: bool) {
    let Some(byte) = set.get_mut(n >> 3) else {
        return;
    };
    let mask = 1u8 << (n & 7);
    if on {
        *byte |= mask;
    } else {
        *byte &= !mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_helpers_match_types_h() {
        let mut set = [0u8; 2];
        bit_put(&mut set, 0, true);
        bit_put(&mut set, 9, true);
        assert!(bit_get(&set, 0));
        assert!(!bit_get(&set, 1));
        assert!(bit_get(&set, 9));
        assert_eq!(set, [0x01, 0x02]);
        bit_put(&mut set, 0, false);
        assert!(!bit_get(&set, 0));
    }

    #[test]
    fn language_numbers_match_file_format() {
        assert_eq!(Language::from_u8(0), Some(Language::English));
        assert_eq!(Language::from_u8(1), Some(Language::Japanese));
        assert_eq!(Language::from_u8(2), Some(Language::Restored));
        assert_eq!(Language::from_u8(3), None);
    }
}
