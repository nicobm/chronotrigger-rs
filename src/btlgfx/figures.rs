//! The moving picture parts of `BattleFigure` and `EffectSprite`
//! (`btlgfx_figures.h`): figure shifts, shakes and an effect sprite's draw
//! order.

use crate::btlgfx::ways::{Facing, FigureShifts, MOVER_FIGURES, MOVER_SPRITES, Point};
use crate::data::tables::field::{FigureLook, LOOK_SPRITES_MOST};
use crate::video::picture::Sprite;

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
#[repr(u8)]
pub enum Playing {
    #[default]
    Not = 0,
    Once = 1,
    On = 2,
}

/// The playing part of an `EffectSprite`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectPlay {
    pub playing: Playing,
    pub frames: u32,
    pub steps_a_facing: u8,
    pub facing_before: Facing,
    pub step: u8,
    pub frames_left: u8,
    pub once_begun: bool,
    pub only_step: bool,
}

/// `EffectSprite`: one of the eight sprites of an action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectSprite {
    pub shown: bool,
    pub shift_x: i16,
    pub shift_y: i16,
    pub picture: u8,
    pub priority: u8,
    pub usual_priority: u8,
    pub leader: u8,
    pub order: [u8; FIGHTERS],
    pub order_figure: u8,
    pub play: EffectPlay,
}

pub const NO_PICTURE: u8 = 0xFF;
pub const FIGHTER_NONE: u8 = 0xFF;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum FigureHiding {
    #[default]
    Seen = 0,
    Hidden = 1,
    KeptBack = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum FigureFront {
    #[default]
    Usual = 0,
    First = 1,
    Free = 2,
}

/// The picture part of `BattleFigure`: the look and its built pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigurePicture {
    pub look: FigureLook,
    pub picture: u8,
    pub first_picture: u8,
    pub room: u8,
    pub room_listed: u8,
    pub sprite_count: u8,
    pub sprites: [Sprite; LOOK_SPRITES_MOST],
    pub body_x: i8,
    pub body_y: i8,
    pub half_width: u8,
    pub box_height: u8,
}

impl Default for FigurePicture {
    fn default() -> Self {
        Self {
            look: FigureLook::default(),
            picture: NO_PICTURE,
            first_picture: 0,
            room: 0,
            room_listed: 0,
            sprite_count: 0,
            sprites: [Sprite::default(); LOOK_SPRITES_MOST],
            body_x: 0,
            body_y: 0,
            half_width: 0,
            box_height: 0,
        }
    }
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
    pub present: [bool; FIGHTERS],
    pub hiding: [FigureHiding; FIGHTERS],
    pub front: [FigureFront; FIGHTERS],
    pub is_out: [bool; FIGHTERS],
    pub shifts: FigureShifts,
    pub shakes: [FigureShake; MOVER_FIGURES],
    pub effect_sprites: [EffectSprite; MOVER_SPRITES],
    pub joined_enemy: bool,
    pub usual_delay: [u8; FIGHTERS],
    pub usual_speed: [u8; FIGHTERS],
    pub enemy_motion: [EnemyMotion; ENEMIES],
    pub action_playing: bool,
    pub walks_held: bool,
}
