//! `btlgfx_menus_state.c` and the menu state of `btlgfx_menus.h`: the
//! battle's windows, names, lists, targets, hands and message band.

use crate::btlgfx::figures::{FIGHTERS, MEMBERS};
use crate::btlgfx::numbers::NameRows;
use crate::data::tables::battle_gfx::WindowFrameCells;
use crate::video::picture::{Cell, Sprite};

pub const WINDOW_ROWS: usize = 6;
pub const WINDOW_COLUMNS: usize = 32;
pub const WINDOW_LIST_LINES: usize = WINDOW_ROWS / 2;
pub const WINDOW_PAGES: usize = 3;
pub const PAGE_PANEL: usize = 0;
pub const PAGE_TECHNIQUES: usize = 1;
pub const PAGE_ITEMS: usize = 2;
pub const FIELD_BATTLE_ROWS: usize = 160;
pub const FIELD_OVER_LETTERS: u16 = 0x100;
pub const MAP_ROW_TEXT: usize = FIELD_BATTLE_ROWS + 1;
pub const MAP_ROW_FRAME: usize = FIELD_BATTLE_ROWS + 16;
pub const MAP_ROW_MESSAGE: usize = FIELD_BATTLE_ROWS + 24;
pub const MAP_ROW_MESSAGE_FRAME: usize = FIELD_BATTLE_ROWS + 28;
pub const MAP_ROW_EMPTY: usize = FIELD_BATTLE_ROWS + 12;

pub const TEXT_WHITE: u8 = 2;
pub const TEXT_YELLOW: u8 = 3;
pub const TEXT_GREY: u8 = 3;
pub const LETTER_BLANK: u8 = 0xFF;
pub const LETTER_HAND: u8 = 0x60;
pub const LETTER_ZERO: u8 = 0x73;
pub const LETTER_ARROW: u8 = 0x7F;

pub const NAME_LETTERS_MOST: usize = 16;
pub const MEMBER_NAME_LETTERS: usize = 5;
pub const KIND_NAME_LETTERS: usize = 11;
pub const LISTED_KINDS: usize = 3;

pub const LEVEL_COMMANDS: u8 = 0;
pub const LEVEL_TECHNIQUES: u8 = 1;
pub const LEVEL_ITEMS: u8 = 2;
pub const COMMAND_ATTACK: u8 = 0;
pub const COMMAND_TECHNIQUE: u8 = 1;
pub const COMMAND_ITEM: u8 = 2;
pub const MENU_COMMANDS: usize = 3;
pub const GAUGES_NONE: u8 = 0;
pub const GAUGES_WITH_NAMES: u8 = 1;
pub const GAUGES_AT_THE_END: u8 = 2;
pub const WINDOW_NONE: u8 = 0xFF;
pub const WINDOW_DRAW_AGAIN: u8 = 0xFE;
pub const HELP_NONE: u8 = 0xFF;
pub const MARKER_SPRITES: usize = 4;
pub const MENU_SPRITES: usize = FIGHTERS + MARKER_SPRITES;
pub const TECHNIQUE_NONE: u8 = 0xFF;
pub const COST_NONE: u8 = 0xFF;
pub const TECHNIQUE_ENTRIES: usize = 20;
pub const SINGLE_ENTRIES: usize = 8;
pub const FIRST_PAIR_ENTRY: usize = 10;
pub const PAIR_ENTRIES: usize = 6;
pub const TRIPLE_ENTRY: usize = 18;
pub const BATTLE_ITEMS: usize = 256;
pub const MESSAGE_UPPER: u16 = FIELD_OVER_LETTERS;
pub const MESSAGE_LOWER: u16 = FIELD_OVER_LETTERS + 0x30;

pub const LINE_TECHNIQUE: u8 = 0;
pub const LINE_NOT_LEARNED: u8 = 1;
pub const LINE_PAIR_HEADING: u8 = 2;
pub const LINE_TRIPLE_HEADING: u8 = 3;
pub const LINE_EMPTY: u8 = 4;

pub const FRAME_PANEL: usize = 0;
pub const FRAME_TECHNIQUES: usize = 1;
pub const FRAME_ITEMS: usize = 2;

pub const LAST_ITEM_TOP: u8 = 0xFA;
pub const HAND_COLUMN: usize = 1;
pub const TECHNIQUES_APART: usize = 10;
pub const ITEMS_APART: usize = 14;

/// `ListPlace`: the hand's row in a window and the line at its top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListPlace {
    pub row: u8,
    pub top: u8,
}

/// `BattleMenu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleMenu {
    pub line: [u8; MEMBERS + 1],
    pub line_length: u8,
    pub window_open: [bool; MEMBERS],
    pub windows_open: u8,
    pub active: u8,
    pub drawn: u8,
    pub level: u8,
    pub put_aside: bool,
    pub level_kept: u8,
    pub panel_held: bool,
    pub quick_attack: bool,
    pub command_hand: [u8; MEMBERS],
    pub command_hand_redraw: bool,
    pub technique_hand: [ListPlace; MEMBERS],
    pub item_hand: ListPlace,
    pub item_hand_drawn: ListPlace,
    pub item_window_redraw: bool,
    pub frame_wanted: bool,
    pub techniques_checked: bool,
    pub technique: u8,
    pub item: u8,
    pub command_kept: [u8; MEMBERS],
    pub technique_place_kept: [ListPlace; MEMBERS],
    pub technique_kept: [u8; MEMBERS],
    pub keeps_command: bool,
    pub keeps_lists: bool,
    pub waits_in_lists: bool,
    pub explains: bool,
    pub gauges: u8,
    pub panel_turn: u8,
    pub low_life_blink: bool,
    pub turn_waits: bool,
}

impl Default for BattleMenu {
    fn default() -> Self {
        Self {
            line: [0; MEMBERS + 1],
            line_length: 0,
            window_open: [false; MEMBERS],
            windows_open: 0,
            active: 0,
            drawn: 0,
            level: 0,
            put_aside: false,
            level_kept: 0,
            panel_held: false,
            quick_attack: false,
            command_hand: [0; MEMBERS],
            command_hand_redraw: false,
            technique_hand: [ListPlace::default(); MEMBERS],
            item_hand: ListPlace::default(),
            item_hand_drawn: ListPlace::default(),
            item_window_redraw: false,
            frame_wanted: false,
            techniques_checked: false,
            technique: 0,
            item: 0,
            command_kept: [0; MEMBERS],
            technique_place_kept: [ListPlace::default(); MEMBERS],
            technique_kept: [0; MEMBERS],
            keeps_command: false,
            keeps_lists: false,
            waits_in_lists: false,
            explains: false,
            gauges: 0,
            panel_turn: 0,
            low_life_blink: false,
            turn_waits: false,
        }
    }
}

/// `BattleButtons`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleButtons {
    pub held: u16,
    pub presses: u16,
    pub repeat: u8,
}

/// `TechniqueListEntry`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechniqueListEntry {
    pub line: u8,
    pub entry: u8,
}

/// `BattleTargets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleTargets {
    pub picking: bool,
    pub one_only: bool,
    pub whole_group: bool,
    pub nobody: bool,
    pub kind: u8,
    pub shows_panel: bool,
    pub order: u8,
    pub member: u8,
    pub hand: u8,
    pub found: [u8; FIGHTERS + 1],
    pub shown: [u8; FIGHTERS + 1],
    pub changed: bool,
    pub named: u8,
    pub framed: u8,
    pub target_hands_turn: u8,
}

impl Default for BattleTargets {
    fn default() -> Self {
        Self {
            picking: false,
            one_only: false,
            whole_group: false,
            nobody: false,
            kind: 0,
            shows_panel: false,
            order: 0,
            member: 0,
            hand: 0,
            found: [0xFF; FIGHTERS + 1],
            shown: [0xFF; FIGHTERS + 1],
            changed: false,
            named: 0,
            framed: 0,
            target_hands_turn: 0,
        }
    }
}

/// `BattleMessages`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleMessages {
    pub speech_shown: bool,
    pub speech_line: u8,
    pub subject: u8,
    pub timed: bool,
    pub countdown: u8,
    pub message_shown: bool,
}

/// `SkillParam` style entry from `TechniqueEntry` in `battle/fighters.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TechniqueEntry {
    pub number: u8,
    pub reach: u8,
    pub unusable: bool,
    pub costs: [u8; MEMBERS],
    pub partners: [u8; 2],
}

impl Default for TechniqueEntry {
    fn default() -> Self {
        Self {
            number: TECHNIQUE_NONE,
            reach: 0,
            unusable: false,
            costs: [COST_NONE; MEMBERS],
            partners: [0xFF; 2],
        }
    }
}

/// `BattleItem`: a place in the battle's bag list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleItem {
    pub item: u8,
    pub reach: u8,
    pub unusable: bool,
    pub count: u8,
    pub users: u8,
}

/// The menu state in `btlgfx_menus_state.c`.
#[derive(Clone, Debug, PartialEq)]
pub struct MenusState {
    pub window_text: [[[Cell; WINDOW_COLUMNS]; WINDOW_ROWS]; WINDOW_PAGES],
    pub window_frame: [[Cell; WINDOW_COLUMNS]; WINDOW_ROWS],
    pub member_name_rows: [NameRows; MEMBERS],
    pub kind_name_rows: [NameRows; LISTED_KINDS],
    pub listed_kinds: [u8; LISTED_KINDS],
    pub listed_kind_counts: [u8; LISTED_KINDS],
    pub battle_menu: BattleMenu,
    pub battle_buttons: BattleButtons,
    pub escape_held_frames: u16,
    pub escape_tried: bool,
    pub no_escape: bool,
    pub technique_list: [[TechniqueListEntry; TECHNIQUE_ENTRIES]; MEMBERS],
    pub technique_list_length: [u8; MEMBERS],
    pub has_pair_techniques: [bool; MEMBERS],
    pub has_triple_technique: [bool; MEMBERS],
    pub magus_present: bool,
    pub magus_place: u8,
    pub battle_targets: BattleTargets,
    pub menu_sprites: [Sprite; MENU_SPRITES],
    pub menu_sprite_count: u8,
    pub message_band: BattleMessages,
    pub technique_menu: [[TechniqueEntry; TECHNIQUE_ENTRIES]; MEMBERS],
    pub battle_items: [BattleItem; BATTLE_ITEMS],
}

impl Default for MenusState {
    fn default() -> Self {
        Self {
            window_text: [[[Cell::default(); WINDOW_COLUMNS]; WINDOW_ROWS]; WINDOW_PAGES],
            window_frame: [[Cell::default(); WINDOW_COLUMNS]; WINDOW_ROWS],
            member_name_rows: [NameRows::default(); MEMBERS],
            kind_name_rows: [NameRows::default(); LISTED_KINDS],
            listed_kinds: [0; LISTED_KINDS],
            listed_kind_counts: [0; LISTED_KINDS],
            battle_menu: BattleMenu::default(),
            battle_buttons: BattleButtons::default(),
            escape_held_frames: 0,
            escape_tried: false,
            no_escape: false,
            technique_list: [[TechniqueListEntry::default(); TECHNIQUE_ENTRIES]; MEMBERS],
            technique_list_length: [0; MEMBERS],
            has_pair_techniques: [false; MEMBERS],
            has_triple_technique: [false; MEMBERS],
            magus_present: false,
            magus_place: 0,
            battle_targets: BattleTargets::default(),
            menu_sprites: [Sprite::default(); MENU_SPRITES],
            menu_sprite_count: 0,
            message_band: BattleMessages::default(),
            technique_menu: [[TechniqueEntry::default(); TECHNIQUE_ENTRIES]; MEMBERS],
            battle_items: [BattleItem::default(); BATTLE_ITEMS],
        }
    }
}

#[must_use]
pub fn text_cell(letter: u8, colour: u8) -> Cell {
    Cell {
        tile: FIELD_OVER_LETTERS + u16::from(letter),
        palette: colour,
        priority: 1,
        ..Cell::default()
    }
}

impl MenusState {
    pub fn put_letter(&mut self, page: usize, row: usize, column: usize, letter: u8, colour: u8) {
        if let Some(slot) = self
            .window_text
            .get_mut(page)
            .and_then(|page| page.get_mut(row))
            .and_then(|line| line.get_mut(column))
        {
            *slot = text_cell(letter, colour);
        }
    }

    pub fn window_page_clear(&mut self, page: usize) {
        for row in 0..WINDOW_ROWS {
            for column in 0..WINDOW_COLUMNS {
                self.put_letter(page, row, column, LETTER_BLANK, TEXT_WHITE);
            }
        }
    }

    pub fn window_letters(
        &mut self,
        page: usize,
        row: usize,
        column: usize,
        letters: &[u8],
        count: usize,
        colour: u8,
    ) {
        for (n, &letter) in letters.iter().take(count).enumerate() {
            self.put_letter(page, row, column + n, letter, colour);
        }
    }

    pub fn window_name(
        &mut self,
        page: usize,
        line: usize,
        column: usize,
        name: &NameRows,
        count: usize,
        colour: u8,
    ) {
        self.window_letters(page, 2 * line, column, &name.marks, count, colour);
        self.window_letters(page, 2 * line + 1, column, &name.letters, count, colour);
    }

    pub fn window_colour(
        &mut self,
        page: usize,
        row: usize,
        column: usize,
        count: usize,
        colour: u8,
    ) {
        for n in 0..count {
            if let Some(cell) = self
                .window_text
                .get_mut(page)
                .and_then(|page| page.get_mut(row))
                .and_then(|line| line.get_mut(column + n))
            {
                cell.palette = colour;
            }
        }
    }

    pub fn window_hand(&mut self, page: usize, line: usize, column: usize) {
        for part in 0..4usize {
            self.put_letter(
                page,
                2 * line + part / 2,
                column + part % 2,
                LETTER_HAND + part as u8,
                TEXT_WHITE,
            );
        }
    }

    pub fn window_hand_away(&mut self, page: usize, line: usize, column: usize) {
        for part in 0..4usize {
            self.put_letter(
                page,
                2 * line + part / 2,
                column + part % 2,
                LETTER_BLANK,
                TEXT_WHITE,
            );
        }
    }

    pub fn window_frame_put(&mut self, window_frames: &[WindowFrameCells], frame: usize) {
        if let Some(cells) = window_frames.get(frame).copied() {
            self.window_frame = cells;
        }
    }

    /// `BattleGfxClearWindowLayer`: puts the panel's frame back.
    pub fn clear_window_layer(&mut self, window_frames: &[WindowFrameCells]) {
        if let Some(cells) = window_frames.get(FRAME_PANEL).copied() {
            self.window_frame = cells;
        }
    }

    pub fn first_open_window(&self) -> u8 {
        for (member, &open) in self.battle_menu.window_open.iter().enumerate() {
            if open {
                return member as u8;
            }
        }
        0xFF
    }

    #[must_use]
    pub fn list_columns(japanese: bool) -> usize {
        if japanese { 2 } else { 1 }
    }

    #[must_use]
    pub const fn list_rows_in_view(japanese: bool) -> usize {
        WINDOW_LIST_LINES * if japanese { 2 } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_pages_names_and_frames_are_written() {
        let mut menus = MenusState::default();
        menus.window_page_clear(PAGE_PANEL);
        menus.put_letter(PAGE_PANEL, 0, 3, 0x42, TEXT_YELLOW);
        let cell = menus.window_text[PAGE_PANEL][0][3];
        assert_eq!(cell.tile, FIELD_OVER_LETTERS + 0x42);
        assert_eq!(cell.palette, TEXT_YELLOW);
        assert_eq!(cell.priority, 1);
        let name = NameRows {
            letters: [1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            marks: [4, 5, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        };
        menus.window_name(PAGE_PANEL, 1, 0, &name, 3, TEXT_WHITE);
        assert_eq!(menus.window_text[PAGE_PANEL][2][1].tile, FIELD_OVER_LETTERS + 5);
        assert_eq!(menus.window_text[PAGE_PANEL][3][2].tile, FIELD_OVER_LETTERS + 3);
        menus.window_hand(PAGE_PANEL, 0, 0);
        assert_eq!(
            menus.window_text[PAGE_PANEL][0][0].tile,
            FIELD_OVER_LETTERS + u16::from(LETTER_HAND)
        );
        menus.window_hand_away(PAGE_PANEL, 0, 0);
        assert_eq!(
            menus.window_text[PAGE_PANEL][0][0].tile,
            FIELD_OVER_LETTERS + u16::from(LETTER_BLANK)
        );
        let mut frames = vec![[[Cell::default(); WINDOW_COLUMNS]; WINDOW_ROWS]; 3];
        frames[FRAME_PANEL][0][0].tile = 9;
        frames[FRAME_ITEMS][0][0].tile = 11;
        menus.window_frame_put(&frames, FRAME_ITEMS);
        assert_eq!(menus.window_frame[0][0].tile, 11);
        menus.clear_window_layer(&frames);
        assert_eq!(menus.window_frame[0][0].tile, 9);
        menus.battle_menu.window_open[1] = true;
        assert_eq!(menus.first_open_window(), 1);
    }
}
