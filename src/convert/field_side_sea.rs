//! `field_side_sea.py`: the coasts beside the capes by the sea and their skies.

use crate::convert::field_side_sea_data::{SEA_LAYERS, SEA_PATCHES};

pub struct SeaSide {
    pub places: &'static [u16],
    pub layers: &'static str,
    pub first: i32,
    pub last: i32,
    pub top: i32,
    pub rows: i32,
    pub columns: i32,
    pub fill: Option<(i32, i32, i32)>,
    pub patches: &'static str,
}

pub const SIDES: [SeaSide; 5] = [
    SeaSide {
        places: &[0x03F, 0x1AC],
        layers: SEA_LAYERS[0],
        first: 0,
        last: 15,
        top: 0,
        rows: 32,
        columns: 18,
        fill: Some((185, 0, 0)),
        patches: SEA_PATCHES[0],
    },
    SeaSide {
        places: &[0x127],
        layers: SEA_LAYERS[1],
        first: 0,
        last: 15,
        top: 0,
        rows: 32,
        columns: 18,
        fill: Some((164, 0, 0)),
        patches: SEA_PATCHES[1],
    },
    SeaSide {
        places: &[0x1ED],
        layers: SEA_LAYERS[2],
        first: 0,
        last: 15,
        top: 0,
        rows: 16,
        columns: 18,
        fill: Some((197, 0, 0)),
        patches: SEA_PATCHES[2],
    },
    SeaSide {
        places: &[0x085],
        layers: SEA_LAYERS[3],
        first: 46,
        last: 63,
        top: 0,
        rows: 16,
        columns: 17,
        fill: Some((185, 0, 8)),
        patches: SEA_PATCHES[3],
    },
    SeaSide {
        places: &[0x1ED],
        layers: SEA_LAYERS[4],
        first: 0,
        last: 15,
        top: 0,
        rows: 32,
        columns: 18,
        fill: None,
        patches: SEA_PATCHES[4],
    },
];

pub const AS_LAID: [u16; 1] = [0x085];

pub struct SeaSky {
    pub places: &'static [u16],
    pub sides: &'static [crate::convert::field_side_bridge::SideSpec],
    pub high: i32,
}

pub static SKIES: [SeaSky; 2] = [
    SeaSky {
        places: &[0x03F, 0x1AC],
        sides: &crate::convert::field_side_bridge::CAPE,
        high: 4,
    },
    SeaSky {
        places: &[0x127],
        sides: &crate::convert::field_side_bridge::DUSK,
        high: 8,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn number_count(text: &str) -> usize {
        let mut count = 0usize;
        let mut in_number = false;
        for ch in text.chars() {
            if ch.is_ascii_digit() {
                if !in_number {
                    count += 1;
                    in_number = true;
                }
            } else {
                in_number = false;
            }
        }
        count
    }

    #[test]
    fn every_coast_patch_table_has_whole_seven_number_patches() {
        assert_eq!(SEA_PATCHES.len(), 5);
        for patch in SEA_PATCHES {
            let count = number_count(patch);
            assert!(count > 0);
            assert_eq!(count % 7, 0);
        }
    }
}
