//! `native/ct/src/field`: the field, its map, objects, scripts and colours.
//!
//! This first wave ports the field's colour layer: the moving colour slots,
//! the colour fades and the objects' own palettes.

pub mod battle_handover;
pub mod battle_return;
pub mod colour_fades;
pub mod colour_parts;
pub mod choice_pointer;
pub mod credits_lines;
pub mod dialogue_shades;
pub mod dialogue_window;
pub mod event_belongings;
pub mod event_branches;
pub mod event_characters;
pub mod event_commands;
pub mod event_compare;
pub mod event_conditions;
pub mod event_dialogue;
pub mod event_dispatch;
pub mod event_functions;
pub mod event_layers;
pub mod event_map_change;
pub mod event_memory;
pub mod event_movies;
pub mod event_object_animation;
pub mod event_object_facing;
pub mod event_object_jumps;
pub mod event_object_place;
pub mod event_object_switches;
pub mod event_object_walk;
pub mod event_palettes;
pub mod event_party;
pub mod event_party_formation;
pub mod event_player_control;
pub mod event_run;
pub mod event_screen_colour;
pub mod event_sound;
pub mod event_special_scenes;
pub mod event_start;
pub mod event_values;
pub mod event_variables;
pub mod event_waits;
pub mod field_interrupts;
pub mod field_sound;
pub mod field_video;
pub mod field_view;
pub mod layer_drift;
pub mod map_block_copy;
pub mod main_loop;
pub mod map_layer_setup;
pub mod map_layers_load;
pub mod map_rooms;
pub mod map_scroll_frame;
pub mod map_scroll_limits;
pub mod map_scroll_pixels;
pub mod map_sides;
pub mod map_tile_changes;
pub mod map_tiles_draw;
pub mod menu_trip;
pub mod object_ahead;
pub mod object_heading;
pub mod object_move;
pub mod object_poses;
pub mod object_poses_run;
pub mod object_rows;
pub mod object_shown;
pub mod palette_animation;
pub mod place_requests;
pub mod place_setup;
pub mod party_follow;
pub mod party_pictures;
pub mod screen_fades;
pub mod screen_lines;
pub mod screen_shapes;
pub mod sprite_list;
pub mod sprite_palettes;
pub mod talk_and_chests;
pub mod touch;
pub mod tile_animation;
pub mod tile_graphics_load;
pub mod tunnel_picture;
pub mod tunnel_scene;
pub mod walk_ground;
pub mod window_tile_map;
pub mod walk_pad;
pub mod walk_walls;

use crate::data::tables::field::{
    FieldFiguresTables, FieldMovingTables, FieldScreenTables, FigureLook, GroundLevel, MapGround,
    PlaceColourMove, PlaceRecord, ScrollLimits, PLACE_COLOUR_MOVES, PLACE_PALETTES,
    PLACE_PALETTE_COLOURS,
};
use crate::field::event_movies::FieldLeaves;
use crate::input::pads::Buttons;
use crate::system::game::{Arrival, BATTLE_ENEMIES};
use crate::video::lines::ColourRegion;
use crate::world::text::TextWriter;

pub const FIELD_OBJECTS: usize = 64;
pub const NO_OBJECT: u8 = 0xFF;
pub const NO_POSE: u8 = 0xFF;
pub const NO_PALETTE_NUMBER: u8 = 0xFF;
pub const NO_COLOUR_EFFECT: i8 = -1;
pub const NO_PLACE_YET: u16 = 0xFF00;
pub const EVENT_LEVELS: usize = 8;
pub const MOVING_COLOURS: usize = 12;
pub const EVENT_COLOUR_MOVES: usize = 8;
pub const SPRITE_COLOURS: usize = 128;
pub const ABILITIES: usize = 7;
pub const FIELD_LAYERS: usize = 3;
pub const LAYER_1: usize = 0;
pub const LAYER_2: usize = 1;
pub const LAYER_3: usize = 2;
pub const SPRITES: usize = 128;
pub const LOOK_SPRITES_MOST: usize = 24;
pub const OBJECT_ROW_FIRST: i32 = -512;
pub const OBJECT_ROW_END: i32 = 1024;
pub const TRAIL_STEPS: usize = 128;
pub const SCRIPT_BYTES: usize = 0x177F + 6;
pub const EVENT_VARIABLES: usize = 256;
pub const EVENT_FUNCTIONS: usize = 16;
pub const EVENT_COMMANDS_A_TURN: u8 = 5;
pub const OWN_SCRIPT_GATHER: u16 = 0x16FF;
pub const OWN_SCRIPT_WALK: u16 = 0x171F;
pub const OWN_SCRIPT_WALK_APART: u16 = 0x20;
pub const OWN_SCRIPT_PUSH: u16 = 0x177F;
pub const OWN_SCRIPT_PUSH_TILE: u16 = OWN_SCRIPT_PUSH + 1;
pub const MAP_SIDE: usize = 64;
pub const TILE_DOTS: i32 = 16;
pub const TILE_PLACES: i32 = 0x100;
pub const STEP_DOT: i32 = 0x10;
pub const NO_EXIT: u8 = 0x80;
pub const NO_CHEST: u8 = 0x80;
pub const FIELD_MAP_CELLS: usize = 128;
pub const FIELD_WINDOW_ROWS: usize = 128;
pub const FIELD_WINDOW_ROWS_COUNT: usize = 64;
pub const FIELD_MAP_ROWS: usize = FIELD_WINDOW_ROWS + FIELD_WINDOW_ROWS_COUNT;
pub const FIELD_DIALOGUE_ROWS: usize = FIELD_WINDOW_ROWS;
pub const FIELD_BATTLE_ROWS: usize = FIELD_WINDOW_ROWS + 32;
pub const VIEW_COLUMNS: u8 = 32;
pub const VIEW_ROWS: u8 = 28;
pub const DOORS_REMEMBERED: usize = 16;
pub const COPY_LAYER_1: u8 = 0x01;
pub const COPY_LAYER_2: u8 = 0x02;
pub const COPY_LAYER_3: u8 = 0x04;
pub const COPY_SHAPES: u8 = 0x08;
pub const COPY_PROPERTIES: u8 = 0x10;
pub const COPY_HEIGHTS: u8 = 0x20;
pub const COPY_LAYER_1_SET: u8 = 0x40;
pub const COPY_LAYER_2_SET: u8 = 0x80;
pub const DIALOGUE_OPEN_LINES: i32 = 0x28;
pub const DIALOGUE_LINES: usize = 4;
pub const NO_DIALOGUE_LIST: u8 = 0xFF;
pub const FOR_THE_BUTTON: u16 = 0xFFFF;
pub const NO_HAND: u8 = 0x80;
pub const DIALOGUE_BY_GAME: u8 = 0;
pub const DIALOGUE_TOP: u8 = 1;
pub const DIALOGUE_BOTTOM: u8 = 2;
pub const DIALOGUE_NONE: u8 = 0;
pub const DIALOGUE_OPENS: u8 = 1;
pub const DIALOGUE_UNROLLS: u8 = 5;
pub const DIALOGUE_WRITES: u8 = 6;
pub const DIALOGUE_WAITS: u8 = 7;
pub const DIALOGUE_NEXT_PAGE: u8 = 8;
pub const DIALOGUE_ROLLS_UP: u8 = 13;
pub const CHOICE_NONE: u8 = 0;
pub const CHOICE_WANTED: u8 = 1;
pub const CHOICE_OPEN: u8 = 2;
pub const CHOICE_MADE: u8 = 3;
pub const ANIMATION_STAND: u8 = 0;
pub const ANIMATION_WALK: u8 = 1;
pub const ANIMATION_RUN: u8 = 6;
pub const ANIMATION_RUN_HELD: u8 = 0x17;
pub const ANIMATION_CHOOSES: u8 = 0x19;
pub const ANIMATION_CLIMB: u8 = 0x1B;
pub const ANIMATION_IDLE: u8 = 0x21;
pub const GLINT: u8 = 112;
pub const FIELD_FIGURE_TILES: u16 = 0x200;
pub const FIGURE_ROOMS: u16 = 2;
pub const FIELD_FIGURE_ROOM: u16 = 6 * 16;
pub const FIELD_FIGURE_PALETTES: u8 = 8;
pub const LOOK_SMALL: u8 = 0;
pub const LOOK_HUGE: u8 = 3;
pub const ANIMATION_RESTARTS: u8 = 0xFF;
pub const ANIMATION_POSE_END: u8 = 0xFF;
pub const PARTY_STAYS: u8 = 0;
pub const PARTY_TWO_GO: u8 = 1;
pub const PARTY_ONE_GOES: u8 = 2;
pub const PARTY_IS_THERE: u8 = 3;
pub const PARTY_ALL_STARTED: u8 = 4;

pub const OBJECT_LEADER: u8 = 0;
pub const OBJECT_SECOND: u8 = 1;
pub const OBJECT_THIRD: u8 = 2;
pub const OBJECT_APART: u8 = 3;
pub const OBJECT_PERSON: u8 = 4;
pub const OBJECT_ENEMY: u8 = 5;
pub const OBJECT_ENEMY_STAYS: u8 = 6;
pub const OBJECT_BARE: u8 = 7;
pub const OBJECT_FREE: u8 = 8;

pub const FACE_UP: u8 = 0;
pub const FACE_DOWN: u8 = 1;
pub const FACE_LEFT: u8 = 2;
pub const FACE_RIGHT: u8 = 3;
pub const FACINGS: usize = 4;

pub const ANIMATE_BY_MOVEMENT: u8 = 0;
pub const ANIMATE_LOOP: u8 = 1;
pub const ANIMATE_COUNTED: u8 = 2;
pub const ANIMATE_STILL: u8 = 3;

/// `TunnelKind`: the four flights through the tunnel of light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TunnelKind {
    Long = 0,
    Middle = 1,
    Short = 2,
    Flickering = 3,
}

pub const DEPTH_ORDINARY: u8 = 0;
pub const DEPTH_BEHIND: u8 = 1;
pub const DEPTH_BEFORE: u8 = 2;

/// `FieldObject` (`field_objects.h`): everybody and everything in a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldObject {
    pub object_type: u8,
    pub out_of_play: bool,
    pub kind: u8,
    pub look: FigureLook,
    pub colours: u16,
    pub x: u16,
    pub y: u16,
    pub step_x: i16,
    pub step_y: i16,
    pub speed: u8,
    pub steps_left: u8,
    pub jumps: bool,
    pub fall: u8,
    pub walk_state: u8,
    pub keeps_off_closed: bool,
    pub stops_for_objects: bool,
    pub arrives_mid_tile: bool,
    pub arrives_exactly: bool,
    pub solid: bool,
    pub can_be_pushed: bool,
    pub drawing_state: i8,
    pub facing: u8,
    pub animation: u8,
    pub animation_kind: u8,
    pub counted_animation: u8,
    pub animation_turns: u8,
    pub animation_step: u8,
    pub pose_ticks: u8,
    pub fixed_pose: u8,
    pub pose: u8,
    pub pose_new: bool,
    pub upper_priority: u8,
    pub lower_priority: u8,
    pub depth_by_ground: bool,
    pub depth_list: u8,
    pub palette_number: u8,
    pub colour_effect: i8,
    pub on_screen: bool,
    pub in_picture: bool,
    pub screen_x: i16,
    pub screen_y: i16,
    pub seen_y: i16,
    pub row: i16,
    pub before: u8,
    pub after: u8,
    pub has_sprites: bool,
    pub pose_waits: bool,
    pub battle_place: u8,
    pub script_at: u16,
    pub saved_at: [u16; EVENT_LEVELS],
    pub level: u8,
    pub script_delay: u8,
    pub script_countdown: u8,
    pub script_off: bool,
    pub in_queue: bool,
    pub functions_off: bool,
    pub command_under_way: bool,
    pub awaits_call: bool,
    pub text_shown: bool,
    pub wait_turns: u8,
    pub result: u16,
}

/// `MapLayer`: one of a place's three map layers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapLayer {
    pub columns: u8,
    pub rows: u8,
    pub column_mask: u8,
    pub row_mask: u8,
    pub there: bool,
    pub on_its_own: bool,
    pub half_speed: bool,
    pub goes_round: bool,
    pub loop_columns: u8,
    pub loop_rows: u8,
    pub x: i32,
    pub y: i32,
    pub rest_x: i8,
    pub rest_y: i8,
    pub drift_x: i8,
    pub drift_y: i8,
    pub event_x: i8,
    pub event_y: i8,
    pub half_step_x: u8,
    pub half_step_y: u8,
}

impl MapLayer {
    #[must_use]
    pub const fn x_dots(&self) -> i32 {
        if self.half_speed { self.x >> 1 } else { self.x }
    }

    #[must_use]
    pub const fn y_dots(&self) -> i32 {
        if self.half_speed { self.y >> 1 } else { self.y }
    }
}

/// `FieldMap`: a place's map and how its view scrolls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldMap {
    pub layers: [MapLayer; FIELD_LAYERS],
    pub tiles: [[[u16; MAP_SIDE]; MAP_SIDE]; FIELD_LAYERS],
    pub ground: [[MapGround; MAP_SIDE]; MAP_SIDE],
    pub exits: [[u8; MAP_SIDE]; MAP_SIDE],
    pub chests: [[u8; MAP_SIDE]; MAP_SIDE],
    pub limits: ScrollLimits,
    pub main: u8,
    pub sub: u8,
    pub mixing: ColourMixing,
    pub layer_3_given_up: bool,
    pub scrolls: bool,
    pub shakes: bool,
    pub event_scroll_frames: u8,
    pub goal_state: u8,
    pub goal_column_reached: bool,
    pub goal_row_reached: bool,
    pub goal_left: u8,
    pub goal_top: u8,
}

impl Default for FieldMap {
    fn default() -> Self {
        Self {
            layers: [MapLayer::default(); FIELD_LAYERS],
            tiles: [[[0; MAP_SIDE]; MAP_SIDE]; FIELD_LAYERS],
            ground: [[MapGround::default(); MAP_SIDE]; MAP_SIDE],
            exits: [[NO_EXIT; MAP_SIDE]; MAP_SIDE],
            chests: [[NO_CHEST; MAP_SIDE]; MAP_SIDE],
            limits: ScrollLimits::default(),
            main: 0,
            sub: 0,
            mixing: ColourMixing::default(),
            layer_3_given_up: false,
            scrolls: false,
            shakes: false,
            event_scroll_frames: 0,
            goal_state: 0,
            goal_column_reached: false,
            goal_row_reached: false,
            goal_left: 0,
            goal_top: 0,
        }
    }
}

impl FieldMap {
    #[must_use]
    pub fn view_left(&self) -> u8 {
        (self.layers[LAYER_1].x >> 3) as u8
    }

    #[must_use]
    pub fn view_top(&self) -> u8 {
        (self.layers[LAYER_1].y >> 3) as u8
    }

    #[must_use]
    pub fn view_right(&self) -> u8 {
        self.view_left().wrapping_add(VIEW_COLUMNS)
    }

    #[must_use]
    pub fn view_bottom(&self) -> u8 {
        self.view_top().wrapping_add(VIEW_ROWS)
    }
}

/// `WalkStep`: what the leader's step for the frame is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WalkStep {
    pub push_x: i8,
    pub push_y: i8,
    pub pad_x: i8,
    pub pad_y: i8,
    pub x: i16,
    pub y: i16,
    pub leader_x: i8,
    pub leader_y: i8,
    pub on_ladder: bool,
    pub is_pushed: bool,
    pub leader_height: u8,
}

/// `TileSpot`: a tile on the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileSpot {
    pub column: u8,
    pub row: u8,
}

/// `Place`: a place across and down, in 256ths of a tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub x: u16,
    pub y: u16,
}

/// `SpotGround`: what the ground is at one exact spot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpotGround {
    pub level: GroundLevel,
    pub upper_depth: u8,
    pub lower_depth: u8,
    pub ladder: bool,
}

/// `FieldDoors`: doors and chests remembered in the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldDoors {
    pub asked: TileSpot,
    pub opened: [TileSpot; DOORS_REMEMBERED],
    pub opened_count: u8,
    pub chest: TileSpot,
    pub door_sound: u8,
    pub chest_sound: u8,
}

impl Default for FieldDoors {
    fn default() -> Self {
        Self {
            asked: TileSpot::default(),
            opened: [TileSpot::default(); DOORS_REMEMBERED],
            opened_count: 0,
            chest: TileSpot::default(),
            door_sound: 0,
            chest_sound: 0,
        }
    }
}

/// `MapCopy`: a block of the map that a script has asked to copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCopy {
    pub first_column: u8,
    pub first_row: u8,
    pub last_column: u8,
    pub last_row: u8,
    pub to_column: u8,
    pub to_row: u8,
    pub parts: u8,
}

/// The map operations that reach the picture.
pub trait MapHost {
    fn field_screen_show(
        &mut self,
        field_map: &FieldMap,
        field_screen: &FieldScreen,
        shown_colours: &[u16; 256],
    );
    fn map_draw_waiting(&mut self, field_map: &FieldMap, field_screen: &FieldScreen);
    fn map_draw_tiles(
        &mut self,
        field_map: &FieldMap,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    );
    fn map_tiles_wait(
        &mut self,
        layer: usize,
        column: i32,
        row: i32,
        columns: i32,
        rows: i32,
    );
    fn map_sides_follow(&mut self, field_map: &FieldMap, copy: &MapCopy);
}

/// `TrailStep`: a step the leader has made, for the followers behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrailStep {
    pub step_x: i8,
    pub step_y: i8,
    pub pad_x: i8,
    pub pad_y: i8,
    pub upper_priority: u8,
    pub lower_priority: u8,
    pub on_ladder: bool,
    pub is_pushed: bool,
}

/// `FieldParty`: the party on the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldParty {
    pub members: [u8; 3],
    pub characters: [u8; 7],
    pub known: [u8; 3],
    pub talk: u8,
    pub large_object: u8,
    pub placed: u8,
    pub sending: u8,
    pub gathering: u8,
    pub gather_command: bool,
    pub push_under_way: bool,
    pub player_control: bool,
    pub still_frames: u16,
    pub long_still: bool,
    pub trail: [TrailStep; TRAIL_STEPS],
    pub trail_places: [u8; 3],
    pub kept_x: [u16; 3],
    pub kept_y: [u16; 3],
    pub kept_upper: [u8; 3],
    pub kept_lower: [u8; 3],
}

impl Default for FieldParty {
    fn default() -> Self {
        Self {
            members: [NO_OBJECT; 3],
            characters: [NO_OBJECT; 7],
            known: [NO_OBJECT; 3],
            talk: NO_OBJECT,
            large_object: NO_OBJECT,
            placed: 0,
            sending: 0,
            gathering: 0,
            gather_command: false,
            push_under_way: false,
            player_control: false,
            still_frames: 0,
            long_still: false,
            trail: [TrailStep::default(); TRAIL_STEPS],
            trail_places: [0; 3],
            kept_x: [0; 3],
            kept_y: [0; 3],
            kept_upper: [0; 3],
            kept_lower: [0; 3],
        }
    }
}

/// `ObjectSprite`: one of an object's sprites hanging on its spot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectSprite {
    pub dx: i8,
    pub dy: i8,
    pub upper: bool,
}

/// `ObjectRoom`: which tile room of an object the picture shows and the list uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectRoom {
    pub made: u8,
    pub listed: u8,
}

/// `FieldRequests`: what the main loop is asked for and what it has done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldRequests {
    pub battle: bool,
    pub chest: bool,
    pub door: bool,
    pub map_copy: bool,
    pub menu: bool,
    pub leave: bool,
    pub battle_done: bool,
    pub menu_done: bool,
    pub menu_asked: u8,
    pub layers_to_redraw: u8,
}

/// `ScreenCorner`: a corner of the four-corner shape effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenCorner {
    pub x: i32,
    pub y: i32,
    pub step_x: i32,
    pub step_y: i32,
}

/// `FieldEffect`: the screen effect a script started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldEffect {
    pub number: u8,
    pub circle_x: u8,
    pub circle_y: u8,
    pub last_radius: u8,
    pub radius: u8,
    pub gate_way: u8,
    pub gate_form: u8,
    pub frames_left: u16,
    pub corners: [ScreenCorner; 4],
}

/// `Credits`: large letters on layer 3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Credits {
    pub text: u8,
    pub text_at: u16,
    pub column: u8,
    pub row: u8,
    pub wipe_upper: bool,
    pub wipe_lower: bool,
    pub write_line: bool,
}

/// `EventNext`: where an event command goes on, and whether the turn goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventNext {
    pub at: u16,
    pub more: bool,
}

#[must_use]
pub const fn event_go_on(at: u16) -> EventNext {
    EventNext { at, more: true }
}

#[must_use]
pub const fn event_stop(at: u16) -> EventNext {
    EventNext { at, more: false }
}

/// `EventByte`: a byte of the place's script data.
#[must_use]
pub fn event_byte(state: &FieldState, at: u16) -> u8 {
    state
        .script_data
        .get(usize::from(at))
        .copied()
        .unwrap_or(0)
}

/// `EventWord`: a little-endian word of the script data.
#[must_use]
pub fn event_word(state: &FieldState, at: u16) -> u16 {
    u16::from(event_byte(state, at))
        | (u16::from(event_byte(state, at.wrapping_add(1))) << 8)
}

/// `EventObjectAt`: the object number in an operand.
#[must_use]
pub fn event_object_at(state: &FieldState, at: u16) -> usize {
    usize::from((event_byte(state, at) >> 1) & (FIELD_OBJECTS as u8 - 1))
}

/// `EventMemberAt`: one of the party's three objects, if there is one.
#[must_use]
pub fn event_member_at(state: &FieldState, at: u16) -> Option<usize> {
    let member = usize::from((event_byte(state, at) >> 1) % 3);
    let object = state.field_party.members.get(member).copied()?;
    if object == NO_OBJECT {
        None
    } else {
        Some(usize::from(object))
    }
}

/// `EventVariableAt`: reads the variable whose number stands at `at`.
#[must_use]
pub fn event_variable(state: &FieldState, at: u16) -> u16 {
    state
        .event_variables
        .get(usize::from(event_byte(state, at)))
        .copied()
        .unwrap_or(0)
}

/// `EventVariableAt`: borrows the variable whose number stands at `at`.
pub fn event_variable_mut(state: &mut FieldState, at: u16) -> Option<&mut u16> {
    let index = usize::from(event_byte(state, at));
    state.event_variables.get_mut(index)
}

/// `event_low_byte`: changes a variable's low byte, leaving the high one.
pub fn event_low_byte(variable: &mut u16, value: u8) {
    *variable = (*variable & 0xFF00) | u16::from(value);
}

/// `event_if`: jumps from `jump` if a condition does not hold.
#[must_use]
pub fn event_if(state: &FieldState, holds: bool, jump: u16) -> EventNext {
    let step = if holds {
        1
    } else {
        u16::from(event_byte(state, jump))
    };
    event_go_on(jump.wrapping_add(step))
}

/// `EventFunction`: the script position of an object's function.
#[must_use]
pub fn event_function(state: &FieldState, object: u8, function: u8) -> u16 {
    let at = (u16::from(object) * EVENT_FUNCTIONS as u16 + u16::from(function)) * 2;
    event_word(state, at)
}

/// `object_to_tile`: puts an object at a tile and an offset within it.
pub fn object_to_tile(object: &mut FieldObject, column: u8, row: u8, in_x: u8, in_y: u8) {
    object.x = (u16::from(column) << 8) | u16::from(in_x);
    object.y = (u16::from(row) << 8) | u16::from(in_y);
}

/// `MapInside`: a tile kept inside layer 1.
#[must_use]
pub fn map_inside(field_map: &FieldMap, column: i32, row: i32) -> TileSpot {
    let layer = &field_map.layers[LAYER_1];
    TileSpot {
        column: (column & i32::from(layer.column_mask)) as u8,
        row: (row & i32::from(layer.row_mask)) as u8,
    }
}

/// `party_object`: the object standing for a party member, if there is one.
#[must_use]
pub fn party_object(state: &FieldState, member: usize) -> Option<usize> {
    let object = state.field_party.members.get(member).copied()?;
    if object == NO_OBJECT {
        None
    } else {
        Some(usize::from(object))
    }
}

/// `object_tile`: the first tile of a sprite in an object's tile room.
#[must_use]
pub fn object_tile(
    state: &FieldState,
    object: usize,
    sprite: usize,
) -> u16 {
    let made = state
        .object_rooms
        .get(object)
        .map_or(0, |room| u16::from(room.made));
    FIELD_FIGURE_TILES
        .wrapping_add(
            (object as u16)
                .wrapping_mul(FIGURE_ROOMS)
                .wrapping_add(made)
                .wrapping_mul(FIELD_FIGURE_ROOM),
        )
        .wrapping_add((sprite / 8 * 32 + sprite % 8 * 2) as u16)
}

/// `ColourMixing`: which layers are mixed with the sub screen or tint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourMixing {
    pub layers: u8,
    pub subtract: bool,
    pub half: bool,
}

/// `Tint`: the fixed colour, one strength in some of its three parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tint {
    pub parts: u8,
    pub strength: u8,
}

/// `FieldMixingOf`: the colour mathematics from a place's or script's setting.
#[must_use]
pub const fn field_mixing_of(setting: u8) -> ColourMixing {
    const MIXED_LAYERS: u8 = 0x3F;
    const MIXED_HALF: u8 = 0x40;
    const MIXED_SUBTRACTS: u8 = 0x80;
    ColourMixing {
        layers: setting & MIXED_LAYERS,
        subtract: setting & MIXED_SUBTRACTS != 0,
        half: setting & MIXED_HALF != 0,
    }
}

/// `FieldMixingByte`: the colour mathematics as a script or a place sees it.
#[must_use]
pub const fn field_mixing_byte(mixing: ColourMixing) -> u8 {
    const MIXED_HALF: u8 = 0x40;
    const MIXED_SUBTRACTS: u8 = 0x80;
    mixing.layers
        | if mixing.subtract { MIXED_SUBTRACTS } else { 0 }
        | if mixing.half { MIXED_HALF } else { 0 }
}

/// `field_tint_colour`: the fixed colour as the picture sees it.
#[must_use]
pub const fn field_tint_colour(tint: Tint) -> u16 {
    let strength = (tint.strength & 31) as u16;
    (if tint.parts & 1 != 0 { strength } else { 0 })
        | (if tint.parts & 2 != 0 { strength << 5 } else { 0 })
        | (if tint.parts & 4 != 0 { strength << 10 } else { 0 })
}

/// `FieldScreen`: how the place is seen, and its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldScreen {
    pub scroll_x: [i32; FIELD_LAYERS],
    pub scroll_y: [i32; FIELD_LAYERS],
    pub main: u8,
    pub sub: u8,
    pub mixing: ColourMixing,
    pub tint: Tint,
    pub unmixed: ColourRegion,
    pub brightness: u8,
    pub shake_x: i16,
    pub shake_y: i16,
    pub waves: [bool; FIELD_LAYERS],
    pub wave_line: u8,
}

impl Default for FieldScreen {
    fn default() -> Self {
        Self {
            scroll_x: [0; FIELD_LAYERS],
            scroll_y: [0; FIELD_LAYERS],
            main: 0,
            sub: 0,
            mixing: ColourMixing::default(),
            tint: Tint::default(),
            unmixed: ColourRegion::Never,
            brightness: 0,
            shake_x: 0,
            shake_y: 0,
            waves: [false; FIELD_LAYERS],
            wave_line: 0,
        }
    }
}

/// `ScreenFade`: one of the two whole-picture fades.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenFade {
    pub goes_on: bool,
    pub goal: u8,
    pub frames: u8,
    pub left: u8,
}

/// `DialogueShade`: the grey mixed into one line of the dialogue window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialogueShade {
    pub strength: u8,
    pub subtract: bool,
}

/// `Dialogue`: the dialogue window's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dialogue {
    pub step: u8,
    pub list: u8,
    pub text: u8,
    pub own_text: bool,
    pub place_wanted: u8,
    pub place: u8,
    pub open_lines: u8,
    pub line: u8,
    pub speaker: u8,
    pub wait: u16,
    pub choice: u8,
    pub first_line: u8,
    pub last_line: u8,
    pub hand_line: u8,
    pub answer: u8,
    pub writer: TextWriter,
}


impl Dialogue {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.place != 0
    }
}

/// `MovingColours`: a run of colours that moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovingColours {
    pub kind: u8,
    pub steps: u8,
    pub first: u8,
    pub count: u8,
    pub step: u8,
    pub clock: u8,
    pub frames: u8,
    pub level_fixed: bool,
    pub parts: u8,
    pub level: u8,
    pub end_level: u8,
    pub pictures: u16,
    pub list: u16,
    pub object: u8,
}

impl Default for MovingColours {
    fn default() -> Self {
        Self {
            kind: 0,
            steps: 0,
            first: 0,
            count: 0,
            step: 0,
            clock: 0,
            frames: 0,
            level_fixed: false,
            parts: 0,
            level: 0,
            end_level: 0,
            pictures: 0,
            list: 0,
            object: NO_OBJECT,
        }
    }
}

/// `ObjectPalette`: an object's own colours, meant and shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectPalette {
    pub meant: [u16; 16],
    pub shown: [u16; 16],
}

/// The field's shared state: objects, party, scripts, colours, dialogue and frame effects.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldState {
    pub field_objects: [FieldObject; FIELD_OBJECTS],
    pub object_count: u8,
    pub current_object: u8,
    pub script_queue_first: u8,
    pub script_queue_last: u8,
    pub script_queue_next: [u8; FIELD_OBJECTS],
    pub field_random_index: u8,
    pub object_palettes: [ObjectPalette; FIELD_OBJECTS],
    pub side_numbers: [u8; FIELD_OBJECTS],
    pub palette_numbers_stay: bool,
    pub moving_colours: [MovingColours; MOVING_COLOURS],
    pub field_party: FieldParty,
    pub row_first: [u8; (OBJECT_ROW_END - OBJECT_ROW_FIRST) as usize],
    pub object_sprites: [[ObjectSprite; LOOK_SPRITES_MOST]; FIELD_OBJECTS],
    pub object_rooms: [ObjectRoom; FIELD_OBJECTS],
    pub object_looks: [FigureLook; FIELD_OBJECTS],
    pub script_data: [u8; SCRIPT_BYTES],
    pub event_variables: [u16; EVENT_VARIABLES],
    pub field_leaves: FieldLeaves,
    pub field_doors: FieldDoors,
    pub battle_objects: [u8; BATTLE_ENEMIES],
    pub field_requests: FieldRequests,
    pub menu_forbidden: bool,
    pub pause_forbidden: bool,
    pub no_fade_in: bool,
    pub battle_song: u8,
    pub pad_pressed: Buttons,
    pub script_action_pressed: Buttons,
    pub script_pad_pressed: Buttons,
    pub brightness_fade: ScreenFade,
    pub tint_fade: ScreenFade,
    pub dialogue: Dialogue,
    pub field_effect: FieldEffect,
    pub credits: Credits,
    pub exit_taken: Arrival,
    pub field_screen: FieldScreen,
    pub map_copy: MapCopy,
    pub script_place: u16,
    pub script_size: u32,
    pub field_view_align: u8,
    pub touches_seen: u8,
}

impl Default for FieldState {
    fn default() -> Self {
        Self {
            field_objects: std::array::from_fn(|_| FieldObject::default()),
            object_count: 0,
            current_object: 0,
            script_queue_first: NO_OBJECT,
            script_queue_last: NO_OBJECT,
            script_queue_next: [NO_OBJECT; FIELD_OBJECTS],
            field_random_index: 0,
            object_palettes: [ObjectPalette::default(); FIELD_OBJECTS],
            side_numbers: [NO_PALETTE_NUMBER; FIELD_OBJECTS],
            palette_numbers_stay: false,
            moving_colours: [MovingColours::default(); MOVING_COLOURS],
            field_party: FieldParty::default(),
            row_first: [NO_OBJECT; (OBJECT_ROW_END - OBJECT_ROW_FIRST) as usize],
            object_sprites: [[ObjectSprite::default(); LOOK_SPRITES_MOST]; FIELD_OBJECTS],
            object_rooms: [ObjectRoom::default(); FIELD_OBJECTS],
            object_looks: [FigureLook::default(); FIELD_OBJECTS],
            script_data: [0; SCRIPT_BYTES],
            event_variables: [0; EVENT_VARIABLES],
            field_leaves: FieldLeaves::default(),
            field_doors: FieldDoors::default(),
            battle_objects: [NO_OBJECT; BATTLE_ENEMIES],
            field_requests: FieldRequests::default(),
            menu_forbidden: false,
            pause_forbidden: false,
            no_fade_in: false,
            battle_song: 0,
            pad_pressed: 0,
            script_action_pressed: 0,
            script_pad_pressed: 0,
            brightness_fade: ScreenFade::default(),
            tint_fade: ScreenFade::default(),
            dialogue: Dialogue::default(),
            field_effect: FieldEffect::default(),
            credits: Credits::default(),
            exit_taken: Arrival::default(),
            field_screen: FieldScreen::default(),
            map_copy: MapCopy::default(),
            script_place: 0,
            script_size: 0,
            field_view_align: 0,
            touches_seen: 0,
        }
    }
}

/// The data tables the field colour modules read.
pub struct FieldColoursTables<'a> {
    pub figure_colours: &'a [[u16; 12]],
    pub place_colours: &'a [[[u16; PLACE_PALETTE_COLOURS]; PLACE_PALETTES]],
    pub window_design_colours: &'a [[u16; 8]],
    pub moving_colours: &'a [[PlaceColourMove; PLACE_COLOUR_MOVES]],
    pub moving_colour_pictures: &'a [u16],
    pub moving_colour_lists: &'a [u8],
}

impl<'a> FieldColoursTables<'a> {
    /// Builds the view from the already-typed field tables.
    #[must_use]
    pub fn from_tables(
        figures: &'a FieldFiguresTables<'a>,
        places: &'a crate::data::tables::field::FieldPlacesTables<'a>,
        screen: &'a FieldScreenTables<'a>,
        moving: &'a FieldMovingTables<'a>,
    ) -> Self {
        Self {
            figure_colours: &figures.figure_colours,
            place_colours: &places.place_colours,
            window_design_colours: &screen.window_design_colours,
            moving_colours: &moving.place_moving_colours,
            moving_colour_pictures: &moving.moving_colour_pictures,
            moving_colour_lists: &moving.moving_colour_lists,
        }
    }
}

/// Keeps the constants and record type visible to sibling field modules.
pub const fn place_colours_of(place: &PlaceRecord) -> u8 {
    place.colours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_field_state_starts_with_the_reference_sizes_and_values() {
        let state = FieldState::default();
        assert_eq!(state.field_objects.len(), FIELD_OBJECTS);
        assert_eq!(state.object_count, 0);
        assert_eq!(state.current_object, 0);
        assert_eq!(state.field_random_index, 0);
        assert_eq!(state.script_data.len(), SCRIPT_BYTES);
        assert_eq!(state.event_variables.len(), EVENT_VARIABLES);
        assert_eq!(state.moving_colours.len(), MOVING_COLOURS);
        assert_eq!(state.battle_objects.len(), BATTLE_ENEMIES);
        assert_eq!(state.row_first.len(), (OBJECT_ROW_END - OBJECT_ROW_FIRST) as usize);
        assert!(state.row_first.iter().all(|&head| head == NO_OBJECT));
        assert_eq!(state.battle_objects, [NO_OBJECT; BATTLE_ENEMIES]);
        assert_eq!(state.field_leaves, FieldLeaves::default());
        assert_eq!(state.field_requests, FieldRequests::default());
        assert!(!state.menu_forbidden);
        assert!(!state.pause_forbidden);
        assert!(!state.no_fade_in);
        assert_eq!(state.battle_song, 0);
        assert_eq!(state.pad_pressed, 0);
        assert_eq!(state.script_action_pressed, 0);
        assert_eq!(state.script_pad_pressed, 0);
        assert_eq!(state.brightness_fade, ScreenFade::default());
        assert_eq!(state.tint_fade, ScreenFade::default());
        assert_eq!(state.dialogue, Dialogue::default());
        assert_eq!(state.field_effect, FieldEffect::default());
        assert_eq!(state.credits, Credits::default());
        assert_eq!(state.exit_taken, Arrival::default());
        assert_eq!(state.field_screen, FieldScreen::default());
        assert_eq!(state.map_copy, MapCopy::default());
        assert_eq!(state.script_place, 0);
        assert_eq!(state.script_size, 0);
    }
}
