//! `native/ct/src/system/print.c`: FNV-1a print of a piece of memory and of
//! the program's executable code.
//!
//! The reference takes the program print from the loaded ELF executable
//! segment. The safe Rust port reads `/proc/self/exe` and parses the ELF
//! headers, so no unsafe memory access or platform C API is needed.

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

/// Parses an ELF image and prints its first executable `PT_LOAD` segment, the
/// same range Linux `ld.so` maps for the reference's `program_print`.
fn elf_program_print(image: &[u8]) -> Option<u32> {
    const PT_LOAD: u32 = 1;
    const PF_X: u32 = 1;
    if image.len() < 16 || &image[..4] != b"\x7fELF" {
        return None;
    }
    let class = image[4];
    let data = image[5];
    if data != 1 {
        return None;
    }
    let read_u16 = |at: usize| -> Option<u16> {
        let b = image.get(at..at + 2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    };
    let read_u32 = |at: usize| -> Option<u32> {
        let b = image.get(at..at + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let read_u64 = |at: usize| -> Option<u64> {
        let b = image.get(at..at + 8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Some(u64::from_le_bytes(a))
    };
    let (phoff, phentsize, phnum, want32) = match class {
        1 => (
            u64::from(read_u32(28)?),
            usize::from(read_u16(42)?),
            usize::from(read_u16(44)?),
            true,
        ),
        2 => (
            read_u64(32)?,
            usize::from(read_u16(54)?),
            usize::from(read_u16(56)?),
            false,
        ),
        _ => return None,
    };
    for index in 0..phnum {
        let at = usize::try_from(phoff)
            .ok()?
            .checked_add(index.checked_mul(phentsize)?)?;
        let (kind, flags, offset, filesz) = if want32 {
            (
                read_u32(at)?,
                read_u32(at + 24)?,
                u64::from(read_u32(at + 4)?),
                u64::from(read_u32(at + 16)?),
            )
        } else {
            (
                read_u32(at)?,
                read_u32(at + 4)?,
                read_u64(at + 8)?,
                read_u64(at + 32)?,
            )
        };
        if kind == PT_LOAD && flags & PF_X != 0 {
            let start = usize::try_from(offset).ok()?;
            let size = usize::try_from(filesz).ok()?;
            let bytes = image.get(start..start.checked_add(size)?)?;
            return Some(print_of(bytes));
        }
    }
    None
}

/// The print of the program's executable code (`program_print`). Returns 0
/// when the running executable image cannot be read or has no executable
/// segment.
#[must_use]
pub fn program_print() -> u32 {
    std::fs::read("/proc/self/exe")
        .ok()
        .and_then(|image| elf_program_print(&image))
        .unwrap_or(0)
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

    #[test]
    fn elf_program_print_selects_the_executable_load_segment() {
        let mut image = vec![0u8; 0x200];
        image[..4].copy_from_slice(b"\x7fELF");
        image[4] = 2;
        image[5] = 1;
        // ELF64 header: phoff = 0x100, phentsize = 56, phnum = 2.
        image[32..40].copy_from_slice(&0x100u64.to_le_bytes());
        image[54..56].copy_from_slice(&56u16.to_le_bytes());
        image[56..58].copy_from_slice(&2u16.to_le_bytes());
        // Program header 0: non-executable load at offset 0x120.
        let p0 = 0x100;
        image[p0..p0 + 4].copy_from_slice(&1u32.to_le_bytes());
        image[p0 + 4..p0 + 8].copy_from_slice(&4u32.to_le_bytes());
        image[p0 + 8..p0 + 16].copy_from_slice(&0x120u64.to_le_bytes());
        image[p0 + 32..p0 + 40].copy_from_slice(&0x10u64.to_le_bytes());
        // Program header 1: executable load at offset 0x40.
        let p1 = 0x100 + 56;
        image[p1..p1 + 4].copy_from_slice(&1u32.to_le_bytes());
        image[p1 + 4..p1 + 8].copy_from_slice(&5u32.to_le_bytes());
        image[p1 + 8..p1 + 16].copy_from_slice(&0x40u64.to_le_bytes());
        image[p1 + 32..p1 + 40].copy_from_slice(&0x20u64.to_le_bytes());
        for (i, byte) in image.iter_mut().enumerate().skip(0x40).take(0x20) {
            *byte = (i * 7) as u8;
        }
        assert_eq!(elf_program_print(&image), Some(print_of(&image[0x40..0x60])));
    }

    #[test]
    fn program_print_of_running_test_binary_is_stable_when_readable() {
        let image = match std::fs::read("/proc/self/exe") {
            Ok(image) => image,
            Err(_) => return,
        };
        let expected = elf_program_print(&image).unwrap_or(0);
        assert_eq!(program_print(), expected);
        if expected != 0 {
            assert_eq!(program_print(), expected);
        }
    }
}
