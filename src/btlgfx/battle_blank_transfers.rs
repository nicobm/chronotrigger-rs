//! `battle_blank_transfers.c`: the battle's windows into the maps that the
//! picture shows, and the map operations that other modules ask of.

use crate::btlgfx::menus::{
    FIELD_BATTLE_ROWS, MAP_ROW_FRAME, MAP_ROW_TEXT, WINDOW_COLUMNS, WINDOW_PAGES,
    WINDOW_ROWS, MenusState,
};
use crate::video::lines::Cell;

/// Where the battle writes the window cells of the picture's maps.
pub trait BattleMapHost {
    fn battle_text_put(&mut self, row: usize, column: usize, cell: Cell);
    fn map_put(&mut self, layer: usize, column: usize, row: usize, cell: Cell);
}

/// `BattleGfxShowWindowText`: shows one of the windows' three pages of
/// text: the panel, the techniques or the items.
pub fn battle_gfx_show_window_text<H: BattleMapHost + ?Sized>(
    menus: &MenusState,
    host: &mut H,
    page: usize,
) {
    for row in 0..WINDOW_ROWS {
        for column in 0..WINDOW_COLUMNS {
            let cell = menus
                .window_text
                .get(page)
                .and_then(|page| page.get(row))
                .and_then(|line| line.get(column))
                .copied()
                .unwrap_or_default();
            host.battle_text_put(MAP_ROW_TEXT - FIELD_BATTLE_ROWS + row, column, cell);
        }
    }
}

/// `BattleGfxBlankTransfers`: shows the windows' frame as it is now.
pub fn battle_gfx_show_window_frame<H: BattleMapHost + ?Sized>(
    menus: &MenusState,
    host: &mut H,
) {
    for (row, line) in menus.window_frame.iter().enumerate() {
        for (column, &cell) in line.iter().enumerate() {
            host.map_put(0, column, MAP_ROW_FRAME + row, cell);
        }
    }
}

/// Keep the page count visible for callers that iterate the window pages.
pub const WINDOW_PAGE_COUNT: usize = WINDOW_PAGES;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{FIELD_OVER_LETTERS, PAGE_PANEL};
    use crate::btlgfx::menus::text_cell;

    #[derive(Default)]
    struct Maps {
        texts: Vec<(usize, usize, Cell)>,
        maps: Vec<(usize, usize, usize, Cell)>,
    }

    impl BattleMapHost for Maps {
        fn battle_text_put(&mut self, row: usize, column: usize, cell: Cell) {
            self.texts.push((row, column, cell));
        }
        fn map_put(&mut self, layer: usize, column: usize, row: usize, cell: Cell) {
            self.maps.push((layer, column, row, cell));
        }
    }

    #[test]
    fn text_and_frame_cells_are_transferred() {
        let mut menus = MenusState::default();
        menus.window_text[PAGE_PANEL][0][0] = text_cell(0x41, 2);
        menus.window_frame[0][0].tile = 9;
        let mut maps = Maps::default();
        battle_gfx_show_window_text(&menus, &mut maps, PAGE_PANEL);
        assert_eq!(maps.texts.len(), WINDOW_ROWS * WINDOW_COLUMNS);
        assert_eq!(maps.texts[0].0, 1);
        assert_eq!(maps.texts[0].1, 0);
        assert_eq!(maps.texts[0].2.tile, FIELD_OVER_LETTERS + 0x41);
        battle_gfx_show_window_frame(&menus, &mut maps);
        assert_eq!(maps.maps.len(), WINDOW_ROWS * WINDOW_COLUMNS);
        assert_eq!(maps.maps[0].2, MAP_ROW_FRAME);
        assert_eq!(maps.maps[0].3.tile, 9);
        assert_eq!(WINDOW_PAGE_COUNT, 3);
    }
}
