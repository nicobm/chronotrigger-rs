//! The battle-rules records that the battle display shares with the rules
//! (`battle/fighters.h`): fighters, orders, gauges and enemy walks. The
//! rules modules are still to be ported; this state is the typed hand-over
//! point.

use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, MEMBERS};
use crate::btlgfx::menus::BattleItem;
use crate::data::tables::items::Abilities;

pub const CHARACTERS: usize = 7;
pub const CRONO: u8 = 0;
pub const MARLE: u8 = 1;
pub const LUCCA: u8 = 2;
pub const ROBO: u8 = 3;
pub const FROG: u8 = 4;
pub const AYLA: u8 = 5;
pub const MAGUS: u8 = 6;

pub const STATE_ROWS: usize = 5;
pub const ROW_FALLEN: usize = 0;
pub const ROW_AILMENTS: usize = 1;
pub const ROW_HELP: usize = 3;
pub const STATE_FALLEN: u8 = 0x80;
pub const STATE_ASLEEP: u8 = 0x02;
pub const MARK_NEAR_DEATH: u8 = 0x01;
pub const KIND_LOOK_1: u8 = 0x01;
pub const WHO_NONE: u8 = 0xFF;
pub const GUARD_ROWS: usize = 3;
pub const GEAR_ROWS: usize = 2;

pub const SETUP_NO_VICTORY_POSE: u8 = 0x01;
pub const SETUP_WINDOWS_LOW: u8 = 0x02;
pub const SETUP_PARTY_SQUARES_FREE: u8 = 0x04;
pub const SETUP_SPRITES_FRONT: u8 = 0x10;
pub const SETUP_SHOW: u8 = 0x20;
pub const SETUP_NO_ESCAPE: u8 = 0x80;

pub const SCENE_LIVING: u8 = 0x01;
pub const SCENE_KEEPS_COLOUR_MOVES: u8 = 0x02;
pub const SCENE_SPECIAL_END: u8 = 0x10;
pub const SCENE_SONG_ENDS: u8 = 0x80;

pub const STAGE_SETTING_UP: u8 = 0;
pub const STAGE_WHOLE: u8 = 1;
pub const STAGE_LEAVING: u8 = 2;

pub const LAYOUT_OPENING: u8 = 0;
pub const LAYOUT_PLAIN: u8 = 2;
pub const LAYOUT_BAND: u8 = 4;
pub const LAYOUT_TALL_WAVES: u8 = 6;
pub const LAYOUT_LEAVING: u8 = 8;
pub const LAYOUT_LINES: u8 = 10;
pub const LAYOUT_CLOSING: u8 = 12;
pub const LAYOUT_NO_WINDOWS: u8 = 14;

pub const WINDOWS_STAND: u8 = 0;
pub const WINDOWS_OPEN: u8 = 1;
pub const WINDOWS_CLOSE: u8 = 2;
pub const WINDOWS_START: u8 = 3;
pub const WINDOWS_MOVE_STEPS: u8 = 23;
pub const WINDOWS_ROWS_FIRST: u8 = 2;
pub const WINDOW_LINES: u8 = 48;

pub const MENU_NONE: u8 = 0;
pub const MENU_WAITS: u8 = 0x01;
pub const MENU_OPEN: u8 = 0x81;
pub const MENU_ANSWERED: u8 = 0x41;

pub const ORDER_NONE: u8 = 0;
pub const ORDER_ATTACK: u8 = 0x80;
pub const ORDER_TECHNIQUE: u8 = 0x20;
pub const ORDER_ITEM: u8 = 0x40;

pub const MOVE_NONE: u8 = 0x00;
pub const MOVE_WITHIN_32: u8 = 0x01;
pub const MOVE_WITHIN_64: u8 = 0x02;
pub const MOVE_WITHIN_4: u8 = 0x03;
pub const MOVE_STANDS: u8 = 0x04;
pub const MOVE_WITHIN_ANY: u8 = 0x05;
pub const MOVE_TO_DISTANCE: u8 = 0x06;
pub const MOVE_CHARGE: u8 = 0x07;
pub const MOVE_ALONG_Y: u8 = 0x08;
pub const MOVE_ALONG_X: u8 = 0x09;
pub const MOVE_PACE_SMALL: u8 = 0x0A;
pub const MOVE_PACE: u8 = 0x0B;
pub const MOVE_PACE_FLYING: u8 = 0x0C;
pub const MOVE_ORBIT_STANDING: u8 = 0x0D;
pub const MOVE_ORBIT_WIDE: u8 = 0x0E;
pub const MOVE_ORBIT_FLYING: u8 = 0x0F;
pub const MOVE_KEEPS_AWAY: u8 = 0x10;
pub const MOVE_UP: u8 = 0x11;
pub const MOVE_DOWN: u8 = 0x12;
pub const MOVE_RIGHT: u8 = 0x13;
pub const MOVE_LEFT: u8 = 0x14;
pub const MOVE_DOWN_RIGHT: u8 = 0x15;
pub const MOVE_DOWN_LEFT: u8 = 0x16;
pub const MOVE_UP_LEFT: u8 = 0x17;
pub const MOVE_UP_RIGHT: u8 = 0x18;
pub const MOVE_TO_MIDDLE: u8 = 0x19;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterGear {
    pub weapon_power: u8,
    pub critical_chance: u8,
    pub weapon_effect: u8,
    pub answer_chance: u8,
}

/// `Fighter`: what the rules know of one fighter, 0 to 10.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fighter {
    pub number: u8,
    pub marks: u8,
    pub hp: u16,
    pub hp_most: u16,
    pub mp: u16,
    pub mp_most: u16,
    pub plain: Abilities,
    pub level: u8,
    pub experience: u32,
    pub technique_points: u32,
    pub kind_bits: u8,
    pub enemy_kind: u8,
    pub own_attack: u8,
    pub states: [u8; STATE_ROWS],
    pub guards: [u8; GUARD_ROWS],
    pub gear_states: [u8; GEAR_ROWS],
    pub helmet: u8,
    pub armour: u8,
    pub weapon: u8,
    pub accessory: u8,
    pub experience_wanted: u16,
    pub points_wanted: u16,
    pub first: Abilities,
    pub now: Abilities,
    pub attack: u8,
    pub defence: u8,
    pub elements: [u8; 4],
    pub gear: FighterGear,
}

/// `MemberOrder`: what a member chose, kept for the battle's turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberOrder {
    pub menu: u8,
    pub kind: u8,
    pub target: u8,
    pub partners: [u8; 2],
    pub number: u8,
}

/// The rules state that the display reads and changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FightersState {
    pub fighters: [Fighter; FIGHTERS],
    pub member_sits_out: [bool; MEMBERS],
    pub member_orders: [MemberOrder; MEMBERS],
    pub command_queue: [u8; MEMBERS + 1],
    pub command_queue_length: u8,
    pub gauge_wait_shown: [u8; MEMBERS],
    pub gauge_length_shown: [u8; MEMBERS],
    pub battle_waits: bool,
    pub member_techs_locked: [bool; MEMBERS],
    pub fighter_wanted_moves: [u8; FIGHTERS],
    pub enemy_aims: [u8; ENEMIES],
    pub stands_watching: [bool; FIGHTERS],
    pub enemy_falls: [bool; ENEMIES],
    pub any_enemy_falls: bool,
    pub enemy_life_known: [bool; ENEMIES],
    pub enemy_life_shown: bool,
    pub escape_effort: u16,
    pub defeat_shown: bool,
    pub battle_frames: u32,
    pub area_found: [u8; FIGHTERS + 1],
    pub item_won_waits: [bool; MEMBERS],
    pub items_won: [BattleItem; MEMBERS],
}

impl Default for FightersState {
    fn default() -> Self {
        Self {
            fighters: [Fighter::default(); FIGHTERS],
            member_sits_out: [false; MEMBERS],
            member_orders: [MemberOrder {
                partners: [FIGHTER_NONE; 2],
                ..MemberOrder::default()
            }; MEMBERS],
            command_queue: [FIGHTER_NONE; MEMBERS + 1],
            command_queue_length: 0,
            gauge_wait_shown: [0; MEMBERS],
            gauge_length_shown: [0; MEMBERS],
            battle_waits: false,
            member_techs_locked: [false; MEMBERS],
            fighter_wanted_moves: [0; FIGHTERS],
            enemy_aims: [FIGHTER_NONE; ENEMIES],
            stands_watching: [false; FIGHTERS],
            enemy_falls: [false; ENEMIES],
            any_enemy_falls: false,
            enemy_life_known: [false; ENEMIES],
            enemy_life_shown: false,
            escape_effort: 0,
            defeat_shown: false,
            battle_frames: 0,
            area_found: [FIGHTER_NONE; FIGHTERS + 1],
            item_won_waits: [false; MEMBERS],
            items_won: [BattleItem::default(); MEMBERS],
        }
    }
}

impl Fighter {
    #[must_use]
    pub const fn states_of(&self, row: usize) -> u8 {
        if row < ROW_HELP {
            self.states[row]
        } else {
            self.states[row] | self.gear_states[row - ROW_HELP]
        }
    }

    #[must_use]
    pub const fn is_fallen(&self) -> bool {
        self.states[ROW_FALLEN] & STATE_FALLEN != 0
    }
}
