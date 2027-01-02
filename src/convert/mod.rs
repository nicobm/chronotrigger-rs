//! Pure-Rust ROM -> `game.dat` converter.
//!
//! Port of the upstream `native/ct/tools/convert` reference. Reads the
//! player's own USA/Japan SNES cartridges, extracts and decodes every data
//! section and writes the `CTDATA` container used by the game. No ROM or
//! game data is bundled with the repository.

#![allow(dead_code, clippy::type_complexity, clippy::needless_range_loop)]

pub mod battle_attacks;
pub mod battle_enemies;
pub mod battle_party;
pub mod btlgfx_actions;
pub mod btlgfx_effects;
pub mod btlgfx_figures;
pub mod btlgfx_scene;
pub mod btlgfx_windows;
pub mod bytes;
pub mod cartridge;
pub mod cloud_field;
pub mod cpython_random;
pub mod effect_sides;
pub mod field_figures;
pub mod field_moving;
pub mod field_numbers;
pub mod field_places;
pub mod field_screen;
pub mod field_scripts;
pub mod field_side_bridge;
pub mod field_side_earth;
pub mod field_side_gate;
pub mod field_side_growth;
pub mod field_side_halls;
pub mod field_side_huts;
pub mod field_side_huts_data;
pub mod field_side_leaves;
pub mod field_side_mist;
pub mod field_side_moonlight;
pub mod field_side_more;
pub mod field_side_noise;
pub mod field_side_patches;
pub mod field_side_quilt;
pub mod field_side_rooms;
pub mod field_side_scatter;
pub mod field_side_sea;
pub mod field_side_sea_data;
pub mod field_side_shapes;
pub mod field_side_sky;
pub mod field_side_valley;
pub mod field_side_water;
pub mod field_sides;
pub mod items;
pub mod last_battle_eras;
pub mod last_battle_sides;
pub mod menu_lists;
pub mod menu_pictures;
pub mod menu_screens;
pub mod movies;
pub mod pack;
pub mod pause;
pub mod pictures;
pub mod py_random;
pub mod restored;
pub mod pymath;
pub mod scene_core;
pub mod scene_craft;
pub mod scene_flight;
pub mod scene_future;
pub mod scene_planes;
pub mod scene_program;
pub mod scene_quilt;
pub mod scene_race;
pub mod scene_race_land;
pub mod scene_random;
pub mod scene_staff;
pub mod scene_title;
pub mod scene_turning;
pub mod scene_whirl;
pub mod shell;
pub mod sound;
pub mod text;
pub mod the_end;
pub mod world_1999;
pub mod world_dial;
pub mod world_figures;
pub mod world_map;
pub mod world_script;
pub mod world_sky;

use std::path::Path;

use cartridge::{Cartridge, Version};
use pack::{merged, write_sections, Pack};

pub type CResult<T> = Result<T, String>;

/// The order of parts from `native/ct/src/data/parts.h`.
pub const PART_NAMES: [&str; 36] = [
    "text",
    "scene_core",
    "sound",
    "scene_title",
    "pause",
    "field_figures",
    "shell",
    "world_script",
    "world_map",
    "world_figures",
    "world_dial",
    "field_places",
    "field_moving",
    "scene_turning",
    "scene_future",
    "field_numbers",
    "field_screen",
    "field_scripts",
    "btlgfx_actions",
    "menu_screens",
    "menu_pictures",
    "menu_lists",
    "items",
    "battle_attacks",
    "battle_enemies",
    "battle_party",
    "btlgfx_effects",
    "btlgfx_figures",
    "btlgfx_windows",
    "btlgfx_scene",
    "scene_whirl",
    "scene_craft",
    "scene_flight",
    "scene_staff",
    "scene_race",
    "field_sides",
];

/// Builds one language/version pack by running the parts in `parts.h` order.
pub fn build_pack(rom: &Cartridge) -> CResult<Pack> {
    let mut pack = Pack::new();
    for name in PART_NAMES {
        build_part(name, rom, &mut pack)?;
    }
    Ok(pack)
}

fn build_part(name: &str, rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    match name {
        "text" => text::build(rom, pack),
        "scene_core" => scene_core::build(rom, pack),
        "sound" => sound::build(rom, pack),
        "scene_title" => scene_title::build(rom, pack),
        "pause" => pause::build(rom, pack),
        "field_figures" => field_figures::build(rom, pack),
        "shell" => shell::build(rom, pack),
        "world_script" => world_script::build(rom, pack),
        "world_map" => world_map::build(rom, pack),
        "world_figures" => world_figures::build(rom, pack),
        "world_dial" => world_dial::build(rom, pack),
        "field_places" => field_places::build(rom, pack),
        "field_moving" => field_moving::build(rom, pack),
        "scene_turning" => scene_turning::build(rom, pack),
        "scene_future" => scene_future::build(rom, pack),
        "field_numbers" => field_numbers::build(rom, pack),
        "field_screen" => field_screen::build(rom, pack),
        "field_scripts" => field_scripts::build(rom, pack),
        "btlgfx_actions" => btlgfx_actions::build(rom, pack),
        "menu_screens" => menu_screens::build(rom, pack),
        "menu_pictures" => menu_pictures::build(rom, pack),
        "menu_lists" => menu_lists::build(rom, pack),
        "items" => items::build(rom, pack),
        "battle_attacks" => battle_attacks::build(rom, pack),
        "battle_enemies" => battle_enemies::build(rom, pack),
        "battle_party" => battle_party::build(rom, pack),
        "btlgfx_effects" => btlgfx_effects::build(rom, pack),
        "btlgfx_figures" => btlgfx_figures::build(rom, pack),
        "btlgfx_windows" => btlgfx_windows::build(rom, pack),
        "btlgfx_scene" => btlgfx_scene::build(rom, pack),
        "scene_whirl" => scene_whirl::build(rom, pack),
        "scene_craft" => scene_craft::build(rom, pack),
        "scene_flight" => scene_flight::build(rom, pack),
        "scene_staff" => scene_staff::build(rom, pack),
        "scene_race" => scene_race::build(rom, pack),
        "field_sides" => field_sides::build(rom, pack),
        other => Err(format!("unknown converter part: {other}")),
    }
}

/// Converts the given cartridges to a `game.dat` at `out`.
///
/// When `japanese` is `None`, the USA cartridge is used for both language
/// slots (single-cartridge fixture, matching the local testing setup).
pub fn convert_cartridges(
    usa: &Path,
    japanese: Option<&Path>,
    out: &Path,
) -> CResult<usize> {
    let usa_rom = Cartridge::load(Version::Us, usa)?;
    let jp_rom = match japanese {
        Some(path) => Some(Cartridge::load(Version::Jp, path)?),
        None => None,
    };
    let english = build_pack(&usa_rom)?;
    let japanese_pack = match &jp_rom {
        Some(rom) => build_pack(rom)?,
        None => build_pack(&usa_rom)?,
    };
    let sections = merged(&english, &japanese_pack)?;
    write_sections(out, &sections, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_order_matches_parts_h() {
        assert_eq!(PART_NAMES.len(), 36);
        assert_eq!(PART_NAMES[0], "text");
        assert_eq!(PART_NAMES[35], "field_sides");
    }
}
