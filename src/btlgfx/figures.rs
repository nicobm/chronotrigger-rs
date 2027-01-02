//! The moving picture parts of `BattleFigure` and `EffectSprite`
//! (`btlgfx_figures.h`): figure shifts, shakes and an effect sprite's draw
//! order.

use crate::btlgfx::ways::{Facing, FigureShifts, MOVER_FIGURES, MOVER_SPRITES, Point};
use crate::data::tables::field::{FigureLook, LOOK_SPRITES_MOST};
use crate::video::lines::Cell;
use crate::video::picture::Sprite;

pub const ENEMY_FRAMES: usize = 8;

pub const MEMBERS: usize = 3;
pub const ENEMIES: usize = 8;
pub const FIRST_ENEMY: usize = MEMBERS;
pub const FIGHTERS: usize = MEMBERS + ENEMIES;
pub const EFFECT_SPRITES: usize = MOVER_SPRITES;
pub const SEVENTH_ENEMY: usize = FIRST_ENEMY + 6;
pub const ORDER_BEFORE: u8 = 1;
pub const ORDER_BEHIND: u8 = 2;
pub const LEADER_NONE: u8 = 0xFF;
pub const LEADER_SPRITE: u8 = 0x40;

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
    pub facing_before: u8,
    pub step: u8,
    pub frames_left: u8,
    pub once_begun: bool,
    pub only_step: bool,
}

pub const TRAIL_COPIES: usize = 4;

/// The trail of copies that a figure leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureTrail {
    pub on: bool,
    pub delay: u8,
    pub countdown: u8,
    pub places: [Point; TRAIL_COPIES],
}

/// The playing part of a `BattleFigure`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigurePlay {
    pub playing: Playing,
    pub pose: u8,
    pub step: u8,
    pub frames: u8,
    pub facing: u8,
    pub once_begun: bool,
    pub only_step: u8,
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

/// The number that bounces over a figure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureNumber {
    pub on: bool,
    pub digits: [Sprite; 4],
}

/// The picture and body part of `BattleFigure`: the look, its built pose,
/// geometry and the number that bounces over him.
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
    pub number_on_body: bool,
    pub number_bounces_low: bool,
    pub number: FigureNumber,
    pub palette: u8,
    pub usual_palette: u8,
    pub priority: u8,
    pub usual_priority: u8,
    pub has_shadow: bool,
    pub trail: FigureTrail,
    pub play: FigurePlay,
    pub flicker_countdown: u8,
    pub flicker_other: bool,
    pub part_of_special_enemy: bool,
    pub path_on: bool,
    pub path_begun: u8,
    pub path_countdown: i8,
    pub path_turn: u8,
    pub path_square: u8,
    pub path_way_back: u8,
    pub path_place: Point,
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
            number_on_body: false,
            number_bounces_low: false,
            number: FigureNumber::default(),
            palette: 0,
            usual_palette: 0,
            priority: 0,
            usual_priority: 0,
            has_shadow: false,
            trail: FigureTrail::default(),
            play: FigurePlay::default(),
            flicker_countdown: 0,
            flicker_other: false,
            part_of_special_enemy: false,
            path_on: false,
            path_begun: 0,
            path_countdown: 0,
            path_turn: 0,
            path_square: 0,
            path_way_back: 0,
            path_place: Point::default(),
        }
    }
}

/// An enemy's pace round a spot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyPace {
    pub kept: bool,
    pub middle: Point,
    pub angle: u8,
    pub back: bool,
}

/// What only an enemy has, by its number 0 to 7 (`EnemyFigure`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyMotion {
    pub kind: u16,
    pub leader_x: i16,
    pub leader_y: i16,
    pub frames: [u8; ENEMY_FRAMES],
    pub times: [u8; ENEMY_FRAMES],
    pub frame: u8,
    pub frame_wait: u8,
    pub facing_before: Facing,
    pub wanted_move: u8,
    pub kept_move: u8,
    pub target: u8,
    pub watched: Point,
    pub walks: bool,
    pub walk_step: u8,
    pub heading: u8,
    pub walk_from: Point,
    pub step_countdown: u8,
    pub walk_countdown: u8,
    pub walk_pause: u8,
    pub turned_aside: u8,
    pub spot: Point,
    pub orbits_back: bool,
    pub pace: EnemyPace,
}

/// What only a member of the party has (`MemberFigure`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberFigure {
    pub character: u8,
    pub frame_wait: u8,
    pub pose_step: u8,
    pub pose_before: u8,
    pub nearest_enemy: u8,
    pub falls: bool,
}

/// The twelve colours of an effect that go round on the fighters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourRound {
    pub on: bool,
    pub background_too: bool,
    pub countdown: u8,
    pub period: u8,
}

/// A special enemy that asks something of the picture of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpecialEnemy {
    pub kind: u8,
    pub ends: bool,
    pub first_colour: u8,
}

/// The mark beside a fighter that shows one of his states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FigureMark {
    pub on: bool,
    pub kind: u8,
    pub picture: u8,
    pub countdown: u8,
    pub delay: u8,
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
    pub member_figures: [MemberFigure; MEMBERS],
    pub action_playing: bool,
    pub walks_held: bool,
    pub colour_round: ColourRound,
    pub special_enemy: SpecialEnemy,
    pub palettes_swapped: bool,
    pub other_palettes_count: u8,
    pub look_wanted: [u8; FIGHTERS],
    pub look_shown: [u8; FIGHTERS],
    pub glows: [bool; FIGHTERS],
    pub glow_step: [u8; FIGHTERS],
    pub state_colours: [bool; FIGHTERS],
    pub mark: [FigureMark; FIGHTERS],
    pub sprite_priority: u8,
    pub turn: u8,
    pub turning_member: u8,
    pub turning_asked: bool,
    pub state_turn: u8,
    pub states_round_done: bool,
    pub leader_present: bool,
    pub leader: u8,
    pub battle_over: bool,
    pub sprites_held: bool,
    pub pointer_step: u8,
    pub blink_countdown: u8,
}

/// Where `battle_text_put` writes a cell of the battle's windows.
pub trait BattleTextMapHost {
    fn field_layer3_put(&mut self, column: usize, row: usize, cell: Cell);
    fn effect_layer_put(&mut self, column: usize, row: usize, cell: Cell);
}

/// `battle_text_put`: a cell of the windows' text, in both maps that layer 3
/// can have.
pub fn battle_text_put(
    host: &mut dyn BattleTextMapHost,
    row: usize,
    column: usize,
    cell: Cell,
) {
    host.field_layer3_put(
        column,
        crate::btlgfx::menus::FIELD_BATTLE_ROWS + row,
        cell,
    );
    host.effect_layer_put(
        column,
        crate::btlgfx::art::EFFECT_PICTURE_ROWS as usize + row,
        cell,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Maps {
        field: Vec<(usize, usize, Cell)>,
        effect: Vec<(usize, usize, Cell)>,
    }

    impl BattleTextMapHost for Maps {
        fn field_layer3_put(&mut self, column: usize, row: usize, cell: Cell) {
            self.field.push((column, row, cell));
        }
        fn effect_layer_put(&mut self, column: usize, row: usize, cell: Cell) {
            self.effect.push((column, row, cell));
        }
    }

    #[test]
    fn battle_text_put_writes_both_layer_maps() {
        let cell = Cell {
            tile: 9,
            palette: 2,
            priority: 1,
            hflip: 0,
            vflip: 0,
        };
        let mut maps = Maps::default();
        battle_text_put(&mut maps, 3, 7, cell);
        assert_eq!(maps.field, vec![(7, 163, cell)]);
        assert_eq!(maps.effect, vec![(7, 67, cell)]);
    }
}
