//! `battle_start_vram.c`: the art that every battle has, and its windows as
//! they are at first.

use crate::btlgfx::art::{
    BattleArt, BATTLE_SPRITE_TILES, COMMON_TILES, EFFECT_LAYER_TILES_COUNT,
    EFFECT_LAYER_LETTERS, EFFECT_TILES,
};
use crate::btlgfx::battle_blank_transfers::{
    BattleMapHost, battle_gfx_show_window_frame,
};
use crate::btlgfx::menus::{
    FIELD_BATTLE_ROWS, FIELD_OVER_LETTERS, LETTER_BLANK, MAP_ROW_MESSAGE,
    MAP_ROW_MESSAGE_FRAME, MESSAGE_LOWER, MESSAGE_UPPER, MenusState, PAGE_PANEL,
    TEXT_WHITE, WINDOW_COLUMNS, WINDOW_ROWS, text_cell,
};
use crate::data::tables::battle_gfx::{
    BATTLE_COMMON_TILES, BATTLE_LETTERS, MESSAGE_COLUMNS, WindowFrameCells,
};
use crate::video::lines::{Cell, Tile};
use crate::video::picture::{TileSetId, VideoResources};

/// The tables that loading the battle's start VRAM needs.
pub struct StartVramTables<'a> {
    pub battle_font: &'a [Tile],
    pub battle_common_tiles: &'a [Tile],
    pub window_frames: &'a [WindowFrameCells],
    pub message_frame: &'a [[Cell; MESSAGE_COLUMNS]],
}

fn tiles_write(
    resources: &mut VideoResources,
    tiles: TileSetId,
    first: u32,
    source: &[Tile],
    count: usize,
) {
    let mut written = 0u32;
    for (offset, tile) in source.iter().take(count).enumerate() {
        let index = first.saturating_add(offset as u32);
        if let Some(target) = resources.tile_at(tiles, index) {
            *target = *tile;
            written = written.saturating_add(1);
        }
    }
    if written != 0 {
        resources.tiles_changed(tiles, first, written);
    }
}

/// `BattleGfxLoadLetters`: loads the font into both sets of layer 3.
pub fn battle_gfx_load_letters(
    resources: &mut VideoResources,
    field_over_tiles: TileSetId,
    effect_layer_tiles: TileSetId,
    battle_font: &[Tile],
) {
    tiles_write(
        resources,
        field_over_tiles,
        FIELD_OVER_LETTERS as u32,
        battle_font,
        BATTLE_LETTERS,
    );
    tiles_write(
        resources,
        effect_layer_tiles,
        EFFECT_LAYER_LETTERS,
        battle_font,
        BATTLE_LETTERS,
    );
}

/// The band's letters are tiles of their own, which the text program draws:
/// these cells show them.
fn make_band<H: BattleMapHost + ?Sized>(
    host: &mut H,
    message_frame: &[[Cell; MESSAGE_COLUMNS]],
) {
    const UPPER_ROW: usize = MAP_ROW_MESSAGE - FIELD_BATTLE_ROWS + 1;
    const LOWER_ROW: usize = UPPER_ROW + 1;
    for column in 0..MESSAGE_COLUMNS {
        host.battle_text_put(
            UPPER_ROW,
            column,
            text_cell((MESSAGE_UPPER - FIELD_OVER_LETTERS) as u8 + column as u8, TEXT_WHITE),
        );
        host.battle_text_put(
            LOWER_ROW,
            column,
            text_cell((MESSAGE_LOWER - FIELD_OVER_LETTERS) as u8 + column as u8, TEXT_WHITE),
        );
        for row in 0..3 {
            let cell = message_frame
                .get(row)
                .and_then(|line| line.get(column))
                .copied()
                .unwrap_or_default();
            host.map_put(0, column, MAP_ROW_MESSAGE_FRAME + row, cell);
        }
    }
}

/// `BattleGfxClearWindows`: all pages blank, the panel's frame and the band's.
pub fn battle_gfx_clear_windows(
    menus: &mut MenusState,
    window_frames: &[WindowFrameCells],
    message_frame: &[[Cell; MESSAGE_COLUMNS]],
    host: &mut dyn BattleMapHost,
) {
    const ROWS: usize = 32;
    let blank = text_cell(LETTER_BLANK, TEXT_WHITE);
    let panel_frame = window_frames.first();
    for column in 0..WINDOW_COLUMNS {
        for row in 0..ROWS {
            host.battle_text_put(row, column, blank);
            host.map_put(0, column, FIELD_BATTLE_ROWS + row, Cell::default());
        }
        for row in 0..WINDOW_ROWS {
            for page in menus.window_text.iter_mut() {
                page[row][column] = blank;
            }
            menus.window_frame[row][column] = panel_frame
                .and_then(|frame| frame.get(row))
                .and_then(|line| line.get(column))
                .copied()
                .unwrap_or_default();
        }
    }
    make_band(host, message_frame);
    battle_gfx_show_window_frame(menus, host);
    let _ = PAGE_PANEL;
}

/// `BattleGfxStartVram`: loads the art that every battle needs.
pub fn battle_gfx_start_vram(
    resources: &mut VideoResources,
    art: BattleArt,
    field_over_tiles: TileSetId,
    tables: &StartVramTables<'_>,
) {
    resources.tiles_clear(art.sprite_tiles, 0, BATTLE_SPRITE_TILES);
    tiles_write(
        resources,
        art.sprite_tiles,
        COMMON_TILES,
        tables.battle_common_tiles,
        BATTLE_COMMON_TILES,
    );
    tiles_write(
        resources,
        art.sprite_tiles,
        EFFECT_TILES,
        tables.battle_common_tiles,
        BATTLE_COMMON_TILES,
    );
    resources.tiles_clear(art.effect_layer_tiles, 0, EFFECT_LAYER_TILES_COUNT);
    battle_gfx_load_letters(
        resources,
        field_over_tiles,
        art.effect_layer_tiles,
        tables.battle_font,
    );
    let _ = tables.window_frames;
}

/// `BattleGfxSendMarkerTiles` helper: the common artwork is written to the
/// effect set as well.
pub fn battle_gfx_send_marker_tiles(
    resources: &mut VideoResources,
    art: BattleArt,
    common: &[Tile],
) {
    tiles_write(resources, art.sprite_tiles, COMMON_TILES, common, BATTLE_COMMON_TILES);
}

/// Keep the white text colour visible to callers that build blank cells.
pub const BLANK_TEXT_COLOUR: u8 = TEXT_WHITE;

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Maps {
        text_count: usize,
        map_count: usize,
        last_frame_row: usize,
    }

    impl BattleMapHost for Maps {
        fn battle_text_put(&mut self, _row: usize, _column: usize, _cell: Cell) {
            self.text_count += 1;
        }
        fn map_put(&mut self, _layer: usize, _column: usize, row: usize, _cell: Cell) {
            self.map_count += 1;
            self.last_frame_row = row;
        }
    }

    #[test]
    fn start_vram_loads_tiles_and_clears_windows() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let field_over = resources.add_tile_set(4, 1024);
        let mut font = vec![Tile::default(); 256];
        font[1].dots[0][0] = 7;
        let common = vec![Tile::default(); 512];
        let mut frames = vec![[[Cell::default(); WINDOW_COLUMNS]; WINDOW_ROWS]; 3];
        frames[0][0][0].tile = 5;
        let message = [[Cell::default(); MESSAGE_COLUMNS]; 3];
        let tables = StartVramTables {
            battle_font: &font,
            battle_common_tiles: &common,
            window_frames: &frames,
            message_frame: &message,
        };
        battle_gfx_start_vram(&mut resources, art, field_over, &tables);
        assert_eq!(
            resources.tile(field_over, FIELD_OVER_LETTERS as u32 + 1).map_or(0, |tile| tile.dots[0][0]),
            7
        );
        assert_eq!(
            resources.tile(art.effect_layer_tiles, EFFECT_LAYER_LETTERS + 1).map_or(0, |tile| tile.dots[0][0]),
            7
        );
        let mut menus = MenusState::default();
        let mut maps = Maps::default();
        battle_gfx_clear_windows(&mut menus, &frames, &message, &mut maps);
        assert_eq!(maps.text_count, 32 * 32 + 64);
        assert_eq!(maps.map_count, 32 * 32 + 3 * 32 + 6 * 32);
        assert_eq!(maps.last_frame_row, crate::btlgfx::menus::MAP_ROW_FRAME + 5);
        assert_eq!(menus.window_frame[0][0].tile, 5);
        assert_eq!(BLANK_TEXT_COLOUR, 2);
        assert_eq!(frames[0][0][0].tile, 5);
    }
}
