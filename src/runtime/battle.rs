//! Battle display state and host composition for the original runtime.
//!
//! The reference keeps the battle display in a group of globals that every
//! `btlgfx` translation unit writes. In this port those values live in
//! [`BattleGfxState`], owned by [`GameRuntime`](crate::runtime::GameRuntime),
//! and the host callbacks are implemented over explicit borrows so no raw
//! memory or aliasing is needed.

use crate::btlgfx::art::BattleArt;
use crate::btlgfx::battle_palettes::{
    MovingColours, MOVING_COLOURS, PLACE_COLOUR_RECORDS,
};
use crate::btlgfx::battle_sprite_list::SpriteListState;
use crate::btlgfx::effect_tile_maps::SpreadState;
use crate::btlgfx::figures::{FigureMotionState, FigurePicture, FIGHTERS, FIRST_ENEMY, MEMBERS};
use crate::btlgfx::fighter_boxes::BoxesState;
use crate::btlgfx::menus::MenusState;
use crate::btlgfx::screen::{
    BattleBounds, BattleScreen, BattleWindows, EffectState, LivingScene, ScreenCircle,
    ScreenLookState, ScreenScript, ScreenShake,
};
use crate::btlgfx::screen_line_waves::LineWavesState;
use crate::btlgfx::screen_script_scroll::ScreenWaveState;
use crate::btlgfx::screen_specials::SpecialsState;
use crate::btlgfx::screen_script_circle::CircleDrawState;
use crate::btlgfx::scroll_tables::{FieldScroll, ScrollTables};
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{Point, WaysState};
use crate::field::field_video::FieldVideo;
use crate::field::FieldScreen;
use crate::system::flow::FlowChain;
use crate::video::picture::VideoResources;

/// Persistent flow chains for the battle's own waiting routines. Each one is
/// the equivalent of one call site in the reference's global flow stack.
#[derive(Clone, Debug)]
pub struct BattleFlows {
    pub open_close: FlowChain,
    pub rules: FlowChain,
    pub gfx_start: FlowChain,
    pub frame: FlowChain,
    pub act: FlowChain,
    pub message: FlowChain,
    pub enemy_speech: FlowChain,
    pub clear_fallen: FlowChain,
    pub won: FlowChain,
    pub lost: FlowChain,
    pub end: FlowChain,
    pub screen_work: FlowChain,
    pub party_pose: FlowChain,
    pub dissolve: FlowChain,
    pub field_return: FlowChain,
}

impl Default for BattleFlows {
    fn default() -> Self {
        Self {
            open_close: FlowChain::new(),
            rules: FlowChain::new(),
            gfx_start: FlowChain::new(),
            frame: FlowChain::new(),
            act: FlowChain::new(),
            message: FlowChain::new(),
            enemy_speech: FlowChain::new(),
            clear_fallen: FlowChain::new(),
            won: FlowChain::new(),
            lost: FlowChain::new(),
            end: FlowChain::new(),
            screen_work: FlowChain::new(),
            party_pose: FlowChain::new(),
            dissolve: FlowChain::new(),
            field_return: FlowChain::new(),
        }
    }
}

impl BattleFlows {
    /// Drops every sub-flow record when a new battle opens. The outer
    /// open/close chain is owned by the field loop and is not touched.
    pub fn reset_battle(&mut self) {
        self.rules = FlowChain::new();
        self.gfx_start = FlowChain::new();
        self.frame = FlowChain::new();
        self.act = FlowChain::new();
        self.message = FlowChain::new();
        self.enemy_speech = FlowChain::new();
        self.clear_fallen = FlowChain::new();
        self.won = FlowChain::new();
        self.lost = FlowChain::new();
        self.end = FlowChain::new();
        self.screen_work = FlowChain::new();
        self.party_pose = FlowChain::new();
        self.dissolve = FlowChain::new();
        self.field_return = FlowChain::new();
    }
}

/// Every mutable piece of the battle display (`btlgfx_*_state.c`).
#[derive(Clone, Debug)]
pub struct BattleGfxState {
    pub art: BattleArt,
    pub figures: FigureMotionState,
    pub pictures: [FigurePicture; FIGHTERS],
    pub ways: WaysState,
    pub boxes: BoxesState,
    pub menus: MenusState,
    pub script: ScriptState,
    pub look: ScreenLookState,
    pub screen: BattleScreen,
    pub windows: BattleWindows,
    pub effect: EffectState,
    pub living_scene: LivingScene,
    pub screen_shake: ScreenShake,
    pub waves: ScreenWaveState,
    pub line_waves: LineWavesState,
    pub moving_colours: [MovingColours; MOVING_COLOURS],
    pub ordered_flash: [MovingColours; 2],
    pub ordered_fade: MovingColours,
    pub flash_ordered: bool,
    pub fade_ordered: bool,
    pub kept_colour_kinds: [u8; PLACE_COLOUR_RECORDS],
    pub kept_effect_colours: [u16; 8],
    pub specials: SpecialsState,
    pub scripts: [ScreenScript; 2],
    pub circles: [ScreenCircle; 2],
    pub circle_draw: CircleDrawState,
    pub place_drift: Point,
    pub colours_before: [[u16; 3]; MEMBERS],
    pub bounds: BattleBounds,
    pub scroll_tables: ScrollTables,
    pub field_scroll: FieldScroll,
    pub sprite_list: SpriteListState,
    pub spread: SpreadState,
    pub walk_paths: crate::btlgfx::walk_paths::WalkPathsState,
    pub party_tables: crate::data::tables::items::BattlePartyTables,
    pub setup_flags: u8,
    pub flows: BattleFlows,
}

impl BattleGfxState {
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        let art = BattleArt::new(resources);
        let bounds = BattleBounds::default();
        Self {
            art,
            figures: FigureMotionState::default(),
            pictures: [FigurePicture::default(); FIGHTERS],
            ways: WaysState::default(),
            boxes: BoxesState::default(),
            menus: MenusState::default(),
            script: ScriptState::default(),
            look: ScreenLookState::default(),
            screen: BattleScreen::default(),
            windows: BattleWindows::default(),
            effect: EffectState::default(),
            living_scene: LivingScene::default(),
            screen_shake: ScreenShake::default(),
            waves: ScreenWaveState::default(),
            line_waves: LineWavesState::default(),
            moving_colours: [MovingColours::default(); MOVING_COLOURS],
            ordered_flash: [MovingColours::default(); 2],
            ordered_fade: MovingColours::default(),
            flash_ordered: false,
            fade_ordered: false,
            kept_colour_kinds: [0; PLACE_COLOUR_RECORDS],
            kept_effect_colours: [0; 8],
            specials: SpecialsState::default(),
            scripts: [ScreenScript::default(); 2],
            circles: [ScreenCircle::default(); 2],
            circle_draw: CircleDrawState::default(),
            place_drift: Point::default(),
            colours_before: [[0; 3]; MEMBERS],
            bounds,
            scroll_tables: ScrollTables::new(bounds),
            field_scroll: FieldScroll::default(),
            sprite_list: SpriteListState::default(),
            spread: SpreadState::default(),
            walk_paths: crate::btlgfx::walk_paths::WalkPathsState::default(),
            party_tables: crate::data::tables::items::BattlePartyTables::default(),
            setup_flags: 0,
            flows: BattleFlows::default(),
        }
    }

    /// Clears the per-battle display state before a battle opens, matching
    /// `clear_figures`, `clear_menus`, `clear_scripts` and `clear_screen` in
    /// `battle_open_close.c`.
    pub fn clear_for_battle(&mut self) {
        self.figures = FigureMotionState::default();
        self.pictures = [FigurePicture::default(); FIGHTERS];
        self.ways = WaysState::default();
        self.boxes = BoxesState::default();
        self.menus = MenusState::default();
        self.script = ScriptState::default();
        self.look = ScreenLookState::default();
        self.screen = BattleScreen::default();
        self.windows = BattleWindows::default();
        self.effect = EffectState::default();
        self.living_scene = LivingScene::default();
        self.screen_shake = ScreenShake::default();
        self.waves = ScreenWaveState::default();
        self.waves.scroll_way = crate::btlgfx::screen_script_scroll::SCROLL_PLACE;
        self.line_waves = LineWavesState::default();
        self.moving_colours = [MovingColours::default(); MOVING_COLOURS];
        self.ordered_flash = [MovingColours::default(); 2];
        self.ordered_fade = MovingColours::default();
        self.flash_ordered = false;
        self.fade_ordered = false;
        self.kept_colour_kinds = [0; PLACE_COLOUR_RECORDS];
        self.kept_effect_colours = [0; 8];
        self.specials = SpecialsState::default();
        self.scripts = [ScreenScript::default(); 2];
        self.circles = [ScreenCircle::default(); 2];
        self.circle_draw = CircleDrawState::default();
        self.place_drift = Point::default();
        self.colours_before = [[0; 3]; MEMBERS];
        self.sprite_list = SpriteListState::default();
        self.spread = SpreadState::default();
        self.walk_paths = crate::btlgfx::walk_paths::WalkPathsState::default();
        self.screen_shake = ScreenShake::default();
        self.flows.reset_battle();
    }
}

/// The battle bounds from the current field picture and slide.
#[must_use]
pub fn battle_bounds_of(
    picture: &crate::video::picture::Picture,
    view: &crate::video::view::View,
    slide_x: i16,
    slide_y: i16,
) -> BattleBounds {
    BattleBounds {
        first_line: picture.first_line(view) - i32::from(slide_y),
        last_line: picture.last_line(view) - i32::from(slide_y),
        first_column: picture.first_column(view) - i32::from(slide_x),
        last_column: picture.last_column(view) - i32::from(slide_x),
    }
}

/// Builds the field-scroll view that the battle scroll tables read.
#[must_use]
pub fn field_scroll_of(
    field_map: &crate::field::FieldMap,
    field_screen: &FieldScreen,
    video: &FieldVideo,
) -> FieldScroll {
    let mut on_its_own = [false; crate::scene::video::FIELD_LAYERS];
    let mut half_speed = [false; crate::scene::video::FIELD_LAYERS];
    for (index, layer) in field_map.layers.iter().take(3).enumerate() {
        on_its_own[index] = layer.on_its_own;
        half_speed[index] = layer.half_speed;
    }
    FieldScroll {
        scroll_x: field_screen.scroll_x,
        scroll_y: field_screen.scroll_y,
        main: field_screen.main,
        sub: field_screen.sub,
        mixing_layers: field_screen.mixing.layers,
        subtract: field_screen.mixing.subtract,
        half: field_screen.mixing.half,
        shake_x: field_screen.shake_x,
        shake_y: field_screen.shake_y,
        on_its_own,
        half_speed,
        slide_x: video.slide_x,
        slide_y: video.slide_y,
        cut_top: i32::from(video.cut.top),
        cut_foot: i32::from(video.cut.foot),
    }
}


use crate::battle::rules_tables::BattleTables;
use crate::battle::host::BattleHost;
use crate::battle::state::BattleState;
use crate::system::game::BattleResult;
use crate::runtime::{PlaceRecord, RuntimeTables};
use crate::field::FieldState;
use crate::system::flow::Flow;
use crate::btlgfx::action_show::{ActionShowContext, ActionShowHost, battle_gfx_act};
use crate::btlgfx::action_start::{
    ActionStartContext, ActionStartHost, battle_gfx_start_action,
};
use crate::btlgfx::battle_blank_transfers::{
    BattleMapHost, battle_gfx_show_window_frame, battle_gfx_show_window_text,
};
use crate::btlgfx::battle_frame_work::{
    BattleFrameWorkContext, battle_gfx_frame_sprites, battle_gfx_own_colours,
};
use crate::btlgfx::battle_interrupts::{
    BattleInterruptsHost, battle_gfx_frame_work,
};
use crate::btlgfx::battle_messages::{
    BattleMessageContext, BattleMessageHost, battle_gfx_enemy_speech, battle_gfx_message,
    battle_gfx_message_time_step,
};
use crate::btlgfx::battle_open_close::{OpenCloseHost, battle_gfx_leave};
use crate::btlgfx::battle_palettes::battle_gfx_hold_palette_animations;
use crate::btlgfx::battle_screen_end::{
    BattleScreenEndContext, BattleScreenEndHost, battle_gfx_end_battle,
    battle_gfx_open_windows, battle_gfx_screen_live, battle_gfx_windows_stand_still,
};
use crate::btlgfx::battle_screen_start::ScreenStartHost;
use crate::btlgfx::battle_services::{BattleServicesHost, battle_gfx_start};
use crate::btlgfx::battle_sprite_list::battle_gfx_clear_sprites;
use crate::btlgfx::battle_start_records::{
    StartRecordsContext, battle_gfx_start_records,
};
use crate::btlgfx::battle_start_sprites::{
    StartSpritesContext, battle_gfx_start_sprites,
};
use crate::btlgfx::battle_start_vram::StartVramTables;
use crate::btlgfx::effect_waits::{MenuStepHost, SoundHost};
use crate::btlgfx::effect_tile_maps::{
    EffectTileMapsContext, battle_gfx_clear_effect_maps,
    battle_gfx_load_effect_colours, battle_gfx_spread_effect_picture,
};
use crate::btlgfx::effect_tiles::{
    battle_gfx_load_effect_tiles, battle_gfx_load_four_sprite_sets,
    battle_gfx_load_two_sprite_sets,
};
use crate::btlgfx::enemy_dissolve::{
    EnemyDissolveContext, EnemyDissolveHost, battle_gfx_dissolve_battler,
};
use crate::btlgfx::enemy_wander::{EnemyWanderContext, battle_gfx_enemies_wander};
use crate::btlgfx::fighter_animation::{
    FighterAnimationContext, FighterAnimationHost, battle_gfx_animate,
};
use crate::btlgfx::fighter_boxes::battle_gfx_find_all_boxes;
use crate::btlgfx::fighter_pictures::battle_gfx_build_picture;
use crate::btlgfx::fighter_questions::{
    QuestionContext, battle_gfx_ask_places as ask_places_display,
    battle_gfx_nearest_enemy,
};
use crate::btlgfx::fighter_records::{FallenHost, battle_gfx_remove_fallen};
use crate::btlgfx::fighter_states::{
    FighterStatesContext, FighterStatesHost, battle_gfx_check_states,
    battle_gfx_state_shows_not,
};
use crate::btlgfx::last_battle_scene::{
    LastBattleSceneContext, LastBattleSceneHost, LastBattleSceneLoad,
    LastBattleSceneTables, battle_gfx_load_scene, battle_gfx_run_scene_colours,
};
use crate::btlgfx::menu_draw::{MenuDrawContext, MenuDrawHost, battle_gfx_draw_menu};
use crate::btlgfx::menu_hands::{
    MenuHandsContext, MenuHandsHost, battle_gfx_menu_hands,
};
use crate::btlgfx::menu_input::{
    MenuInputContext, MenuInputHost, battle_gfx_menu_buttons,
};
use crate::btlgfx::menu_turns::{
    MenuTurnHost, MenuTurnsContext, battle_gfx_frame, battle_gfx_menu_step,
};
use crate::btlgfx::party_panel::{PartyPanelContext, battle_gfx_draw_panel};
use crate::btlgfx::party_poses::{
    PartyPosesContext, PartyPosesHost, battle_gfx_draw_all_fighters,
    battle_gfx_lost, battle_gfx_party_ready_pose, battle_gfx_won,
};
use crate::btlgfx::screen_effect_start::{
    ScreenEffectContext, ScreenEffectHost, battle_gfx_load_screen_effect,
    battle_gfx_restore_layers, battle_gfx_screen_work, battle_gfx_start_effect_scripts,
};
use crate::btlgfx::screen_frame::{
    ScreenFrameContext, ScreenFrameHost, battle_gfx_frame_by_kind,
    battle_gfx_show_screen,
};
use crate::btlgfx::screen_script::{
    ScreenScriptContext, ScreenScriptHost, battle_gfx_run_screen_scripts,
};
use crate::btlgfx::screen_tables::battle_gfx_scene_waves;
use crate::btlgfx::scroll_tables::{
    ScrollTablesContext, ScrollTablesHost, battle_gfx_build_scroll_tables,
    battle_gfx_shake_screen,
};
use crate::btlgfx::script_parts::{
    ScriptPartsContext, ScriptPartsHost, battle_gfx_run_script_parts,
};
use crate::field::battle_handover::field_battle_lines;
use crate::field::field_sound::field_battle_music;
use crate::field::layer_drift::field_battle_picture;
use crate::field::palette_animation::field_move_colours as field_palette_move_colours;
use crate::field::field_video::field_cut_show;
use crate::field::{FieldColoursTables, FieldMap, MapCopy, MapHost};
use crate::input::pads::PadButtons;
use crate::sound::sound_request;
use crate::system::frame::{FrameWorkId, SystemState};
use crate::system::game::{play_time_goes_on, BattleRequest, Game};
use crate::system::types::LanguageState;
use crate::system::window_wipe::RandomState;
use crate::video::picture::{Cell, Picture, TileSetId};
use crate::video::view::View;
use crate::world::tables::TextData;
use crate::world::text::{TextCanvas, text_canvas_clear};

/// Builds the battle rules' read-only tables view from the loaded data.
#[must_use]
pub fn battle_tables_of(tables: &RuntimeTables) -> BattleTables<'_> {
    let gt = &tables.game_tables;
    BattleTables {
        attack_steps: &gt.attack_steps,
        added_effects: &gt.added_effects,
        enemy_loot: &gt.enemy_loot,
        item_facts: &gt.item_facts,
        item_uses: &gt.item_uses,
        techniques: &gt.technique_records,
        enemy_techniques: &gt.enemy_techniques,
        enemy_blows: &gt.enemy_blows,
        enemy_records: &gt.enemy_records,
        enemy_scripts: &gt.enemy_scripts,
        script_parts: &gt.script_parts,
        script_conditions: &gt.script_conditions,
        script_actions: &gt.script_actions,
        technique_groups: &gt.technique_groups,
        figure_raises: &gt.figure_raises,
        armour_records: &gt.armour_records,
        accessory_records: &gt.accessory_records,
        weapon_records: &gt.weapon_records,
        character_elements: &gt.character_elements,
        strike_areas: &gt.strike_areas,
        start_characters: &gt.start_characters,
    }
}

/// The data sources for the ways and sine lookups of the battle display.
#[must_use]
pub fn ways_data_of(tables: &RuntimeTables) -> crate::btlgfx::ways::WaysData<'_> {
    let gt = &tables.game_tables;
    crate::btlgfx::ways::WaysData {
        fine_sine_table: &gt.fine_sine_table,
        quarter_directions: &gt.quarter_directions,
        facing_of_angle: &gt.facing_of_angle,
    }
}

/// The state, tables and surrounding game that every battle host callback
/// borrows. The display state itself is always passed explicitly so no two
/// mutable borrows of it are kept at once.
pub struct BattleRuntimeHost<'a> {
    pub tables: &'a RuntimeTables,
    pub art: BattleArt,
    pub picture: &'a mut Picture,
    pub resources: &'a mut VideoResources,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub field_state: &'a mut FieldState,
    pub field_map: &'a mut FieldMap,
    pub field_video: &'a mut FieldVideo,
    pub field_place: PlaceRecord,
    pub field_place_index: usize,
    pub view: &'a View,
    pub play_time_stopped: &'a mut bool,
    pub buttons: PadButtons,
    pub system: &'a mut SystemState,
    pub language: &'a LanguageState,
    pub random: &'a mut RandomState,
    pub tile_animation: &'a mut TileAnimationState,
    pub menu_steps: usize,
}

/// A `MapHost` for the battle's copy of the field picture.
pub struct BattleMapRunner<'a> {
    pub tables: &'a RuntimeTables,
    pub picture: &'a mut Picture,
    pub resources: &'a mut VideoResources,
    pub view: &'a View,
    pub field_video: &'a mut FieldVideo,
    pub field_place: PlaceRecord,
    pub field_place_index: usize,
}

impl MapHost for BattleMapRunner<'_> {
    fn field_screen_show(
        &mut self,
        field_map: &FieldMap,
        field_screen: &FieldScreen,
        shown_colours: &[u16; 256],
    ) {
        let tables = crate::field::map_tiles_draw::MapDrawTables {
            places: &self.tables.places,
            sides: &self.tables.sides,
            place: &self.field_place,
            place_index: self.field_place_index,
        };
        crate::field::field_video::field_screen_show(
            self.field_video,
            self.resources,
            self.picture,
            self.view,
            field_map,
            field_screen,
            &tables,
            shown_colours,
        );
    }

    fn map_draw_waiting(&mut self, field_map: &FieldMap, field_screen: &FieldScreen) {
        let tables = crate::field::map_tiles_draw::MapDrawTables {
            places: &self.tables.places,
            sides: &self.tables.sides,
            place: &self.field_place,
            place_index: self.field_place_index,
        };
        crate::field::map_tiles_draw::map_draw_waiting(
            self.field_video,
            self.resources,
            field_map,
            field_screen,
            &tables,
        );
    }

    fn map_draw_tiles(
        &mut self,
        field_map: &FieldMap,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        let tables = crate::field::map_tiles_draw::MapDrawTables {
            places: &self.tables.places,
            sides: &self.tables.sides,
            place: &self.field_place,
            place_index: self.field_place_index,
        };
        crate::field::map_tiles_draw::map_draw_tiles(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_tiles_wait(
        &mut self,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    ) {
        crate::field::map_tiles_draw::map_tiles_wait(
            &mut self.field_video.waiting,
            layer,
            column,
            row,
            columns,
            rows,
        );
    }

    fn map_sides_follow(&mut self, field_map: &FieldMap, copy: &MapCopy) {
        let tables = crate::field::map_tiles_draw::MapDrawTables {
            places: &self.tables.places,
            sides: &self.tables.sides,
            place: &self.field_place,
            place_index: self.field_place_index,
        };
        crate::field::map_sides::map_sides_follow(
            self.field_video,
            self.resources,
            field_map,
            &tables,
            copy,
        );
    }
}

/// Writes the battle's windows into the field and effect maps.
pub struct BattleMapWriteHost<'a> {
    pub effect_layer_map: crate::video::picture::TileMapId,
    pub resources: &'a mut VideoResources,
    pub field_video: &'a mut FieldVideo,
}

impl BattleMapHost for BattleMapWriteHost<'_> {
    fn battle_text_put(&mut self, row: usize, column: usize, cell: Cell) {
        let mut maps = BattleTextMaps {
            effect_layer_map: self.effect_layer_map,
            resources: self.resources,
            field_video: self.field_video,
        };
        crate::btlgfx::figures::battle_text_put(&mut maps, row, column, cell);
    }

    fn map_put(&mut self, layer: usize, column: usize, row: usize, cell: Cell) {
        if let Some(&map) = self.field_video.maps.get(layer) {
            self.resources.map_put(map, column as u32, row as u32, cell);
        }
    }
}

struct BattleTextMaps<'a> {
    effect_layer_map: crate::video::picture::TileMapId,
    resources: &'a mut VideoResources,
    field_video: &'a mut FieldVideo,
}

impl crate::btlgfx::figures::BattleTextMapHost for BattleTextMaps<'_> {
    fn field_layer3_put(&mut self, column: usize, row: usize, cell: Cell) {
        self.resources.map_put(
            self.field_video.maps[crate::field::LAYER_3],
            column as u32,
            row as u32,
            cell,
        );
    }

    fn effect_layer_put(&mut self, column: usize, row: usize, cell: Cell) {
        self.resources
            .map_put(self.effect_layer_map, column as u32, row as u32, cell);
    }
}

impl SoundHost for BattleRuntimeHost<'_> {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        sound_request(command, value_1, value_2, value_3);
    }
}

impl MenuStepHost for BattleRuntimeHost<'_> {
    fn menu_step(&mut self) {
        self.menu_steps = self.menu_steps.saturating_add(1);
    }
}

impl ScreenStartHost for BattleRuntimeHost<'_> {
    fn clear_message(&mut self) {
        for tiles in [self.field_video.over_tiles, self.art.effect_layer_tiles] {
            let canvas = TextCanvas {
                tiles: Some(tiles),
                first: crate::btlgfx::menus::MESSAGE_UPPER,
                row_apart: crate::btlgfx::menus::MESSAGE_LOWER
                    - crate::btlgfx::menus::MESSAGE_UPPER,
                columns: 32,
            };
            text_canvas_clear(&canvas, self.resources);
        }
    }

    fn field_battle_music(&mut self, request: &BattleRequest) {
        field_battle_music(self.field_state, request, &mut GlobalFieldMusic);
    }
}

struct GlobalFieldMusic;

impl crate::field::field_sound::FieldMusicHost for GlobalFieldMusic {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        crate::sound::sound_request(command, value_1, value_2, value_3);
    }

    fn sound_want_effect_set(&mut self, set: crate::sound::SoundEffectSet) {
        crate::sound::sound_want_effect_set(set);
    }
}

impl OpenCloseHost for BattleRuntimeHost<'_> {
    fn screen_colours_copy(&self) -> [u16; 256] {
        *self.screen_colours
    }

    fn battle_main(
        &mut self,
        battle: &mut BattleState,
        gfx: &mut BattleGfxState,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow {
        let mut flow = std::mem::take(&mut gfx.flows.rules);
        let party = std::mem::take(&mut gfx.party_tables);
        let battle_tables = battle_tables_of(self.tables);
        let result = {
            let mut host = BattleRulesHost { gfx, runtime: self };
            battle.battle_main(
                &mut flow,
                &mut host,
                game,
                request,
                &party,
                &battle_tables,
            )
        };
        gfx.flows.rules = flow;
        gfx.party_tables = party;
        let pending = self.menu_steps;
        self.menu_steps = 0;
        for _ in 0..pending {
            battle_menu_turn_step(self, gfx, battle, game);
        }
        result
    }

    fn end_battle(
        &mut self,
        battle: &mut BattleState,
        gfx: &mut BattleGfxState,
        game: &mut Game,
        request: &mut BattleRequest,
    ) -> Flow {
        let mut flow = std::mem::take(&mut gfx.flows.end);
        let won = game
            .story
            .get(crate::system::game::story_byte::BATTLE_RESULT)
            .copied()
            .unwrap_or(0)
            == BattleResult::Won as u8;
        let mut sound = GlobalSound;
        let result = {
            let mut context = BattleScreenEndContext {
                gfx,
                game,
                request,
                won,
                sound: &mut sound,
                host: self,
            };
            battle_gfx_end_battle(&mut context, &mut flow)
        };
        gfx.flows.end = flow;
        let pending = self.menu_steps;
        self.menu_steps = 0;
        for _ in 0..pending {
            battle_menu_turn_step(self, gfx, battle, game);
        }
        result
    }

    fn clear_sprites(&mut self, gfx: &mut BattleGfxState) {
        battle_gfx_clear_sprites(self.picture, gfx.menus.menu_sprite_count);
    }

    fn install_battle_frame_work(&mut self) {
        let _ = self.system.set_frame_work(Some(FrameWorkId::BattleGfx));
    }

    fn restore_field_frame_work(&mut self) {
        let _ = self.system.set_frame_work(Some(FrameWorkId::Field));
    }
}

/// The rules host borrows the display state mutably for one battle call at a
/// time; the surrounding runtime state is held separately.
struct BattleRulesHost<'a, 'b> {
    gfx: &'a mut BattleGfxState,
    runtime: &'a mut BattleRuntimeHost<'b>,
}



fn field_colours_of(tables: &RuntimeTables) -> FieldColoursTables<'_> {
    FieldColoursTables {
        figure_colours: &tables.figures.figure_colours,
        place_colours: &tables.places.place_colours,
        window_design_colours: &tables.screen.window_design_colours,
        moving_colours: &tables.moving.place_moving_colours,
        moving_colour_pictures: &tables.moving.moving_colour_pictures,
        moving_colour_lists: &tables.moving.moving_colour_lists,
    }
}

struct SpreadRunner<'a> {
    resources: &'a mut VideoResources,
    art: BattleArt,
    effect_records: &'a [crate::data::tables::battle_gfx::EffectRecord],
    effect_maps: &'a crate::data::format::BlockSet<'a>,
    effect_side_maps: &'a crate::data::format::BlockSet<'a>,
    spread: &'a mut crate::btlgfx::effect_tile_maps::SpreadState,
    margin: i32,
    effect: crate::btlgfx::screen::EffectState,
}

impl ScrollTablesHost for SpreadRunner<'_> {
    fn spread_effect_picture(&mut self, across: i32, down: i32, by_line: bool) {
        let mut context = EffectTileMapsContext {
            resources: self.resources,
            art: self.art,
            effect: &mut self.effect,
            effect_records: self.effect_records,
            effect_maps: self.effect_maps,
            effect_side_maps: self.effect_side_maps,
            spread: self.spread,
            margin: self.margin,
        };
        battle_gfx_spread_effect_picture(&mut context, across, down, by_line);
    }
}

/// The screen-frame callbacks borrow every runtime field except the picture,
/// which the frame context passes separately.
struct ScreenFrameHostState<'a> {
    tables: &'a RuntimeTables,
    art: BattleArt,
    resources: &'a mut VideoResources,
    screen_colours: &'a mut [u16; 256],
    shown_colours: &'a mut [u16; 256],
    field_state: &'a mut FieldState,
    field_map: &'a mut FieldMap,
    field_video: &'a mut FieldVideo,
    field_place: PlaceRecord,
    field_place_index: usize,
    view: &'a View,
    buttons: PadButtons,
    system: &'a mut SystemState,
    scene_marks: u8,
}

fn split_screen_frame_host<'a>(
    host: &'a mut BattleRuntimeHost<'_>,
    scene_marks: u8,
) -> (ScreenFrameHostState<'a>, &'a mut Picture) {
    let BattleRuntimeHost {
        tables,
        art,
        picture,
        resources,
        screen_colours,
        shown_colours,
        field_state,
        field_map,
        field_video,
        field_place,
        field_place_index,
        view,
        buttons,
        system,
        ..
    } = host;
    let state = ScreenFrameHostState {
        tables,
        art: *art,
        resources,
        screen_colours,
        shown_colours,
        field_state,
        field_map,
        field_video,
        field_place: *field_place,
        field_place_index: *field_place_index,
        view,
        buttons: *buttons,
        system,
        scene_marks,
    };
    (state, picture)
}


fn services_context<'a, 'b>(
    state: &'b mut ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
    own_index: usize,
) -> crate::btlgfx::screen_script_services::ServicesContext<'b>
where
    'a: 'b,
{
    let tables = state.tables;
    let gt = &tables.game_tables;
    let bounds = gfx.bounds;
    let scene_marks = state.scene_marks;
    crate::btlgfx::screen_script_services::ServicesContext {
        script: &mut gfx.script,
        pictures: &mut gfx.pictures,
        figures: &mut gfx.figures,
        screen: &mut gfx.screen,
        effect: &mut gfx.effect,
        windows: &mut gfx.windows,
        living_scene: &mut gfx.living_scene,
        moving_colours: &mut gfx.moving_colours,
        scripts: &mut gfx.scripts,
        own_index,
        line_waves: &mut gfx.line_waves,
        screen_colours: &mut *state.screen_colours,
        shown_colours: &mut *state.shown_colours,
        effect_colours: &gt.effect_colours,
        random_numbers: &gt.battle_random_numbers,
        battle_sines: &gt.battle_sines,
        bounds,
        scene_marks,
    }
}

fn scroll_context<'a, 'b>(
    state: &'b mut ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
    own_index: usize,
) -> crate::btlgfx::screen_script_scroll::ScrollScriptContext<'b>
where
    'a: 'b,
{
    let tables = state.tables;
    let gt = &tables.game_tables;
    let bounds = gfx.bounds;
    let margin = state.view.margin;
    crate::btlgfx::screen_script_scroll::ScrollScriptContext {
        script: &mut gfx.script,
        ways: &gfx.ways,
        windows: &mut gfx.windows,
        scripts: &mut gfx.scripts,
        own_index,
        screen: &gfx.screen,
        effect: &mut gfx.effect,
        special_enemy: &gfx.figures.special_enemy,
        waves: &mut gfx.waves,
        screen_shake: &mut gfx.screen_shake,
        random_numbers: &gt.battle_random_numbers,
        battle_sines: &gt.battle_sines,
        bounds,
        margin,
    }
}

fn layers_context<'a, 'b>(
    state: &'b mut ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
) -> crate::btlgfx::screen_script_layers::LayerScriptContext<'b>
where
    'a: 'b,
{
    crate::btlgfx::screen_script_layers::LayerScriptContext {
        look: &mut gfx.look,
        screen_colours: &mut *state.screen_colours,
        shown_colours: &mut *state.shown_colours,
    }
}

fn triangle_context<'a, 'b>(
    state: &'b ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
) -> crate::btlgfx::screen_script_triangle::TriangleScriptContext<'b>
where
    'a: 'b,
{
    let tables = state.tables;
    let gt = &tables.game_tables;
    let bounds = gfx.bounds;
    crate::btlgfx::screen_script_triangle::TriangleScriptContext {
        script: &gfx.script,
        effect: &mut gfx.effect,
        windows: &mut gfx.windows,
        ways: &gfx.ways,
        bounds,
        battle_sines: &gt.battle_sines,
        triangle_models: &gt.triangle_models,
    }
}

fn circle_context<'a, 'b>(
    state: &'b ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
) -> crate::btlgfx::screen_script_circle::CircleScriptContext<'b>
where
    'a: 'b,
{
    let bounds = gfx.bounds;
    let margin = state.view.margin;
    crate::btlgfx::screen_script_circle::CircleScriptContext {
        script: &mut gfx.script,
        circles: &mut gfx.circles,
        windows: &mut gfx.windows,
        draw: &mut gfx.circle_draw,
        bounds,
        margin,
    }
}

fn beam_context<'a, 'b>(
    state: &'b mut ScreenFrameHostState<'a>,
    gfx: &'b mut BattleGfxState,
) -> crate::btlgfx::screen_script_beams::BeamScriptContext<'b>
where
    'a: 'b,
{
    let tables = state.tables;
    let gt = &tables.game_tables;
    let bounds = gfx.bounds;
    let margin = state.view.margin;
    crate::btlgfx::screen_script_beams::BeamScriptContext {
        script: &mut gfx.script,
        windows: &mut gfx.windows,
        bounds,
        margin,
        screen_edge_points: &gt.screen_edge_points,
    }
}

impl ScreenScriptHost for ScreenFrameHostState<'_> {
    fn opcode(
        &mut self,
        gfx: &mut BattleGfxState,
        picture: &mut Picture,
        operands_place: u32,
        opcode: usize,
        own_index: usize,
        operands: &[u8],
    ) {
        use crate::btlgfx::screen_script_beams as beams;
        use crate::btlgfx::screen_script_circle as circles;
        use crate::btlgfx::screen_script_jumps as jumps;
        use crate::btlgfx::screen_script_layers as layers;
        use crate::btlgfx::screen_script_scroll as scroll;
        use crate::btlgfx::screen_script_services as services;
        use crate::btlgfx::screen_script_triangle as triangles;
        use crate::btlgfx::screen_specials as specials;
        match opcode {
            0x00 => {
                let tables = self.tables;
                let gt = &tables.game_tables;
                let bounds = gfx.bounds;
                let mut front = crate::btlgfx::screen_specials::CollectedSprites::default();
                {
                    let mut context = crate::btlgfx::screen_specials::SpecialsContext {
                        script: &mut gfx.script,
                        figures: &mut gfx.figures,
                        pictures: &mut gfx.pictures,
                        effect: &mut gfx.effect,
                        windows: &mut gfx.windows,
                        living_scene: &mut gfx.living_scene,
                        screen: &mut gfx.screen,
                        scripts: &mut gfx.scripts,
                        own_index,
                        moving_colours: &mut gfx.moving_colours,
                        kept_colour_kinds: &mut gfx.kept_colour_kinds,
                        screen_colours: &mut *self.screen_colours,
                        shown_colours: &mut *self.shown_colours,
                        scene_other_colours: &gt.scene_other_colours,
                        line_waves: &mut gfx.line_waves,
                        wave_state: &mut gfx.waves,
                        specials: &mut gfx.specials,
                        battle_sines: &gt.battle_sines,
                        random_numbers: &gt.battle_random_numbers,
                        fall_curve: &gt.fall_curve,
                        effect_layouts: &gt.effect_layouts,
                        effect_pieces: &gt.effect_pieces,
                        front_sprites: &mut front,
                        bounds,
                    };
                    specials::battle_gfx_screen_special(&mut context, operands);
                }
                if !front.sprites.is_empty() {
                    let field_slide_x = self.field_video.slide_x;
                    let field_slide_y = self.field_video.slide_y;
                    let battle_sprite_tiles = gfx.art.sprite_tiles;
                    let mut context = crate::btlgfx::battle_sprite_list::SpriteListContext {
                        picture,
                        figures: &mut gfx.figures,
                        pictures: &mut gfx.pictures,
                        ways: &gfx.ways,
                        menus: &gfx.menus,
                        script: &gfx.script,
                        screen: &gfx.screen,
                        state_marks: &gt.state_marks,
                        effect_layouts: &gt.effect_layouts,
                        effect_pieces: &gt.effect_pieces,
                        sprite_list: &mut gfx.sprite_list,
                        field_slide_x,
                        field_slide_y,
                        battle_sprite_tiles,
                    };
                    crate::btlgfx::battle_sprite_list::battle_sprites_in_front(
                        &mut context,
                        &front.sprites,
                    );
                }
            }
            0x01 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    crate::btlgfx::screen_script::battle_gfx_screen_set_speed(own, operands);
                }
            }
            0x02 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_move_layer(&mut context, operands);
            }
            0x03 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_loop_start(own, operands);
                }
            }
            0x04 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_loop_end(own, operands);
                }
            }
            0x05 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_frame_loop_start(own, operands);
                }
            }
            0x06 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_frame_loop_end(own, operands);
                }
            }
            0x07 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_layout(&mut context, operands);
            }
            0x08 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_clear_window(&mut context, operands);
            }
            0x09 => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_move(&mut context, operands);
            }
            0x0a => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_set(&mut context, operands);
            }
            0x0b => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_draw_circle(&mut context, operands);
            }
            0x0c => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_save_positions(&mut context, operands);
            }
            0x0d => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_load_positions(&mut context, operands);
            }
            0x0e => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_color_change(&mut context, operands);
            }
            0x0f => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_wave(&mut context, operands);
            }
            0x10 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_mosaic_step(&mut context, operands);
            }
            0x11 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_call(own, operands);
                }
            }
            0x12 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_return(own, operands);
                }
            }
            0x13 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_layers_and_math(&mut context, operands);
            }
            0x14 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_windows_bg12(&mut context, operands);
            }
            0x15 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_windows_bg34(&mut context, operands);
            }
            0x16 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_windows_sprites(&mut context, operands);
            }
            0x17 => {
                let bounds = gfx.bounds;
                let margin = self.view.margin;
                let tables = self.tables;
                let gt = &tables.game_tables;
                let mut context = beams::BeamScriptContext {
                    script: &mut gfx.script,
                    windows: &mut gfx.windows,
                    bounds,
                    margin,
                    screen_edge_points: &gt.screen_edge_points,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    beams::battle_gfx_screen_turning_line(own, operands, &mut context);
                }
            }
            0x18 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_window_logic(&mut context, operands);
            }
            0x19 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_window_logic_sprites(&mut context, operands);
            }
            0x1a => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_math_control(&mut context, operands);
            }
            0x1b => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_math_layers(&mut context, operands);
            }
            0x1c => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_fixed_color(&mut context, operands);
            }
            0x1d => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_main_layers(&mut context, operands);
            }
            0x1e => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_sub_layers(&mut context, operands);
            }
            0x1f => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_main_window_layers(&mut context, operands);
            }
            0x20 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_sub_window_layers(&mut context, operands);
            }
            0x21 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_draw_triangle(&mut context, operands);
            }
            0x22 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_set(&mut context, operands);
            }
            0x23 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_move(&mut context, operands);
            }
            0x24 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_corners(&mut context, operands);
            }
            0x25 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_save_triangles(&mut context, operands);
            }
            0x26 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_load_triangles(&mut context, operands);
            }
            0x27 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_solid_set(&mut context, operands);
            }
            0x28 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_move_solid(&mut context, operands);
            }
            0x29 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_until_variable(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x2a => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_pin_to_target(&mut context, operands);
            }
            0x2b => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_on_target(&mut context, operands);
            }
            0x2c => {
                let mut context = beam_context(self, gfx);
                beams::battle_gfx_screen_beam_along_second_pair(&mut context, operands);
            }
            0x2d => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_middle(&mut context, operands);
            }
            0x2e => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_draw_scaled_triangle(&mut context, operands);
            }
            0x2f => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_on_party(&mut context, operands);
            }
            0x30 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_mode(&mut context, operands);
            }
            0x31 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_scale(&mut context, operands);
            }
            0x32 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_keep_window(&mut context, operands);
            }
            0x33 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_ripple(&mut context, operands);
            }
            0x34 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_pin_to_triangle(&mut context, operands);
            }
            0x35 | 0x36 => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_draw_square(&mut context, operands);
            }
            0x37 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    crate::btlgfx::screen_script::battle_gfx_screen_map_place(
                        &mut gfx.effect,
                        own,
                        operands,
                    );
                }
            }
            0x38 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_draw_beam_triangle(&mut context, operands);
            }
            0x39 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_colors(&mut context, operands);
            }
            0x3a => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_solid_spin(&mut context, operands);
            }
            0x3b => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_solid_model(&mut context, operands);
            }
            0x3c => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_solid_turn(&mut context, operands);
            }
            0x3d => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_style(&mut context, operands);
            }
            0x3e => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_solid_third_model(&mut context, operands);
            }
            0x3f => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_while_colours(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x40 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_shake(&mut context, operands);
            }
            0x41 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_wait_line(&mut context, operands);
            }
            0x42 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_grow(&mut context, operands);
            }
            0x43 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    crate::btlgfx::screen_script::battle_gfx_screen_count_last(
                        &mut gfx.script,
                        own,
                        operands,
                    );
                }
            }
            0x44 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_spiral(&mut context, operands);
            }
            0x45 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_circle_target(&mut context, operands);
            }
            0x46 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_rock(&mut context, operands);
            }
            0x47 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_to_enemy_height(&mut context, operands);
            }
            0x48 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_to_enemy_height(&mut context, operands);
            }
            0x49 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_fighters_other_palettes(&mut context, operands);
            }
            0x4a => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_jump(own, operands);
                }
            }
            0x4b => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_jump_if_special_enemy(own, operands, &mut state);
                }
            }
            0x4c => {
                let mut context = beam_context(self, gfx);
                beams::battle_gfx_screen_point_direction(&mut context, operands);
            }
            0x4d => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_start_swing(&mut context, operands);
            }
            0x4e => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_swing_step(&mut context, operands);
            }
            0x4f => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_echo_window_opposite(&mut context, operands);
            }
            0x50 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_jump_by_low_nibble(own, operands, &mut state);
                }
            }
            0x51 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_jump_by_high_nibble(own, operands, &mut state);
                }
            }
            0x52 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_colors_from_variable(&mut context, operands);
            }
            0x53 => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_grow(&mut context, operands);
            }
            0x54 => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_circle_shrink(&mut context, operands);
            }
            0x55 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_until_gone(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x56 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_until_wide(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x57 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_scatter(&mut context, operands);
            }
            0x58 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    crate::btlgfx::screen_script::battle_gfx_screen_add_to_variable(
                        &mut gfx.script,
                        own,
                        operands,
                    );
                }
            }
            0x59 => {
                let mut context = beam_context(self, gfx);
                beams::battle_gfx_screen_beam_between_points(&mut context, operands);
            }
            0x5a => {
                let mut context = beam_context(self, gfx);
                beams::battle_gfx_screen_cone_to_target(&mut context, operands);
            }
            0x5b => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_echo_window(&mut context, operands);
            }
            0x5c => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_sound(&mut context, operands);
            }
            0x5d => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_triangle_on_targets_far(&mut context, operands);
            }
            0x5e => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_hold_fighters(&mut context, operands);
            }
            0x5f => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_pin_at_random(&mut context, operands);
            }
            0x60 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_keep_sprites(&mut context, operands);
            }
            0x61 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_swap_sprite_palettes(&mut context, operands);
            }
            0x62 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_no_line_wait(&mut context, operands);
            }
            0x63 => {
                let mut context = triangle_context(self, gfx);
                triangles::battle_gfx_screen_triangle_on_targets(&mut context, operands);
            }
            0x64 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_sound_at_point(&mut context, operands);
            }
            0x65 => {
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    crate::btlgfx::screen_script::battle_gfx_screen_count_up(
                        &mut gfx.script,
                        own,
                        operands,
                    );
                }
            }
            0x66 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_hold_color_cycles(&mut context, operands);
            }
            0x67 => {
                let mut context = scroll_context(self, gfx, own_index);
                scroll::battle_gfx_screen_split_lines(&mut context, operands);
            }
            0x68 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_band_height(&mut context, operands);
            }
            0x69 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_band_width(&mut context, operands);
            }
            0x6a => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_backdrop_color(&mut context, operands);
            }
            0x6b => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_swirl(&mut context, operands);
            }
            0x6c => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_stretch(&mut context);
            }
            0x6d => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_drift_wave(&mut context, operands);
            }
            0x6e => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_curtain(&mut context, operands);
            }
            0x6f => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_colors_count(&mut context, operands);
            }
            0x70 => {
                let mut context = circle_context(self, gfx);
                circles::battle_gfx_screen_radius_from_variable(&mut context, operands);
            }
            0x71 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_while_loading(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x72 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_load_graphics(&mut context, operands);
            }
            0x73 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_swirl_running(&mut context, operands);
            }
            0x74 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_swaying_beam(&mut context, operands);
            }
            0x75 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_layer_mask(&mut context, operands);
            }
            0x76 => {
                let mut state = jumps::ScreenJumpState {
                    script: &gfx.script,
                    effect: &mut gfx.effect,
                    living_scene: &gfx.living_scene,
                    circles: &gfx.circles,
                    moving_colours: &gfx.moving_colours,
                    special_enemy: &gfx.figures.special_enemy,
                };
                if let Some(own) = gfx.scripts.get_mut(own_index) {
                    jumps::battle_gfx_screen_back_until_signal(
                        own, operands, operands_place, &mut state,
                    );
                }
            }
            0x77 => {
                let mut context = services_context(self, gfx, own_index);
                services::battle_gfx_screen_color_stage(&mut context, operands);
            }
            0x78 => {
                let mut context = layers_context(self, gfx);
                layers::battle_gfx_screen_copy_color(&mut context, operands);
            }
            0x79 => {
                crate::btlgfx::screen_script::battle_gfx_screen_set_byte(gfx, operands);
            }
            _ => {}
        }
    }
}

impl ScreenFrameHost for ScreenFrameHostState<'_> {
    fn field_battle_picture(&mut self, picture: &mut Picture) {
        let ScreenFrameHostState {
            tables,
            resources,
            view,
            field_video,
            field_place,
            field_place_index,
            shown_colours,
            field_state,
            field_map,
            ..
        } = self;
        let mut host = BattleMapRunner {
            tables,
            picture,
            resources,
            view,
            field_video,
            field_place: *field_place,
            field_place_index: *field_place_index,
        };
        field_battle_picture(
            field_map,
            &mut field_state.field_screen,
            shown_colours,
            &mut host,
        );
    }

    fn field_battle_lines(&mut self, picture: &mut Picture) {
        field_battle_lines(
            self.field_state,
            self.field_map,
            self.field_video,
            picture,
            self.view,
        );
    }

    fn field_cut_show(&mut self, picture: &mut Picture) {
        field_cut_show(self.field_video, picture, self.view);
    }

    fn build_scroll_tables(&mut self, gfx: &mut BattleGfxState, field: &crate::btlgfx::scroll_tables::FieldScroll) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let effect_now = gfx.effect.clone();
        let margin = i32::from(self.view.margin);
        let mut spread = SpreadRunner {
            resources: self.resources,
            art: self.art,
            effect_records: &gt.effect_records,
            effect_maps: &gt.effect_maps,
            effect_side_maps: &gt.effect_side_maps,
            spread: &mut gfx.spread,
            margin,
            effect: effect_now,
        };
        let mut context = ScrollTablesContext {
            tables: &mut gfx.scroll_tables,
            field,
            screen: &gfx.screen,
            screen_shake: &mut gfx.screen_shake,
            living_scene: &gfx.living_scene,
            effect: &gfx.effect,
            scripts: &gfx.scripts,
            windows: &gfx.windows,
            waves: &gfx.waves,
            place_drift_x: gfx.place_drift.x,
            place_drift_y: gfx.place_drift.y,
            random_numbers: &gt.battle_random_numbers,
            moving_colours: &mut gfx.moving_colours,
            ordered_flash: &gfx.ordered_flash,
            ordered_fade: &gfx.ordered_fade,
            flash_ordered: &mut gfx.flash_ordered,
            fade_ordered: &mut gfx.fade_ordered,
            host: &mut spread,
        };
        battle_gfx_build_scroll_tables(&mut context);
    }

    fn shake_screen(&mut self, gfx: &mut BattleGfxState, field: &crate::btlgfx::scroll_tables::FieldScroll) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let effect_now = gfx.effect.clone();
        let margin = i32::from(self.view.margin);
        let mut spread = SpreadRunner {
            resources: self.resources,
            art: self.art,
            effect_records: &gt.effect_records,
            effect_maps: &gt.effect_maps,
            effect_side_maps: &gt.effect_side_maps,
            spread: &mut gfx.spread,
            margin,
            effect: effect_now,
        };
        let mut context = ScrollTablesContext {
            tables: &mut gfx.scroll_tables,
            field,
            screen: &gfx.screen,
            screen_shake: &mut gfx.screen_shake,
            living_scene: &gfx.living_scene,
            effect: &gfx.effect,
            scripts: &gfx.scripts,
            windows: &gfx.windows,
            waves: &gfx.waves,
            place_drift_x: gfx.place_drift.x,
            place_drift_y: gfx.place_drift.y,
            random_numbers: &gt.battle_random_numbers,
            moving_colours: &mut gfx.moving_colours,
            ordered_flash: &gfx.ordered_flash,
            ordered_fade: &gfx.ordered_fade,
            flash_ordered: &mut gfx.flash_ordered,
            fade_ordered: &mut gfx.fade_ordered,
            host: &mut spread,
        };
        battle_gfx_shake_screen(&mut context);
    }

    fn hold_palette_animations(&mut self, gfx: &mut BattleGfxState) {
        battle_gfx_hold_palette_animations(
            &mut gfx.moving_colours,
            &mut gfx.kept_colour_kinds,
            gfx.screen.holds_place_colours,
            &mut gfx.screen.place_colours_held,
        );
    }

    fn field_move_colours(&mut self, gfx: &mut BattleGfxState) {
        self.field_state.moving_colours = gfx.moving_colours;
        let colours = field_colours_of(self.tables);
        field_palette_move_colours(
            self.field_state,
            self.screen_colours,
            self.shown_colours,
            &colours,
        );
        gfx.moving_colours = self.field_state.moving_colours;
    }

    fn frame_sprites(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
        picture: &mut Picture,
        buttons: &PadButtons,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let bounds = gfx.bounds;
        let field_slide_x = self.field_video.slide_x;
        let field_slide_y = self.field_video.slide_y;
        let battle_sprite_tiles = gfx.art.sprite_tiles;
        let mut context = BattleFrameWorkContext {
            gfx,
            picture,
            request,
            fighters: &mut battle.fighters,
            screen_colours: self.screen_colours,
            shown_colours: self.shown_colours,
            buttons,
            glow_colours: &gt.glow_colours,
            pointer_colours: &gt.pointer_colours,
            number_bounces: &gt.number_bounces,
            hop_ways: &gt.hop_ways,
            figure_colours: &gt.figure_colours,
            state_marks: &gt.state_marks,
            effect_layouts: &gt.effect_layouts,
            effect_pieces: &gt.effect_pieces,
            field_slide_x,
            field_slide_y,
            battle_sprite_tiles,
            data: &data,
            bounds,
            system: self.system,
        };
        battle_gfx_frame_sprites(&mut context);
    }

    fn window_rows_note(&mut self, gfx: &mut BattleGfxState, bounds: crate::btlgfx::screen::BattleBounds) {
        gfx.windows.window_rows_note(bounds);
    }

    fn run_screen_scripts(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        _field: &crate::btlgfx::scroll_tables::FieldScroll,
        picture: &mut Picture,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut scroll_way = gfx.waves.scroll_way;
        {
            let mut context = ScreenScriptContext {
                gfx,
                effect_records: &gt.effect_records,
                screen_script_code: &gt.screen_script_code,
                screen_script_starts: &gt.screen_script_starts,
                screen_opcode_operands: &gt.screen_opcode_operands,
                picture,
                host: self,
            };
            battle_gfx_run_screen_scripts(&mut context, &mut scroll_way);
        }
        gfx.waves.scroll_way = scroll_way;
    }

    fn scene_waves(&mut self, gfx: &mut BattleGfxState) {
        let waves = &self.tables.game_tables.scene_waves;
        battle_gfx_scene_waves(&mut gfx.living_scene, waves);
    }

    fn run_scene_colours(&mut self, gfx: &mut BattleGfxState, fighters: &crate::btlgfx::battle_state::FightersState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut context = LastBattleSceneContext {
            living_scene: &mut gfx.living_scene,
            screen_colours: self.screen_colours,
            shown_colours: self.shown_colours,
            scene_colour_sets: &gt.scene_colour_sets,
            scene_starts: &gt.scene_starts,
            moving_colours: &gfx.moving_colours,
            effect: &gfx.effect,
            fighters,
        };
        battle_gfx_run_scene_colours(&mut context);
    }

    fn touch_step(&mut self) {
        // The desktop original ignores the touch overlay.
    }
}

impl BattleInterruptsHost for BattleRuntimeHost<'_> {
    fn read_pad(&mut self, _gfx: &mut BattleGfxState) {
        // The app loop has already read the pads for this frame.
    }

    fn play_time_goes_on(&mut self, game: &mut Game) {
        play_time_goes_on(game, *self.play_time_stopped);
    }

    fn frame_by_kind(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
    ) {
        let bounds = gfx.bounds;
        let (mut state, picture) = split_screen_frame_host(self, request.scene_marks);
        let field = field_scroll_of(state.field_map, &state.field_state.field_screen, state.field_video);
        let buttons = state.buttons;
        let field_layer3_map = state.field_video.maps[crate::field::LAYER_3];
        let field_over_tiles = state.field_video.over_tiles;
        let art = state.art;
        let mut context = ScreenFrameContext {
            gfx,
            picture,
            art,
            field_over_tiles,
            field_layer3_map,
            buttons: &buttons,
            field: &field,
            bounds,
            battle,
            request,
            host: &mut state,
        };
        battle_gfx_frame_by_kind(&mut context);
    }

    fn message_time_step(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
    ) {
        let BattleRuntimeHost {
            tables,
            art,
            resources,
            field_video,
            language,
            menu_steps,
            ..
        } = self;
        let tables = *tables;
        let gt = &tables.game_tables;
        let data = TextData::from_game(gt);
        let language = **language;
        let mut sound = GlobalSound;
        let mut menu_host = DeferredMenuHost(menu_steps);
        let mut context = BattleMessageContext {
            menus: &mut gfx.menus,
            screen: &mut gfx.screen,
            figures: &gfx.figures,
            fighters: &battle.fighters,
            resources,
            field_over_tiles: field_video.over_tiles,
            effect_layer_tiles: art.effect_layer_tiles,
            data: &data,
            game,
            language,
            message_times: &gt.message_times,
            message_sounds: &gt.message_sounds,
            battle_messages: &gt.battle_messages,
            enemy_speeches: &gt.enemy_speeches,
            technique_helps: &gt.technique_helps,
            message_numbers: [0; 2],
            message_item: 0,
            sound: &mut sound,
            host: &mut menu_host,
        };
        battle_gfx_message_time_step(&mut context);
    }

    fn move_tiles(&mut self, _gfx: &mut BattleGfxState) {
        crate::field::tile_animation::field_move_tiles(
            self.tile_animation,
            self.resources,
            self.field_video.ground_tiles,
            &self.field_place,
            &self.tables.moving,
        );
    }

    fn own_colours(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let bounds = gfx.bounds;
        let field_slide_x = self.field_video.slide_x;
        let field_slide_y = self.field_video.slide_y;
        let battle_sprite_tiles = gfx.art.sprite_tiles;
        let mut context = BattleFrameWorkContext {
            gfx,
            picture: self.picture,
            request,
            fighters: &mut battle.fighters,
            screen_colours: self.screen_colours,
            shown_colours: self.shown_colours,
            buttons: &self.buttons,
            glow_colours: &gt.glow_colours,
            pointer_colours: &gt.pointer_colours,
            number_bounces: &gt.number_bounces,
            hop_ways: &gt.hop_ways,
            figure_colours: &gt.figure_colours,
            state_marks: &gt.state_marks,
            effect_layouts: &gt.effect_layouts,
            effect_pieces: &gt.effect_pieces,
            field_slide_x,
            field_slide_y,
            battle_sprite_tiles,
            data: &data,
            bounds,
            system: self.system,
        };
        battle_gfx_own_colours(&mut context);
    }

    fn show_screen(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
    ) {
        let bounds = gfx.bounds;
        let (mut state, picture) = split_screen_frame_host(self, request.scene_marks);
        let field = field_scroll_of(
            state.field_map,
            &state.field_state.field_screen,
            state.field_video,
        );
        let buttons = state.buttons;
        let field_layer3_map = state.field_video.maps[crate::field::LAYER_3];
        let field_over_tiles = state.field_video.over_tiles;
        let art = state.art;
        let mut context = ScreenFrameContext {
            gfx,
            picture,
            art,
            field_over_tiles,
            field_layer3_map,
            buttons: &buttons,
            field: &field,
            bounds,
            battle,
            request,
            host: &mut state,
        };
        battle_gfx_show_screen(&mut context);
    }
}


use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::effect_waits::GlobalSound;
use crate::btlgfx::menu_turns::battle_gfx_menu_and_effect_step;
use crate::btlgfx::script_points::{
    ScriptPointContext, battle_gfx_script_point,
};
use crate::btlgfx::target_groups::{
    TargetGroupsContext, battle_gfx_find_group as find_group_display,
};
use crate::field::tile_animation::TileAnimationState;

struct DeferredMenuHost<'a>(&'a mut usize);

impl MenuStepHost for DeferredMenuHost<'_> {
    fn menu_step(&mut self) {
        *self.0 = self.0.saturating_add(1);
    }
}

impl BattleMessageHost for DeferredMenuHost<'_> {}

fn battle_menu_turn_step(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    battle: &mut BattleState,
    game: &Game,
) {
    let tables = host.tables;
    let setup = gfx.setup_flags;
    let mut sound = GlobalSound;
    let mut context = MenuTurnsContext {
        gfx,
        battle,
        game,
        window_frames: &tables.game_tables.window_frames,
        setup,
        sound: &mut sound,
        host,
    };
    battle_gfx_menu_step(&mut context);
}

/// The display host for the screen-effect routines: all the runtime state
/// except the two palette buffers, which the effect context borrows itself.
struct EffectHost<'a> {
    tables: &'a RuntimeTables,
    art: BattleArt,
    resources: &'a mut VideoResources,
    field_state: &'a mut FieldState,
    field_map: &'a mut FieldMap,
    field_video: &'a mut FieldVideo,
    view: &'a View,
    menu_steps: &'a mut usize,
}

impl EffectHost<'_> {
    fn screen_work_context(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let field = field_scroll_of(self.field_map, &self.field_state.field_screen, self.field_video);
        let kept = gfx.kept_effect_colours;
        let mut context = ScreenEffectContext {
            gfx,
            field: &field,
            records: &gt.effect_records,
            scene_fades: &gt.scene_fades,
            screen_script_code: &gt.screen_script_code,
            screen_script_starts: &gt.screen_script_starts,
            kept_effect_colours: &kept,
            screen_colours,
            shown_colours,
            host: self,
        };
        battle_gfx_screen_work(&mut context, flow)
    }

    fn play_screen_effect_context(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let field = field_scroll_of(self.field_map, &self.field_state.field_screen, self.field_video);
        let kept = gfx.kept_effect_colours;
        let mut context = ScreenEffectContext {
            gfx,
            field: &field,
            records: &gt.effect_records,
            scene_fades: &gt.scene_fades,
            screen_script_code: &gt.screen_script_code,
            screen_script_starts: &gt.screen_script_starts,
            kept_effect_colours: &kept,
            screen_colours,
            shown_colours,
            host: self,
        };
        crate::btlgfx::screen_effect_start::battle_gfx_play_screen_effect(
            &mut context,
            flow,
            effect,
        )
    }
}

struct BattleSceneLoadHost<'a> {
    resources: &'a mut VideoResources,
    field_video: &'a mut FieldVideo,
}

impl LastBattleSceneHost for BattleSceneLoadHost<'_> {
    fn layer2_put(&mut self, column: usize, row: usize, cell: Cell) {
        let map = self.field_video.maps[crate::field::LAYER_2];
        self.resources.map_put(map, column as u32, row as u32, cell);
    }

    fn layer2_changed(&mut self) {
        let map = self.field_video.maps[crate::field::LAYER_2];
        self.resources.map_changed(map, 0, crate::field::FIELD_MAP_CELLS as u32);
    }

    fn put_ground_tiles(&mut self, set: TileSetId, first: u32, source: &[u8], most: usize) {
        crate::btlgfx::last_battle_scene::battle_gfx_write_scene_tiles(
            self.resources,
            set,
            first,
            source,
            most,
        );
    }
}

impl SoundHost for EffectHost<'_> {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        sound_request(command, value_1, value_2, value_3);
    }
}

impl MenuStepHost for EffectHost<'_> {
    fn menu_step(&mut self) {
        *self.menu_steps = self.menu_steps.saturating_add(1);
    }
}

impl ScreenEffectHost for EffectHost<'_> {
    fn load_effect_tiles(&mut self, gfx: &mut BattleGfxState, number: u16) {
        let _ = gfx;
        let gt = &self.tables.game_tables;
        battle_gfx_load_effect_tiles(
            self.resources,
            self.art,
            &gt.effect_records,
            &gt.effect_screen_tiles,
            usize::from(number),
        );
    }

    fn clear_effect_maps(&mut self, gfx: &mut BattleGfxState) {
        let gt = &self.tables.game_tables;
        let mut context = EffectTileMapsContext {
            resources: self.resources,
            art: self.art,
            effect: &mut gfx.effect,
            effect_records: &gt.effect_records,
            effect_maps: &gt.effect_maps,
            effect_side_maps: &gt.effect_side_maps,
            spread: &mut gfx.spread,
            margin: i32::from(self.view.margin),
        };
        battle_gfx_clear_effect_maps(&mut context);
    }

    fn load_effect_colours(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
    ) {
        let gt = &self.tables.game_tables;
        battle_gfx_load_effect_colours(
            screen_colours,
            shown_colours,
            &gfx.effect.colour_sets,
            &gt.effect_colours,
        );
    }

    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        flow: &mut FlowChain,
    ) -> Flow {
        self.screen_work_context(gfx, screen_colours, shown_colours, flow)
    }

    fn play_asked_sound(&mut self, gfx: &mut BattleGfxState) {
        crate::btlgfx::effect_waits::battle_gfx_play_asked_sound(self, &mut gfx.effect);
    }

    fn load_scene(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        picture: u8,
        flow: &mut FlowChain,
    ) -> Flow {
        let _ = flow;
        let tables = self.tables;
        let gt = &tables.game_tables;
        let scene_tables = LastBattleSceneTables {
            ground_sheets: &gt.ground_sheets,
            scene_pictures: &gt.scene_pictures,
            scene_colours: &gt.scene_colours,
            scene_side_art: &gt.scene_side_art,
            last_battle_maps: &gt.last_battle_maps,
            scene_wide_maps: &gt.scene_wide_maps,
        };
        let nobody = FightersState::default();
        let margin = i32::from(self.view.margin);
        let field_ground_tiles = self.field_video.ground_tiles;
        let mut scene_context = LastBattleSceneContext {
            living_scene: &mut gfx.living_scene,
            screen_colours,
            shown_colours,
            scene_colour_sets: &gt.scene_colour_sets,
            scene_starts: &gt.scene_starts,
            moving_colours: &gfx.moving_colours,
            effect: &gfx.effect,
            fighters: &nobody,
        };
        let mut load_host = BattleSceneLoadHost {
            resources: self.resources,
            field_video: self.field_video,
        };
        let mut load = LastBattleSceneLoad {
            field_ground_tiles,
            margin,
            host: &mut load_host,
        };
        battle_gfx_load_scene(&mut scene_context, &mut load, &scene_tables, picture)
    }
}

fn split_effect_host<'a>(
    host: &'a mut BattleRuntimeHost<'_>,
) -> (EffectHost<'a>, &'a mut [u16; 256], &'a mut [u16; 256]) {
    let BattleRuntimeHost {
        tables,
        art,
        picture: _,
        resources,
        screen_colours,
        shown_colours,
        field_state,
        field_map,
        field_video,
        view,
        menu_steps,
        ..
    } = host;
    let effect_host = EffectHost {
        tables,
        art: *art,
        resources,
        field_state,
        field_map,
        field_video,
        view,
        menu_steps,
    };
    (effect_host, screen_colours, shown_colours)
}

fn run_screen_work(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    flow: &mut FlowChain,
) -> Flow {
    let (mut effect_host, screen_colours, shown_colours) = split_effect_host(host);
    effect_host.screen_work_context(gfx, screen_colours, shown_colours, flow)
}

fn run_load_screen_effect(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    number: u8,
    flow: &mut FlowChain,
) -> Flow {
    let (mut effect_host, screen_colours, shown_colours) = split_effect_host(host);
    let tables = effect_host.tables;
    let gt = &tables.game_tables;
    let field = field_scroll_of(effect_host.field_map, &effect_host.field_state.field_screen, effect_host.field_video);
    let kept = gfx.kept_effect_colours;
    let mut context = ScreenEffectContext {
        gfx,
        field: &field,
        records: &gt.effect_records,
        scene_fades: &gt.scene_fades,
        screen_script_code: &gt.screen_script_code,
        screen_script_starts: &gt.screen_script_starts,
        kept_effect_colours: &kept,
        screen_colours,
        shown_colours,
        host: &mut effect_host,
    };
    battle_gfx_load_screen_effect(&mut context, flow, number)
}

fn run_restore_layers(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    flow: &mut FlowChain,
) -> Flow {
    let (mut effect_host, screen_colours, shown_colours) = split_effect_host(host);
    let tables = effect_host.tables;
    let gt = &tables.game_tables;
    let field = field_scroll_of(effect_host.field_map, &effect_host.field_state.field_screen, effect_host.field_video);
    let kept = gfx.kept_effect_colours;
    let mut context = ScreenEffectContext {
        gfx,
        field: &field,
        records: &gt.effect_records,
        scene_fades: &gt.scene_fades,
        screen_script_code: &gt.screen_script_code,
        screen_script_starts: &gt.screen_script_starts,
        kept_effect_colours: &kept,
        screen_colours,
        shown_colours,
        host: &mut effect_host,
    };
    battle_gfx_restore_layers(&mut context, flow)
}

fn run_start_effect_scripts(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
) {
    let (mut effect_host, screen_colours, shown_colours) = split_effect_host(host);
    let tables = effect_host.tables;
    let gt = &tables.game_tables;
    let field = field_scroll_of(effect_host.field_map, &effect_host.field_state.field_screen, effect_host.field_video);
    let kept = gfx.kept_effect_colours;
    let mut context = ScreenEffectContext {
        gfx,
        field: &field,
        records: &gt.effect_records,
        scene_fades: &gt.scene_fades,
        screen_script_code: &gt.screen_script_code,
        screen_script_starts: &gt.screen_script_starts,
        kept_effect_colours: &kept,
        screen_colours,
        shown_colours,
        host: &mut effect_host,
    };
    battle_gfx_start_effect_scripts(&mut context);
}

fn run_start_screen_effect(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    effect: u8,
    flow: &mut FlowChain,
) -> Flow {
    let (mut effect_host, screen_colours, shown_colours) = split_effect_host(host);
    let tables = effect_host.tables;
    let gt = &tables.game_tables;
    let field = field_scroll_of(effect_host.field_map, &effect_host.field_state.field_screen, effect_host.field_video);
    let kept = gfx.kept_effect_colours;
    let mut context = ScreenEffectContext {
        gfx,
        field: &field,
        records: &gt.effect_records,
        scene_fades: &gt.scene_fades,
        screen_script_code: &gt.screen_script_code,
        screen_script_starts: &gt.screen_script_starts,
        kept_effect_colours: &kept,
        screen_colours,
        shown_colours,
        host: &mut effect_host,
    };
    crate::btlgfx::screen_effect_start::battle_gfx_start_screen_effect(&mut context, flow, effect)
}


use crate::btlgfx::action_actors::{
    ActionActorsContext, battle_gfx_clear_action, battle_gfx_mark_taken_squares,
    battle_gfx_set_actors,
};
use crate::btlgfx::art::figure_tile;
use crate::btlgfx::battle_messages::{
    battle_gfx_help_message11, battle_gfx_help_message12, battle_gfx_tech_help,
};
use crate::btlgfx::fighter_records::battle_gfx_hand_item_back;
use crate::btlgfx::walk_paths::{WalkPathsContext, battle_gfx_aim_attacker};
use crate::video::picture::SHOW_1;

struct CombatantHost<'a> {
    tables: &'a RuntimeTables,
    art: BattleArt,
    resources: &'a mut VideoResources,
}

impl FighterStatesHost for CombatantHost<'_> {
    fn nearest_enemy(
        &mut self,
        gfx: &mut BattleGfxState,
        fighters: &FightersState,
        member: usize,
    ) -> u8 {
        let data = ways_data_of(self.tables);
        let mut fallen = [false; FIGHTERS];
        for (n, slot) in fallen.iter_mut().enumerate() {
            *slot = fighters.fighters.get(n).is_some_and(|fighter| {
                fighter.states[crate::btlgfx::battle_state::ROW_FALLEN]
                    & crate::btlgfx::battle_state::STATE_FALLEN
                    != 0
            });
        }
        let mut context = QuestionContext {
            figures: &gfx.figures,
            pictures: &gfx.pictures,
            ways: &gfx.ways,
            boxes: &mut gfx.boxes,
            data: &data,
            fallen: &fallen,
            setup: gfx.setup_flags,
        };
        battle_gfx_nearest_enemy(&mut context, member)
    }
}

impl FighterAnimationHost for CombatantHost<'_> {
    fn build_picture(&mut self, gfx: &mut BattleGfxState, figure: usize, picture: u8) {
        battle_gfx_build_picture(
            self.resources,
            self.art,
            &mut gfx.pictures,
            figure,
            picture,
            self.tables.game_tables.as_ref(),
        );
    }
}


impl ScriptPartsHost for BattleRuntimeHost<'_> {
    fn run_command(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        code: u8,
        part: usize,
        command: &[u8],
    ) -> u8 {
        use crate::btlgfx::script_animations as animations;
        use crate::btlgfx::script_arcs as arcs;
        use crate::btlgfx::script_circles as script_circles;
        use crate::btlgfx::script_context::ScriptContext;
        use crate::btlgfx::script_curved_ways as curved;
        use crate::btlgfx::script_figure_looks as looks;
        use crate::btlgfx::script_headings as headings;
        use crate::btlgfx::script_leaps as leaps;
        use crate::btlgfx::script_marks as marks;
        use crate::btlgfx::script_numbers as numbers;
        use crate::btlgfx::script_palettes as palettes;
        use crate::btlgfx::script_places as places;
        use crate::btlgfx::script_sounds as sounds;
        use crate::btlgfx::script_straight_ways as straight;
        use crate::btlgfx::script_variables as variables;
        use crate::btlgfx::script_walks as walks;

        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);

        match code {
            0x02 => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_play(&mut context, part, command)
            }
            0x03 => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_play_once(&mut context, part, command)
            }
            0x04..=0x06 => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_show_first(&mut context, part, command)
            }
            0x07 => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_own_speed(&mut context, part, command)
            }
            0x08..=0x0f => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_speed(&mut context, part, command)
            }
            0x10 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                straight::battle_gfx_script_go_to(&mut context, part, command)
            }
            0x11 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                straight::battle_gfx_script_go_to_mark(&mut context, part, command)
            }
            0x12 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                straight::battle_gfx_script_go_to_point(&mut context, part, command)
            }
            0x13 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                curved::battle_gfx_script_curve_to(&mut context, part, command)
            }
            0x14 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                curved::battle_gfx_script_curve_to_mark(&mut context, part, command)
            }
            0x15 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                curved::battle_gfx_script_curve_to_point(&mut context, part, command)
            }
            0x16 => {
                let bounds = gfx.bounds;
                let setup = gfx.setup_flags;
                let mut context = crate::btlgfx::walk_paths::WalkPathsContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &gfx.figures,
                    ways: &mut gfx.ways,
                    boxes: &mut gfx.boxes,
                    paths: &mut gfx.walk_paths,
                    data: &data,
                    path_looks: &gt.path_looks,
                    path_turns: &gt.path_turns,
                    strikes_from_near: &gt.strikes_from_near,
                    bounds,
                    setup,
                };
                crate::btlgfx::walk_paths::battle_gfx_script_walk_round_to(
                    &mut context, part, command,
                )
            }
            0x17 => {
                let bounds = gfx.bounds;
                let setup = gfx.setup_flags;
                let mut context = crate::btlgfx::walk_paths::WalkPathsContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &gfx.figures,
                    ways: &mut gfx.ways,
                    boxes: &mut gfx.boxes,
                    paths: &mut gfx.walk_paths,
                    data: &data,
                    path_looks: &gt.path_looks,
                    path_turns: &gt.path_turns,
                    strikes_from_near: &gt.strikes_from_near,
                    bounds,
                    setup,
                };
                crate::btlgfx::walk_paths::battle_gfx_script_walk_round_to_mark(
                    &mut context, part, command,
                )
            }
            0x18 => {
                let bounds = gfx.bounds;
                let setup = gfx.setup_flags;
                let mut context = crate::btlgfx::walk_paths::WalkPathsContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &gfx.figures,
                    ways: &mut gfx.ways,
                    boxes: &mut gfx.boxes,
                    paths: &mut gfx.walk_paths,
                    data: &data,
                    path_looks: &gt.path_looks,
                    path_turns: &gt.path_turns,
                    strikes_from_near: &gt.strikes_from_near,
                    bounds,
                    setup,
                };
                crate::btlgfx::walk_paths::battle_gfx_script_walk_round_to_point(
                    &mut context, part, command,
                )
            }
            0x19 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_put_at(&mut context, part, command)
            }
            0x1a => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_put_at_mark(&mut context, part, command)
            }
            0x1b => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_put_at_point(&mut context, part, command)
            }
            0x1c => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_follow(&mut context, part, command)
            }
            0x1d => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_follow_nobody(&mut context, part, command)
            }
            0x26 => {
                let mut context = animations::AnimationContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    ways: &mut gfx.ways,
                    frame_sets: &gt.action_frame_sets,
                    speed_steps: &gt.speed_steps,
                };
                animations::battle_gfx_script_show_step(&mut context, part, command)
            }
            0x27 => {
                marks::battle_gfx_script_in_front(&gfx.script, &mut gfx.figures, part, command)
            }
            0x28 => {
                marks::battle_gfx_script_in_row(&gfx.script, &mut gfx.figures, part, command)
            }
            0x29 => marks::battle_gfx_script_hide(&gfx.script, &mut gfx.figures, part, command),
            0x2a => marks::battle_gfx_script_unhide(&gfx.script, &mut gfx.figures, part, command),
            0x2b => marks::battle_gfx_script_clear_shift(
                &gfx.script,
                &mut gfx.figures,
                part,
                command,
            ),
            0x2c => marks::battle_gfx_script_appear(
                &mut gfx.script,
                &mut gfx.figures,
                part,
                command,
            ),
            0x2d => marks::battle_gfx_script_stop_scenery_colours(
                &mut gfx.screen,
                part,
                command,
            ),
            0x2e => marks::battle_gfx_script_start_scenery_colours(
                &mut gfx.screen,
                part,
                command,
            ),
            0x30 => variables::battle_gfx_script_set_variable(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x31 => variables::battle_gfx_script_set_first(&mut gfx.script, part, command),
            0x32 => variables::battle_gfx_script_set_second(&mut gfx.script, part, command),
            0x33 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_mark_point(&mut context, part, command)
            }
            0x34 => variables::battle_gfx_script_count_up_variable(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x35 => variables::battle_gfx_script_count_up_first(&mut gfx.script, part, command),
            0x36 => variables::battle_gfx_script_count_up_second(&mut gfx.script, part, command),
            0x37 => variables::battle_gfx_script_count_down_variable(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x38 => variables::battle_gfx_script_count_down_first(&mut gfx.script, part, command),
            0x39 => variables::battle_gfx_script_count_down_second(&mut gfx.script, part, command),
            0x3a => variables::battle_gfx_script_add_to_variable(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x3b => variables::battle_gfx_script_add_to_first(&mut gfx.script, part, command),
            0x3c => variables::battle_gfx_script_add_variable_to_first(
                &mut gfx.script,
                &gfx.effect.running,
                part,
                command,
            ),
            0x3d | 0x3e | 0x3f | 0x40 | 0x45 | 0x46 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_effect_point(&mut context, part, command)
            }
            0x41 => variables::battle_gfx_script_copy_variable(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x42 => variables::battle_gfx_script_keep_first(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x43 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_mark_beside(&mut context, part, command)
            }
            0x44 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_mark_here(&mut context, part, command)
            }
            0x47 | 0x48 | 0x81 | 0x82 | 0x83 | 0x84 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                places::battle_gfx_script_tie_effect_point(&mut context, part, command)
            }
            0x49 => variables::battle_gfx_script_add_within(
                &mut gfx.script,
                &mut gfx.effect.running,
                part,
                command,
            ),
            0x4a | 0x4d => variables::battle_gfx_script_swap_second(&mut gfx.script, part, command),
            0x4e => variables::battle_gfx_script_swap_third(&mut gfx.script, part, command),
            0x4f => variables::battle_gfx_script_swap_fourth(&mut gfx.script, part, command),
            0x50..=0x55 => numbers::battle_gfx_script_numbers(
                &mut gfx.script,
                &mut gfx.pictures,
                &gfx.ways,
                part,
                command,
                &battle.shown_points,
            ),
            0x5d => marks::battle_gfx_script_come_back(
                &gfx.script,
                &mut gfx.figures,
                part,
                command,
            ),
            0x5e => marks::battle_gfx_script_go_away(&gfx.script, &mut gfx.figures, part, command),
            0x60 => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_colours(&mut context, part, command)
            }
            0x61..=0x64 => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_start_colour_loop(&mut context, part, command)
            }
            0x65..=0x68 => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_stop_colour_loop(&mut context, part, command)
            }
            0x69 => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_colour_fighters(&mut context, part, command)
            }
            0x6a => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_own_colours(&mut context, part, command)
            }
            0x6b => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_start_colour_round(&mut context, part, command)
            }
            0x6c => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_flicker(&mut context, part, command)
            }
            0x6d => {
                let mut context = palettes::PaletteContext {
                    script: &mut gfx.script,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                    shown_colours: &mut *self.shown_colours,
                    screen_colours: &*self.screen_colours,
                    action_colours: &gt.action_colours,
                    effect_small_colours: &gt.effect_small_colours,
                    effect_large_colours: &gt.effect_large_colours,
                    fighter_effect_colours: &gt.fighter_effect_colours,
                };
                palettes::battle_gfx_script_stop_colour_round(&mut context, part, command)
            }
            0x6e => marks::battle_gfx_script_show_all_sprites(&mut gfx.figures, part, command),
            0x6f => marks::battle_gfx_script_hide_all_sprites(&mut gfx.figures, part, command),
            0x70 => marks::battle_gfx_script_show_sprite(&mut gfx.figures, part, command),
            0x71 => marks::battle_gfx_script_hide_sprite(&mut gfx.figures, part, command),
            0x72 => {
                let bounds = gfx.bounds;
                let mut state = headings::ScriptHeadingState {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    bounds,
                    data: &data,
                };
                headings::battle_gfx_script_turn(&mut state, part, command)
            }
            0x73 => marks::battle_gfx_script_sprite_before(
                &gfx.script,
                &mut gfx.figures,
                part,
                command,
            ),
            0x74 => marks::battle_gfx_script_sprite_behind(
                &gfx.script,
                &mut gfx.figures,
                part,
                command,
            ),
            0x75 => {
                let bounds = gfx.bounds;
                let mut state = headings::ScriptHeadingState {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    bounds,
                    data: &data,
                };
                headings::battle_gfx_script_head_as(&mut state, part, command)
            }
            0x76 => {
                let bounds = gfx.bounds;
                let mut state = headings::ScriptHeadingState {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    bounds,
                    data: &data,
                };
                headings::battle_gfx_script_head_along(&mut state, part, command)
            }
            0x77 => {
                let bounds = gfx.bounds;
                let mut state = headings::ScriptHeadingState {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    bounds,
                    data: &data,
                };
                headings::battle_gfx_script_head_aside(&mut state, part, command)
            }
            0x78 | 0x79 | 0x7a | 0x7b | 0x7c | 0x7d | 0x80 => {
                let mut orders = crate::btlgfx::screen_shake_start::ScreenOrders {
                    screen_shake: gfx.screen_shake,
                    ordered_flash: gfx.ordered_flash,
                    ordered_fade: gfx.ordered_fade,
                    flash_ordered: gfx.flash_ordered,
                    fade_ordered: gfx.fade_ordered,
                };
                let order_tables = crate::btlgfx::screen_shake_start::ScreenOrderTables {
                    shake_frames: &gt.shake_frames,
                    shake_layers: &gt.shake_layers,
                    flash_kinds: &gt.flash_kinds,
                    flash_times: &gt.flash_times,
                    flash_steps: &gt.flash_steps,
                };
                let bounds = gfx.bounds;
                let result = {
                    let mut context = sounds::SoundContext {
                        script: &mut gfx.script,
                        ways: &gfx.ways,
                        pictures: &gfx.pictures,
                        figures: &gfx.figures,
                        bounds,
                        data: &data,
                        weapon_sounds: &gt.weapon_sounds,
                        orders: &mut orders,
                        order_tables: &order_tables,
                        sound: self,
                    };
                    match code {
                        0x78 | 0x79 => {
                            sounds::battle_gfx_script_sound(&mut context, part, command)
                        }
                        0x7a | 0x7b => {
                            sounds::battle_gfx_script_sound_at_point(&mut context, part, command)
                        }
                        0x7c => {
                            sounds::battle_gfx_script_weapon_sound(&mut context, part, command)
                        }
                        0x7d => sounds::battle_gfx_script_weapon_second_sound(
                            &mut context,
                            part,
                            command,
                        ),
                        _ => sounds::battle_gfx_script_shake_screen(&mut context, part, command),
                    }
                };
                gfx.screen_shake = orders.screen_shake;
                gfx.ordered_flash = orders.ordered_flash;
                gfx.ordered_fade = orders.ordered_fade;
                gfx.flash_ordered = orders.flash_ordered;
                gfx.fade_ordered = orders.fade_ordered;
                result
            }
            0x85 => {
                let bounds = gfx.bounds;
                let mut state = headings::ScriptHeadingState {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    bounds,
                    data: &data,
                };
                headings::battle_gfx_script_head(&mut state, part, command)
            }
            0x98 | 0x9c => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                arcs::battle_gfx_script_leap_point(&mut context, part, command)
            }
            0x99 | 0x9d => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_leap_memory(&mut context, part, command)
            }
            0x9a => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_dip_point(&mut context, part, command)
            }
            0x9b => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_dip_memory(&mut context, part, command)
            }
            0xa2 => {
                let setup = gfx.setup_flags;
                let mut context = walks::WalkContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    boxes: &mut gfx.boxes,
                    setup,
                    data: &data,
                };
                walks::battle_gfx_script_walk_on(&mut context, part, command)
            }
            0xa4 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_after_images(&mut context, part, command)
            }
            0xa5 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_after_images_end(&mut context, part, command)
            }
            0xa8 => {
                let setup = gfx.setup_flags;
                let mut context = walks::WalkContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    boxes: &mut gfx.boxes,
                    setup,
                    data: &data,
                };
                walks::battle_gfx_script_walk_steps(&mut context, part, command)
            }
            0xa9 => {
                let setup = gfx.setup_flags;
                let mut context = walks::WalkContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &gfx.pictures,
                    figures: &gfx.figures,
                    boxes: &mut gfx.boxes,
                    setup,
                    data: &data,
                };
                walks::battle_gfx_script_walk_steps_free(&mut context, part, command)
            }
            0xc0..=0xc3 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                match code {
                    0xc0 => script_circles::battle_gfx_script_circle_point(
                        &mut context, part, command,
                    ),
                    0xc1 => script_circles::battle_gfx_script_circle_memory(
                        &mut context, part, command,
                    ),
                    0xc2 => script_circles::battle_gfx_script_ellipse_point(
                        &mut context, part, command,
                    ),
                    _ => script_circles::battle_gfx_script_ellipse_memory(
                        &mut context, part, command,
                    ),
                }
            }
            0xc4 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_shift_down(&mut context, part, command)
            }
            0xc5 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_shift_back(&mut context, part, command)
            }
            0xd0 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_figure_mark_add(&mut context, part, command)
            }
            0xd1 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_figure_mark_clear(&mut context, part, command)
            }
            0xd2 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_high_leap(&mut context, part, command)
            }
            0xd3 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_dash_to_peak(&mut context, part, command)
            }
            0xd4 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_leap_wait(&mut context, part, command)
            }
            0xd5 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_dash_wait(&mut context, part, command)
            }
            0xd6 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_move_until_done(&mut context, part, command)
            }
            0xd7 => {
                let bounds = gfx.bounds;
                let mut context = ScriptContext {
                    script: &mut gfx.script,
                    ways: &mut gfx.ways,
                    figures: &mut gfx.figures,
                    pictures: &gfx.pictures,
                    bounds,
                    data: &data,
                    action_scripts: &gt.action_scripts,
                };
                leaps::battle_gfx_script_remember_way_point(&mut context, part, command)
            }
            0xd8 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_shake(&mut context, part, command)
            }
            0xd9 => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_set_priority(&mut context, part, command)
            }
            0xda => {
                let mut context = looks::FigureLooksContext {
                    script: &gfx.script,
                    ways: &mut gfx.ways,
                    pictures: &mut gfx.pictures,
                    figures: &mut gfx.figures,
                };
                looks::battle_gfx_script_reset_priority(&mut context, part, command)
            }
            _ => crate::btlgfx::script_parts::battle_gfx_script_end_action(
                &mut gfx.script,
                part,
                command,
            ),
        }
    }
}

impl ActionShowHost for BattleRuntimeHost<'_> {
    fn script_point(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        number: usize,
        mover: usize,
    ) -> crate::btlgfx::ways::Point {
        let data = ways_data_of(self.tables);
        let context = ScriptPointContext {
            script: &gfx.script,
            pictures: &gfx.pictures,
            figures: &gfx.figures,
            ways: &gfx.ways,
            bounds: gfx.bounds,
            data: &data,
        };
        battle_gfx_script_point(&context, number, mover)
    }

    fn build_picture(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        figure: usize,
        picture: u8,
    ) {
        battle_gfx_build_picture(
            self.resources,
            self.art,
            &mut gfx.pictures,
            figure,
            picture,
            self.tables.game_tables.as_ref(),
        );
    }

    fn clear_action(&mut self, gfx: &mut BattleGfxState, _battle: &mut BattleState) {
        let mut context = ActionActorsContext {
            script: &mut gfx.script,
            pictures: &mut gfx.pictures,
            figures: &mut gfx.figures,
            ways: &mut gfx.ways,
            effect: &mut gfx.effect,
            boxes: &mut gfx.boxes,
        };
        battle_gfx_clear_action(&mut context);
    }

    fn set_actors(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let action = battle.battle_action;
        let mut context = ActionActorsContext {
            script: &mut gfx.script,
            pictures: &mut gfx.pictures,
            figures: &mut gfx.figures,
            ways: &mut gfx.ways,
            effect: &mut gfx.effect,
            boxes: &mut gfx.boxes,
        };
        battle_gfx_set_actors(&mut context, &action);
    }

    fn start_action(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let action = battle.battle_action;
        let mut context = ActionStartContext {
            gfx,
            battle,
            game,
            action: &action,
            weapon_looks: &gt.weapon_looks,
            character_attack_scripts: &gt.character_attack_scripts,
            party_technique_looks: &gt.party_technique_looks,
            item_looks: &gt.item_looks,
            enemy_attack_looks: &gt.enemy_attack_looks,
            enemy_technique_looks: &gt.enemy_technique_looks,
            action_script_heads: &gt.action_script_heads,
            host: self,
        };
        battle_gfx_start_action(&mut context, flow)
    }

    fn menu_and_effect_step(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let setup = gfx.setup_flags;
        let mut sound = GlobalSound;
        let mut context = MenuTurnsContext {
            gfx,
            battle,
            game,
            window_frames: &tables.game_tables.window_frames,
            setup,
            sound: &mut sound,
            host: self,
        };
        battle_gfx_menu_and_effect_step(&mut context, flow)
    }

    fn step_action_steps(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        crate::btlgfx::effect_colours_and_parts::battle_gfx_step_parts(
            &mut gfx.figures.effect_sprites,
            &gfx.ways,
            &gt.action_frames,
        );
        crate::btlgfx::effect_colours_and_parts::battle_gfx_step_colour_loops(
            &mut gfx.script.colour_loops,
            &gfx.script.action_look,
            &gt.action_colours,
            &gt.effect_large_colours,
            &gt.effect_small_colours,
            self.shown_colours,
        );
        self.mark_taken_squares(gfx, battle);
        let setup = gfx.setup_flags;
        battle_gfx_find_all_boxes(&gfx.pictures, &gfx.figures, &gfx.ways, &mut gfx.boxes, setup);
    }

    fn step_action_parts(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut context = ScriptPartsContext {
            gfx,
            battle,
            action_scripts: &gt.action_scripts,
            script_common_pieces: &gt.script_common_pieces,
            host: self,
        };
        battle_gfx_run_script_parts(&mut context);
    }

    fn check_states(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let no_escape = gfx.menus.no_escape;
        let mut combat_host = CombatantHost {
            tables,
            art: self.art,
            resources: self.resources,
        };
        let screen_colours = &*self.screen_colours;
        let shown_colours = &mut *self.shown_colours;
        let mut context = FighterStatesContext {
            gfx,
            fighters: &battle.fighters,
            data: &data,
            state_looks: &gt.state_looks,
            state_figure_colours: &gt.state_figure_colours,
            state_mark_frames: &gt.state_mark_frames,
            screen_colours,
            shown_colours,
            no_escape,
            host: &mut combat_host,
        };
        battle_gfx_check_states(&mut context);
    }

    fn play_sound_end(&mut self) {
        sound_request(crate::sound::SOUND_EFFECT, 0xFF, 0, 0);
    }
}

impl ActionStartHost for BattleRuntimeHost<'_> {
    fn mark_taken_squares(&mut self, gfx: &mut BattleGfxState, _battle: &mut BattleState) {
        let setup = gfx.setup_flags;
        let mut context = ActionActorsContext {
            script: &mut gfx.script,
            pictures: &mut gfx.pictures,
            figures: &mut gfx.figures,
            ways: &mut gfx.ways,
            effect: &mut gfx.effect,
            boxes: &mut gfx.boxes,
        };
        battle_gfx_mark_taken_squares(&mut context, setup);
    }

    fn aim_attacker(&mut self, gfx: &mut BattleGfxState, _battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let setup = gfx.setup_flags;
        let bounds = gfx.bounds;
        let mut context = WalkPathsContext {
            script: &mut gfx.script,
            pictures: &mut gfx.pictures,
            figures: &gfx.figures,
            ways: &mut gfx.ways,
            boxes: &mut gfx.boxes,
            paths: &mut gfx.walk_paths,
            data: &data,
            path_looks: &gt.path_looks,
            path_turns: &gt.path_turns,
            strikes_from_near: &gt.strikes_from_near,
            bounds,
            setup,
        };
        battle_gfx_aim_attacker(&mut context);
    }

    fn load_four_sprite_sets(
        &mut self,
        _gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        pictures: u8,
    ) {
        let tiles = &self.tables.game_tables.effect_sprite_tiles;
        battle_gfx_load_four_sprite_sets(self.resources, self.art, tiles, pictures);
    }

    fn load_two_sprite_sets(
        &mut self,
        _gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        pictures_2: u8,
    ) {
        let tiles = &self.tables.game_tables.effect_sprite_tiles;
        battle_gfx_load_two_sprite_sets(self.resources, self.art, tiles, pictures_2);
    }

    fn start_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow {
        run_start_screen_effect(self, gfx, effect, flow)
    }

    fn menu_and_effect_step(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let setup = gfx.setup_flags;
        let mut sound = GlobalSound;
        let mut context = MenuTurnsContext {
            gfx,
            battle,
            game,
            window_frames: &tables.game_tables.window_frames,
            setup,
            sound: &mut sound,
            host: self,
        };
        battle_gfx_menu_and_effect_step(&mut context, flow)
    }
}

impl BattleRuntimeHost<'_> {
    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize) {
        let mut host = BattleMapWriteHost {
            effect_layer_map: self.art.effect_layer_map,
            resources: self.resources,
            field_video: self.field_video,
        };
        battle_gfx_show_window_text(&gfx.menus, &mut host, page);
    }

    fn show_window_frame(&mut self, gfx: &mut BattleGfxState) {
        let mut host = BattleMapWriteHost {
            effect_layer_map: self.art.effect_layer_map,
            resources: self.resources,
            field_video: self.field_video,
        };
        battle_gfx_show_window_frame(&gfx.menus, &mut host);
    }

    fn with_message_context<F>(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &BattleState,
        game: &Game,
        decimals: u8,
        call: F,
    )
    where
        F: FnOnce(&mut BattleMessageContext<'_>),
    {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = TextData::from_game(gt);
        let language = *self.language;
        let mut menu_host = DeferredMenuHost(&mut self.menu_steps);
        let mut sound = GlobalSound;
        let mut context = BattleMessageContext {
            menus: &mut gfx.menus,
            screen: &mut gfx.screen,
            figures: &gfx.figures,
            fighters: &battle.fighters,
            resources: self.resources,
            field_over_tiles: self.field_video.over_tiles,
            effect_layer_tiles: self.art.effect_layer_tiles,
            data: &data,
            game,
            language,
            message_times: &gt.message_times,
            message_sounds: &gt.message_sounds,
            battle_messages: &gt.battle_messages,
            enemy_speeches: &gt.enemy_speeches,
            technique_helps: &gt.technique_helps,
            message_numbers: [0; 2],
            message_item: decimals,
            sound: &mut sound,
            host: &mut menu_host,
        };
        call(&mut context);
    }

    fn show_tech_help(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        technique: u8,
    ) {
        self.with_message_context(gfx, battle, game, 0, |context| {
            battle_gfx_tech_help(context, technique);
        });
    }

    fn show_help_message(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        subject: u8,
        with_life: bool,
    ) {
        self.with_message_context(gfx, battle, game, 0, |context| {
            if with_life {
                battle_gfx_help_message11(context, subject);
            } else {
                battle_gfx_help_message12(context, subject);
            }
        });
    }
}

impl MenuTurnHost for BattleRuntimeHost<'_> {
    fn draw_menu(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState, game: &Game) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let weapons = [
            battle.party_weapons[0].item,
            battle.party_weapons[1].item,
            battle.party_weapons[2].item,
        ];
        let mut context = MenuDrawContext {
            gfx,
            battle: &*battle,
            game,
            command_words: &gt.command_words,
            command_window_frame: &gt.command_window_frame,
            window_frames: &gt.window_frames,
            technique_window_side: &gt.technique_window_side,
            technique_names: &gt.technique_names,
            technique_headings: &gt.technique_headings,
            weapon_items: &weapons,
            japanese: self.language.japanese,
            host: self,
        };
        battle_gfx_draw_menu(&mut context);
    }

    fn menu_buttons(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState, game: &Game) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let enemies_there =
            std::array::from_fn(|n| gfx.figures.present[FIRST_ENEMY + n]);
        let enemy_kinds =
            std::array::from_fn(|n| gfx.figures.enemy_motion[n].kind as u8);
        let mut sound = GlobalSound;
        let mut context = MenuInputContext {
            gfx,
            battle,
            game,
            data: &data,
            window_frames: &gt.window_frames,
            item_names: &gt.item_names,
            command_words: &gt.command_words,
            special_enemies: &gt.special_enemies,
            enemies_there: &enemies_there,
            enemy_kinds: &enemy_kinds,
            japanese: self.language.japanese,
            sound: &mut sound,
            host: self,
        };
        battle_gfx_menu_buttons(&mut context);
    }

    fn menu_hands(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState, game: &Game) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let mut context = MenuHandsContext {
            gfx,
            battle: &*battle,
            game,
            enemy_names_hidden: &gt.enemy_names_hidden,
            japanese: self.language.japanese,
            host: self,
        };
        battle_gfx_menu_hands(&mut context);
    }

    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        flow: &mut FlowChain,
    ) -> Flow {
        run_screen_work(self, gfx, flow)
    }

    fn animate(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let escape_held_frames = gfx.menus.escape_held_frames;
        let no_escape = gfx.menus.no_escape;
        let active_member = gfx.menus.battle_menu.active;
        let mut combat_host = CombatantHost {
            tables,
            art: self.art,
            resources: self.resources,
        };
        let screen_colours = &*self.screen_colours;
        let shown_colours = &mut *self.shown_colours;
        let mut context = FighterAnimationContext {
            gfx,
            battle,
            data: &data,
            state_looks: &gt.state_looks,
            state_figure_colours: &gt.state_figure_colours,
            state_mark_frames: &gt.state_mark_frames,
            screen_colours,
            shown_colours,
            figure_animations: &gt.figure_animations,
            figure_animation_poses: &gt.figure_animation_poses,
            figure_animation_times: &gt.figure_animation_times,
            enemy_moves: &gt.enemy_moves,
            escape_held_frames,
            no_escape,
            active_member,
            host: &mut combat_host,
        };
        battle_gfx_animate(&mut context);
    }

    fn enemies_wander(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let setup = gfx.setup_flags;
        let mut context = EnemyWanderContext {
            figures: &mut gfx.figures,
            pictures: &gfx.pictures,
            ways: &mut gfx.ways,
            boxes: &mut gfx.boxes,
            fighters: &mut battle.fighters,
            data: &data,
            enemy_moves: &gt.enemy_moves,
            setup,
        };
        battle_gfx_enemies_wander(&mut context);
    }

    fn find_all_boxes(&mut self, gfx: &mut BattleGfxState, _battle: &mut BattleState) {
        let setup = gfx.setup_flags;
        battle_gfx_find_all_boxes(&gfx.pictures, &gfx.figures, &gfx.ways, &mut gfx.boxes, setup);
    }

    fn tech_help(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        technique: u8,
    ) {
        self.show_tech_help(gfx, battle, game, technique);
    }
}

impl MenuDrawHost for BattleRuntimeHost<'_> {
    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize) {
        BattleRuntimeHost::show_window_text(self, gfx, page);
    }

    fn show_window_frame(&mut self, gfx: &mut BattleGfxState) {
        BattleRuntimeHost::show_window_frame(self, gfx);
    }

    fn tech_help(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &BattleState,
        game: &Game,
        technique: u8,
    ) {
        let mut battle = battle.clone();
        self.show_tech_help(gfx, &mut battle, game, technique);
    }
}

impl MenuHandsHost for BattleRuntimeHost<'_> {
    fn help_message_with_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &BattleState,
        game: &Game,
        subject: u8,
    ) {
        let mut battle = battle.clone();
        self.show_help_message(gfx, &mut battle, game, subject, true);
    }

    fn help_message_without_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &BattleState,
        game: &Game,
        subject: u8,
    ) {
        let mut battle = battle.clone();
        self.show_help_message(gfx, &mut battle, game, subject, false);
    }

    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize) {
        BattleRuntimeHost::show_window_text(self, gfx, page);
    }
}

impl MenuInputHost for BattleRuntimeHost<'_> {
    fn hand_item_back(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState) {
        battle_gfx_hand_item_back(&mut battle.fighters, &mut gfx.menus);
    }

    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize) {
        BattleRuntimeHost::show_window_text(self, gfx, page);
    }

    fn help_message_with_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        game: &Game,
        subject: u8,
    ) {
        self.show_help_message(gfx, battle, game, subject, true);
    }
}

impl PartyPosesHost for BattleRuntimeHost<'_> {
    fn nearest_enemy(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        member: usize,
    ) -> u8 {
        let tables = self.tables;
        let data = ways_data_of(tables);
        let mut fallen = [false; FIGHTERS];
        for (n, slot) in fallen.iter_mut().enumerate() {
            *slot = battle.fighters.fighters.get(n).is_some_and(|fighter| {
                fighter.states[crate::btlgfx::battle_state::ROW_FALLEN]
                    & crate::btlgfx::battle_state::STATE_FALLEN
                    != 0
            });
        }
        let mut context = QuestionContext {
            figures: &gfx.figures,
            pictures: &gfx.pictures,
            ways: &gfx.ways,
            boxes: &mut gfx.boxes,
            data: &data,
            fallen: &fallen,
            setup: gfx.setup_flags,
        };
        battle_gfx_nearest_enemy(&mut context, member)
    }

    fn build_picture(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        figure: usize,
        picture: u8,
    ) {
        battle_gfx_build_picture(
            self.resources,
            self.art,
            &mut gfx.pictures,
            figure,
            picture,
            self.tables.game_tables.as_ref(),
        );
    }

    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        flow: &mut FlowChain,
    ) -> Flow {
        run_screen_work(self, gfx, flow)
    }

    fn state_shows_not(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        member: usize,
    ) {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let no_escape = gfx.menus.no_escape;
        let mut combat_host = CombatantHost {
            tables,
            art: self.art,
            resources: self.resources,
        };
        let screen_colours = &*self.screen_colours;
        let shown_colours = &mut *self.shown_colours;
        let mut context = FighterStatesContext {
            gfx,
            fighters: &battle.fighters,
            data: &data,
            state_looks: &gt.state_looks,
            state_figure_colours: &gt.state_figure_colours,
            state_mark_frames: &gt.state_mark_frames,
            screen_colours,
            shown_colours,
            no_escape,
            host: &mut combat_host,
        };
        battle_gfx_state_shows_not(&mut context, member);
    }

    fn may_not_choose(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        member: u8,
    ) {
        let tables = self.tables;
        crate::btlgfx::menu_turns::battle_gfx_remove_member(
            gfx,
            battle,
            &tables.game_tables.window_frames,
            member,
        );
    }

    fn draw_menu(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState, game: &Game) {
        self.draw_menu_menu(gfx, battle, game);
    }
}

impl BattleRuntimeHost<'_> {
    fn draw_menu_menu(&mut self, gfx: &mut BattleGfxState, battle: &mut BattleState, game: &Game) {
        <Self as MenuTurnHost>::draw_menu(self, gfx, battle, game);
    }
}

impl BattleScreenEndHost for BattleRuntimeHost<'_> {
    fn restore_layers(&mut self, gfx: &mut BattleGfxState, flow: &mut FlowChain) -> Flow {
        run_restore_layers(self, gfx, flow)
    }

    fn load_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow {
        run_load_screen_effect(self, gfx, effect, flow)
    }

    fn start_effect_scripts(&mut self, gfx: &mut BattleGfxState) {
        run_start_effect_scripts(self, gfx);
    }

    fn screen_work(&mut self, gfx: &mut BattleGfxState, flow: &mut FlowChain) -> Flow {
        run_screen_work(self, gfx, flow)
    }

    fn sound_fade_left(&mut self) -> bool {
        crate::sound::sound_fade_left() != 0
    }

    fn field_music_back(&mut self, game: &Game, request: &BattleRequest) {
        crate::field::field_sound::field_music_back(game, request, &mut GlobalFieldMusic);
    }
}


impl EnemyDissolveHost for EffectHost<'_> {
    fn clear_dot(&mut self, gfx: &mut BattleGfxState, figure: usize, point: u8) {
        const TILES_PER_LARGE_SPRITE: [u32; 4] = [0, 1, 16, 17];
        let column = usize::from(point & 7);
        let row = usize::from(point >> 3 & 7);
        let picture = gfx.pictures[figure];
        for n in 0..usize::from(picture.sprite_count) {
            let first = u32::from(figure_tile(figure as u32, u32::from(picture.room), n as u32));
            for offset in TILES_PER_LARGE_SPRITE {
                if let Some(tile) = self.resources.tile_at(self.art.sprite_tiles, first + offset)
                    && let Some(dot) = tile.dots.get_mut(row).and_then(|line| line.get_mut(column))
                {
                    *dot = 0;
                }
            }
        }
    }

    fn tiles_changed(&mut self, gfx: &mut BattleGfxState, figure: usize) {
        let room = u32::from(gfx.pictures[figure].room);
        self.resources.tiles_changed(
            self.art.sprite_tiles,
            u32::from(figure_tile(figure as u32, room, 0)),
            crate::btlgfx::art::FIGURE_ROOM,
        );
    }

    fn hide_layer3(&mut self, look_main: u8) {
        self.field_state.field_screen.main = look_main & !SHOW_1;
    }

    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        flow: &mut FlowChain,
    ) -> Flow {
        self.screen_work_context(gfx, screen_colours, shown_colours, flow)
    }

    fn play_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        _battle: &mut BattleState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow {
        self.play_screen_effect_context(gfx, screen_colours, shown_colours, effect, flow)
    }

    fn play_sound(&mut self, sound: u8, place: u8) {
        sound_request(crate::sound::SOUND_EFFECT, sound, place, 0);
    }
}

impl FallenHost for EffectHost<'_> {
    fn dissolve_battler(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        figure: usize,
        flow: &mut FlowChain,
    ) -> Flow {
        let tables = self.tables;
        let gt = &tables.game_tables;
        let look_main = gfx.look.battle_look.main;
        let mut context = EnemyDissolveContext {
            gfx,
            battle,
            request,
            screen_colours,
            shown_colours,
            dissolve_steps: &gt.dissolve_steps,
            dissolve_fade: &gt.dissolve_fade,
            look_main,
            host: self,
        };
        battle_gfx_dissolve_battler(&mut context, flow, figure)
    }
}

struct ServicesHost<'a, 'b> {
    gfx: &'a mut BattleGfxState,
    runtime: &'a mut BattleRuntimeHost<'b>,
    battle: &'a mut BattleState,
    game: &'a Game,
    request: &'a BattleRequest,
}

impl BattleServicesHost for ServicesHost<'_, '_> {
    fn start_records(&mut self) {
        let BattleRuntimeHost {
            tables,
            art,
            picture: _,
            resources,
            screen_colours,
            shown_colours,
            field_video,
            language,
            ..
        } = &mut *self.runtime;
        let tables = *tables;
        let gt = &tables.game_tables;
        let mut map_host = BattleMapWriteHost {
            effect_layer_map: art.effect_layer_map,
            resources,
            field_video,
        };
        let mut context = StartRecordsContext {
            game: self.game,
            request: self.request,
            fighters: &self.battle.fighters,
            menus: &mut self.gfx.menus,
            figures: &mut self.gfx.figures,
            pictures: &mut self.gfx.pictures,
            ways: &mut self.gfx.ways,
            boxes: &mut self.gfx.boxes,
            screen: &mut self.gfx.screen,
            colours_before: &mut self.gfx.colours_before,
            screen_colours,
            shown_colours,
            battle_text_colours: &gt.battle_text_colours,
            window_frames: &gt.window_frames,
            message_frame: &gt.message_frame,
            character_looks: &gt.character_looks,
            enemy_looks: &gt.enemy_looks,
            enemy_bodies: &gt.enemy_bodies,
            weapon_colours: &gt.weapon_colours,
            enemy_names: &gt.enemy_names,
            walk_pauses: &gt.walk_pauses,
            special_enemies: &gt.special_enemies,
            map_host: &mut map_host,
            japanese: language.japanese,
        };
        battle_gfx_start_records(&mut context);
    }

    fn draw_panel(&mut self) {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let mut context = PartyPanelContext {
            menus: &mut self.gfx.menus,
            figures: &self.gfx.figures,
            fighters: &self.battle.fighters,
            command_words: &gt.command_words,
            command_window_frame: &gt.command_window_frame,
            window_frames: &gt.window_frames,
            japanese: self.runtime.language.japanese,
        };
        battle_gfx_draw_panel(&mut context);
    }

    fn show_panel_text(&mut self) {
        let gfx = &mut *self.gfx;
        BattleRuntimeHost::show_window_text(self.runtime, gfx, crate::btlgfx::menus::PAGE_PANEL);
    }

    fn find_all_boxes(&mut self) {
        let setup = self.request.setup;
        battle_gfx_find_all_boxes(
            &self.gfx.pictures,
            &self.gfx.figures,
            &self.gfx.ways,
            &mut self.gfx.boxes,
            setup,
        );
    }

    fn start_sprites(&mut self) {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let vram = StartVramTables {
            battle_font: &gt.battle_font,
            battle_common_tiles: &gt.battle_common_tiles,
            window_frames: &gt.window_frames,
            message_frame: &gt.message_frame,
        };
        let art = self.runtime.art;
        let mut context = StartSpritesContext {
            resources: self.runtime.resources,
            art,
            field_over_tiles: self.runtime.field_video.over_tiles,
            tables: &vram,
            picture: self.runtime.picture,
            menus: &mut self.gfx.menus,
            figures: &self.gfx.figures,
            fighters: &mut self.battle.fighters,
            panel_colours: &gt.panel_colours,
            number_colours: &gt.number_colours,
            mark_colours: &gt.mark_colours,
        };
        battle_gfx_start_sprites(&mut context);
    }

    fn draw_all_fighters(&mut self) {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let mut context = PartyPosesContext {
            gfx: self.gfx,
            battle: self.battle,
            game: self.game,
            data: &data,
            request: self.request,
            figure_animations: &gt.figure_animations,
            figure_animation_poses: &gt.figure_animation_poses,
            figure_animation_times: &gt.figure_animation_times,
            host: self.runtime,
        };
        battle_gfx_draw_all_fighters(&mut context);
    }

    fn screen_live(&mut self) {
        battle_gfx_screen_live(&mut self.gfx.screen);
    }

    fn open_windows(&mut self) {
        let mut sound = GlobalSound;
        battle_gfx_open_windows(&mut self.gfx.screen, &mut sound);
    }

    fn windows_stand_still(&mut self) -> bool {
        battle_gfx_windows_stand_still(&self.gfx.screen)
    }

    fn party_ready_pose(&mut self) -> Flow {
        let mut flow = std::mem::take(&mut self.gfx.flows.party_pose);
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let result = {
            let mut context = PartyPosesContext {
                gfx: self.gfx,
                battle: self.battle,
                game: self.game,
                data: &data,
                request: self.request,
                figure_animations: &gt.figure_animations,
                figure_animation_poses: &gt.figure_animation_poses,
                figure_animation_times: &gt.figure_animation_times,
                host: self.runtime,
            };
            battle_gfx_party_ready_pose(&mut context, &mut flow)
        };
        self.gfx.flows.party_pose = flow;
        result
    }

    fn clear_fallen(&mut self) -> Flow {
        let gfx = &mut *self.gfx;
        run_clear_fallen(self.runtime, gfx, self.battle, self.request)
    }
}

fn run_clear_fallen(
    host: &mut BattleRuntimeHost<'_>,
    gfx: &mut BattleGfxState,
    battle: &mut BattleState,
    request: &BattleRequest,
) -> Flow {
    let BattleRuntimeHost {
        tables,
        art,
        picture,
        resources,
        screen_colours,
        shown_colours,
        field_state,
        field_map,
        field_video,
        view,
        menu_steps,
        ..
    } = host;
    let mut more_colours = picture.more_colours;
    let mut effect_host = EffectHost {
        tables,
        art: *art,
        resources,
        field_state,
        field_map,
        field_video,
        view,
        menu_steps,
    };
    let mut flow = std::mem::take(&mut gfx.flows.clear_fallen);
    let result = {
        let mut context = crate::btlgfx::fighter_records::FighterRecordsContext {
            gfx,
            battle,
            request,
            screen_colours,
            shown_colours,
            more_colours: &mut more_colours,
            host: &mut effect_host,
        };
        battle_gfx_remove_fallen(&mut context, &mut flow)
    };
    gfx.flows.clear_fallen = flow;
    picture.more_colours = more_colours;
    result
}

impl BattleHost for BattleRulesHost<'_, '_> {
    fn battle_gfx_ask_places(&mut self, state: &mut BattleState) {
        let tables = self.runtime.tables;
        let data = ways_data_of(tables);
        let mut fallen = [false; FIGHTERS];
        for (n, slot) in fallen.iter_mut().enumerate() {
            *slot = state.fighters.fighters.get(n).is_some_and(|fighter| {
                fighter.states[crate::btlgfx::battle_state::ROW_FALLEN]
                    & crate::btlgfx::battle_state::STATE_FALLEN
                    != 0
            });
        }
        let setup = self.gfx.setup_flags;
        let mut context = QuestionContext {
            figures: &self.gfx.figures,
            pictures: &self.gfx.pictures,
            ways: &self.gfx.ways,
            boxes: &mut self.gfx.boxes,
            data: &data,
            fallen: &fallen,
            setup,
        };
        ask_places_display(&mut context, &mut state.place_asked);
    }

    fn battle_gfx_find_group(&mut self, state: &mut BattleState) {
        let tables = self.runtime.tables;
        let data = ways_data_of(tables);
        let mut sound = GlobalSound;
        let mut context = TargetGroupsContext {
            figures: &self.gfx.figures,
            ways: &self.gfx.ways,
            data: &data,
            menus: &mut self.gfx.menus,
            fighters: &mut state.fighters,
            search_area: &mut state.search_area,
            window_frames: &tables.game_tables.window_frames,
            sound: &mut sound,
        };
        find_group_display(&mut context);
    }

    fn battle_gfx_act(&mut self, state: &mut BattleState, game: &Game) -> Flow {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let mut flow = std::mem::take(&mut self.gfx.flows.act);
        let result = {
            let mut context = ActionShowContext {
                gfx: self.gfx,
                battle: state,
                game,
                figure_animations: &gt.figure_animations,
                figure_animation_poses: &gt.figure_animation_poses,
                figure_animation_times: &gt.figure_animation_times,
                fallen_pictures: &gt.fallen_pictures,
                host: self.runtime,
            };
            battle_gfx_act(&mut context, &mut flow)
        };
        self.gfx.flows.act = flow;
        result
    }

    fn battle_gfx_clear_fallen(
        &mut self,
        state: &mut BattleState,
        request: &BattleRequest,
    ) -> Flow {
        run_clear_fallen(self.runtime, self.gfx, state, request)
    }

    fn battle_enter_points(&mut self, state: &mut BattleState) {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let draw = crate::battle::rules_tables::BattleDraw {
            setup: self.gfx.setup_flags,
            numbers: &gt.battle_random_numbers,
        };
        state.battle_enter_points(&gt.enemy_loot, draw);
    }

    fn battle_gfx_may_not_choose(&mut self, state: &mut BattleState, member: u8) {
        let tables = self.runtime.tables;
        crate::btlgfx::menu_turns::battle_gfx_remove_member(
            self.gfx,
            state,
            &tables.game_tables.window_frames,
            member,
        );
    }

    fn battle_gfx_message(
        &mut self,
        state: &mut BattleState,
        game: &Game,
        number: u8,
    ) -> Flow {
        let tables = self.runtime.tables;
        let mut flow = std::mem::take(&mut self.gfx.flows.message);
        let result = {
            let BattleRuntimeHost {
                resources,
                art,
                screen_colours: _,
                shown_colours: _,
                field_video,
                language,
                menu_steps,
                ..
            } = self.runtime;
            let gt = &tables.game_tables;
            let data = TextData::from_game(gt);
            let mut menu_host = DeferredMenuHost(menu_steps);
            let mut sound = GlobalSound;
            let mut context = BattleMessageContext {
                menus: &mut self.gfx.menus,
                screen: &mut self.gfx.screen,
                figures: &self.gfx.figures,
                fighters: &state.fighters,
                resources,
                field_over_tiles: field_video.over_tiles,
                effect_layer_tiles: art.effect_layer_tiles,
                data: &data,
                game,
                language: **language,
                message_times: &gt.message_times,
                message_sounds: &gt.message_sounds,
                battle_messages: &gt.battle_messages,
                enemy_speeches: &gt.enemy_speeches,
                technique_helps: &gt.technique_helps,
                message_numbers: state.message_values.numbers,
                message_item: state.message_values.item,
                sound: &mut sound,
                host: &mut menu_host,
            };
            battle_gfx_message(&mut context, &mut flow, number)
        };
        self.gfx.flows.message = flow;
        result
    }

    fn battle_gfx_enemy_speech(
        &mut self,
        state: &mut BattleState,
        game: &Game,
        line: u8,
    ) -> Flow {
        let tables = self.runtime.tables;
        let mut flow = std::mem::take(&mut self.gfx.flows.enemy_speech);
        let result = {
            let BattleRuntimeHost {
                resources,
                art,
                screen_colours: _,
                shown_colours: _,
                field_video,
                language,
                menu_steps,
                ..
            } = self.runtime;
            let gt = &tables.game_tables;
            let data = TextData::from_game(gt);
            let mut menu_host = DeferredMenuHost(menu_steps);
            let mut sound = GlobalSound;
            let mut context = BattleMessageContext {
                menus: &mut self.gfx.menus,
                screen: &mut self.gfx.screen,
                figures: &self.gfx.figures,
                fighters: &state.fighters,
                resources,
                field_over_tiles: field_video.over_tiles,
                effect_layer_tiles: art.effect_layer_tiles,
                data: &data,
                game,
                language: **language,
                message_times: &gt.message_times,
                message_sounds: &gt.message_sounds,
                battle_messages: &gt.battle_messages,
                enemy_speeches: &gt.enemy_speeches,
                technique_helps: &gt.technique_helps,
                message_numbers: state.message_values.numbers,
                message_item: state.message_values.item,
                sound: &mut sound,
                host: &mut menu_host,
            };
            battle_gfx_enemy_speech(&mut context, &mut flow, line)
        };
        self.gfx.flows.enemy_speech = flow;
        result
    }

    fn battle_gfx_start(
        &mut self,
        state: &mut BattleState,
        game: &Game,
        request: &BattleRequest,
    ) -> Flow {
        let mut services = ServicesHost {
            gfx: self.gfx,
            runtime: self.runtime,
            battle: state,
            game,
            request,
        };
        let mut flow = std::mem::take(&mut services.gfx.flows.gfx_start);
        let result = battle_gfx_start(&mut services, &mut flow);
        services.gfx.flows.gfx_start = flow;
        result
    }

    fn battle_gfx_frame(&mut self, state: &mut BattleState, game: &mut Game) -> Flow {
        let tables = self.runtime.tables;
        let setup = self.gfx.setup_flags;
        let mut sound = GlobalSound;
        let mut flow = std::mem::take(&mut self.gfx.flows.frame);
        let result = {
            let mut context = MenuTurnsContext {
                gfx: self.gfx,
                battle: state,
                game,
                window_frames: &tables.game_tables.window_frames,
                setup,
                sound: &mut sound,
                host: self.runtime,
            };
            battle_gfx_frame(&mut context, &mut flow)
        };
        self.gfx.flows.frame = flow;
        result
    }

    fn battle_gfx_won(
        &mut self,
        state: &mut BattleState,
        request: &BattleRequest,
        game: &Game,
    ) -> Flow {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let mut flow = std::mem::take(&mut self.gfx.flows.won);
        let result = {
            let mut context = PartyPosesContext {
                gfx: self.gfx,
                battle: state,
                game,
                data: &data,
                request,
                figure_animations: &gt.figure_animations,
                figure_animation_poses: &gt.figure_animation_poses,
                figure_animation_times: &gt.figure_animation_times,
                host: self.runtime,
            };
            battle_gfx_won(&mut context, &mut flow)
        };
        self.gfx.flows.won = flow;
        result
    }

    fn battle_gfx_lost(
        &mut self,
        state: &mut BattleState,
        request: &BattleRequest,
        game: &Game,
    ) -> Flow {
        let tables = self.runtime.tables;
        let gt = &tables.game_tables;
        let data = ways_data_of(tables);
        let mut flow = std::mem::take(&mut self.gfx.flows.lost);
        let result = {
            let mut context = PartyPosesContext {
                gfx: self.gfx,
                battle: state,
                game,
                data: &data,
                request,
                figure_animations: &gt.figure_animations,
                figure_animation_poses: &gt.figure_animation_poses,
                figure_animation_times: &gt.figure_animation_times,
                host: self.runtime,
            };
            battle_gfx_lost(&mut context, &mut flow)
        };
        self.gfx.flows.lost = flow;
        result
    }

    fn battle_gfx_leave(
        &mut self,
        _state: &mut BattleState,
        game: &mut Game,
        request: &mut BattleRequest,
    ) {
        let runtime = &mut *self.runtime;
        battle_gfx_leave(
            self.gfx,
            game,
            request,
            runtime.screen_colours,
            runtime.shown_colours,
        );
    }

    fn battle_gfx_may_choose(&mut self, state: &mut BattleState, member: u8) {
        let mut sound = GlobalSound;
        crate::btlgfx::menu_turns::battle_gfx_queue_member(
            self.gfx,
            state,
            &mut sound,
            member,
        );
    }
}


impl crate::runtime::GameRuntime {
    /// `BattleGfxFrameWork`: one frame of the battle's picture.
    pub fn battle_frame_work(&mut self) {
        use crate::state::{AppState, GameState, RunState};
        let crate::runtime::GameRuntime {
            tables,
            state,
            field_state,
            field_map,
            field_place,
            field_place_index,
            field_video,
            tile_animation,
            battle,
            battle_gfx,
            ..
        } = self;
        let AppState { game, run, .. } = state;
        let GameState {
            game: game_data,
            battle_request,
            screen_colours,
            shown_colours,
            play_time_stopped,
            language,
            picture,
            resources,
            random,
            ..
        } = game;
        let RunState {
            pads,
            system,
            view,
            ..
        } = run;
        let art = battle_gfx.art;
        let buttons = pads.buttons;
        let mut host = BattleRuntimeHost {
            tables: &*tables,
            art,
            picture,
            resources,
            screen_colours,
            shown_colours,
            field_state,
            field_map,
            field_video,
            field_place: *field_place,
            field_place_index: *field_place_index,
            view,
            play_time_stopped,
            buttons,
            system,
            language: &*language,
            random,
            tile_animation,
            menu_steps: 0,
        };
        battle_gfx_frame_work(
            battle_gfx,
            battle,
            game_data,
            battle_request,
            &mut host,
        );
    }
}
