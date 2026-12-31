//! Borrowed views of the game tables the world maps and the text program use.
//!
//! `GameTables` is the source of truth in a running game; tests build only
//! the small slices they need from here without a full CTDATA fixture.

use crate::data::tables::text::NAME_ROW;
use crate::data::tables::world::{
    DialCorner, DialSign, EraMapSize, WorldBigTiles, WorldEvent, WorldExit, WorldFiguresTables,
    WorldGroundKinds, WorldMaps, WorldMark, WorldPace, WorldPart, WorldPicture, WorldPictureStep,
    WorldRecord, WorldRegions, WorldShadow, WorldSpeed, WorldStep, WorldTileCopy,
};
use crate::data::tables::{GameTables, Glyph};
use crate::data::format::BlockSet;

/// The text tables used by the shared text writer (`data/text_tables.h`).
#[derive(Clone, Copy, Debug)]
pub struct TextData<'a> {
    pub glyphs: &'a [Glyph],
    pub glyph_widths: &'a [u8],
    pub common_words: Option<&'a BlockSet<'a>>,
    pub item_names: &'a [[u8; NAME_ROW]],
    pub technique_names: &'a [[u8; NAME_ROW]],
    pub enemy_names: &'a [[u8; NAME_ROW]],
    pub second_nickname: &'a [u8],
}

impl Default for TextData<'_> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<'a> TextData<'a> {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            glyphs: &[],
            glyph_widths: &[],
            common_words: None,
            item_names: &[],
            technique_names: &[],
            enemy_names: &[],
            second_nickname: &[],
        }
    }

    #[must_use]
    pub fn from_game(tables: &'a GameTables<'_>) -> Self {
        Self {
            glyphs: &tables.text_glyphs,
            glyph_widths: &tables.text_glyph_widths,
            common_words: Some(&tables.text_common_words),
            item_names: &tables.item_names,
            technique_names: &tables.technique_names,
            enemy_names: &tables.enemy_names,
            second_nickname: &tables.text_second_nickname,
        }
    }

    #[must_use]
    pub fn glyph(&self, letter: u16) -> Option<&Glyph> {
        self.glyphs.get(usize::from(letter))
    }

    #[must_use]
    pub fn glyph_width(&self, letter: u16) -> u8 {
        self.glyph_widths
            .get(usize::from(letter))
            .copied()
            .unwrap_or(0)
    }

    #[must_use]
    pub fn common_word(&self, number: usize) -> Option<&'a [u8]> {
        self.common_words.and_then(|words| words.get(number))
    }
}

/// All immutable world data tables (`world_*_tables.h` and `text_tables.h`).
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldTables<'a> {
    // world_script_tables.h
    pub world_steps: &'a [WorldStep],
    pub world_first_steps: &'a [u16],
    pub world_engine_scripts: &'a [u16],
    pub world_event_scripts: &'a [[u16; 2]],
    pub world_tile_copies: &'a [WorldTileCopy],
    pub world_picture_scripts: &'a [u16],
    pub world_picture_steps: &'a [WorldPictureStep],
    pub world_pictures: &'a [WorldPicture],
    pub world_parts: &'a [WorldPart],

    // world_map_tables.h
    pub world_tile_blocks: Option<&'a BlockSet<'a>>,
    pub world_sprite_blocks: Option<&'a BlockSet<'a>>,
    pub world_colour_blocks: Option<&'a BlockSet<'a>>,
    pub world_fixed_colours: &'a [[u16; 16]],
    pub world_big_tiles: &'a [WorldBigTiles],
    pub world_maps: &'a [WorldMaps],
    pub world_ground_kinds: &'a [WorldGroundKinds],
    pub world_regions: &'a [WorldRegions],
    pub world_layer_3_maps: Option<&'a BlockSet<'a>>,
    pub world_long_layer_3_maps: Option<&'a BlockSet<'a>>,
    pub world_wide_clouds_tiles: &'a [crate::video::picture::Tile],
    pub world_wide_clouds: &'a [crate::video::lines::Cell],
    pub world_records: &'a [WorldRecord],
    pub world_exits: &'a [WorldExit],
    pub world_events: &'a [WorldEvent],
    pub world_marks: &'a [WorldMark],
    pub world_place_names: Option<&'a BlockSet<'a>>,

    // world_figures_tables.h
    pub world_quarter_directions: &'a [[u8; 32]],
    pub world_facing_of_angle: &'a [u8],
    pub world_sines: &'a [i8],
    pub world_fine_sines: &'a [u8],
    pub world_chance_numbers: &'a [u8],
    pub world_noise: &'a [i16],
    pub world_way_to_look: &'a [u8],
    pub world_walking_pictures: &'a [[u8; 2]],
    pub world_standing_pictures: &'a [u8],
    pub world_epoch_speeds: &'a [WorldPace],
    pub world_epoch_pictures: &'a [[u8; 4]],
    pub world_dactyl_speeds: &'a [WorldPace],
    pub world_dactyl_pictures: &'a [u8],
    pub world_dactyl_shadows: &'a [WorldShadow],
    pub world_wing_places: &'a [[WorldPace; 2]],
    pub world_wing_pictures: &'a [[u8; 4]],
    pub world_chance_speeds: &'a [WorldSpeed],
    pub world_ground_tilts: &'a [u8],
    pub world_dot_patterns: &'a [[u8; 8]],
    pub world_name_sprites: &'a [u8],
    pub world_name_offsets: &'a [i8],

    // world_dial_tables.h
    pub dial_sprite_tiles: &'a [crate::video::picture::Tile],
    pub dial_colours: &'a [u16],
    pub dial_ground: &'a [[u8; 32]],
    pub dial_ground_tiles: &'a [crate::video::picture::Tile],
    pub dial_places: &'a [[u16; 7]],
    pub dial_angles: &'a [i16],
    pub dial_needle: &'a [DialCorner],
    pub dial_signs: &'a [DialSign],
    pub era_map_sprite_tiles: &'a [crate::video::picture::Tile],
    pub era_map_colours: &'a [u16],
    pub era_map_sizes: &'a [EraMapSize],
    pub era_map_name_places: &'a [u16],
    pub era_map_names: &'a [u8],

    // text_tables.h
    pub text: TextData<'a>,
}

impl<'a> WorldTables<'a> {
    #[must_use]
    pub fn from_game(tables: &'a GameTables<'_>) -> Self {
        Self {
            world_steps: &tables.world_steps,
            world_first_steps: &tables.world_first_steps,
            world_engine_scripts: &tables.world_engine_scripts,
            world_event_scripts: &tables.world_event_scripts,
            world_tile_copies: &tables.world_tile_copies,
            world_picture_scripts: &tables.world_picture_scripts,
            world_picture_steps: &tables.world_picture_steps,
            world_pictures: &tables.world_pictures,
            world_parts: &tables.world_parts,
            world_tile_blocks: Some(&tables.world_tile_blocks),
            world_sprite_blocks: Some(&tables.world_sprite_blocks),
            world_colour_blocks: Some(&tables.world_colour_blocks),
            world_fixed_colours: &tables.world_fixed_colours,
            world_big_tiles: &tables.world_big_tiles,
            world_maps: &tables.world_maps,
            world_ground_kinds: &tables.world_ground_kinds,
            world_regions: &tables.world_regions,
            world_layer_3_maps: Some(&tables.world_layer_3_maps),
            world_long_layer_3_maps: Some(&tables.world_long_layer_3_maps),
            world_wide_clouds_tiles: &tables.world_wide_clouds_tiles,
            world_wide_clouds: &tables.world_wide_clouds,
            world_records: &tables.world_records,
            world_exits: &tables.world_exits,
            world_events: &tables.world_events,
            world_marks: &tables.world_marks,
            world_place_names: Some(&tables.world_place_names),
            world_quarter_directions: &tables.world_quarter_directions,
            world_facing_of_angle: &tables.world_facing_of_angle,
            world_sines: &tables.world_sines,
            world_fine_sines: &tables.world_fine_sines,
            world_chance_numbers: &tables.world_chance_numbers,
            world_noise: &tables.world_noise,
            world_way_to_look: &tables.world_way_to_look,
            world_walking_pictures: &tables.world_walking_pictures,
            world_standing_pictures: &tables.world_standing_pictures,
            world_epoch_speeds: &tables.world_epoch_speeds,
            world_epoch_pictures: &tables.world_epoch_pictures,
            world_dactyl_speeds: &tables.world_dactyl_speeds,
            world_dactyl_pictures: &tables.world_dactyl_pictures,
            world_dactyl_shadows: &tables.world_dactyl_shadows,
            world_wing_places: &tables.world_wing_places,
            world_wing_pictures: &tables.world_wing_pictures,
            world_chance_speeds: &tables.world_chance_speeds,
            world_ground_tilts: &tables.world_ground_tilts,
            world_dot_patterns: &tables.world_dot_patterns,
            world_name_sprites: &tables.world_name_sprites,
            world_name_offsets: &tables.world_name_offsets,
            dial_sprite_tiles: &tables.dial_sprite_tiles,
            dial_colours: &tables.dial_colours,
            dial_ground: &tables.dial_ground,
            dial_ground_tiles: &tables.dial_ground_tiles,
            dial_places: &tables.dial_places,
            dial_angles: &tables.dial_angles,
            dial_needle: &tables.dial_needle,
            dial_signs: &tables.dial_signs,
            era_map_sprite_tiles: &tables.era_map_sprite_tiles,
            era_map_colours: &tables.era_map_colours,
            era_map_sizes: &tables.era_map_sizes,
            era_map_name_places: &tables.era_map_name_places,
            era_map_names: &tables.era_map_names,
            text: TextData::from_game(tables),
        }
    }

    /// An empty table view for tests and headless setup. Fill only the
    /// slices the scenario uses.
    #[must_use]
    pub fn minimal() -> WorldTables<'static> {
        WorldTables {
            world_steps: &[],
            world_first_steps: &[],
            world_engine_scripts: &[],
            world_event_scripts: &[],
            world_tile_copies: &[],
            world_picture_scripts: &[],
            world_picture_steps: &[],
            world_pictures: &[],
            world_parts: &[],
            world_tile_blocks: None,
            world_sprite_blocks: None,
            world_colour_blocks: None,
            world_fixed_colours: &[],
            world_big_tiles: &[],
            world_maps: &[],
            world_ground_kinds: &[],
            world_regions: &[],
            world_layer_3_maps: None,
            world_long_layer_3_maps: None,
            world_wide_clouds_tiles: &[],
            world_wide_clouds: &[],
            world_records: &[],
            world_exits: &[],
            world_events: &[],
            world_marks: &[],
            world_place_names: None,
            world_quarter_directions: &[],
            world_facing_of_angle: &[],
            world_sines: &[],
            world_fine_sines: &[],
            world_chance_numbers: &[],
            world_noise: &[],
            world_way_to_look: &[],
            world_walking_pictures: &[],
            world_standing_pictures: &[],
            world_epoch_speeds: &[],
            world_epoch_pictures: &[],
            world_dactyl_speeds: &[],
            world_dactyl_pictures: &[],
            world_dactyl_shadows: &[],
            world_wing_places: &[],
            world_wing_pictures: &[],
            world_chance_speeds: &[],
            world_ground_tilts: &[],
            world_dot_patterns: &[],
            world_name_sprites: &[],
            world_name_offsets: &[],
            dial_sprite_tiles: &[],
            dial_colours: &[],
            dial_ground: &[],
            dial_ground_tiles: &[],
            dial_places: &[],
            dial_angles: &[],
            dial_needle: &[],
            dial_signs: &[],
            era_map_sprite_tiles: &[],
            era_map_colours: &[],
            era_map_sizes: &[],
            era_map_name_places: &[],
            era_map_names: &[],
            text: TextData::empty(),
        }
    }
}

/// Keep a reference to `WorldFiguresTables` useful for callers assembling
/// partial table views in tests without importing every type twice.
pub fn figures_from(tables: &WorldFiguresTables) -> (&[[u8; 32]], &[i8]) {
    (&tables.world_quarter_directions, &tables.world_sines)
}
