//! Battle rules state shared with the battle display: the typed replacement
//! for the globals of `battle/*.h` and `battle_clearing.c`.

use crate::btlgfx::action_actors::BattleAction;
use crate::btlgfx::battle_state::{FightersState, Fighter};
use crate::btlgfx::fighter_questions::PlaceAsked;
use crate::btlgfx::figures::{ENEMIES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS};
use crate::btlgfx::menus::{BATTLE_ITEMS, BattleItem, TECHNIQUE_ENTRIES, TechniqueEntry};
use crate::btlgfx::script_numbers::ShownPoints;
use crate::btlgfx::target_shapes::SearchArea;
use crate::data::tables::items::STEPS;

pub use crate::btlgfx::battle_state::{
    CRONO, GEAR_ROWS, GUARD_ROWS, KIND_LOOK_1, LUCCA, MARK_NEAR_DEATH, MARLE, ROW_AILMENTS,
    ROW_FALLEN, ROW_HELP, STATE_ASLEEP, STATE_FALLEN, STATE_ROWS, WHO_NONE,
};

pub const STATE_STOPPED: u8 = 0x80;
pub const STATE_POISONED: u8 = 0x40;
pub const STATE_SLOW: u8 = 0x20;
pub const STATE_BLEEDS: u8 = 0x10;
pub const STATE_LOCKED: u8 = 0x08;
pub const STATE_BLIND: u8 = 0x01;
pub const STATE_CONFUSED: u8 = 0x04;
pub const STATE_NIMBLE: u8 = 0x40;
pub const STATE_HASTE: u8 = 0x80;
pub const STATE_BERSERK: u8 = 0x80;
pub const STATE_SHIELD: u8 = 0x40;
pub const STATE_GAINS_MP: u8 = 0x20;
pub const STATE_STRONGER_HALF: u8 = 0x08;
pub const STATE_BARRIER: u8 = 0x04;
pub const STATE_STRONGER_QUARTER: u8 = 0x02;
pub const AILMENTS_CANNOT_ACT: u8 = STATE_STOPPED | STATE_CONFUSED | STATE_ASLEEP;
pub const GUARD_COMES_BACK: u8 = 0x80;
pub const ROW_HOLDS: usize = 2;
pub const ROW_BARRIERS: usize = 4;
pub const KIND_HARD_TO_FELL: u8 = 0x80;
pub const KIND_HIDES_LIFE: u8 = 0x02;
pub const MARK_LEARNS_NOTHING: u8 = 0x10;
pub const ELEMENTS: usize = 4;
pub const ELEMENT_USUAL: u32 = 4;
pub const ELEMENT_FIGURE: u8 = 0x3F;
pub const ELEMENT_WEAKER: u8 = 0x40;
pub const ELEMENT_DOES_GOOD: u8 = 0x80;

pub const FIELD_STATES: u8 = 0;
pub const FIELD_GUARDS: u8 = 5;
pub const FIELD_GEAR_STATES: u8 = 8;
pub const FIELD_WEAPON: u8 = 10;
pub const FIELD_POWER: u8 = 11;
pub const FIELD_STAMINA: u8 = 12;
pub const FIELD_SPEED: u8 = 13;
pub const FIELD_MAGIC: u8 = 14;
pub const FIELD_ACCURACY: u8 = 15;
pub const FIELD_EVASION: u8 = 16;
pub const FIELD_MAGIC_DEFENCE: u8 = 17;
pub const FIELD_ATTACK: u8 = 18;
pub const FIELD_DEFENCE: u8 = 19;
pub const FIELD_ELEMENTS: u8 = 20;
pub const FIELD_LEVEL: u8 = 24;
pub const FIELD_NONE: u8 = 0xFF;

pub const TIMERS: usize = 10;
pub const TIMER_STOP: usize = 0;
pub const TIMER_POISON: usize = 1;
pub const TIMER_SLOW: usize = 2;
pub const TIMER_HASTE: usize = 3;
pub const TIMER_NIMBLE: usize = 4;
pub const TIMER_SHIELD: usize = 5;
pub const TIMER_BLEEDS: usize = 6;
pub const TIMER_GAINS_MP: usize = 7;
pub const TIMER_BARRIER: usize = 8;
pub const TIMER_TURN: usize = 9;
pub const CLOCK_ROUNDS: u8 = 10;
pub const LONGEST_WAIT: u8 = 0xFF;

pub const PART_NONE: u16 = 0xFFFF;
pub const NO_SCRIPT_ACTION: u16 = 0xFFFF;
pub const MOST_DAMAGE: u32 = 9999;
pub const MOST_DEFENCE: u32 = 255;
pub const MOST_HIT_POINTS: u32 = 999;
pub const MOST_MAGIC_POINTS: u32 = 99;
pub const MOST_FIGURE: u32 = 99;
pub const MOST_SPEED: u32 = 16;
pub const MOST_EVASION: u32 = 255;
pub const MOST_EXPERIENCE: u32 = 9_999_999;

pub const SETUP_SHOW: u8 = 0x20;

pub const ACTION_NOTHING: u8 = 0;
pub const ACTION_ATTACK: u8 = 1;
pub const ACTION_TECHNIQUE: u8 = 2;
pub const ACTION_ITEM: u8 = 3;

pub const MENU_NONE: u8 = 0;
pub const MENU_WAITS: u8 = 0x01;
pub const MENU_OPEN: u8 = 0x81;
pub const MENU_ANSWERED: u8 = 0x41;

pub const ORDER_NONE: u8 = 0;
pub const ORDER_ATTACK: u8 = 0x80;
pub const ORDER_TECHNIQUE: u8 = 0x20;
pub const ORDER_ITEM: u8 = 0x40;

pub const MOVE_NONE: u8 = 0x00;
pub const MOVE_STANDS: u8 = 0x04;
pub const MOVE_UP: u8 = 0x11;
pub const MOVE_DOWN: u8 = 0x12;
pub const MOVE_RIGHT: u8 = 0x13;
pub const MOVE_LEFT: u8 = 0x14;
pub const MOVE_DOWN_RIGHT: u8 = 0x15;
pub const MOVE_DOWN_LEFT: u8 = 0x16;
pub const MOVE_UP_LEFT: u8 = 0x17;
pub const MOVE_UP_RIGHT: u8 = 0x18;
pub const MOVE_TO_MIDDLE: u8 = 0x19;

pub const SCRIPT_HOLDS: u8 = 0;
pub const SCRIPT_FAILS: u8 = 1;
pub const SCRIPT_NOTHING_TO_DO: u8 = 2;

pub const SCRIPT_STRIKES: u8 = 0;
pub const SCRIPT_SHOWS: u8 = 1;
pub const SCRIPT_GOES_ON: u8 = 2;

pub const THEFT_NONE: u8 = 0;
pub const THEFT_MISSED: u8 = 1;
pub const THEFT_NOTHING_LEFT: u8 = 2;
pub const THEFT_ITEM: u8 = 3;

pub const POINTS_NONE: u8 = 0;
pub const POINTS_HP_GAIN: u8 = 1;
pub const POINTS_MP_GAIN: u8 = 2;
pub const POINTS_HP_LOSS: u8 = 3;
pub const POINTS_MP_LOSS: u8 = 4;
pub const POINTS_MISS: u8 = 5;
pub const RESULT_PAGES: usize = 4;
pub const SHOWN_PAGES: usize = crate::btlgfx::script_numbers::SHOWN_PAGES;

pub const MESSAGE_EXPERIENCE: u8 = 0;
pub const MESSAGE_POINTS: u8 = 1;
pub const MESSAGE_MONEY: u8 = 2;
pub const MESSAGE_ITEM: u8 = 3;
pub const MESSAGE_LEVEL: u8 = 4;
pub const MESSAGE_TECHNIQUE: u8 = 5;
pub const MESSAGE_PAIR_TECHNIQUE: u8 = 6;
pub const MESSAGE_TRIPLE_TECHNIQUE: u8 = 7;
pub const MESSAGE_FLED: u8 = 8;
pub const MESSAGE_CAME_BACK: u8 = 9;
pub const MESSAGE_NOTHING_TO_STEAL: u8 = 13;

pub const PLAIN_TECHNIQUES: u8 = 117;

/// `FighterField`: a mutable byte of a fighter's record selected by the data tables.
pub fn fighter_field(fighter: &mut Fighter, field: u8) -> Option<&mut u8> {
    match field {
        0..=4 => fighter.states.get_mut(usize::from(field)),
        5..=7 => fighter.guards.get_mut(usize::from(field - FIELD_GUARDS)),
        8..=9 => fighter.gear_states.get_mut(usize::from(field - FIELD_GEAR_STATES)),
        FIELD_WEAPON => Some(&mut fighter.weapon),
        FIELD_POWER => Some(&mut fighter.now.power),
        FIELD_STAMINA => Some(&mut fighter.now.stamina),
        FIELD_SPEED => Some(&mut fighter.now.speed),
        FIELD_MAGIC => Some(&mut fighter.now.magic),
        FIELD_ACCURACY => Some(&mut fighter.now.accuracy),
        FIELD_EVASION => Some(&mut fighter.now.evasion),
        FIELD_MAGIC_DEFENCE => Some(&mut fighter.now.magic_defence),
        FIELD_ATTACK => Some(&mut fighter.attack),
        FIELD_DEFENCE => Some(&mut fighter.defence),
        20..=23 => fighter.elements.get_mut(usize::from(field - FIELD_ELEMENTS)),
        FIELD_LEVEL => Some(&mut fighter.level),
        _ => None,
    }
}

/// Read-only `fighter_field` counterpart for calculations.
pub fn fighter_field_value(fighter: &Fighter, field: u8) -> Option<u8> {
    match field {
        0..=4 => fighter.states.get(usize::from(field)).copied(),
        5..=7 => fighter.guards.get(usize::from(field - FIELD_GUARDS)).copied(),
        8..=9 => fighter.gear_states.get(usize::from(field - FIELD_GEAR_STATES)).copied(),
        FIELD_WEAPON => Some(fighter.weapon),
        FIELD_POWER => Some(fighter.now.power),
        FIELD_STAMINA => Some(fighter.now.stamina),
        FIELD_SPEED => Some(fighter.now.speed),
        FIELD_MAGIC => Some(fighter.now.magic),
        FIELD_ACCURACY => Some(fighter.now.accuracy),
        FIELD_EVASION => Some(fighter.now.evasion),
        FIELD_MAGIC_DEFENCE => Some(fighter.now.magic_defence),
        FIELD_ATTACK => Some(fighter.attack),
        FIELD_DEFENCE => Some(fighter.defence),
        20..=23 => fighter.elements.get(usize::from(field - FIELD_ELEMENTS)).copied(),
        FIELD_LEVEL => Some(fighter.level),
        _ => None,
    }
}

pub fn is_member(fighter: u8) -> bool {
    fighter < MEMBERS as u8
}

pub fn is_enemy(fighter: u8) -> bool {
    fighter >= FIRST_ENEMY as u8 && fighter < FIGHTERS as u8
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyTurn {
    pub ready: bool,
    pub result: u8,
    pub part_begun: u16,
    pub next_action: u16,
    pub target: u8,
    pub counter: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetList {
    pub fighters: [u8; FIGHTERS],
    pub count: u8,
}

impl Default for TargetList {
    fn default() -> Self {
        Self::new()
    }
}

impl TargetList {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fighters: [FIGHTER_NONE; FIGHTERS],
            count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackNote {
    pub attacker: u8,
    pub kind: u8,
    pub number: u8,
    pub elements: u8,
    pub special: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointChange {
    pub loss: i32,
    pub of_magic: bool,
    pub without_effect: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterClock {
    pub length: u8,
    pub left: u8,
    pub rounds: u8,
    pub runs: bool,
    pub ran_out: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spoils {
    pub experience: u32,
    pub money: u32,
    pub technique_points: u32,
    pub items: [u8; 6],
    pub tells_experience: bool,
    pub tells_points: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberNews {
    pub levels: u8,
    pub techniques: [u8; 8],
    pub technique_count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedNews {
    pub techniques: [u8; 111],
    pub count: u8,
}

impl Default for SharedNews {
    fn default() -> Self {
        Self {
            techniques: [0; 111],
            count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageValues {
    pub numbers: [u32; 2],
    pub item: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attack {
    pub actor: u8,
    pub target: u8,
    pub step: crate::data::tables::items::AttackStep,
    pub effect: u8,
    pub note: AttackNote,
    pub part: u8,
    pub page: u8,
    pub points: u32,
    pub whole: u32,
    pub misses: bool,
    pub does_good: bool,
}

/// The rules-only half of the battle state; [`crate::btlgfx::battle_state::FightersState`]
/// holds the records and lists the display shares.
#[derive(Clone, Debug, PartialEq)]
pub struct BattleState {
    pub fighters: FightersState,
    pub who_takes_part: [u8; FIGHTERS],
    pub who_stands: [u8; FIGHTERS],
    pub member_place_of: [u8; 7],
    pub enemy_kept_back: [bool; ENEMIES],
    pub enemy_gone: [bool; ENEMIES],
    pub fighter_stand_in: [u8; FIGHTERS],
    pub party_all_down: bool,
    pub turn_actor: u8,
    pub turn_kind: u8,
    pub turn_action: u8,
    pub chosen_target: u8,
    pub turn_targets: TargetList,
    pub chosen_targets: TargetList,
    pub action_failed: bool,
    pub fighters_struck: TargetList,
    pub turn_attacker: u8,
    pub answers_due: bool,
    pub party_may_answer: bool,
    pub last_attack_notes: [AttackNote; FIGHTERS],
    pub confusion_seen: [bool; FIGHTERS],
    pub theft_outcome: u8,
    pub stolen_item: u8,
    pub robbed_item_left: [bool; ENEMIES],
    pub dropped_item_left: [bool; ENEMIES],
    pub critical_struck: bool,
    pub barriers_passed: bool,
    pub point_changes: [[PointChange; FIGHTERS]; STEPS],
    pub enemy_turns: [EnemyTurn; ENEMIES],
    pub script_enemy: u8,
    pub script_result: u8,
    pub script_answer: u16,
    pub script_next_step: u8,
    pub member_ready: [bool; MEMBERS],
    pub spoils: Spoils,
    pub money_for_experience: bool,
    pub member_news: [MemberNews; MEMBERS],
    pub pair_news: SharedNews,
    pub triple_news: SharedNews,
    pub battle_action: BattleAction,
    pub shown_points: [[ShownPoints; FIGHTERS]; SHOWN_PAGES],
    pub message_values: MessageValues,
    pub clocks: [[FighterClock; FIGHTERS]; TIMERS],
    pub timer_places: [u8; TIMERS],
    pub timer_found: [bool; TIMERS],
    pub draw_place: u8,
    pub aside_place: u8,
    pub fighter_order_drawn: [u8; FIGHTERS],
    pub fighters_counted: u8,
    pub enemy_order_drawn: [u8; ENEMIES],
    pub place_asked: PlaceAsked,
    pub search_area: SearchArea,
    pub technique_menu: [[TechniqueEntry; TECHNIQUE_ENTRIES]; MEMBERS],
    pub battle_items: [BattleItem; BATTLE_ITEMS],
    pub party_weapons: [BattleItem; MEMBERS],
    pub usual_most_points: [u16; MEMBERS],
}

impl Default for BattleState {
    fn default() -> Self {
        Self {
            fighters: FightersState::default(),
            who_takes_part: [WHO_NONE; FIGHTERS],
            who_stands: [WHO_NONE; FIGHTERS],
            member_place_of: [FIGHTER_NONE; 7],
            enemy_kept_back: [false; ENEMIES],
            enemy_gone: [false; ENEMIES],
            fighter_stand_in: [0; FIGHTERS],
            party_all_down: false,
            turn_actor: 0,
            turn_kind: ACTION_NOTHING,
            turn_action: 0,
            chosen_target: FIGHTER_NONE,
            turn_targets: TargetList::new(),
            chosen_targets: TargetList::new(),
            action_failed: false,
            fighters_struck: TargetList::new(),
            turn_attacker: 0,
            answers_due: false,
            party_may_answer: false,
            last_attack_notes: [AttackNote::default(); FIGHTERS],
            confusion_seen: [false; FIGHTERS],
            theft_outcome: THEFT_NONE,
            stolen_item: 0,
            robbed_item_left: [false; ENEMIES],
            dropped_item_left: [false; ENEMIES],
            critical_struck: false,
            barriers_passed: false,
            point_changes: [[PointChange::default(); FIGHTERS]; STEPS],
            enemy_turns: [EnemyTurn {
                part_begun: PART_NONE,
                next_action: NO_SCRIPT_ACTION,
                target: FIGHTER_NONE,
                ..EnemyTurn::default()
            }; ENEMIES],
            script_enemy: 0,
            script_result: SCRIPT_HOLDS,
            script_answer: 0,
            script_next_step: SCRIPT_GOES_ON,
            member_ready: [false; MEMBERS],
            spoils: Spoils::default(),
            money_for_experience: false,
            member_news: [MemberNews::default(); MEMBERS],
            pair_news: SharedNews::default(),
            triple_news: SharedNews::default(),
            battle_action: BattleAction::default(),
            shown_points: [[ShownPoints::default(); FIGHTERS]; SHOWN_PAGES],
            message_values: MessageValues::default(),
            clocks: [[FighterClock::default(); FIGHTERS]; TIMERS],
            timer_places: [0; TIMERS],
            timer_found: [false; TIMERS],
            draw_place: 0,
            aside_place: 0,
            fighter_order_drawn: [FIGHTER_NONE; FIGHTERS],
            fighters_counted: 0,
            enemy_order_drawn: [FIGHTER_NONE; ENEMIES],
            place_asked: PlaceAsked::default(),
            search_area: SearchArea::default(),
            technique_menu: [[TechniqueEntry::default(); TECHNIQUE_ENTRIES]; MEMBERS],
            battle_items: [BattleItem::default(); BATTLE_ITEMS],
            party_weapons: [BattleItem::default(); MEMBERS],
            usual_most_points: [0; MEMBERS],
        }
    }
}

impl BattleState {
    /// `BattleClearResults`.
    pub fn clear_results(&mut self) {
        self.point_changes = [[PointChange::default(); FIGHTERS]; STEPS];
    }

    /// `BattleClearShownResults`.
    pub fn clear_shown_results(&mut self) {
        self.shown_points = [[ShownPoints::default(); FIGHTERS]; SHOWN_PAGES];
    }

    /// `BattleClearCommandLists`.
    pub fn clear_command_lists(&mut self) {
        self.technique_menu =
            [[TechniqueEntry::default(); TECHNIQUE_ENTRIES]; MEMBERS];
    }

    /// `BattleClearMemory`.
    pub fn clear_memory(&mut self) {
        self.enemy_kept_back = [false; ENEMIES];
        self.enemy_gone = [false; ENEMIES];
        self.party_all_down = false;
        self.turn_actor = 0;
        self.turn_kind = ACTION_NOTHING;
        self.turn_action = 0;
        self.action_failed = false;
        self.turn_attacker = 0;
        self.answers_due = false;
        self.party_may_answer = false;
        self.last_attack_notes = [AttackNote::default(); FIGHTERS];
        self.confusion_seen = [false; FIGHTERS];
        self.theft_outcome = THEFT_NONE;
        self.stolen_item = 0;
        self.robbed_item_left = [false; ENEMIES];
        self.dropped_item_left = [false; ENEMIES];
        self.critical_struck = false;
        self.barriers_passed = false;
        self.script_enemy = 0;
        self.script_result = SCRIPT_HOLDS;
        self.script_answer = 0;
        self.script_next_step = SCRIPT_GOES_ON;
        self.member_ready = [false; MEMBERS];
        self.spoils = Spoils::default();
        self.money_for_experience = false;
        self.member_news = [MemberNews::default(); MEMBERS];
        self.pair_news = SharedNews::default();
        self.triple_news = SharedNews::default();
        self.battle_action = BattleAction::default();
        self.fighters.any_enemy_falls = false;
        self.fighters.enemy_falls = [false; ENEMIES];
        self.fighters.fighter_wanted_moves = [0; FIGHTERS];
        self.fighters.enemy_aims = [FIGHTER_NONE; ENEMIES];
        self.fighters.member_techs_locked = [false; MEMBERS];
        self.fighters.item_won_waits = [false; MEMBERS];
        self.fighters.items_won = [BattleItem::default(); MEMBERS];
        self.fighters.stands_watching = [false; FIGHTERS];
        self.fighters.escape_effort = 0;
        self.fighters.battle_waits = false;
        self.fighters.defeat_shown = false;
        self.fighters.battle_frames = 0;
        self.clear_results();
        self.clear_shown_results();
        self.turn_targets = TargetList::new();
        self.chosen_targets = TargetList::new();
        self.fighters_struck = TargetList::new();
        self.chosen_target = FIGHTER_NONE;
        self.battle_action.partners = [FIGHTER_NONE; 2];
        self.enemy_turns = [EnemyTurn {
            part_begun: PART_NONE,
            next_action: NO_SCRIPT_ACTION,
            target: FIGHTER_NONE,
            ..EnemyTurn::default()
        }; ENEMIES];
        for order in &mut self.fighters.member_orders {
            order.partners = [FIGHTER_NONE; 2];
        }
        self.fighters.command_queue = [FIGHTER_NONE; MEMBERS + 1];
        self.fighters.command_queue_length = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_memory_restores_complete_battle_baseline() {
        let mut state = BattleState::default();
        state.enemy_kept_back[0] = true;
        state.enemy_gone[1] = true;
        state.party_all_down = true;
        state.turn_actor = 4;
        state.answers_due = true;
        state.critical_struck = true;
        state.script_enemy = 2;
        state.member_ready[0] = true;
        state.spoils.experience = 10;
        state.fighters.enemy_falls[1] = true;
        state.fighters.any_enemy_falls = true;
        state.fighters.battle_frames = 99;
        state.clocks[TIMER_TURN][0].left = 5;
        state.clocks[TIMER_TURN][0].runs = true;
        state.point_changes[0][0].loss = 12;
        state.shown_points[0][0].points = 12;
        state.technique_menu[0][0].number = 5;
        state.clear_memory();
        assert!(!state.enemy_kept_back[0]);
        assert!(!state.enemy_gone[1]);
        assert!(!state.party_all_down);
        assert_eq!(state.turn_actor, 0);
        assert!(!state.answers_due);
        assert!(!state.critical_struck);
        assert_eq!(state.script_enemy, 0);
        assert!(!state.member_ready[0]);
        assert_eq!(state.spoils.experience, 0);
        assert!(!state.fighters.any_enemy_falls);
        assert_eq!(state.fighters.battle_frames, 0);
        assert_eq!(state.clocks[TIMER_TURN][0].left, 5);
        assert_eq!(state.point_changes[0][0].loss, 0);
        assert_eq!(state.shown_points[0][0].points, 0);
        assert_eq!(state.chosen_target, FIGHTER_NONE);
        assert_eq!(state.enemy_turns[0].part_begun, PART_NONE);
        assert_eq!(state.enemy_turns[0].target, FIGHTER_NONE);
        assert_eq!(state.fighters.command_queue, [FIGHTER_NONE; MEMBERS + 1]);
        assert_eq!(state.battle_action.partners, [FIGHTER_NONE; 2]);

        assert_eq!(state.technique_menu[0][0].number, 5);
        state.clear_command_lists();
        assert_eq!(state.technique_menu[0][0].number, 0xFF);
        state.technique_menu[0][0].number = 7;
        state.clear_command_lists();
        assert_eq!(state.technique_menu[0][0].number, 0xFF);
        assert_eq!(state.technique_menu[0][0].partners, [FIGHTER_NONE; 2]);
    }
}
