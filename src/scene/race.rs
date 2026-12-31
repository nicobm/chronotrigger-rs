//! `race.h`: the bike race's shared state.

/// `RaceStep`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RaceStep {
    #[default]
    Runs = 0,
    Won = 1,
    RidesOn = 2,
}

/// `RaceSteer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RaceSteer {
    #[default]
    On = 0,
    Up = 1,
    Down = 2,
}

pub const PLACE_PARTS: i32 = 16;
pub const SIDE_PARTS: i32 = 256;
pub const ROAD_EDGE: i32 = 0x7000;
pub const ROAD_MIDDLE: i32 = 0x4000;
pub const COURSE_END: i32 = 8 << 16;

/// `RaceBike`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaceBike {
    pub place: i32,
    pub side: i32,
    pub speed: i32,
    pub gain: i32,
    pub limit: i32,
    pub limit_ahead: i32,
    pub limit_behind: i32,
    pub push_up: i32,
    pub push_down: i32,
}

/// `RaceState`: the race's state.
#[derive(Clone, Debug, Default)]
pub struct RaceState {
    pub watched: bool,
    pub other_form: bool,
    pub step: u8,
    pub lost: bool,
    pub frames: u16,
    pub player: RaceBike,
    pub rival: RaceBike,
    pub lead: i32,
    pub kept_lead: i32,
    pub rival_drives: bool,
    pub rival_gone: bool,
    pub rival_nearer: bool,
    pub steers: u8,
    pub apart_before: u8,
    pub points: i32,
    pub boost_wait: u16,
    pub boosts: u8,
    pub gauge: u8,
    pub gauge_drawn: u8,
    pub boost_held: bool,
    pub way_less: u8,
    pub player_goal: i32,
    pub rival_goal: i32,
    pub leaves: bool,
    pub line_lies: bool,
    pub frames_left: u16,
    pub view_moves: bool,
    pub swing_right: u8,
    pub swing_left: u8,
    pub quarters: u8,
    pub road_part: f32,
    pub road_speed_part: f32,
    pub passed: f32,
    pub size_part: f32,
    pub reach_part: f32,
    pub horizon_part: f32,
    pub phase: u8,
    pub phase_frames: u8,
}

pub const RACE_BIKE_TILES_FIRST: u16 = 0x100;

impl RaceState {
    /// `race.step` as a [`RaceStep`].
    #[must_use]
    pub const fn step_kind(&self) -> Option<RaceStep> {
        match self.step {
            0 => Some(RaceStep::Runs),
            1 => Some(RaceStep::Won),
            2 => Some(RaceStep::RidesOn),
            _ => None,
        }
    }
}
