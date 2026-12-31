//! `btlgfx_scene.py`: the living background of the last battle.

use std::collections::HashMap;
use std::rc::Rc;

use crate::convert::cartridge::Cartridge;
use crate::convert::field_sides;
use crate::convert::last_battle_eras;
use crate::convert::pack::Pack;
use crate::convert::pictures::cells;
use crate::convert::CResult;

const PICTURES: usize = 5;
const SET_COLOURS: usize = 14;
const SETS: usize = 9;
const WAVE_LINES: usize = 32;

fn cell_list(words: &[u16]) -> Vec<[i32; 5]> {
    cells(words)
        .as_chunks::<6>().0.iter()
        .map(|chunk| {
            [
                i32::from(u16::from_le_bytes([chunk[0], chunk[1]])),
                i32::from(chunk[2]),
                i32::from(chunk[3]),
                i32::from(chunk[4]),
                i32::from(chunk[5]),
            ]
        })
        .collect()
}

fn wide_pictures(
    rom: &Cartridge,
    words: &[Vec<u16>],
    sheets: &[u8],
    colours: &[Vec<u8>],
) -> CResult<Vec<(Vec<[i32; 5]>, Vec<u8>)>> {
    let places = Rc::new(field_sides::Maps::new(rom)?);
    let mut cache: HashMap<(u16, i32), Vec<Vec<Option<i32>>>> = HashMap::new();
    let mut out = Vec::new();
    for (era, picture) in words.iter().enumerate() {
        let mut art = vec![0u8; 1024 * 64];
        for n in 0..4usize {
            let Some(&sheet) = sheets.get(era * 4 + n) else {
                continue;
            };
            if sheet != 0xFF
                && let Some(tiles) = places.sheets.0.get(usize::from(sheet)) {
                    let data = tiles.get(..128 * 64).unwrap_or(tiles.as_slice());
                    let start = (256 + n * 128) * 64;
                    if let Some(slot) = art.get_mut(start..start + data.len()) {
                        slot.copy_from_slice(data);
                    }
                }
        }
        let mut own = Vec::with_capacity(3);
        let colour_bytes = colours.get(era).map(Vec::as_slice).unwrap_or(&[]);
        for n in 0..3usize {
            let mut palette = Vec::with_capacity(16);
            for k in 0..16usize {
                let at = (n * 16 + k) * 2;
                let value = colour_bytes
                    .get(at..at + 2)
                    .map(|pair| i32::from(u16::from_le_bytes([pair[0], pair[1]])))
                    .unwrap_or(0);
                palette.push(value);
            }
            own.push(palette);
        }
        let mut layer_of = |place: u16, layer: i32| -> Vec<Vec<Option<i32>>> {
            if let Some(found) = cache.get(&(place, layer)) {
                return found.clone();
            }
            let (side, rows) = field_sides::whole_layer(&places, place, layer);
            let result: Vec<Vec<Option<i32>>> = rows
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|dot| {
                            if dot != 0 {
                                Some(
                                    side.colours
                                        .get(dot as usize)
                                        .copied()
                                        .unwrap_or(0),
                                )
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .collect();
            cache.insert((place, layer), result.clone());
            result
        };
        let picture_cells = cell_list(picture);
        out.push(last_battle_eras::wide_picture(
            era,
            &picture_cells,
            &art,
            &own,
            &mut layer_of,
        ));
    }
    Ok(out)
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "scene_pictures",
        "last_battle_maps",
        "scene_colours",
        "scene_other_colours",
        "scene_colour_sets",
        "scene_starts",
        "scene_waves",
        "scene_wide_maps",
        "scene_side_art",
        "scene_side_art.starts",
    ]);
    let sheets = rom.bytes(0xD1ECDB, PICTURES * 4)?;
    pack.raw("scene_pictures", sheets, 4)?;
    let mut maps = Vec::new();
    for place in rom.u24(0xD0E000, PICTURES)? {
        maps.push(rom.unpack(place)?);
    }
    let words: Vec<Vec<u16>> = maps
        .iter()
        .map(|data| {
            (0..0x800usize)
                .step_by(2)
                .map(|at| {
                    u16::from(data.get(at).copied().unwrap_or(0))
                        | (u16::from(data.get(at + 1).copied().unwrap_or(0)) << 8)
                })
                .collect()
        })
        .collect();
    let colour_starts = rom.u16(0xD1ECCF, PICTURES)?;
    let mut colours = Vec::new();
    for first in colour_starts {
        colours.push(rom.bytes(0xD0FA00 + u32::from(first), 0x60)?.to_vec());
    }
    let all_cells: Vec<u8> = words
        .iter()
        .flat_map(|picture| cells(picture))
        .collect();
    pack.raw("last_battle_maps", &all_cells, 32 * 32 * 6)?;
    let wide = wide_pictures(rom, &words, sheets, &colours)?;
    let mut wide_maps = Vec::new();
    for (picture, _) in &wide {
        for cell in picture {
            wide_maps.extend_from_slice(&(cell[0] as u16).to_le_bytes());
            wide_maps.push(cell[1] as u8);
            wide_maps.push(cell[2] as u8);
            wide_maps.push(cell[3] as u8);
            wide_maps.push(cell[4] as u8);
        }
    }
    pack.raw(
        "scene_wide_maps",
        &wide_maps,
        (last_battle_eras::CELLS * last_battle_eras::WIDE * 6) as usize,
    )?;
    let art: Vec<Vec<u8>> = wide.iter().map(|(_, art)| art.clone()).collect();
    pack.blocks("scene_side_art", &art)?;
    let joined_colours: Vec<u8> = colours.iter().flatten().copied().collect();
    pack.raw("scene_colours", &joined_colours, 0x60)?;
    pack.raw(
        "scene_other_colours",
        rom.bytes(0xD0FD00, 0x60)?,
        0x20,
    )?;
    let mut sets = Vec::new();
    for first in rom.u16(0xD1E9EF, SETS)? {
        sets.extend_from_slice(rom.bytes(0xD0FBE2 + u32::from(first), SET_COLOURS * 2)?);
    }
    pack.raw("scene_colour_sets", &sets, SET_COLOURS * 2)?;
    pack.raw(
        "scene_starts",
        rom.bytes(0xD1EA21, 3 * SET_COLOURS)?,
        SET_COLOURS,
    )?;
    let waves = rom.s16(0xCEE08E, WAVE_LINES * 2)?;
    let rows: Vec<[i64; 2]> = waves
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| [i64::from(pair[0]), i64::from(pair[1])])
        .collect();
    pack.records("scene_waves", "2b", &rows)?;
    Ok(())
}
