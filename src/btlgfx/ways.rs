//! `btlgfx/btlgfx_ways.h`: places, movers and ways of a battle.

pub const QUARTER_TURN: u8 = 64;
pub const HALF_TURN: u8 = 128;
pub const FACING_NONE: u8 = 0xFF;
pub const MOVER_FIGURES: usize = 11;
pub const MOVER_SPRITES: usize = 8;
pub const MOVERS: usize = MOVER_FIGURES + MOVER_SPRITES;

/// `Point`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i16,
    pub y: i16,
}

/// `Facing` (`field/field_objects.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Facing {
    #[default]
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

impl Facing {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Up),
            1 => Some(Self::Down),
            2 => Some(Self::Left),
            3 => Some(Self::Right),
            _ => None,
        }
    }
}

/// `MotionKind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MotionKind {
    #[default]
    Line = 0,
    Arc = 1,
    Walk = 2,
    Circle = 3,
    HighLeap = 4,
    Ellipse = 5,
    Shake = 6,
    Curve = 7,
}

/// `LeapPart`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum LeapPart {
    #[default]
    Rises = 0,
    IsAbove = 1,
    Falls = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoverCircle {
    pub middle: Point,
    pub angle: u8,
    pub turn: i8,
    pub radius: u8,
    pub steps: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoverHoming {
    pub angle: u8,
    pub straight: bool,
    pub shrinks: bool,
}

/// `Mover`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mover {
    pub x: i16,
    pub y: i16,
    pub facing: Facing,
    pub moving: bool,
    pub motion: MotionKind,
    pub over: bool,
    pub speed: u8,
    pub step_delay: u8,
    pub step_countdown: u8,
    pub from: Point,
    pub goal: Point,
    pub step_x: i16,
    pub step_y: i16,
    pub moved_x: i32,
    pub moved_y: i32,
    pub line_steps: u8,
    pub rise: i32,
    pub height: i32,
    pub gravity: u16,
    pub first_rise: u16,
    pub leap_height: u16,
    pub falling: bool,
    pub leap_downwards: bool,
    pub leap_part: LeapPart,
    pub leap_steps: u8,
    pub walked: u8,
    pub steps_left: u8,
    pub walk_heading: u8,
    pub heading: u8,
    pub circle: MoverCircle,
    pub homing: MoverHoming,
}

/// `WayMeasure`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WayMeasure {
    pub step_x: i16,
    pub step_y: i16,
    pub longer: u16,
    pub longer_down: bool,
}

/// The figure shifts that path motion updates (the drawing part of
/// `BattleFigure.shift_x`/`shift_y`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureShifts {
    pub x: [i8; MOVER_FIGURES],
    pub y: [i8; MOVER_FIGURES],
}

/// The tables the ways need for sine and angle lookups.
#[derive(Clone, Copy, Debug)]
pub struct WaysData<'a> {
    pub fine_sine_table: &'a [u8],
    pub quarter_directions: &'a [[u8; crate::data::tables::field::QUARTER_STEPS]],
    pub facing_of_angle: &'a [u8],
}

/// The movers and the points shared by their high leaps.
#[derive(Clone, Debug, PartialEq)]
pub struct WaysState {
    pub movers: [Mover; MOVERS],
    pub leap_peak: Point,
    pub leap_wait: u16,
    pub dash_wait: u16,
    pub orbit_radius: u8,
}

impl Default for WaysState {
    fn default() -> Self {
        Self {
            movers: [Mover::default(); MOVERS],
            leap_peak: Point::default(),
            leap_wait: 0,
            dash_wait: 0,
            orbit_radius: 0,
        }
    }
}

impl WaysState {
    #[must_use]
    pub fn figure_mover(&self, figure: usize) -> Option<&Mover> {
        self.movers.get(figure)
    }

    #[must_use]
    pub fn figure_mover_mut(&mut self, figure: usize) -> Option<&mut Mover> {
        self.movers.get_mut(figure)
    }

    #[must_use]
    pub fn sprite_mover(&self, sprite: usize) -> Option<&Mover> {
        self.movers.get(MOVER_FIGURES + sprite)
    }

    #[must_use]
    pub fn sprite_mover_mut(&mut self, sprite: usize) -> Option<&mut Mover> {
        self.movers.get_mut(MOVER_FIGURES + sprite)
    }
}

#[must_use]
pub const fn mover_place(mover: &Mover) -> Point {
    Point {
        x: mover.x,
        y: mover.y,
    }
}
