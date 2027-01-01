//! `native/ct/src/field`: the field, its map, objects, scripts and colours.
//!
//! This first wave ports the field's colour layer: the moving colour slots,
//! the colour fades and the objects' own palettes.

pub mod colour_fades;
pub mod colour_parts;
pub mod dialogue_shades;
pub mod event_compare;
pub mod event_movies;
pub mod palette_animation;
pub mod screen_fades;
pub mod sprite_palettes;
pub mod tile_animation;

use crate::data::tables::field::{
    FieldFiguresTables, FieldMovingTables, FieldScreenTables, FigureLook, PlaceColourMove,
    PlaceRecord, PLACE_COLOUR_MOVES, PLACE_PALETTES, PLACE_PALETTE_COLOURS,
};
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
pub const DIALOGUE_OPEN_LINES: i32 = 0x28;
pub const DIALOGUE_LINES: usize = 4;
pub const NO_DIALOGUE_LIST: u8 = 0xFF;
pub const FOR_THE_BUTTON: u16 = 0xFFFF;
pub const NO_HAND: u8 = 0x80;
pub const DIALOGUE_BY_GAME: u8 = 0;
pub const DIALOGUE_TOP: u8 = 1;
pub const DIALOGUE_BOTTOM: u8 = 2;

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

/// The field colour state shared by the colour modules.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldColoursState {
    pub field_objects: [FieldObject; FIELD_OBJECTS],
    pub object_count: u8,
    pub object_palettes: [ObjectPalette; FIELD_OBJECTS],
    pub side_numbers: [u8; FIELD_OBJECTS],
    pub palette_numbers_stay: bool,
    pub moving_colours: [MovingColours; MOVING_COLOURS],
}

impl Default for FieldColoursState {
    fn default() -> Self {
        Self {
            field_objects: std::array::from_fn(|_| FieldObject::default()),
            object_count: 0,
            object_palettes: [ObjectPalette::default(); FIELD_OBJECTS],
            side_numbers: [NO_PALETTE_NUMBER; FIELD_OBJECTS],
            palette_numbers_stay: false,
            moving_colours: [MovingColours::default(); MOVING_COLOURS],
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
