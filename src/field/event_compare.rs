//! `event_compare.c`: the eight comparisons of script conditional jumps.

pub const COMPARE_EQUAL: u8 = 0;
pub const COMPARE_NOT_EQUAL: u8 = 1;
pub const COMPARE_GREATER: u8 = 2;
pub const COMPARE_LESS: u8 = 3;
pub const COMPARE_AT_LEAST: u8 = 4;
pub const COMPARE_AT_MOST: u8 = 5;
pub const COMPARE_COMMON_BIT: u8 = 6;
pub const COMPARE_ANY_BIT: u8 = 7;

/// `EventCompareWords`: compares two unsigned words in the way given.
#[must_use]
pub fn event_compare_words(way: u8, value: u16, other: u16) -> bool {
    match way {
        COMPARE_EQUAL => value == other,
        COMPARE_NOT_EQUAL => value != other,
        COMPARE_GREATER => value > other,
        COMPARE_LESS => value < other,
        COMPARE_AT_LEAST => value >= other,
        COMPARE_AT_MOST => value <= other,
        COMPARE_COMMON_BIT => (value & other) != 0,
        COMPARE_ANY_BIT => (value | other) != 0,
        _ => false,
    }
}

/// `EventCompareBytes`: the same for bytes.
#[must_use]
pub fn event_compare_bytes(way: u8, value: u8, other: u8) -> bool {
    event_compare_words(way, u16::from(value), u16::from(other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_comparisons_work() {
        assert!(event_compare_words(COMPARE_EQUAL, 5, 5));
        assert!(event_compare_words(COMPARE_NOT_EQUAL, 5, 6));
        assert!(event_compare_words(COMPARE_GREATER, 7, 6));
        assert!(event_compare_words(COMPARE_LESS, 6, 7));
        assert!(event_compare_words(COMPARE_AT_LEAST, 7, 7));
        assert!(event_compare_words(COMPARE_AT_MOST, 6, 7));
        assert!(event_compare_words(COMPARE_COMMON_BIT, 0x06, 0x03));
        assert!(event_compare_words(COMPARE_ANY_BIT, 0x00, 0x01));
        assert!(!event_compare_bytes(99, 0, 1));
        assert!(event_compare_bytes(COMPARE_GREATER, 0xFF, 0x01));
    }
}
