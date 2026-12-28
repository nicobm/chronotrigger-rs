//! `native/ct/src/system/print.c`: FNV-1a print of a piece of memory.
//! The program-code print of the original is not needed by the Rust port;
//! this keeps the byte-print half for data and quick-save identity.

/// FNV-1a, eight bytes at a time, exactly as `print_of` in `print.c`.
#[must_use]
pub fn print_of(bytes: &[u8]) -> u32 {
    const PRIME: u64 = 0x100_0000_01B3;
    let mut print: u64 = 0xCBF2_9CE4_8422_2325;
    let mut rest = bytes;
    while let Some((head, tail)) = rest.split_at_checked(8) {
        let word = u64::from_le_bytes([
            head[0], head[1], head[2], head[3], head[4], head[5], head[6], head[7],
        ]);
        print = (print ^ word).wrapping_mul(PRIME);
        print ^= print >> 32;
        rest = tail;
    }
    for &byte in rest {
        print = (print ^ u64::from(byte)).wrapping_mul(PRIME);
    }
    (print ^ (print >> 32)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_fnv_offset_basis_folded() {
        assert_eq!(print_of(&[]), 0x4FD0_BFC1);
    }

    #[test]
    fn known_input_matches_byte_by_byte_definition() {
        let bytes: Vec<u8> = (0..37u8).collect();
        assert_eq!(print_of(&bytes), 2_905_036_890);
        let mut one = bytes.clone();
        one.push(0x5a);
        assert_ne!(print_of(&bytes), print_of(&one));
    }
}
