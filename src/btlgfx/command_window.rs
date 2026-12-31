//! `command_window.c`: the small windows of the commands over the panel,
//! one for each member who may choose, and what all battle windows are
//! written with.

use crate::btlgfx::figures::MEMBERS;
use crate::btlgfx::menus::{
    GAUGES_WITH_NAMES, MEMBER_NAME_LETTERS, MENU_COMMANDS, PAGE_PANEL,
    TEXT_WHITE, WINDOW_ROWS, BattleMenu, MenusState,
};
use crate::data::tables::battle_gfx::{
    COMMAND_WINDOW_COLUMNS, COMMAND_WORDS_LETTERS, COMMAND_WORDS_ROWS, WindowFrameCells,
};

const WINDOW_CELLS: usize = COMMAND_WINDOW_COLUMNS;
const WINDOWS_APART: usize = 6;
const WORDS_TECHNIQUE: usize = 0;
const WORDS_COMBO: usize = 1;

/// `command_words`: the two headings over the command windows.
pub type CommandWordsTable = [[u8; COMMAND_WORDS_LETTERS]; COMMAND_WORDS_ROWS];

/// The tables that writing a command window needs.
pub struct CommandWindowContext<'a> {
    pub menus: &'a mut MenusState,
    pub command_words: &'a [CommandWordsTable],
    pub command_window_frame: &'a [[crate::video::picture::Cell; COMMAND_WINDOW_COLUMNS]],
    pub window_frames: &'a [WindowFrameCells],
}

/// `is_member`: whether a fighter number belongs to the party.
#[must_use]
pub const fn is_member(fighter: u8) -> bool {
    (fighter as usize) < MEMBERS
}

/// `words_for`: the second command is a technique, or a combination while
/// others may choose as well who could take part.
#[must_use]
fn words_for(menus: &MenusState, member: u8) -> usize {
    let menu = &menus.battle_menu;
    if menu.windows_open < 2
        || (!menus.has_pair_techniques[usize::from(member)]
            && !menus.has_triple_technique[usize::from(member)])
    {
        return WORDS_TECHNIQUE;
    }
    if !menus.magus_present || menu.windows_open == MEMBERS as u8 {
        return WORDS_COMBO;
    }
    if member != menus.magus_place
        && !menu
            .window_open
            .get(usize::from(menus.magus_place))
            .copied()
            .unwrap_or(false)
    {
        WORDS_COMBO
    } else {
        WORDS_TECHNIQUE
    }
}

/// `BattleGfxWriteCommands`: writes the text of a member's command window.
pub fn battle_gfx_write_commands(context: &mut CommandWindowContext<'_>, member: u8) {
    let words = words_for(context.menus, member);
    let Some(table) = context.command_words.get(words).copied() else {
        return;
    };
    for row in 0..WINDOW_ROWS {
        if let Some(letters) = table.get(row) {
            context.menus.window_letters(
                PAGE_PANEL,
                row,
                usize::from(member) * WINDOWS_APART,
                letters,
                WINDOW_CELLS,
                TEXT_WHITE,
            );
        }
    }
}

/// `BattleGfxDrawWindowFrame`: draws one open command window's frame.
/// Beside an open window on its left it leaves out its own left edge so
/// that the two share one.
pub fn battle_gfx_draw_window_frame(context: &mut CommandWindowContext<'_>, member: u8) {
    let member_usize = usize::from(member);
    let first = usize::from(
        member > 0
            && context
                .menus
                .battle_menu
                .window_open
                .get(member_usize - 1)
                .copied()
                .unwrap_or(false),
    );
    for row in 0..WINDOW_ROWS {
        let Some(source) = context.command_window_frame.get(row) else {
            continue;
        };
        for column in first..WINDOW_CELLS {
            if let Some(cell) = source.get(column)
                && let Some(destination) = context
                    .menus
                    .window_frame
                    .get_mut(row)
                    .and_then(|line| line.get_mut(member_usize * WINDOWS_APART + column))
            {
                *destination = *cell;
            }
        }
    }
}

/// `BattleGfxWhitenName`: turns a member's name in the panel white.
pub fn battle_gfx_whiten_name(menus: &mut MenusState, fighter: u8) {
    const NAME: usize = 13;
    const NAME_BEHIND_GAUGE: usize = 20;
    if !is_member(fighter) {
        return;
    }
    let column = if menus.battle_menu.gauges == GAUGES_WITH_NAMES {
        NAME_BEHIND_GAUGE
    } else {
        NAME
    };
    let member = usize::from(fighter);
    menus.window_colour(
        PAGE_PANEL,
        2 * member,
        column,
        MEMBER_NAME_LETTERS,
        TEXT_WHITE,
    );
    menus.window_colour(
        PAGE_PANEL,
        2 * member + 1,
        column,
        MEMBER_NAME_LETTERS,
        TEXT_WHITE,
    );
}

/// `BattleGfxPlaceCommandHand`: puts the hand beside the command chosen in
/// the active window, or takes it away while a target is picked.
pub fn battle_gfx_place_command_hand(menus: &mut MenusState) {
    let member = menus.battle_menu.active;
    let column = usize::from(member) * WINDOWS_APART;
    if is_member(member) {
        for command in 0..MENU_COMMANDS {
            menus.window_hand_away(PAGE_PANEL, command, column);
        }
        if menus.battle_menu.command_hand_redraw && !menus.battle_targets.picking {
            let command = usize::from(
                menus
                    .battle_menu
                    .command_hand
                    .get(usize::from(member))
                    .copied()
                    .unwrap_or(0),
            );
            menus.window_hand(PAGE_PANEL, command, column);
        }
    }
    menus.battle_menu.command_hand_redraw = false;
}

/// `BattleGfxDrawCommandWindows`: draws the frames of all open command
/// windows, marks the active member's name and puts the hand at the command.
pub fn battle_gfx_draw_command_windows(context: &mut CommandWindowContext<'_>) {
    for member in 0..MEMBERS {
        if context.menus.battle_menu.window_open[member] {
            battle_gfx_draw_window_frame(context, member as u8);
        }
    }
    let active = context.menus.battle_menu.active;
    battle_gfx_whiten_name(context.menus, active);
    context.menus.battle_menu.command_hand_redraw = true;
    battle_gfx_place_command_hand(context.menus);
}

/// `BattleGfxShowWindowFrame`: copies the frame's cells to the place where
/// a caller can show them.
pub fn battle_gfx_window_frame_put(context: &mut CommandWindowContext<'_>, frame: usize) {
    context.menus.window_frame_put(context.window_frames, frame);
}

/// `BattleGfxClearWindowLayer`: puts the panel's frame back.
pub fn battle_gfx_clear_window_layer(context: &mut CommandWindowContext<'_>) {
    context
        .menus
        .clear_window_layer(context.window_frames);
}

/// Small helper for callers that only have a menu and a frame table.
pub fn clear_window_layer(menus: &mut MenusState, window_frames: &[WindowFrameCells]) {
    menus.clear_window_layer(window_frames);
}

/// Helpers kept here mirror the C functions that are not tied to tables.
pub fn battle_menu_is_active(menu: &BattleMenu) -> bool {
    is_member(menu.active)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{FIELD_OVER_LETTERS, FRAME_PANEL, WINDOW_COLUMNS};
    use crate::data::tables::battle_gfx::COMMAND_WINDOW_COLUMNS;
    use crate::video::picture::Cell;

    fn fixture() -> (
        MenusState,
        Vec<CommandWordsTable>,
        Vec<[Cell; COMMAND_WINDOW_COLUMNS]>,
        Vec<WindowFrameCells>,
    ) {
        let mut words = vec![[[0u8; COMMAND_WORDS_LETTERS]; COMMAND_WORDS_ROWS]; 2];
        words[WORDS_TECHNIQUE][0][0] = 0x11;
        words[WORDS_COMBO][0][0] = 0x22;
        let mut frame = vec![[Cell::default(); COMMAND_WINDOW_COLUMNS]; COMMAND_WORDS_ROWS];
        frame[0][0].tile = 0x30;
        frame[0][1].tile = 0x31;
        let frames = vec![[[Cell::default(); WINDOW_COLUMNS]; WINDOW_ROWS]; 3];
        (MenusState::default(), words, frame, frames)
    }

    #[test]
    fn commands_write_words_and_frames() {
        let (mut menus, words, frame, frames) = fixture();
        menus.battle_menu.window_open[0] = true;
        menus.battle_menu.window_open[1] = true;
        menus.battle_menu.active = 0;
        menus.battle_menu.windows_open = 2;
        let mut context = CommandWindowContext {
            menus: &mut menus,
            command_words: &words,
            command_window_frame: &frame,
            window_frames: &frames,
        };
        battle_gfx_write_commands(&mut context, 0);
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][0][0].tile,
            FIELD_OVER_LETTERS + 0x11
        );
        battle_gfx_draw_window_frame(&mut context, 1);
        assert_eq!(context.menus.window_frame[0][WINDOWS_APART].tile, 0);
        assert_eq!(context.menus.window_frame[0][WINDOWS_APART + 1].tile, 0x31);
        context.menus.has_pair_techniques[0] = true;
        context.menus.battle_menu.windows_open = 3;
        context.menus.magus_present = true;
        context.menus.magus_place = 2;
        battle_gfx_write_commands(&mut context, 0);
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][0][0].tile,
            FIELD_OVER_LETTERS + 0x22
        );
        context.menus.battle_menu.command_hand_redraw = true;
        battle_gfx_place_command_hand(context.menus);
        assert_eq!(
            context.menus.window_text[PAGE_PANEL][0][0].tile,
            FIELD_OVER_LETTERS + 0x60
        );
        battle_gfx_whiten_name(context.menus, 0);
        assert_eq!(context.menus.window_text[PAGE_PANEL][0][13].palette, TEXT_WHITE);
        battle_gfx_draw_command_windows(&mut context);
        assert!(!context.menus.battle_menu.command_hand_redraw);
        battle_gfx_window_frame_put(&mut context, FRAME_PANEL);
        assert_eq!(context.menus.window_frame[0][0].tile, 0);
        assert!(battle_menu_is_active(&context.menus.battle_menu));
    }
}
