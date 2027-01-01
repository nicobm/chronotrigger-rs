//! Every non-sound game-data table for one language selection.

use super::super::cursor::DataRecord;
use super::super::format::{BlockSet, Data, DataError};
use super::text::{EraMapPicture, LockLetter, NAME_ROW, ShellPicture, ShellTables, TextTables};
use super::scenes::{
    SceneCoreTables, SceneCraftTables, SceneFlightTables, SceneFutureTables, ScenePart,
    SceneRaceTables, SceneStaffTables, SceneTitleTables, SceneTurningTables, SceneWhirlTables,
};
use super::field::{
    DESIGN_COLOURS, DIALOGUE_LISTS, EnemyBody, FIGURE_COLOURS, FRAME_TILES, FieldFiguresTables,
    FieldMovingTables, FieldNumbersTables, FieldPlacesTables, FieldScreenTables,
    FieldScriptsTables, FieldSidesTables, FigureAnimations, FigureLook, GroundSlope,
    MOVING_TILES, MapGround, MapTile, MovingTile, PLACE_COLOUR_MOVES, PLACE_PALETTES,
    PLACE_PALETTE_COLOURS, PlaceChest, PlaceColourMove, PlaceExit, PlaceLayout, PlaceRecord,
    PoseSprite, QUARTER_STEPS, SHEETS_A_SET,
};
use super::world::{
    DIAL_GROUND_SIDE, DIRECTION_STEPS, DialCorner, DialSign, ERAS, EraMapSize, WAYS,
    WorldBigTiles, WorldDialTables, WorldEvent, WorldExit, WorldFiguresTables,
    WorldGroundKinds, WorldMapTables, WorldMaps, WorldMark, WorldPace, WorldPart, WorldPicture,
    WorldPictureStep, WorldRecord, WorldRegions, WorldScriptTables, WorldShadow, WorldSpeed,
    WorldStep, WorldTileCopy,
};
use super::items::{
    Abilities, AccessoryRecord, AddedEffect, ArmourRecord, AttackStep, BattleAttacksTables,
    BattleEnemiesTables, BattlePartyTables, Character, EnemyAttack, EnemyLoot, EnemyRecord,
    EnemyScript, FigureRaise, GAIN_STEPS, GainStep, ItemFacts, ItemUse, ItemsTables,
    MemberOrder, OWN_TECHNIQUES, SPEED_THAT_COUNTS, ScriptAction, ScriptCondition, ScriptPart,
    ShowPoints, StrikeArea, TechniqueGroup, TechniqueRecord, WeaponRecord,
};
use super::battle_gfx::{
    ActionArt, ActionColour, ActionFrame, ActionFrameSet, ActionScriptHead, BLOW_LOOKS,
    BOUNCE_STEPS, BtlgfxActionsTables, BtlgfxEffectsTables, BtlgfxFiguresTables,
    BtlgfxSceneTables, BtlgfxWindowsTables, COMMAND_WINDOW_COLUMNS, COMMAND_WORDS_LETTERS,
    COMMAND_WORDS_ROWS, ColourChange, DissolveFade, EFFECT_SET_TILES, EffectLayout,
    EffectPicture, EffectPiece, EffectRecord, EnemyMove, FlashTime, GLOW_STEPS, HOP_STEPS,
    HopStep, LastBattleMap, MESSAGE_COLUMNS, MarkSprite, ModelCorner, PathLook, PathTurn,
    SCENE_SHEETS, SceneColours, SceneWideMap, SpecialEnemyWish, SpeedStep, StateLook,
    TECHNIQUE_SIDE_LETTERS, TechniqueHeading, WindowFrameCells,
};
use super::menus::{
    ElementPicture, FACE_TILES, HandPlace, MENU_DESIGN_COLOURS, MenuCommand, MenuListsTables,
    MenuMix, MenuPicturesTables, MenuScreensTables, MenuShading, PAUSE_FACE_COLOURS,
    PAUSE_FACE_TILES, PAUSE_LETTER_COLOURS, PAUSE_STORY_NAME, PAUSE_WINDOW_COLOURS,
    PAUSE_WINDOW_TILES, PauseTables, RunList, TechniqueHeal,
};
#[cfg(feature = "touch")]
use super::touch_texts::TouchTexts;
use super::{CHARACTERS, Cell, Glyph, MEMBERS, NAME_LETTERS, Tile};
use crate::system::types::Language;

/// Every non-sound table of the reference `data_bind_*` parts, loaded for
/// one language. Field names mirror the C globals (snake_case).
#[derive(Clone, Debug, Default)]
pub struct GameTables<'a> {
    pub text_glyphs: Vec<Glyph>,
    pub text_glyph_count: u32,
    pub text_glyph_widths: Vec<u8>,
    pub text_common_words: BlockSet<'a>,
    pub item_names: Vec<[u8; NAME_ROW]>,
    pub technique_names: Vec<[u8; NAME_ROW]>,
    pub enemy_names: Vec<[u8; NAME_ROW]>,
    pub text_second_nickname: Vec<u8>,
    pub scene_core: SceneCoreTables,
    pub scene_title: SceneTitleTables,
    pub pause_letters_latin: Vec<Tile>,
    pub pause_letters_kana: Option<Vec<Tile>>,
    pub pause_letter_colours: Vec<[u16; PAUSE_LETTER_COLOURS]>,
    pub pause_glyphs_latin: Vec<Glyph>,
    pub pause_glyphs_kana: Option<Vec<Glyph>>,
    pub pause_widths_latin: Vec<u8>,
    pub pause_window_tiles: Vec<[Tile; PAUSE_WINDOW_TILES]>,
    pub pause_window_colours: Vec<[u16; PAUSE_WINDOW_COLOURS]>,
    pub pause_window_pattern: Vec<u8>,
    pub pause_window_shades: Vec<i8>,
    pub pause_hand: Vec<Tile>,
    pub pause_hand_colours: Vec<u16>,
    pub pause_faces: Vec<[Tile; PAUSE_FACE_TILES]>,
    pub pause_face_colours: Vec<[u16; PAUSE_FACE_COLOURS]>,
    pub pause_chapters: Vec<[u16; PAUSE_STORY_NAME]>,
    pub pause_chapter_starts: Vec<u8>,
    pub pause_eras: Vec<[u16; PAUSE_STORY_NAME]>,
    pub pause_place_eras: Vec<u8>,
    pub figure_tiles: BlockSet<'a>,
    pub figure_poses: BlockSet<'a>,
    pub figure_animations: Vec<FigureAnimations>,
    pub figure_animation_poses: Vec<u8>,
    pub figure_animation_times: Vec<u8>,
    pub figure_colours: Vec<[u16; FIGURE_COLOURS]>,
    pub character_looks: Vec<FigureLook>,
    pub person_looks: Vec<FigureLook>,
    pub enemy_looks: Vec<FigureLook>,
    pub enemy_bodies: Vec<EnemyBody>,
    pub first_names: Vec<[u8; NAME_LETTERS]>,
    pub lock_letters: Vec<LockLetter>,
    pub era_map_pictures: Vec<EraMapPicture>,
    pub touch_pictures: BlockSet<'a>,
    pub world_steps: Vec<WorldStep>,
    pub world_first_steps: Vec<u16>,
    pub world_engine_scripts: Vec<u16>,
    pub world_event_scripts: Vec<[u16; 2]>,
    pub world_tile_copies: Vec<WorldTileCopy>,
    pub world_picture_scripts: Vec<u16>,
    pub world_picture_steps: Vec<WorldPictureStep>,
    pub world_pictures: Vec<WorldPicture>,
    pub world_parts: Vec<WorldPart>,
    pub world_tile_blocks: BlockSet<'a>,
    pub world_sprite_blocks: BlockSet<'a>,
    pub world_colour_blocks: BlockSet<'a>,
    pub world_fixed_colours: Vec<[u16; 16]>,
    pub world_big_tiles: Vec<WorldBigTiles>,
    pub world_maps: Vec<WorldMaps>,
    pub world_ground_kinds: Vec<WorldGroundKinds>,
    pub world_regions: Vec<WorldRegions>,
    pub world_layer_3_maps: BlockSet<'a>,
    pub world_long_layer_3_maps: BlockSet<'a>,
    pub world_wide_clouds_tiles: Vec<super::Tile>,
    pub world_wide_clouds_tile_count: u32,
    pub world_wide_clouds: Vec<Cell>,
    pub world_records: Vec<WorldRecord>,
    pub world_exits: Vec<WorldExit>,
    pub world_events: Vec<WorldEvent>,
    pub world_marks: Vec<WorldMark>,
    pub world_place_names: BlockSet<'a>,
    pub world_quarter_directions: Vec<[u8; DIRECTION_STEPS]>,
    pub world_facing_of_angle: Vec<u8>,
    pub world_sines: Vec<i8>,
    pub world_fine_sines: Vec<u8>,
    pub world_chance_numbers: Vec<u8>,
    pub world_noise: Vec<i16>,
    pub world_way_to_look: Vec<u8>,
    pub world_walking_pictures: Vec<[u8; 2]>,
    pub world_standing_pictures: Vec<u8>,
    pub world_epoch_speeds: Vec<WorldPace>,
    pub world_epoch_pictures: Vec<[u8; WAYS]>,
    pub world_dactyl_speeds: Vec<WorldPace>,
    pub world_dactyl_pictures: Vec<u8>,
    pub world_dactyl_shadows: Vec<WorldShadow>,
    pub world_wing_places: Vec<[WorldPace; 2]>,
    pub world_wing_pictures: Vec<[u8; WAYS]>,
    pub world_chance_speeds: Vec<WorldSpeed>,
    pub world_ground_tilts: Vec<u8>,
    pub world_dot_patterns: Vec<[u8; 8]>,
    pub world_name_sprites: Vec<u8>,
    pub world_name_offsets: Vec<i8>,
    pub dial_sprite_tiles: Vec<super::Tile>,
    pub dial_sprite_tile_count: u32,
    pub dial_colours: Vec<u16>,
    pub dial_ground: Vec<[u8; DIAL_GROUND_SIDE]>,
    pub dial_ground_tiles: Vec<super::Tile>,
    pub dial_places: Vec<[u16; ERAS]>,
    pub dial_angles: Vec<i16>,
    pub dial_needle: Vec<DialCorner>,
    pub dial_signs: Vec<DialSign>,
    pub era_map_sprite_tiles: Vec<super::Tile>,
    pub era_map_colours: Vec<u16>,
    pub era_map_sizes: Vec<EraMapSize>,
    pub era_map_name_places: Vec<u16>,
    pub era_map_names: Vec<u8>,
    pub place_records: Vec<PlaceRecord>,
    pub place_layouts: Vec<PlaceLayout>,
    pub layout_tiles: Vec<u16>,
    pub layout_ground: Vec<u16>,
    pub ground_kinds: Vec<MapGround>,
    pub place_tile_sets: BlockSet<'a>,
    pub place_over_sets: BlockSet<'a>,
    pub ground_sheet_sets: Vec<[u8; SHEETS_A_SET]>,
    pub ground_sheets: BlockSet<'a>,
    pub over_sheets: BlockSet<'a>,
    pub place_colours: Vec<[[u16; PLACE_PALETTE_COLOURS]; PLACE_PALETTES]>,
    pub place_exits: BlockSet<'a>,
    pub place_chests: BlockSet<'a>,
    pub moving_tile_sheets: BlockSet<'a>,
    pub place_moving_tiles: Vec<[MovingTile; MOVING_TILES]>,
    pub place_moving_colours: Vec<[PlaceColourMove; PLACE_COLOUR_MOVES]>,
    pub moving_colour_pictures: Vec<u16>,
    pub moving_colour_lists: Vec<u8>,
    pub scene_turning: SceneTurningTables,
    pub scene_future: SceneFutureTables,
    pub ground_slopes: Vec<GroundSlope>,
    pub quarter_directions: Vec<[u8; QUARTER_STEPS]>,
    pub facing_of_angle: Vec<u8>,
    pub sine_table: Vec<i8>,
    pub fine_sine_table: Vec<u8>,
    pub random_numbers: Vec<u8>,
    pub small_wave_offsets: Vec<i16>,
    pub window_frame_tiles: Vec<[Tile; FRAME_TILES]>,
    pub window_design_colours: Vec<[u16; DESIGN_COLOURS]>,
    pub window_pointer_tiles: Vec<Tile>,
    pub small_sprite_tiles: Vec<Tile>,
    pub credits_tiles: Vec<Tile>,
    pub credits_texts: BlockSet<'a>,
    pub tunnel_window_sizes: Vec<u8>,
    pub tunnel_flicker_levels: Vec<u8>,
    pub tunnel_ground_reds: Vec<u16>,
    pub tunnel_ground_blues: Vec<u16>,
    pub tunnel_star_blues: Vec<u16>,
    pub tunnel_tint_shades: Vec<u16>,
    pub place_scripts: BlockSet<'a>,
    pub own_scripts: Vec<u8>,
    pub dialogue_texts: [BlockSet<'a>; DIALOGUE_LISTS],
    pub chest_texts: BlockSet<'a>,
    pub weapon_looks: Vec<[ActionArt; BLOW_LOOKS]>,
    pub character_attack_scripts: Vec<[u8; 7]>,
    pub party_technique_looks: Vec<ActionArt>,
    pub item_looks: Vec<ActionArt>,
    pub enemy_attack_looks: Vec<[ActionArt; 2]>,
    pub enemy_technique_looks: Vec<ActionArt>,
    pub weapon_sounds: Vec<[u8; 2]>,
    pub weapon_colours: Vec<[u16; 3]>,
    pub action_scripts: Vec<u8>,
    pub action_script_heads: Vec<ActionScriptHead>,
    pub script_common_pieces: Vec<u32>,
    pub action_frames: Vec<ActionFrame>,
    pub action_frame_sets: Vec<ActionFrameSet>,
    pub action_colours: Vec<ActionColour>,
    pub effect_small_colours: Vec<[u16; 3]>,
    pub effect_large_colours: Vec<[u16; 7]>,
    pub fighter_effect_colours: Vec<[u16; 12]>,
    pub effect_pieces: Vec<EffectPiece>,
    pub effect_layouts: Vec<EffectLayout>,
    pub menu_commands: Vec<MenuCommand>,
    pub menu_list_starts: Vec<u16>,
    pub menu_run_lists: Vec<RunList>,
    pub menu_hand_places: Vec<HandPlace>,
    pub menu_mixes: Vec<MenuMix>,
    pub menu_shadings: Vec<MenuShading>,
    pub menu_texts: BlockSet<'a>,
    pub menu_loaded_tiles: Vec<Tile>,
    pub menu_loaded_front_tiles: Vec<Tile>,
    pub menu_loaded_sprite_tiles: Vec<Tile>,
    pub menu_first_colours: Vec<u16>,
    pub menu_face_tiles: Vec<[Tile; FACE_TILES]>,
    pub menu_face_colours: Vec<[u16; 16]>,
    pub menu_shop_number_tiles: Vec<Tile>,
    pub menu_mode_tiles: Vec<Tile>,
    pub menu_exchange_tiles: Vec<Tile>,
    pub menu_no_data_tiles: Option<Vec<Tile>>,
    pub menu_window_colours: Vec<[u16; MENU_DESIGN_COLOURS]>,
    pub menu_hand_colours: Vec<u16>,
    pub menu_low_colours: Vec<u16>,
    pub menu_letter_colours: Vec<u16>,
    pub menu_second_letter_colours: Vec<u16>,
    pub menu_settings_colours: Vec<u16>,
    pub menu_dull_choice_colours: Vec<u16>,
    pub menu_choice_colours: Vec<[u16; 8]>,
    pub menu_choice_edge_colours: Vec<u16>,
    pub menu_small_picture_colours: Vec<[u16; 16]>,
    pub menu_technique_colours: Vec<u16>,
    pub menu_second_technique_colours: Vec<u16>,
    pub menu_files_colours: Vec<u16>,
    pub menu_mode_colours: Vec<u16>,
    pub menu_number_colours: Vec<u16>,
    pub menu_exchange_colours: Vec<u16>,
    pub menu_element_pictures: Vec<ElementPicture>,
    pub menu_element_colours: Vec<u16>,
    pub menu_item_help: BlockSet<'a>,
    pub menu_technique_help: BlockSet<'a>,
    pub menu_setting_help: BlockSet<'a>,
    pub menu_notices: BlockSet<'a>,
    pub menu_chapter_names: BlockSet<'a>,
    pub menu_era_names: BlockSet<'a>,
    pub menu_item_kinds: BlockSet<'a>,
    pub menu_place_names: BlockSet<'a>,
    pub menu_name_letters: Vec<u8>,
    pub menu_shop_wares: BlockSet<'a>,
    pub menu_technique_heals: Vec<TechniqueHeal>,
    pub menu_bare_hand_attack: Vec<u16>,
    pub menu_chapter_starts: Vec<u8>,
    pub menu_place_eras: Vec<u8>,
    pub menu_exchange_waves: Vec<i16>,
    pub menu_number_heights: Vec<u8>,
    pub menu_first_techniques: Vec<u8>,
    pub item_facts: Vec<ItemFacts>,
    pub figure_raises: Vec<FigureRaise>,
    pub weapon_records: Vec<WeaponRecord>,
    pub armour_records: Vec<ArmourRecord>,
    pub accessory_records: Vec<AccessoryRecord>,
    pub item_uses: Vec<ItemUse>,
    pub technique_records: Vec<TechniqueRecord>,
    pub technique_groups: Vec<TechniqueGroup>,
    pub start_characters: Vec<Character>,
    pub character_elements: Vec<u8>,
    pub attack_steps: Vec<AttackStep>,
    pub enemy_techniques: Vec<EnemyAttack>,
    pub enemy_blows: Vec<EnemyAttack>,
    pub added_effects: Vec<AddedEffect>,
    pub strike_areas: Vec<StrikeArea>,
    pub enemy_records: Vec<EnemyRecord>,
    pub enemy_loot: Vec<EnemyLoot>,
    pub enemy_scripts: Vec<EnemyScript>,
    pub script_parts: Vec<ScriptPart>,
    pub script_conditions: Vec<ScriptCondition>,
    pub script_actions: Vec<ScriptAction>,
    pub hit_point_gains: Vec<[GainStep; GAIN_STEPS]>,
    pub magic_point_gains: Vec<[GainStep; GAIN_STEPS]>,
    pub growth_of_characters: Vec<Abilities>,
    pub experience_for_level: Vec<u16>,
    pub points_for_technique: Vec<[u16; OWN_TECHNIQUES]>,
    pub wait_added_by_speed: Vec<[i8; SPEED_THAT_COUNTS]>,
    pub show_points: Vec<[ShowPoints; CHARACTERS]>,
    pub show_orders: Vec<[MemberOrder; MEMBERS]>,
    pub battle_random_numbers: Vec<u8>,
    pub effect_sprite_tiles: Vec<[Tile; EFFECT_SET_TILES]>,
    pub effect_screen_tiles: Vec<[Tile; EFFECT_SET_TILES]>,
    pub effect_records: Vec<EffectRecord>,
    pub effect_colours: Vec<[u16; 3]>,
    pub effect_maps: BlockSet<'a>,
    pub effect_side_maps: BlockSet<'a>,
    pub screen_script_code: Vec<u8>,
    pub screen_script_starts: Vec<u16>,
    pub screen_opcode_operands: Vec<u8>,
    pub fall_curve: Vec<i8>,
    pub screen_edge_points: Vec<[u8; 2]>,
    pub battle_sines: Vec<u8>,
    pub triangle_models: Vec<[ModelCorner; 4]>,
    pub scene_fades: Vec<[ColourChange; 2]>,
    pub flash_kinds: Vec<[ColourChange; 2]>,
    pub state_looks: Vec<StateLook>,
    pub state_marks: Vec<[MarkSprite; 4]>,
    pub state_mark_frames: Vec<u8>,
    pub glow_colours: Vec<[u16; GLOW_STEPS]>,
    pub state_figure_colours: Vec<u16>,
    pub pointer_colours: Vec<u16>,
    pub mark_colours: Vec<[u16; 3]>,
    pub number_colours: Vec<[u16; 4]>,
    pub panel_colours: Vec<u16>,
    pub hop_ways: Vec<[HopStep; HOP_STEPS]>,
    pub number_bounces: Vec<[i8; BOUNCE_STEPS]>,
    pub fallen_pictures: Vec<[u8; 4]>,
    pub path_turns: Vec<PathTurn>,
    pub path_looks: Vec<PathLook>,
    pub strikes_from_near: Vec<u8>,
    pub enemy_moves: Vec<EnemyMove>,
    pub speed_steps: Vec<SpeedStep>,
    pub walk_pauses: Vec<[u8; 4]>,
    pub shake_frames: Vec<[u8; 8]>,
    pub shake_layers: Vec<[u8; 4]>,
    pub dissolve_fade: Vec<DissolveFade>,
    pub dissolve_steps: Vec<u8>,
    pub flash_times: Vec<[FlashTime; 2]>,
    pub flash_steps: Vec<[u8; 2]>,
    pub special_enemies: Vec<SpecialEnemyWish>,
    pub enemy_names_hidden: Vec<u8>,
    pub battle_font: Vec<Tile>,
    pub battle_common_tiles: Vec<Tile>,
    pub battle_text_colours: Vec<[u16; 4]>,
    pub window_frames: Vec<WindowFrameCells>,
    pub message_frame: Vec<[Cell; MESSAGE_COLUMNS]>,
    pub command_window_frame: Vec<[Cell; COMMAND_WINDOW_COLUMNS]>,
    pub command_words: Vec<[[u8; COMMAND_WORDS_LETTERS]; COMMAND_WORDS_ROWS]>,
    pub technique_window_side: Vec<[u8; TECHNIQUE_SIDE_LETTERS]>,
    pub technique_headings: Vec<TechniqueHeading>,
    pub message_times: Vec<u8>,
    pub message_sounds: Vec<u8>,
    pub battle_messages: BlockSet<'a>,
    pub enemy_speeches: BlockSet<'a>,
    pub technique_helps: BlockSet<'a>,
    pub scene_pictures: Vec<[u8; SCENE_SHEETS]>,
    pub last_battle_maps: Vec<LastBattleMap>,
    pub scene_wide_maps: Vec<SceneWideMap>,
    pub scene_side_art: BlockSet<'a>,
    pub scene_colours: Vec<SceneColours>,
    pub scene_other_colours: Vec<[u16; 16]>,
    pub scene_colour_sets: Vec<[u16; 14]>,
    pub scene_starts: Vec<[u8; 14]>,
    pub scene_waves: Vec<[i8; 2]>,
    pub scene_whirl: SceneWhirlTables,
    pub scene_craft: SceneCraftTables,
    pub scene_flight: SceneFlightTables,
    pub scene_staff: SceneStaffTables,
    pub scene_race: SceneRaceTables,
    pub side_set_of_place: Vec<u16>,
    pub side_sets: BlockSet<'a>,
    pub side_looks: BlockSet<'a>,
    pub side_art: BlockSet<'a>,
    pub side_over_art: BlockSet<'a>,
    pub side_tiles: Vec<u16>,
    pub place_rooms: BlockSet<'a>,
    #[cfg(feature = "touch")]
    pub touch_texts: TouchTexts,
}

impl<'a> GameTables<'a> {
    /// Load every table for `language`. The previous language selection of
    /// `data` is restored afterwards; the loaded tables stay for the language
    /// asked for.
    pub fn load(data: &'a Data, language: Language) -> Result<Self, DataError> {
        let previous = data.language();
        data.set_language(language);
        let loaded = Self::load_selected(data);
        data.set_language(previous);
        loaded
    }

    /// Load every table for the language `data` already has selected
    /// (`data_language`), including the restored overlay when selected.
    pub fn load_current(data: &'a Data) -> Result<Self, DataError> {
        Self::load_selected(data)
    }

    fn load_selected(data: &'a Data) -> Result<Self, DataError> {
        let japanese = data.language() == Language::Japanese;
        let text = TextTables::load(data)?;
        let core = SceneCoreTables::load(data)?;
        let title = SceneTitleTables::load(data)?;
        let pause = PauseTables::load(data)?;
        let figures = FieldFiguresTables::load(data)?;
        let shell = ShellTables::load(data)?;
        let world_script = WorldScriptTables::load(data)?;
        let world_map = WorldMapTables::load(data)?;
        let world_figures = WorldFiguresTables::load(data)?;
        let world_dial = WorldDialTables::load(data)?;
        let places = FieldPlacesTables::load(data)?;
        let moving = FieldMovingTables::load(data)?;
        let turning = SceneTurningTables::load(data)?;
        let future = SceneFutureTables::load(data)?;
        let numbers = FieldNumbersTables::load(data)?;
        let screen = FieldScreenTables::load(data)?;
        let scripts = FieldScriptsTables::load(data)?;
        let btlgfx_actions = BtlgfxActionsTables::load(data)?;
        let menu_screens = MenuScreensTables::load(data)?;
        let menu_pictures = MenuPicturesTables::load(data, japanese)?;
        let menu_lists = MenuListsTables::load(data, japanese)?;
        let items = ItemsTables::load(data)?;
        let battle_attacks = BattleAttacksTables::load(data)?;
        let battle_enemies = BattleEnemiesTables::load(data)?;
        let battle_party = BattlePartyTables::load(data)?;
        let btlgfx_effects = BtlgfxEffectsTables::load(data)?;
        let btlgfx_figures = BtlgfxFiguresTables::load(data)?;
        let btlgfx_windows = BtlgfxWindowsTables::load(data)?;
        let btlgfx_scene = BtlgfxSceneTables::load(data)?;
        let scene_whirl = SceneWhirlTables::load(data)?;
        let scene_craft = SceneCraftTables::load(data)?;
        let scene_flight = SceneFlightTables::load(data)?;
        let scene_staff = SceneStaffTables::load(data)?;
        let scene_race = SceneRaceTables::load(data)?;
        let scene_sides = FieldSidesTables::load(data)?;
        #[cfg(feature = "touch")]
        let touch_texts =
            TouchTexts::make(&scripts.dialogue_texts, &menu_lists.menu_notices, data.language());
        Ok(Self {
            text_glyphs: text.text_glyphs,
            text_glyph_count: text.text_glyph_count,
            text_glyph_widths: text.text_glyph_widths,
            text_common_words: text.text_common_words,
            item_names: text.item_names,
            technique_names: text.technique_names,
            enemy_names: text.enemy_names,
            text_second_nickname: text.text_second_nickname,
            scene_core: core,
            scene_title: title,
            pause_letters_latin: pause.pause_letters_latin,
            pause_letters_kana: pause.pause_letters_kana,
            pause_letter_colours: pause.pause_letter_colours,
            pause_glyphs_latin: pause.pause_glyphs_latin,
            pause_glyphs_kana: pause.pause_glyphs_kana,
            pause_widths_latin: pause.pause_widths_latin,
            pause_window_tiles: pause.pause_window_tiles,
            pause_window_colours: pause.pause_window_colours,
            pause_window_pattern: pause.pause_window_pattern,
            pause_window_shades: pause.pause_window_shades,
            pause_hand: pause.pause_hand,
            pause_hand_colours: pause.pause_hand_colours,
            pause_faces: pause.pause_faces,
            pause_face_colours: pause.pause_face_colours,
            pause_chapters: pause.pause_chapters,
            pause_chapter_starts: pause.pause_chapter_starts,
            pause_eras: pause.pause_eras,
            pause_place_eras: pause.pause_place_eras,
            figure_tiles: figures.figure_tiles,
            figure_poses: figures.figure_poses,
            figure_animations: figures.figure_animations,
            figure_animation_poses: figures.figure_animation_poses,
            figure_animation_times: figures.figure_animation_times,
            figure_colours: figures.figure_colours,
            character_looks: figures.character_looks,
            person_looks: figures.person_looks,
            enemy_looks: figures.enemy_looks,
            enemy_bodies: figures.enemy_bodies,
            first_names: shell.first_names,
            lock_letters: shell.lock_letters,
            era_map_pictures: shell.era_map_pictures,
            touch_pictures: shell.touch_pictures,
            world_steps: world_script.world_steps,
            world_first_steps: world_script.world_first_steps,
            world_engine_scripts: world_script.world_engine_scripts,
            world_event_scripts: world_script.world_event_scripts,
            world_tile_copies: world_script.world_tile_copies,
            world_picture_scripts: world_script.world_picture_scripts,
            world_picture_steps: world_script.world_picture_steps,
            world_pictures: world_script.world_pictures,
            world_parts: world_script.world_parts,
            world_tile_blocks: world_map.world_tile_blocks,
            world_sprite_blocks: world_map.world_sprite_blocks,
            world_colour_blocks: world_map.world_colour_blocks,
            world_fixed_colours: world_map.world_fixed_colours,
            world_big_tiles: world_map.world_big_tiles,
            world_maps: world_map.world_maps,
            world_ground_kinds: world_map.world_ground_kinds,
            world_regions: world_map.world_regions,
            world_layer_3_maps: world_map.world_layer_3_maps,
            world_long_layer_3_maps: world_map.world_long_layer_3_maps,
            world_wide_clouds_tiles: world_map.world_wide_clouds_tiles,
            world_wide_clouds_tile_count: world_map.world_wide_clouds_tile_count,
            world_wide_clouds: world_map.world_wide_clouds,
            world_records: world_map.world_records,
            world_exits: world_map.world_exits,
            world_events: world_map.world_events,
            world_marks: world_map.world_marks,
            world_place_names: world_map.world_place_names,
            world_quarter_directions: world_figures.world_quarter_directions,
            world_facing_of_angle: world_figures.world_facing_of_angle,
            world_sines: world_figures.world_sines,
            world_fine_sines: world_figures.world_fine_sines,
            world_chance_numbers: world_figures.world_chance_numbers,
            world_noise: world_figures.world_noise,
            world_way_to_look: world_figures.world_way_to_look,
            world_walking_pictures: world_figures.world_walking_pictures,
            world_standing_pictures: world_figures.world_standing_pictures,
            world_epoch_speeds: world_figures.world_epoch_speeds,
            world_epoch_pictures: world_figures.world_epoch_pictures,
            world_dactyl_speeds: world_figures.world_dactyl_speeds,
            world_dactyl_pictures: world_figures.world_dactyl_pictures,
            world_dactyl_shadows: world_figures.world_dactyl_shadows,
            world_wing_places: world_figures.world_wing_places,
            world_wing_pictures: world_figures.world_wing_pictures,
            world_chance_speeds: world_figures.world_chance_speeds,
            world_ground_tilts: world_figures.world_ground_tilts,
            world_dot_patterns: world_figures.world_dot_patterns,
            world_name_sprites: world_figures.world_name_sprites,
            world_name_offsets: world_figures.world_name_offsets,
            dial_sprite_tiles: world_dial.dial_sprite_tiles,
            dial_sprite_tile_count: world_dial.dial_sprite_tile_count,
            dial_colours: world_dial.dial_colours,
            dial_ground: world_dial.dial_ground,
            dial_ground_tiles: world_dial.dial_ground_tiles,
            dial_places: world_dial.dial_places,
            dial_angles: world_dial.dial_angles,
            dial_needle: world_dial.dial_needle,
            dial_signs: world_dial.dial_signs,
            era_map_sprite_tiles: world_dial.era_map_sprite_tiles,
            era_map_colours: world_dial.era_map_colours,
            era_map_sizes: world_dial.era_map_sizes,
            era_map_name_places: world_dial.era_map_name_places,
            era_map_names: world_dial.era_map_names,
            place_records: places.place_records,
            place_layouts: places.place_layouts,
            layout_tiles: places.layout_tiles,
            layout_ground: places.layout_ground,
            ground_kinds: places.ground_kinds,
            place_tile_sets: places.place_tile_sets,
            place_over_sets: places.place_over_sets,
            ground_sheet_sets: places.ground_sheet_sets,
            ground_sheets: places.ground_sheets,
            over_sheets: places.over_sheets,
            place_colours: places.place_colours,
            place_exits: places.place_exits,
            place_chests: places.place_chests,
            moving_tile_sheets: moving.moving_tile_sheets,
            place_moving_tiles: moving.place_moving_tiles,
            place_moving_colours: moving.place_moving_colours,
            moving_colour_pictures: moving.moving_colour_pictures,
            moving_colour_lists: moving.moving_colour_lists,
            scene_turning: turning,
            scene_future: future,
            ground_slopes: numbers.ground_slopes,
            quarter_directions: numbers.quarter_directions,
            facing_of_angle: numbers.facing_of_angle,
            sine_table: numbers.sine_table,
            fine_sine_table: numbers.fine_sine_table,
            random_numbers: numbers.random_numbers,
            small_wave_offsets: numbers.small_wave_offsets,
            window_frame_tiles: screen.window_frame_tiles,
            window_design_colours: screen.window_design_colours,
            window_pointer_tiles: screen.window_pointer_tiles,
            small_sprite_tiles: screen.small_sprite_tiles,
            credits_tiles: screen.credits_tiles,
            credits_texts: screen.credits_texts,
            tunnel_window_sizes: screen.tunnel_window_sizes,
            tunnel_flicker_levels: screen.tunnel_flicker_levels,
            tunnel_ground_reds: screen.tunnel_ground_reds,
            tunnel_ground_blues: screen.tunnel_ground_blues,
            tunnel_star_blues: screen.tunnel_star_blues,
            tunnel_tint_shades: screen.tunnel_tint_shades,
            place_scripts: scripts.place_scripts,
            own_scripts: scripts.own_scripts,
            dialogue_texts: scripts.dialogue_texts,
            chest_texts: scripts.chest_texts,
            weapon_looks: btlgfx_actions.weapon_looks,
            character_attack_scripts: btlgfx_actions.character_attack_scripts,
            party_technique_looks: btlgfx_actions.party_technique_looks,
            item_looks: btlgfx_actions.item_looks,
            enemy_attack_looks: btlgfx_actions.enemy_attack_looks,
            enemy_technique_looks: btlgfx_actions.enemy_technique_looks,
            weapon_sounds: btlgfx_actions.weapon_sounds,
            weapon_colours: btlgfx_actions.weapon_colours,
            action_scripts: btlgfx_actions.action_scripts,
            action_script_heads: btlgfx_actions.action_script_heads,
            script_common_pieces: btlgfx_actions.script_common_pieces,
            action_frames: btlgfx_actions.action_frames,
            action_frame_sets: btlgfx_actions.action_frame_sets,
            action_colours: btlgfx_actions.action_colours,
            effect_small_colours: btlgfx_actions.effect_small_colours,
            effect_large_colours: btlgfx_actions.effect_large_colours,
            fighter_effect_colours: btlgfx_actions.fighter_effect_colours,
            effect_pieces: btlgfx_actions.effect_pieces,
            effect_layouts: btlgfx_actions.effect_layouts,
            menu_commands: menu_screens.menu_commands,
            menu_list_starts: menu_screens.menu_list_starts,
            menu_run_lists: menu_screens.menu_run_lists,
            menu_hand_places: menu_screens.menu_hand_places,
            menu_mixes: menu_screens.menu_mixes,
            menu_shadings: menu_screens.menu_shadings,
            menu_texts: menu_screens.menu_texts,
            menu_loaded_tiles: menu_pictures.menu_loaded_tiles,
            menu_loaded_front_tiles: menu_pictures.menu_loaded_front_tiles,
            menu_loaded_sprite_tiles: menu_pictures.menu_loaded_sprite_tiles,
            menu_first_colours: menu_pictures.menu_first_colours,
            menu_face_tiles: menu_pictures.menu_face_tiles,
            menu_face_colours: menu_pictures.menu_face_colours,
            menu_shop_number_tiles: menu_pictures.menu_shop_number_tiles,
            menu_mode_tiles: menu_pictures.menu_mode_tiles,
            menu_exchange_tiles: menu_pictures.menu_exchange_tiles,
            menu_no_data_tiles: menu_pictures.menu_no_data_tiles,
            menu_window_colours: menu_pictures.menu_window_colours,
            menu_hand_colours: menu_pictures.menu_hand_colours,
            menu_low_colours: menu_pictures.menu_low_colours,
            menu_letter_colours: menu_pictures.menu_letter_colours,
            menu_second_letter_colours: menu_pictures.menu_second_letter_colours,
            menu_settings_colours: menu_pictures.menu_settings_colours,
            menu_dull_choice_colours: menu_pictures.menu_dull_choice_colours,
            menu_choice_colours: menu_pictures.menu_choice_colours,
            menu_choice_edge_colours: menu_pictures.menu_choice_edge_colours,
            menu_small_picture_colours: menu_pictures.menu_small_picture_colours,
            menu_technique_colours: menu_pictures.menu_technique_colours,
            menu_second_technique_colours: menu_pictures.menu_second_technique_colours,
            menu_files_colours: menu_pictures.menu_files_colours,
            menu_mode_colours: menu_pictures.menu_mode_colours,
            menu_number_colours: menu_pictures.menu_number_colours,
            menu_exchange_colours: menu_pictures.menu_exchange_colours,
            menu_element_pictures: menu_pictures.menu_element_pictures,
            menu_element_colours: menu_pictures.menu_element_colours,
            menu_item_help: menu_lists.menu_item_help,
            menu_technique_help: menu_lists.menu_technique_help,
            menu_setting_help: menu_lists.menu_setting_help,
            menu_notices: menu_lists.menu_notices,
            menu_chapter_names: menu_lists.menu_chapter_names,
            menu_era_names: menu_lists.menu_era_names,
            menu_item_kinds: menu_lists.menu_item_kinds,
            menu_place_names: menu_lists.menu_place_names,
            menu_name_letters: menu_lists.menu_name_letters,
            menu_shop_wares: menu_lists.menu_shop_wares,
            menu_technique_heals: menu_lists.menu_technique_heals,
            menu_bare_hand_attack: menu_lists.menu_bare_hand_attack,
            menu_chapter_starts: menu_lists.menu_chapter_starts,
            menu_place_eras: menu_lists.menu_place_eras,
            menu_exchange_waves: menu_lists.menu_exchange_waves,
            menu_number_heights: menu_lists.menu_number_heights,
            menu_first_techniques: menu_lists.menu_first_techniques,
            item_facts: items.item_facts,
            figure_raises: items.figure_raises,
            weapon_records: items.weapon_records,
            armour_records: items.armour_records,
            accessory_records: items.accessory_records,
            item_uses: items.item_uses,
            technique_records: items.technique_records,
            technique_groups: items.technique_groups,
            start_characters: items.start_characters,
            character_elements: items.character_elements,
            attack_steps: battle_attacks.attack_steps,
            enemy_techniques: battle_attacks.enemy_techniques,
            enemy_blows: battle_attacks.enemy_blows,
            added_effects: battle_attacks.added_effects,
            strike_areas: battle_attacks.strike_areas,
            enemy_records: battle_enemies.enemy_records,
            enemy_loot: battle_enemies.enemy_loot,
            enemy_scripts: battle_enemies.enemy_scripts,
            script_parts: battle_enemies.script_parts,
            script_conditions: battle_enemies.script_conditions,
            script_actions: battle_enemies.script_actions,
            hit_point_gains: battle_party.hit_point_gains,
            magic_point_gains: battle_party.magic_point_gains,
            growth_of_characters: battle_party.growth_of_characters,
            experience_for_level: battle_party.experience_for_level,
            points_for_technique: battle_party.points_for_technique,
            wait_added_by_speed: battle_party.wait_added_by_speed,
            show_points: battle_party.show_points,
            show_orders: battle_party.show_orders,
            battle_random_numbers: battle_party.battle_random_numbers,
            effect_sprite_tiles: btlgfx_effects.effect_sprite_tiles,
            effect_screen_tiles: btlgfx_effects.effect_screen_tiles,
            effect_records: btlgfx_effects.effect_records,
            effect_colours: btlgfx_effects.effect_colours,
            effect_maps: btlgfx_effects.effect_maps,
            effect_side_maps: btlgfx_effects.effect_side_maps,
            screen_script_code: btlgfx_effects.screen_script_code,
            screen_script_starts: btlgfx_effects.screen_script_starts,
            screen_opcode_operands: btlgfx_effects.screen_opcode_operands,
            fall_curve: btlgfx_effects.fall_curve,
            screen_edge_points: btlgfx_effects.screen_edge_points,
            battle_sines: btlgfx_effects.battle_sines,
            triangle_models: btlgfx_effects.triangle_models,
            scene_fades: btlgfx_effects.scene_fades,
            flash_kinds: btlgfx_effects.flash_kinds,
            state_looks: btlgfx_figures.state_looks,
            state_marks: btlgfx_figures.state_marks,
            state_mark_frames: btlgfx_figures.state_mark_frames,
            glow_colours: btlgfx_figures.glow_colours,
            state_figure_colours: btlgfx_figures.state_figure_colours,
            pointer_colours: btlgfx_figures.pointer_colours,
            mark_colours: btlgfx_figures.mark_colours,
            number_colours: btlgfx_figures.number_colours,
            panel_colours: btlgfx_figures.panel_colours,
            hop_ways: btlgfx_figures.hop_ways,
            number_bounces: btlgfx_figures.number_bounces,
            fallen_pictures: btlgfx_figures.fallen_pictures,
            path_turns: btlgfx_figures.path_turns,
            path_looks: btlgfx_figures.path_looks,
            strikes_from_near: btlgfx_figures.strikes_from_near,
            enemy_moves: btlgfx_figures.enemy_moves,
            speed_steps: btlgfx_figures.speed_steps,
            walk_pauses: btlgfx_figures.walk_pauses,
            shake_frames: btlgfx_figures.shake_frames,
            shake_layers: btlgfx_figures.shake_layers,
            dissolve_fade: btlgfx_figures.dissolve_fade,
            dissolve_steps: btlgfx_figures.dissolve_steps,
            flash_times: btlgfx_figures.flash_times,
            flash_steps: btlgfx_figures.flash_steps,
            special_enemies: btlgfx_figures.special_enemies,
            enemy_names_hidden: btlgfx_figures.enemy_names_hidden,
            battle_font: btlgfx_windows.battle_font,
            battle_common_tiles: btlgfx_windows.battle_common_tiles,
            battle_text_colours: btlgfx_windows.battle_text_colours,
            window_frames: btlgfx_windows.window_frames,
            message_frame: btlgfx_windows.message_frame,
            command_window_frame: btlgfx_windows.command_window_frame,
            command_words: btlgfx_windows.command_words,
            technique_window_side: btlgfx_windows.technique_window_side,
            technique_headings: btlgfx_windows.technique_headings,
            message_times: btlgfx_windows.message_times,
            message_sounds: btlgfx_windows.message_sounds,
            battle_messages: btlgfx_windows.battle_messages,
            enemy_speeches: btlgfx_windows.enemy_speeches,
            technique_helps: btlgfx_windows.technique_helps,
            scene_pictures: btlgfx_scene.scene_pictures,
            last_battle_maps: btlgfx_scene.last_battle_maps,
            scene_wide_maps: btlgfx_scene.scene_wide_maps,
            scene_side_art: btlgfx_scene.scene_side_art,
            scene_colours: btlgfx_scene.scene_colours,
            scene_other_colours: btlgfx_scene.scene_other_colours,
            scene_colour_sets: btlgfx_scene.scene_colour_sets,
            scene_starts: btlgfx_scene.scene_starts,
            scene_waves: btlgfx_scene.scene_waves,
            scene_whirl,
            scene_craft,
            scene_flight,
            scene_staff,
            scene_race,
            side_set_of_place: scene_sides.side_set_of_place,
            side_sets: scene_sides.side_sets,
            side_looks: scene_sides.side_looks,
            side_art: scene_sides.side_art,
            side_over_art: scene_sides.side_over_art,
            side_tiles: scene_sides.side_tiles,
            place_rooms: scene_sides.place_rooms,
            #[cfg(feature = "touch")]
            touch_texts,
        })
    }

    /// `shell_picture` (shell_tables.c): parse one touch-control picture.
    #[must_use]
    pub fn shell_picture(&self, number: usize) -> Option<ShellPicture<'a>> {
        let bytes = self.touch_pictures.get(number)?;
        ShellPicture::parse(bytes)
    }

    #[must_use]
    pub fn member_picture(&self, member: u8, picture: u8) -> Option<ShellPicture<'a>> {
        let number = super::text::PICTURE_MEMBERS
            .checked_add(u32::from(member).checked_mul(u32::from(super::text::MEMBER_PICTURES))?)?
            .checked_add(u32::from(picture))?;
        self.shell_picture(usize::try_from(number).ok()?)
    }

    /// `figure_pose` (field_figures_tables.h).
    #[must_use]
    pub fn figure_pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>> {
        let block = self.figure_poses.get(usize::from(look.poses))?;
        let count = super::field::look_sprites(look.size);
        let byte_start = pose.checked_mul(count)?.checked_mul(PoseSprite::SIZE)?;
        let byte_end = byte_start.checked_add(count * PoseSprite::SIZE)?;
        let slice = block.get(byte_start..byte_end)?;
        super::super::cursor::parse_records(slice).ok()
    }

    /// `map_tile_set` / `map_over_set` / `exits_of` / `chests_of`.
    #[must_use]
    pub fn map_tile_set(&self, set: usize) -> Option<Vec<MapTile>> {
        super::block_records(&self.place_tile_sets, set)
    }

    #[must_use]
    pub fn map_over_set(&self, set: usize) -> Option<Vec<MapTile>> {
        super::block_records(&self.place_over_sets, set)
    }

    #[must_use]
    pub fn exits_of(&self, place: usize) -> Option<Vec<PlaceExit>> {
        super::block_records(&self.place_exits, place)
    }

    #[must_use]
    pub fn chests_of(&self, place: usize) -> Option<Vec<PlaceChest>> {
        super::block_records(&self.place_chests, place)
    }

    /// `effect_layout` (btlgfx_actions_tables.h).
    #[must_use]
    pub fn effect_layout(&self, set: usize, picture: usize) -> Option<&EffectLayout> {
        let index = if picture >= super::battle_gfx::LAYOUTS_IN_SET {
            picture - super::battle_gfx::LAYOUTS_IN_SET
        } else {
            super::battle_gfx::SINGLE_PIECES
                .checked_add(set.checked_mul(super::battle_gfx::LAYOUTS_IN_SET)?)?
                .checked_add(picture)?
        };
        self.effect_layouts.get(index)
    }

    /// `effect_picture` / `effect_sides` / `effect_side_picture`.
    #[must_use]
    pub fn effect_picture(&self, effect: usize, n: usize) -> Option<EffectPicture> {
        let block = self.effect_maps.get(effect)?;
        let size = <EffectPicture as DataRecord>::SIZE;
        let start = n.checked_mul(size)?;
        let end = start.checked_add(size)?;
        let slice = block.get(start..end)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    #[must_use]
    pub fn effect_sides(&self, effect: usize) -> Option<usize> {
        let count = usize::from(self.effect_records.get(effect)?.maps);
        if count == 0 {
            return Some(0);
        }
        let block = self.effect_side_maps.get(effect)?;
        block.len().checked_div(<EffectPicture as DataRecord>::SIZE * count)
    }

    #[must_use]
    pub fn effect_side_picture(&self, effect: usize, n: usize, side: usize) -> Option<EffectPicture> {
        let sides = self.effect_sides(effect)?;
        if sides == 0 {
            return None;
        }
        let index = n.checked_mul(sides)?.checked_add(side)?;
        let block = self.effect_side_maps.get(effect)?;
        let size = <EffectPicture as DataRecord>::SIZE;
        let start = index.checked_mul(size)?;
        let end = start.checked_add(size)?;
        let slice = block.get(start..end)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    /// `scene_part_list` (scene_core_tables.h).
    #[must_use]
    pub fn scene_part_list<'b>(&self, all: &'b [ScenePart], starts: &[u16], list: usize) -> Option<&'b [ScenePart]> {
        let first = usize::from(*starts.get(list)?);
        let end = usize::from(*starts.get(list + 1)?);
        all.get(first..end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::scenes::SceneCommand;

    #[test]
    fn representative_record_sizes_are_available_on_game_tables() {
        assert_eq!(SceneCommand::SIZE, 6);
        assert_eq!(Character::SIZE, 68);
        assert_eq!(WorldStep::SIZE, 12);
        assert_eq!(ActionArt::SIZE, 12);
        assert_eq!(MenuCommand::SIZE, 14);
        assert_eq!(Tile::SIZE, 64);
        assert_eq!(Cell::SIZE, 6);
        assert_eq!(Glyph::SIZE, 144);
    }
}
