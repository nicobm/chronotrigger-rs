//! `menu_draw.c`: what the menu shows at its present level: the panel
//! with the command windows, or the window of the techniques with what the
//! one at the hand would cost.

use crate::btlgfx::command_window::{
    CommandWordsTable, battle_gfx_place_command_hand,
};
use crate::btlgfx::figures::{FIGHTER_NONE, MEMBERS};
use crate::btlgfx::menus::{
    COST_NONE, FRAME_TECHNIQUES, HAND_COLUMN, HELP_NONE, LETTER_BLANK, LETTER_ZERO,
    LEVEL_COMMANDS, LEVEL_TECHNIQUES, LINE_TECHNIQUE, PAGE_PANEL, PAGE_TECHNIQUES,
    TECHNIQUES_APART, TECHNIQUE_ENTRIES, TECHNIQUE_NONE, TEXT_WHITE, WINDOW_ROWS,
    MenusState, TechniqueEntry,
};
use crate::runtime::battle::BattleGfxState;
use crate::system::game::Game;
use std::ops::{Deref, DerefMut};
use crate::btlgfx::numbers::{battle_gfx_blank_zeros, battle_gfx_two_digits};
use crate::btlgfx::party_panel::{
    PartyPanelContext, battle_gfx_draw_panel, battle_gfx_refresh_panel,
};
use crate::btlgfx::tech_list::{
    TechListContext, battle_gfx_build_tech_list, battle_gfx_check_techs,
    battle_gfx_clear_tech_hand,
};
use crate::data::tables::battle_gfx::{
    COMMAND_WINDOW_COLUMNS, TECHNIQUE_SIDE_LETTERS,
    TechniqueHeading, WindowFrameCells,
};
use crate::data::tables::text::NAME_ROW;

const SIDE_COLUMN: usize = 21;
const SIDE_CELLS: usize = TECHNIQUE_SIDE_LETTERS;
const POINTS_COLUMN: usize = 24;
const STROKE_COLUMN: usize = 27;
const COST_COLUMN: usize = 29;

/// What drawing a menu asks of the rest of the battle's display.
pub trait MenuDrawHost {
    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize);
    fn show_window_frame(&mut self, gfx: &mut BattleGfxState);
    fn tech_help(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &crate::battle::state::BattleState,
        game: &Game,
        technique: u8,
    );
}

/// The state and tables that drawing the menu needs.
pub struct MenuDrawContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a crate::battle::state::BattleState,
    pub game: &'a Game,
    pub command_words: &'a [CommandWordsTable],
    pub command_window_frame: &'a [[crate::video::picture::Cell; COMMAND_WINDOW_COLUMNS]],
    pub window_frames: &'a [WindowFrameCells],
    pub technique_window_side: &'a [[u8; TECHNIQUE_SIDE_LETTERS]],
    pub technique_names: &'a [[u8; NAME_ROW]],
    pub technique_headings: &'a [TechniqueHeading],
    pub weapon_items: &'a [u8; MEMBERS],
    pub japanese: bool,
    pub host: &'a mut dyn MenuDrawHost,
}

impl Deref for MenuDrawContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for MenuDrawContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `technique_at_hand`: the active member's technique at the hand.
#[must_use]
pub fn technique_at_hand(menus: &MenusState) -> Option<TechniqueEntry> {
    let active = usize::from(menus.battle_menu.active);
    let technique = usize::from(menus.battle_menu.technique);
    if active >= MEMBERS || technique >= TECHNIQUE_ENTRIES {
        return None;
    }
    menus
        .technique_menu
        .get(active)
        .and_then(|menu| menu.get(technique))
        .copied()
}

fn find_technique_at_hand(menus: &mut MenusState, japanese: bool) {
    let active = usize::from(menus.battle_menu.active);
    let hand = menus
        .battle_menu
        .technique_hand
        .get(active)
        .copied()
        .unwrap_or_default();
    let line = usize::from(hand.top) * MenusState::list_columns(japanese) + usize::from(hand.row);
    menus.battle_menu.technique = TECHNIQUE_NONE;
    if line < TECHNIQUE_ENTRIES
        && menus
            .technique_list
            .get(active)
            .and_then(|list| list.get(line))
            .is_some_and(|entry| entry.line == LINE_TECHNIQUE)
        && let Some(entry) = menus
            .technique_list
            .get(active)
            .and_then(|list| list.get(line))
    {
        menus.battle_menu.technique = entry.entry;
    }
}

/// "MP", and in each member's line the magic points that are there.
fn put_side(context: &mut MenuDrawContext<'_>) {
    for row in 0..WINDOW_ROWS {
        if let Some(side) = context.technique_window_side.get(row) {
            context.menus.window_letters(
                PAGE_TECHNIQUES,
                row,
                SIDE_COLUMN,
                side,
                SIDE_CELLS,
                TEXT_WHITE,
            );
        }
    }
    for member in 0..MEMBERS {
        let row = 2 * member + 1;
        if !context.figures.present[member] {
            context.menus.put_letter(
                PAGE_TECHNIQUES,
                row,
                STROKE_COLUMN,
                LETTER_BLANK,
                TEXT_WHITE,
            );
            continue;
        }
        let mut points = battle_gfx_two_digits(context.battle.fighters.fighters[member].mp);
        battle_gfx_blank_zeros(&mut points);
        context.menus.window_letters(
            PAGE_TECHNIQUES,
            row,
            POINTS_COLUMN,
            &points.digits[2..],
            2,
            TEXT_WHITE,
        );
    }
}

/// Beside them what the technique at the hand takes from each.
fn put_costs(context: &mut MenuDrawContext<'_>, technique: Option<TechniqueEntry>) {
    let Some(technique) = technique else {
        return;
    };
    for (member, &cost) in technique.costs.iter().enumerate().take(MEMBERS) {
        if cost == COST_NONE {
            continue;
        }
        let mut letters = battle_gfx_two_digits(u16::from(cost));
        if letters.digits[2] == LETTER_ZERO {
            letters.digits[2] = letters.digits[3];
            letters.digits[3] = LETTER_BLANK;
        }
        context.menus.window_letters(
            PAGE_TECHNIQUES,
            2 * member + 1,
            COST_COLUMN,
            &letters.digits[2..],
            2,
            TEXT_WHITE,
        );
    }
}

fn draw_commands(context: &mut MenuDrawContext<'_>) {
    if context.menus.battle_menu.active != context.menus.battle_menu.drawn {
        context.menus.battle_menu.drawn = context.menus.battle_menu.active;
        context.gfx.menus.clear_window_layer(context.window_frames);
        let mut panel = PartyPanelContext {
            menus: &mut context.gfx.menus,
            figures: &context.gfx.figures,
            fighters: &context.battle.fighters,
            command_words: context.command_words,
            command_window_frame: context.command_window_frame,
            window_frames: context.window_frames,
            japanese: context.japanese,
        };
        battle_gfx_draw_panel(&mut panel);
    } else {
        let mut panel = PartyPanelContext {
            menus: &mut context.gfx.menus,
            figures: &context.gfx.figures,
            fighters: &context.battle.fighters,
            command_words: context.command_words,
            command_window_frame: context.command_window_frame,
            window_frames: context.window_frames,
            japanese: context.japanese,
        };
        battle_gfx_refresh_panel(&mut panel);
        if context.menus.battle_menu.command_hand_redraw {
            battle_gfx_place_command_hand(&mut context.gfx.menus);
        }
    }
    if context.menus.battle_menu.active == FIGHTER_NONE {
        context.gfx.menus.clear_window_layer(context.window_frames);
    }
    context.host.show_window_text(context.gfx, PAGE_PANEL);
    context.host.show_window_frame(context.gfx);
}

fn draw_techniques(context: &mut MenuDrawContext<'_>) {
    let active = usize::from(context.menus.battle_menu.active);
    let row = usize::from(
        context
            .menus
            .battle_menu
            .technique_hand
            .get(active)
            .map_or(0, |place| place.row),
    );
    {
        let mut tech = TechListContext {
            menus: &mut context.gfx.menus,
            figures: &context.gfx.figures,
            fighters: &context.battle.fighters,
            technique_names: context.technique_names,
            technique_headings: context.technique_headings,
            weapon_items: context.weapon_items,
            japanese: context.japanese,
        };
        battle_gfx_build_tech_list(&mut tech);
        battle_gfx_check_techs(&mut tech);
    }
    find_technique_at_hand(&mut context.gfx.menus, context.japanese);
    put_side(context);
    let technique = technique_at_hand(&context.gfx.menus);
    put_costs(context, technique);
    battle_gfx_clear_tech_hand(&mut context.gfx.menus, context.japanese);
    let columns = MenusState::list_columns(context.japanese);
    if !context.menus.battle_targets.picking && row < MenusState::list_rows_in_view(context.japanese) {
        context.menus.window_hand(
            PAGE_TECHNIQUES,
            row / columns,
            HAND_COLUMN + row % columns * TECHNIQUES_APART,
        );
    }
    if context.menus.battle_menu.explains {
        let subject = technique.map_or(HELP_NONE, |technique| technique.number);
        context.host.tech_help(context.gfx, context.battle, context.game, subject);
    }
    context.host.show_window_text(context.gfx, PAGE_TECHNIQUES);
    if context.menus.battle_menu.frame_wanted {
        context.gfx.menus.window_frame_put(context.window_frames, FRAME_TECHNIQUES);
        context.menus.battle_menu.frame_wanted = false;
    }
}

/// `BattleGfxDrawMenu`: draws what the menu shows at its present level.
pub fn battle_gfx_draw_menu(context: &mut MenuDrawContext<'_>) {
    if context.menus.battle_menu.level == LEVEL_COMMANDS {
        draw_commands(context);
    } else if context.menus.battle_menu.level == LEVEL_TECHNIQUES
        && crate::btlgfx::command_window::is_member(context.menus.battle_menu.active)
    {
        draw_techniques(context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::battle_gfx::TECHNIQUE_SIDE_ROWS;
    use crate::video::picture::Cell;

    #[derive(Default)]
    struct Host {
        texts: Vec<usize>,
        frames: usize,
        helps: Vec<u8>,
    }

    impl MenuDrawHost for Host {
        fn show_window_text(&mut self, _gfx: &mut BattleGfxState, page: usize) {
            self.texts.push(page);
        }
        fn show_window_frame(&mut self, _gfx: &mut BattleGfxState) {
            self.frames += 1;
        }
        fn tech_help(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &crate::battle::state::BattleState,
            _game: &Game,
            technique: u8,
        ) {
            self.helps.push(technique);
        }
    }

    #[test]
    fn menu_draws_commands_and_techniques() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.menus.battle_menu.active = 0;
        gfx.menus.battle_menu.drawn = 1;
        gfx.menus.battle_menu.window_open[0] = true;
        gfx.menus.battle_menu.windows_open = 1;
        gfx.menus.listed_kind_counts[0] = 1;
        gfx.figures.present[0] = true;
        let mut battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        let words = vec![[[0u8; 7]; 6]; 2];
        let frame = vec![[Cell::default(); COMMAND_WINDOW_COLUMNS]; 6];
        let frames = vec![[[Cell::default(); 32]; 6]; 3];
        let side = [[0u8; TECHNIQUE_SIDE_LETTERS]; TECHNIQUE_SIDE_ROWS];
        let names = vec![[0u8; NAME_ROW]; 2];
        let headings = vec![TechniqueHeading::default(); 2];
        let weapons = [0u8; MEMBERS];
        let mut host = Host::default();
        {
            let mut context = MenuDrawContext {
                gfx: &mut gfx,
                battle: &battle,
                game: &game,
                command_words: &words,
                command_window_frame: &frame,
                window_frames: &frames,
                technique_window_side: &side,
                technique_names: &names,
                technique_headings: &headings,
                weapon_items: &weapons,
                japanese: false,
                host: &mut host,
            };
            battle_gfx_draw_menu(&mut context);
        }
        assert_eq!(host.texts, vec![PAGE_PANEL]);
        assert_eq!(host.frames, 1);
        {
            let menus = &mut gfx.menus;
            let battle = &mut battle;
            let _ = battle;
            let _ = menus;
        }
        gfx.menus.battle_menu.level = LEVEL_TECHNIQUES;
        gfx.menus.battle_menu.explains = true;
        gfx.menus.battle_menu.frame_wanted = true;
        gfx.menus.battle_menu.technique_hand[0].row = 0;
        gfx.menus.technique_menu[0][0].number = 4;
        gfx.menus.technique_list[0][0] = crate::btlgfx::menus::TechniqueListEntry {
            line: LINE_TECHNIQUE,
            entry: 0,
        };
        gfx.menus.technique_list_length[0] = 1;
        let mut host2 = Host::default();
        {
            let mut context2 = MenuDrawContext {
                gfx: &mut gfx,
                battle: &battle,
                game: &game,
                command_words: &words,
                command_window_frame: &frame,
                window_frames: &frames,
                technique_window_side: &side,
                technique_names: &names,
                technique_headings: &headings,
                weapon_items: &weapons,
                japanese: false,
                host: &mut host2,
            };
            battle_gfx_draw_menu(&mut context2);
        }
        assert_eq!(host2.helps, vec![4]);
        assert_eq!(gfx.menus.battle_menu.technique, 0);
        assert!(!gfx.menus.battle_menu.frame_wanted);
        assert_eq!(host2.texts, vec![PAGE_TECHNIQUES]);
        assert!(technique_at_hand(&gfx.menus).is_some());
    }
}
