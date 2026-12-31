//! `field_figures.py`: what everybody on a place's map looks like
//! (`src/data/field_figures_tables.h`): the figures' tiles, the poses put
//! together from them, the animations, the colours, and who has which.
//!
//! The cartridge has four lists of 256 places in bank E4: tiles, poses,
//! animations' poses and their times. A record of looks names an entry of
//! each. It is the same in both versions.

use std::collections::BTreeMap;

use crate::convert::bytes::push_number;
use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::pictures::tiles;
use crate::convert::CResult;

const FIGURES: usize = 248;
const POSE_SETS: usize = 231;
const ANIMATIONS: usize = 192;
const COLOURS: usize = 253;
const SPRITES: [usize; 4] = [4, 8, 12, 24];
const CHARACTER_TILES: usize = 7;
const TILE: u16 = 0x7FF;
const FLIPPED: u16 = 0x4000;
const POSES_FROM: u32 = 0x3000;
const POSES_END: u32 = 0xA800;
const TIMES_END: u32 = 0xCD00;

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    pack.share(&[
        "figure_tiles",
        "figure_tiles.starts",
        "figure_poses",
        "figure_poses.starts",
        "figure_animations",
        "figure_animation_poses",
        "figure_animation_times",
        "figure_colours",
        "character_looks",
        "person_looks",
        "enemy_looks",
        "enemy_bodies",
    ]);

    let tile_places = rom.u24(0xE4_2000, 256)?;
    let pose_places = rom.u24(0xE4_2300, 256)?;
    let poses_at = rom.u16(0xE4_2600, ANIMATIONS + 1)?;
    let times_at = rom.u16(0xE4_2800, ANIMATIONS)?;
    let mut looks: Vec<Vec<u8>> = Vec::with_capacity(7 + 256 + 256);
    for n in 0..7usize {
        looks.push(rom.u8(0xE4_F000 + u32::try_from(n * 5).map_err(|_| "look offset")?, 5)?);
    }
    for n in 0..256usize {
        looks.push(rom.u8(
            0xE4_F023 + u32::try_from(n * 5).map_err(|_| "look offset")?,
            5,
        )?);
    }
    for n in 0..256usize {
        looks.push(rom.u8(
            0xE4_F600 + u32::try_from(n * 10).map_err(|_| "look offset")?,
            10,
        )?);
    }

    // ---- tiles ----
    let mut starts: Vec<u32> = tile_places
        .iter()
        .take(FIGURES)
        .chain(pose_places.iter().take(POSE_SETS))
        .copied()
        .collect();
    starts.sort_unstable();
    starts.dedup();

    let mut blocks = Vec::with_capacity(FIGURES);
    for figure in 0..FIGURES {
        let place = *tile_places
            .get(figure)
            .ok_or_else(|| format!("no figure tile place {figure}"))?;
        let data = if figure < CHARACTER_TILES {
            let limit = room(place, &starts)?.min((u32::from(TILE) + 1) * 32);
            let len = usize::try_from(limit & !31u32).map_err(|_| "figure room too large")?;
            rom.bytes(place, len)?.to_vec()
        } else {
            let mut data = rom.unpack(place)?;
            let pad = (32 - data.len() % 32) % 32;
            data.resize(data.len() + pad, 0);
            data
        };
        blocks.push(tiles(&data, 4)?);
    }
    pack.blocks("figure_tiles", &blocks)?;

    // ---- poses: a set is there once for every size it is used in ----
    let animation_poses = rom.bytes(0xE4_0000 + POSES_FROM, (POSES_END - POSES_FROM) as usize)?;
    let mut sets: BTreeMap<(u32, usize), usize> = BTreeMap::new();
    for look in &looks {
        let size = usize::from(*look.get(4).ok_or_else(|| "short look".to_owned())? & 3);
        let animation = usize::from(*look.get(3).ok_or_else(|| "short look".to_owned())?);
        let start_at = u32::from(
            *poses_at
                .get(animation)
                .ok_or_else(|| format!("no animation {animation}"))?,
        );
        let end_at = u32::from(
            *poses_at
                .get(animation + 1)
                .ok_or_else(|| format!("no animation end {animation}"))?,
        );
        let length = usize::try_from(
            end_at
                .checked_sub(start_at)
                .ok_or_else(|| format!("animation {animation} runs backwards"))?,
        )
        .map_err(|_| "animation too long")?;
        let listed = rom.u8(0xE4_0000 + start_at, length)?;
        let most = listed
            .iter()
            .copied()
            .filter(|pose| *pose != 0xFF)
            .max()
            .map_or(0usize, usize::from)
            + 1;
        let pose_entry = usize::from(*look.get(1).ok_or_else(|| "short look".to_owned())?);
        let pose_place = *pose_places
            .get(pose_entry)
            .ok_or_else(|| format!("no pose place {pose_entry}"))?;
        let sprites = *SPRITES
            .get(size)
            .ok_or_else(|| format!("bad figure size {size}"))?;
        let capacity = usize::try_from(room(pose_place, &starts)?)
            .map_err(|_| "pose room too large")?
            / (sprites * 10);
        let cap = capacity.min(256);
        let key = (u32::try_from(pose_entry).map_err(|_| "pose index")?, size);
        let value = most.max(cap);
        sets.entry(key)
            .and_modify(|existing| *existing = (*existing).max(value))
            .or_insert(value);
    }

    let mut first: BTreeMap<u32, usize> = BTreeMap::new();
    for &(poses, size) in sets.keys() {
        first.entry(poses).or_insert(size);
    }
    let mut order: Vec<(u32, Option<usize>)> = Vec::new();
    for n in 0..POSE_SETS {
        let n_u32 = u32::try_from(n).map_err(|_| "pose number too large")?;
        order.push((n_u32, first.get(&n_u32).copied()));
    }
    for &(poses, size) in sets.keys() {
        if first.get(&poses).copied() != Some(size) {
            order.push((poses, Some(size)));
        }
    }
    let mut number_of: BTreeMap<(u32, usize), usize> = BTreeMap::new();
    for (number, &(poses, size)) in order.iter().enumerate() {
        if let Some(size) = size {
            number_of.insert((poses, size), number);
        }
    }

    let mut pose_blocks = Vec::with_capacity(order.len());
    for &(poses, size) in &order {
        match size {
            None => pose_blocks.push(Vec::new()),
            Some(size) => {
                let place = *pose_places
                    .get(poses as usize)
                    .ok_or_else(|| format!("no pose place {poses}"))?;
                let count = *sets
                    .get(&(poses, size))
                    .ok_or_else(|| format!("no pose set ({poses}, {size})"))?;
                pose_blocks.push(pose_set(rom, place, size, count)?);
            }
        }
    }
    pack.blocks("figure_poses", &pose_blocks)?;

    // ---- animations ----
    let mut animation_rows = Vec::with_capacity(ANIMATIONS);
    for n in 0..ANIMATIONS {
        let current = u32::from(
            *poses_at
                .get(n)
                .ok_or_else(|| format!("no animation {n}"))?,
        );
        let next = u32::from(
            *poses_at
                .get(n + 1)
                .ok_or_else(|| format!("no animation end {n}"))?,
        );
        let time = u32::from(*times_at.get(n).ok_or_else(|| format!("no time {n}"))?);
        animation_rows.push([
            i64::from(current) - i64::from(POSES_FROM),
            (i64::from(next) - i64::from(current)) >> 2,
            i64::from(time) - i64::from(POSES_END),
        ]);
    }
    pack.records("figure_animations", "3H", &animation_rows)?;
    pack.raw("figure_animation_poses", animation_poses, 1)?;
    pack.raw(
        "figure_animation_times",
        rom.bytes(0xE4_0000 + POSES_END, (TIMES_END - POSES_END) as usize)?,
        1,
    )?;

    // ---- colours and looks ----
    pack.raw("figure_colours", rom.bytes(0xE4_0000, COLOURS * 24)?, 24)?;

    let mut rows = Vec::with_capacity(looks.len());
    for look in &looks {
        let size = usize::from(*look.get(4).ok_or_else(|| "short look".to_owned())? & 3);
        let pose_entry = u32::from(*look.get(1).ok_or_else(|| "short look".to_owned())?);
        let number = *number_of
            .get(&(pose_entry, size))
            .ok_or_else(|| format!("no look pose set ({pose_entry}, {size})"))?;
        rows.push([
            i64::from(*look.first().ok_or_else(|| "empty look".to_owned())?),
            i64::from(*look.get(2).ok_or_else(|| "short look".to_owned())?),
            i64::try_from(number).map_err(|_| "look number too large")?,
            i64::from(*look.get(3).ok_or_else(|| "short look".to_owned())?),
            i64::from(*look.get(4).ok_or_else(|| "short look".to_owned())? & 3),
            i64::from(*look.get(4).ok_or_else(|| "short look".to_owned())? & 0xFC),
        ]);
    }
    let people = rows.len().min(263);
    let character_rows = rows
        .get(..7)
        .ok_or_else(|| "not enough looks for characters".to_owned())?;
    let person_rows = rows
        .get(7..people)
        .ok_or_else(|| "not enough looks for people".to_owned())?;
    let enemy_rows = rows
        .get(263..)
        .ok_or_else(|| "not enough looks for enemies".to_owned())?;
    pack.records("character_looks", "2BH2BBx", character_rows)?;
    pack.records("person_looks", "2BH2BBx", person_rows)?;
    pack.records("enemy_looks", "2BH2BBx", enemy_rows)?;

    // The rest of an enemy's record is for the battle's display.
    let enemy_look_rows = looks
        .get(263..)
        .ok_or_else(|| "not enough enemy looks".to_owned())?;
    let mut bodies = Vec::with_capacity(enemy_look_rows.len());
    for (n, look) in enemy_look_rows.iter().enumerate() {
        let at = 0xE4_F600u32
            .checked_add(
                u32::try_from(n * 10 + 5).map_err(|_| "enemy body offset too large".to_owned())?,
            )
            .ok_or_else(|| "enemy body offset overflow".to_owned())?;
        let signed = rom.s8(at, 2)?;
        let x = *signed
            .first()
            .ok_or_else(|| "short enemy body coordinates".to_owned())?;
        let y = *signed
            .get(1)
            .ok_or_else(|| "short enemy body coordinates".to_owned())?;
        bodies.push([
            i64::from(x),
            i64::from(y),
            i64::from(*look.get(7).ok_or_else(|| "short enemy look".to_owned())?),
            i64::from(*look.get(8).ok_or_else(|| "short enemy look".to_owned())?),
            i64::from(*look.get(9).ok_or_else(|| "short enemy look".to_owned())? & 7),
            i64::from(*look.get(9).ok_or_else(|| "short enemy look".to_owned())? >> 4),
        ]);
    }
    pack.records("enemy_bodies", "2b4B", &bodies)?;
    Ok(())
}

fn room(place: u32, starts: &[u32]) -> CResult<u32> {
    let end = (place & 0xFF_0000)
        .checked_add(0x1_0000)
        .ok_or_else(|| "figure bank end overflow".to_owned())?;
    let next = starts
        .iter()
        .copied()
        .filter(|start| *start > place)
        .min()
        .unwrap_or(end)
        .min(end);
    next.checked_sub(place)
        .ok_or_else(|| format!("figure place {place:06X} after its bank"))
}

/// The words of a pose that are the four tiles of one of its sprites:
/// upper left, upper right, lower left, lower right. A pose lists its tiles
/// in rows of 16, but in rows of 8 where there are only four sprites side by
/// side.
pub fn sprite_words(size: usize, sprite: usize) -> (usize, usize, usize, usize) {
    let (upper, below) = if size == 0 {
        (sprite * 2, 8)
    } else if size == 2 {
        (sprite / 4 * 16 + sprite % 4 * 2, 8)
    } else {
        (sprite / 8 * 32 + sprite % 8 * 2, 16)
    };
    (upper, upper + 1, upper + below, upper + below + 1)
}

/// A `PoseSprite` (`src/data/field_figures_tables.h`) for each sprite of each
/// pose.
fn pose_set(rom: &Cartridge, place: u32, size: usize, count: usize) -> CResult<Vec<u8>> {
    let sprites = *SPRITES
        .get(size)
        .ok_or_else(|| format!("bad figure size {size}"))?;
    let long = sprites * 10;
    let mut out = Vec::with_capacity(count * sprites * 10);
    for pose in 0..count {
        let at = place
            .checked_add(
                u32::try_from(pose * long).map_err(|_| "pose offset too large".to_owned())?,
            )
            .ok_or_else(|| "pose offset overflow".to_owned())?;
        let words = rom.u16(at, sprites * 4)?;
        let apart = rom.s8(
            at.checked_add(u32::try_from(sprites * 8).map_err(|_| "pose offset too large")?)
                .ok_or_else(|| "pose offset overflow".to_owned())?,
            sprites * 2,
        )?;
        for sprite in 0..sprites {
            let (a, b, c, d) = sprite_words(size, sprite);
            let mask = TILE | FLIPPED;
            let tile_words = [
                *words.get(a).ok_or_else(|| "pose tile word out of range".to_owned())? & mask,
                *words.get(b).ok_or_else(|| "pose tile word out of range".to_owned())? & mask,
                *words.get(c).ok_or_else(|| "pose tile word out of range".to_owned())? & mask,
                *words.get(d).ok_or_else(|| "pose tile word out of range".to_owned())? & mask,
            ];
            let x = *apart
                .get(sprite * 2)
                .ok_or_else(|| "pose sprite apart out of range".to_owned())?;
            let y = *apart
                .get(sprite * 2 + 1)
                .ok_or_else(|| "pose sprite apart out of range".to_owned())?;
            push_pose_sprite(&mut out, x, y, tile_words)?;
        }
    }
    Ok(out)
}

fn push_pose_sprite(out: &mut Vec<u8>, x: i8, y: i8, words: [u16; 4]) -> CResult<()> {
    push_number(out, "s8", i64::from(x))?;
    push_number(out, "s8", i64::from(y))?;
    for word in words {
        push_number(out, "u16", i64::from(word))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_words_follow_pose_layouts() {
        assert_eq!(sprite_words(0, 0), (0, 1, 8, 9));
        assert_eq!(sprite_words(0, 3), (6, 7, 14, 15));
        assert_eq!(sprite_words(1, 0), (0, 1, 16, 17));
        assert_eq!(sprite_words(1, 7), (14, 15, 30, 31));
        assert_eq!(sprite_words(2, 5), (18, 19, 26, 27));
        assert_eq!(sprite_words(3, 23), (78, 79, 94, 95));
    }

    #[test]
    fn pose_sprite_packs_signed_coordinates_and_masked_words() {
        let mut out = Vec::new();
        push_pose_sprite(&mut out, -2, 5, [0x1234, 0xFFFF, 0x0000, 0x4800])
            .expect("pose sprite");
        assert_eq!(
            out,
            vec![0xFE, 0x05, 0x34, 0x12, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x48]
        );
    }
}
