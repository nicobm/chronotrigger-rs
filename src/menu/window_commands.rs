//! `window_commands.c`: the lists of commands that lay out a menu screen,
//! and the windows with their frames.

use crate::data::tables::menus::{
    MenuCommand, MenuMix, MenuShading, HandPlace, RunList, COMMAND_COPY, COMMAND_FILL,
    COMMAND_FRAME, COMMAND_HANDS, COMMAND_INSIDE, COMMAND_KEPT, COMMAND_KEPT_BEFORE,
    COMMAND_KEPT_EDGES, COMMAND_LINES, COMMAND_MIX, COMMAND_PLACE, COMMAND_SHADING,
    COMMAND_SWAP, COMMAND_TEXT, COMMAND_WINDOW,
};
use crate::menu::picture_transfers::menu_build_window_shading;
use crate::menu::tile_blocks::{menu_copy, menu_fill, menu_swap};
use crate::menu::{
    menu_cell, menu_colours, menu_letter_cell, MenuLines, MenuState, DESIGN_COLOURS,
    DESIGN_TILES, HAND_EDGE, MENU_HANDS, MENU_ROW, TILES_DESIGNS, TILES_WINDOW,
};
use crate::video::picture::{Picture, SCREEN_LINES};

const PATTERN_SIDE: usize = 4;
const WINDOW_PATTERN: [[u8; PATTERN_SIDE]; PATTERN_SIDE] = [
    [0x0C, 0x0D, 0x10, 0x11],
    [0x0E, 0x0F, 0x12, 0x13],
    [0x10, 0x11, 0x0C, 0x0D],
    [0x12, 0x13, 0x0E, 0x0F],
];

/// The tables and settings that running window commands reads.
pub struct WindowCommandsTables<'a> {
    pub window_design: u8,
    pub list_starts: &'a [u16],
    pub commands: &'a [MenuCommand],
    pub run_lists: &'a [RunList],
    pub hand_places: &'a [HandPlace],
    pub mixes: &'a [MenuMix],
    pub shadings: &'a [MenuShading],
    pub window_colours: &'a [[u16; DESIGN_COLOURS]],
}

/// What a text command asks of the text module.
pub trait WindowCommandsHost {
    fn menu_text_show(
        &mut self,
        state: &mut MenuState,
        number: u8,
        column: u8,
        row: u8,
        how: u8,
    );
}

/// `MenuWindowPrepare`: finds the first tile of a window's design.
fn first_tile(design: u8, default_design: u8) -> u8 {
    let number = if design & 0x80 != 0 {
        design & !0x80
    } else {
        default_design
    };
    number.wrapping_mul(DESIGN_TILES as u8)
}

/// `MenuFrameRow`: draws the top or the bottom row of a window's frame.
fn menu_frame_row(state: &mut MenuState, at: u16, width: u8, tile: u8, look: u8) {
    const LEFT: u8 = 0;
    const EDGE: u8 = 1;
    const RIGHT: u8 = 3;
    if width == 0 {
        return;
    }
    if let Some(slot) = state.cell_mut(at) {
        *slot = menu_letter_cell(tile + LEFT, look);
    }
    for column in 1..usize::from(width).saturating_sub(1) {
        if let Some(slot) = state.cell_mut(at.wrapping_add(column as u16)) {
            *slot = menu_letter_cell(tile + EDGE + (column - 1) as u8 % 2, look);
        }
    }
    if let Some(slot) = state.cell_mut(at.wrapping_add(u16::from(width) - 1)) {
        *slot = menu_letter_cell(tile + RIGHT, look);
    }
}

/// `MenuFrame`: draws the frame of a window. Twelve tiles: four for the top
/// row, two pairs that take turns downwards for the sides, four for the
/// bottom row.
pub fn menu_frame(
    state: &mut MenuState,
    at: u16,
    width: u8,
    height: u8,
    design: u8,
    look: u8,
    default_design: u8,
) {
    const SIDES: u8 = 4;
    const BOTTOM: u8 = 8;
    let tile = first_tile(design, default_design);
    if width == 0 || height == 0 {
        return;
    }
    menu_frame_row(state, at, width, tile, look);
    for row in 1..usize::from(height).saturating_sub(1) {
        let side = at.wrapping_add((row * MENU_ROW) as u16);
        let pair = tile + SIDES + (row as u8 - 1) % 2 * 2;
        if let Some(slot) = state.cell_mut(side) {
            *slot = menu_letter_cell(pair, look);
        }
        if let Some(slot) = state.cell_mut(side.wrapping_add(u16::from(width) - 1)) {
            *slot = menu_letter_cell(pair + 1, look);
        }
    }
    menu_frame_row(
        state,
        at.wrapping_add(((usize::from(height) - 1) * MENU_ROW) as u16),
        width,
        tile + BOTTOM,
        look,
    );
}

/// `MenuInside`: fills the inside of a window with its pattern, four by four
/// cells over and over.
pub fn menu_inside(
    state: &mut MenuState,
    at: u16,
    width: u8,
    height: u8,
    design: u8,
    look: u8,
    default_design: u8,
) {
    let tile = first_tile(design, default_design);
    for row in 0..usize::from(height).saturating_sub(2) {
        for column in 0..usize::from(width).saturating_sub(2) {
            let of = WINDOW_PATTERN[row % PATTERN_SIDE][column % PATTERN_SIDE];
            let place = at.wrapping_add(((row + 1) * MENU_ROW + column + 1) as u16);
            if let Some(slot) = state.cell_mut(place) {
                *slot = menu_letter_cell(tile.wrapping_add(of), look);
            }
        }
    }
}

/// `MenuWindow`: draws a window, frame and inside.
pub fn menu_window(
    state: &mut MenuState,
    at: u16,
    width: u8,
    height: u8,
    design: u8,
    look: u8,
    default_design: u8,
) {
    menu_frame(state, at, width, height, design, look, default_design);
    menu_inside(state, at, width, height, design, look, default_design);
}

/// `MenuWindowDesignColours`: puts a window design's eight colours into the
/// upper half of a palette.
pub fn menu_window_design_colours(
    picture: &mut Picture,
    window_colours: &[[u16; DESIGN_COLOURS]],
    design: u8,
    palette: u8,
) {
    const COLOURS: usize = 16;
    const UPPER_HALF: usize = 8;
    let Some(colours) = window_colours.get(usize::from(design) % window_colours.len().max(1)) else {
        return;
    };
    menu_colours(
        picture,
        usize::from(palette) * COLOURS + UPPER_HALF,
        colours,
    );
}

/// `MenuCommandLineTable`, `MenuCommandBytes`, `MenuCommandMap`: the window
/// commands that draw nothing.
fn set_up(state: &mut MenuState, tables: &WindowCommandsTables<'_>, command: &MenuCommand) {
    let runs = tables
        .run_lists
        .get(usize::from(command.number))
        .copied()
        .unwrap_or_default();
    match command.kind {
        COMMAND_PLACE => state.base = command.number,
        COMMAND_LINES => {
            if let Some(line) = state.lines.get_mut(usize::from(command.column)) {
                *line = MenuLines {
                    kind: command.row,
                    runs,
                };
            }
        }
        COMMAND_KEPT => state.slide_table = runs,
        COMMAND_KEPT_BEFORE => state.slide_table_before = runs,
        COMMAND_KEPT_EDGES => state.edge_table = runs,
        COMMAND_HANDS => {
            let width = usize::from(command.width).min(MENU_HANDS);
            state.hand_place_count = command.width;
            state.hand_places = [HandPlace::default(); MENU_HANDS];
            if let Some(places) = tables.hand_places.get(usize::from(command.number)..) {
                for (slot, source) in state.hand_places.iter_mut().zip(places).take(width) {
                    *slot = *source;
                }
            }
        }
        COMMAND_MIX => {
            if let Some(mix) = tables.mixes.get(usize::from(command.number)) {
                state.mix = *mix;
            }
        }
        COMMAND_SHADING => {
            if let Some(shading) = tables.shadings.get(usize::from(command.number)) {
                state.shading_plan = *shading;
                menu_build_window_shading(state);
            }
        }
        _ => {}
    }
}

/// `MenuCommandsRun`: runs a list of window commands: the way every menu
/// screen's fixed parts are drawn.
pub fn menu_commands_run(
    state: &mut MenuState,
    tables: &WindowCommandsTables<'_>,
    list: usize,
    host: &mut dyn WindowCommandsHost,
) {
    let start = tables.list_starts.get(list).copied().unwrap_or(0);
    let end = tables.list_starts.get(list + 1).copied().unwrap_or(start);
    for n in usize::from(start)..usize::from(end) {
        let Some(command) = tables.commands.get(n).copied() else {
            break;
        };
        let at = state
            .base
            .wrapping_add((usize::from(command.row) * MENU_ROW + usize::from(command.column)) as u16);
        let from = state.base.wrapping_add(
            (usize::from(command.from_row) * MENU_ROW + usize::from(command.from_column)) as u16,
        );
        match command.kind {
            COMMAND_FILL => menu_fill(
                state,
                state.base,
                command.number,
                menu_cell(command.tile, command.look),
            ),
            COMMAND_COPY => menu_copy(
                state,
                at,
                from,
                command.width,
                command.height,
            ),
            COMMAND_WINDOW => menu_window(
                state,
                at,
                command.width,
                command.height,
                command.design,
                command.look,
                tables.window_design,
            ),
            COMMAND_FRAME => menu_frame(
                state,
                at,
                command.width,
                command.height,
                command.design,
                command.look,
                tables.window_design,
            ),
            COMMAND_INSIDE => menu_inside(
                state,
                at,
                command.width,
                command.height,
                command.design,
                command.look,
                tables.window_design,
            ),
            COMMAND_SWAP => menu_swap(
                state,
                at,
                from,
                command.width,
                command.height,
            ),
            COMMAND_TEXT => host.menu_text_show(
                state,
                command.number as u8,
                command.column,
                command.row,
                command.how,
            ),
            _ => set_up(state, tables, &command),
        }
    }
}

/// Keep the window design constants visible to callers.
pub const MENU_DESIGN_SET: u8 = 0x80;
pub const MENU_DESIGNS: usize = 8;
pub const MENU_DESIGN_TILE_COUNT: u16 = TILES_DESIGNS + TILES_WINDOW;
pub const MENU_SHADED_LINES: i32 = SCREEN_LINES as i32;
pub const MENU_HAND_EDGE: u8 = HAND_EDGE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::{MenuShading, ShadedPart};
    use crate::menu::menu_at;
    use crate::video::picture::{Picture, VideoResources};

    struct Host {
        texts: Vec<(u8, u8, u8, u8)>,
    }

    impl WindowCommandsHost for Host {
        fn menu_text_show(
            &mut self,
            _state: &mut MenuState,
            number: u8,
            column: u8,
            row: u8,
            how: u8,
        ) {
            self.texts.push((number, column, row, how));
        }
    }

    #[test]
    fn commands_draw_windows_runs_and_set_up_lines_and_hands() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let commands = vec![
            MenuCommand { kind: COMMAND_FILL, look: 0, tile: 7, number: 4, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_PLACE, number: 100, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_WINDOW, column: 1, row: 1, width: 4, height: 3, design: 0x80 | 2, look: 0, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_COPY, column: 8, row: 1, from_column: 1, from_row: 1, width: 4, height: 3, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_SWAP, column: 1, row: 1, from_column: 8, from_row: 1, width: 4, height: 3, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_LINES, column: 2, row: 8, number: 1, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_HANDS, width: 2, number: 0, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_MIX, number: 0, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_SHADING, number: 0, ..MenuCommand::default() },
            MenuCommand { kind: COMMAND_TEXT, column: 3, row: 4, number: 5, how: 0x81, ..MenuCommand::default() },
        ];
        let command_count = commands.len() as u16;
        let mut run_lists = vec![RunList::default(); 2];
        run_lists[1].count = 1;
        run_lists[1].run[0].lines = 2;
        let hand_places = vec![
            HandPlace { x: 1, y: 2, up: 3, down: 4, left: 5, right: 6 },
            HandPlace { x: 7, y: 8, up: 9, down: 10, left: 11, right: 12 },
        ];
        let mut mixes = vec![MenuMix::default(); 1];
        mixes[0].main = 0x1F;
        let mut shadings = vec![MenuShading::default(); 1];
        shadings[0].count = 1;
        shadings[0].part[0] = ShadedPart { window: true, lines: 16 };
        let window_colours = vec![[0x1234u16; 8]; 8];
        let tables = WindowCommandsTables {
            window_design: 3,
            list_starts: &[0, 0, command_count],
            commands: &commands,
            run_lists: &run_lists,
            hand_places: &hand_places,
            mixes: &mixes,
            shadings: &shadings,
            window_colours: &window_colours,
        };
        let mut host = Host { texts: Vec::new() };
        menu_commands_run(&mut state, &tables, 1, &mut host);
        assert_eq!(state.base, 100);
        assert_eq!(state.cell(0).tile, 7);
        assert_eq!(state.cell(133).tile, 40);
        assert_eq!(state.cell(166).tile, 40 + 0x0C);
        assert_eq!(state.lines[2].kind, 8);
        assert_eq!(state.lines[2].runs.count, 1);
        assert_eq!(state.hand_place_count, 2);
        assert_eq!(state.hand_places[1].right, 12);
        assert_eq!(state.mix.main, 0x1F);
        assert_eq!(host.texts, vec![(5, 3, 4, 0x81)]);
        assert_eq!(state.shading_plan.count, 1);
        assert_eq!(state.line_light[0], 8);
        assert!(state.strip_begins[0]);
        assert_eq!(state.base, 100);

        menu_window_design_colours(&mut picture, &window_colours, 2, 1);
        assert_eq!(picture.colours[24], 0x1234);
        menu_frame(&mut state, 0, 4, 3, 0, 0, 4);
        assert_eq!(state.cell(0).tile & 0xFF, 4 * 20);
        menu_inside(&mut state, 0, 4, 3, 0, 0, 4);
        assert_eq!(state.cell((MENU_ROW + 1) as u16).tile & 0xFF, 4 * 20 + 0x0C);
        assert_eq!(state.cell(menu_at(0, 1, 1)).palette, 0);
    }
}
