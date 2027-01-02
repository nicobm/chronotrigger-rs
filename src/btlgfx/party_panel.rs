//! `party_panel.c`: the panel of a battle: the party's names, hit points,
//! magic points and gauges, and the names of the enemies.

use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::command_window::{
    CommandWindowContext, CommandWordsTable, battle_gfx_draw_command_windows,
    battle_gfx_whiten_name, battle_gfx_write_commands, is_member,
};
use crate::btlgfx::figures::{MEMBERS, FigureMotionState};
use crate::btlgfx::menus::{
    GAUGES_AT_THE_END, GAUGES_NONE, GAUGES_WITH_NAMES, KIND_NAME_LETTERS,
    LEVEL_COMMANDS, LISTED_KINDS, MEMBER_NAME_LETTERS, PAGE_PANEL, TEXT_WHITE,
    TEXT_YELLOW, WINDOW_DRAW_AGAIN, MenusState,
};
use crate::btlgfx::numbers::{
    battle_gfx_blank_zeros, battle_gfx_three_digits, battle_gfx_two_digits,
};
use crate::data::tables::battle_gfx::{COMMAND_WINDOW_COLUMNS, WindowFrameCells};
use crate::data::tables::items::Abilities;

const LETTER_GAUGE_LEFT: u8 = 0x5D;
const LETTER_GAUGE_RIGHT: u8 = 0x5E;
const LETTER_SIGN: u8 = 0x5F;
const LETTER_H: u8 = 0x64;
const LETTER_M: u8 = 0x65;
const LETTER_P: u8 = 0x66;
const LETTER_GAUGE_EMPTY: u8 = 0x67;
const HP_CELLS: usize = 3;
const SIGN_AT: usize = HP_CELLS;
const MOST_AT: usize = HP_CELLS + 1;
const MP_CELLS: usize = 2;
const GAUGE_CELLS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PanelColumns {
    name: usize,
    hp_heading: usize,
    mp_heading: usize,
    hp: usize,
    mp: usize,
    gauge: usize,
}

const COLUMNS_BY_GAUGES: [PanelColumns; 3] = [
    PanelColumns {
        name: 13,
        hp_heading: 20,
        mp_heading: 29,
        hp: 20,
        mp: 29,
        gauge: 0,
    },
    PanelColumns {
        name: 20,
        hp_heading: 13,
        mp_heading: 17,
        hp: 13,
        mp: 17,
        gauge: 25,
    },
    PanelColumns {
        name: 13,
        hp_heading: 19,
        mp_heading: 23,
        hp: 19,
        mp: 23,
        gauge: 25,
    },
];

/// The state and tables that drawing the panel needs.
pub struct PartyPanelContext<'a> {
    pub menus: &'a mut MenusState,
    pub figures: &'a FigureMotionState,
    pub fighters: &'a FightersState,
    pub command_words: &'a [CommandWordsTable],
    pub command_window_frame: &'a [[crate::video::picture::Cell; COMMAND_WINDOW_COLUMNS]],
    pub window_frames: &'a [WindowFrameCells],
    pub japanese: bool,
}

fn panel_columns(gauges: u8) -> &'static PanelColumns {
    COLUMNS_BY_GAUGES
        .get(usize::from(gauges))
        .unwrap_or(&COLUMNS_BY_GAUGES[0])
}

fn put(context: &mut PartyPanelContext<'_>, row: usize, column: usize, letter: u8, colour: u8) {
    context
        .menus
        .put_letter(PAGE_PANEL, row, column, letter, colour);
}

fn put_headings(context: &mut PartyPanelContext<'_>) {
    let at = *panel_columns(context.menus.battle_menu.gauges);
    put(context, 0, at.hp_heading, LETTER_H, TEXT_WHITE);
    put(context, 0, at.hp_heading + 1, LETTER_P, TEXT_WHITE);
    put(context, 0, at.mp_heading, LETTER_M, TEXT_WHITE);
    put(context, 0, at.mp_heading + 1, LETTER_P, TEXT_WHITE);
}

fn danger_colour(fighter: &crate::btlgfx::battle_state::Fighter, blink: bool) -> u8 {
    let low = fighter.hp <= fighter.hp_most / 8 && blink;
    if fighter.hp == 0 || low {
        TEXT_YELLOW
    } else {
        TEXT_WHITE
    }
}

fn put_three_digits(
    context: &mut PartyPanelContext<'_>,
    row: usize,
    column: usize,
    number: u16,
    colour: u8,
) {
    let mut letters = battle_gfx_three_digits(number);
    battle_gfx_blank_zeros(&mut letters);
    context
        .menus
        .window_letters(PAGE_PANEL, row, column, &letters.digits[1..], HP_CELLS, colour);
}

/// `put_points`: a member's hit points and magic points.
fn put_points(context: &mut PartyPanelContext<'_>, member: usize) {
    let fighter = context.fighters.fighters[member];
    let at = *panel_columns(context.menus.battle_menu.gauges);
    let row = 2 * member + 1;
    let colour = danger_colour(&fighter, context.menus.battle_menu.low_life_blink);
    let mut magic = battle_gfx_two_digits(fighter.mp);
    put_three_digits(context, row, at.hp, fighter.hp, colour);
    if context.menus.battle_menu.gauges == GAUGES_NONE {
        let sign = if context.japanese { 0xED } else { 0xE0 };
        put(context, row, at.hp + SIGN_AT, sign, colour);
        put_three_digits(context, row, at.hp + MOST_AT, fighter.hp_most, colour);
    } else {
        put(context, row, at.hp + SIGN_AT, LETTER_SIGN, colour);
    }
    battle_gfx_blank_zeros(&mut magic);
    context
        .menus
        .window_letters(PAGE_PANEL, row, at.mp, &magic.digits[2..], MP_CELLS, colour);
}

/// `BattleGfxDrawGauge`: draws a member's gauge: four cells that fill as
/// the member's turn comes nearer.
fn battle_gfx_draw_gauge(context: &mut PartyPanelContext<'_>, member: usize) {
    const STEPS: usize = 32;
    const CELL_STEPS: usize = STEPS / GAUGE_CELLS;
    let wait = usize::from(context.fighters.gauge_wait_shown[member]);
    let length = usize::from(context.fighters.gauge_length_shown[member]);
    let empty = (wait * 256)
        .checked_div(length)
        .map_or(0, |part| part / CELL_STEPS);
    let mut steps = STEPS.saturating_sub(empty);
    let colour = if wait != 0 { TEXT_YELLOW } else { TEXT_WHITE };
    let gauge = panel_columns(context.menus.battle_menu.gauges).gauge;
    for cell in 0..GAUGE_CELLS {
        let full = steps.min(CELL_STEPS);
        put(
            context,
            2 * member + 1,
            gauge + 1 + cell,
            LETTER_GAUGE_EMPTY + full as u8,
            colour,
        );
        steps -= full;
    }
}

fn put_member(context: &mut PartyPanelContext<'_>, member: usize) {
    let at = *panel_columns(context.menus.battle_menu.gauges);
    let name = context.menus.member_name_rows[member];
    context
        .menus
        .window_name(PAGE_PANEL, member, at.name, &name, MEMBER_NAME_LETTERS, TEXT_YELLOW);
    put_points(context, member);
    if context.menus.battle_menu.gauges != GAUGES_NONE {
        put(context, 2 * member + 1, at.gauge, LETTER_GAUGE_LEFT, TEXT_WHITE);
        put(
            context,
            2 * member + 1,
            at.gauge + 1 + GAUGE_CELLS,
            LETTER_GAUGE_RIGHT,
            TEXT_WHITE,
        );
        battle_gfx_draw_gauge(context, member);
    }
}

/// `put_enemy_names`: the names of up to three kinds of enemies.
fn put_enemy_names(context: &mut PartyPanelContext<'_>) {
    const COLUMN: usize = 1;
    let mut line = 0;
    for n in 0..LISTED_KINDS {
        if context.menus.listed_kind_counts[n] != 0 {
            let name = context.menus.kind_name_rows[n];
            let count = if context.japanese { 8 } else { KIND_NAME_LETTERS };
            context.menus.window_name(
                PAGE_PANEL,
                line,
                COLUMN,
                &name,
                count,
                TEXT_WHITE,
            );
            line += 1;
        }
    }
}

/// `BattleGfxDrawPanel`: draws the whole panel.
pub fn battle_gfx_draw_panel(context: &mut PartyPanelContext<'_>) {
    context.menus.window_page_clear(PAGE_PANEL);
    put_headings(context);
    for member in 0..MEMBERS {
        if context.figures.present[member] {
            put_member(context, member);
        }
    }
    put_enemy_names(context);
    if context.menus.battle_menu.windows_open == 0 {
        return;
    }
    if context.menus.battle_menu.put_aside {
        let shown = context.menus.battle_targets.shown[0];
        if shown != context.menus.battle_targets.framed {
            context.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
            battle_gfx_whiten_name(context.menus, shown);
        }
        return;
    }
    if context.menus.battle_menu.level != LEVEL_COMMANDS {
        return;
    }
    let active = context.menus.battle_menu.active;
    if !is_member(active)
        || !context
            .menus
            .battle_menu
            .window_open
            .get(usize::from(active))
            .copied()
            .unwrap_or(false)
    {
        context.menus.battle_menu.active = context.menus.first_open_window();
    }
    for member in 0..MEMBERS {
        if context.menus.battle_menu.window_open[member] {
            let mut command_context = CommandWindowContext {
                menus: &mut *context.menus,
                command_words: context.command_words,
                command_window_frame: context.command_window_frame,
                window_frames: context.window_frames,
            };
            battle_gfx_write_commands(&mut command_context, member as u8);
        }
    }
    let mut command_context = CommandWindowContext {
        menus: &mut *context.menus,
        command_words: context.command_words,
        command_window_frame: context.command_window_frame,
        window_frames: context.window_frames,
    };
    battle_gfx_draw_command_windows(&mut command_context);
}

/// `BattleGfxRefreshPanel`: brings the points of one member and all the
/// gauges up to date.
pub fn battle_gfx_refresh_panel(context: &mut PartyPanelContext<'_>) {
    let covered = context.menus.battle_menu.window_open[MEMBERS - 1]
        && !context.menus.battle_menu.panel_held
        && context.menus.battle_menu.gauges == GAUGES_WITH_NAMES;
    if !covered {
        let turn = context.menus.battle_menu.panel_turn;
        context.menus.battle_menu.panel_turn = if turn >= (MEMBERS - 1) as u8 {
            0
        } else {
            turn + 1
        };
        let next = usize::from(context.menus.battle_menu.panel_turn);
        // The original returned here when this member was not there, before
        // drawing the gauges, so all of them stood still on that turn.
        if !context.figures.present[next] {
            return;
        }
        put_points(context, next);
    }
    if context.menus.battle_menu.gauges != GAUGES_NONE {
        for member in 0..MEMBERS {
            if context.figures.present[member] {
                battle_gfx_draw_gauge(context, member);
            }
        }
    }
}

/// One heading constant used by tests.
pub const PANEL_GAUGE_STYLES: [u8; 3] = [GAUGES_NONE, GAUGES_WITH_NAMES, GAUGES_AT_THE_END];

/// Make the `Abilities` import part of the public type context.
pub type PanelAbilities = Abilities;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::FIELD_OVER_LETTERS;
    use crate::video::picture::Cell;

    type Fixture = (
        MenusState,
        FigureMotionState,
        FightersState,
        Vec<CommandWordsTable>,
        Vec<[Cell; COMMAND_WINDOW_COLUMNS]>,
        Vec<WindowFrameCells>,
    );

    fn fixture() -> Fixture {
        let mut menus = MenusState::default();
        menus.battle_menu.gauges = GAUGES_NONE;
        menus.listed_kind_counts[0] = 2;
        menus.listed_kinds[0] = 1;
        menus.kind_name_rows[0].letters[0] = 0x41;
        let mut figures = FigureMotionState::default();
        figures.present[0] = true;
        figures.present[1] = true;
        let mut fighters = FightersState::default();
        fighters.fighters[0].hp = 120;
        fighters.fighters[0].hp_most = 200;
        fighters.fighters[0].mp = 45;
        fighters.gauge_wait_shown[0] = 10;
        fighters.gauge_length_shown[0] = 20;
        let words = vec![[[0u8; 7]; 6]; 2];
        let frame = vec![[Cell::default(); COMMAND_WINDOW_COLUMNS]; 6];
        let frames = vec![[[Cell::default(); 32]; 6]; 3];
        (menus, figures, fighters, words, frame, frames)
    }

    #[test]
    fn panel_shows_points_names_and_gauges() {
        let (mut menus, figures, fighters, words, frame, frames) = fixture();
        let mut context = PartyPanelContext {
            menus: &mut menus,
            figures: &figures,
            fighters: &fighters,
            command_words: &words,
            command_window_frame: &frame,
            window_frames: &frames,
            japanese: false,
        };
        battle_gfx_draw_panel(&mut context);
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][0][20].tile,
            FIELD_OVER_LETTERS + u16::from(LETTER_H)
        );
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][1][20].tile,
            FIELD_OVER_LETTERS + 0x74
        );
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][1][1].tile,
            FIELD_OVER_LETTERS + 0x41
        );
        context.menus.battle_menu.gauges = GAUGES_WITH_NAMES;
        context.menus.battle_menu.window_open[0] = true;
        context.menus.battle_menu.windows_open = 1;
        context.menus.battle_menu.active = 0;
        context.menus.battle_menu.panel_turn = 0xFF;
        battle_gfx_draw_panel(&mut context);
        battle_gfx_refresh_panel(&mut context);
        assert_eq!(context.menus.battle_menu.panel_turn, 0);
        assert_eq!(PANEL_GAUGE_STYLES.len(), 3);
    }
}
