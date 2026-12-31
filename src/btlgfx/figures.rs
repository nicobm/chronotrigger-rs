//! The moving picture parts of `BattleFigure` and `EffectSprite`
//! (`btlgfx_figures.h`): figure shifts, shakes and an effect sprite's draw
//! order.

use crate::btlgfx::ways::{FigureShifts, MOVER_FIGURES, MOVER_SPRITES, Point};

pub const MEMBERS: usize = 3;
pub const ENEMIES: usize = 8;
pub const FIRST_ENEMY: usize = MEMBERS;
pub const FIGHTERS: usize = MEMBERS + ENEMIES;
pub const SEVENTH_ENEMY: usize = FIRST_ENEMY + 6;
pub const ORDER_BEFORE: u8 = 1;
pub const ORDER_BEHIND: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureShake {
    pub frames: u8,
    pub width: u8,
    pub countdown: u8,
    pub delay: u8,
    pub other_side: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectOrder {
    pub order_figure: u8,
    pub order: [u8; FIGHTERS],
}

/// An enemy's own walk between actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyMotion {
    pub walks: bool,
    pub step_countdown: u8,
    pub walk_step: u8,
    pub heading: u8,
    pub walk_from: Point,
}

/// The figure/effect-sprite state used by the motion paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FigureMotionState {
    pub shifts: FigureShifts,
    pub shakes: [FigureShake; MOVER_FIGURES],
    pub orders: [EffectOrder; MOVER_SPRITES],
    pub joined_enemy: bool,
    pub usual_delay: [u8; FIGHTERS],
    pub usual_speed: [u8; FIGHTERS],
    pub enemy_motion: [EnemyMotion; ENEMIES],
    pub action_playing: bool,
    pub walks_held: bool,
}
