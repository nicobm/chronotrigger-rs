//! `picture_transfers.c`: what is seen of the menus: the parts of the pages
//! that are shown, what changes from line to line, the mixing of the layers,
//! the windows' shading, and the lines that glide.

use crate::data::tables::menus::{MenuShading, RunList};
use crate::menu::{
    menu_at, pictures_made, MenuLines, MenuState, ShiftedColumn,
    LINES_EDGES, LINES_LAYERS, LINES_MATHS, LINES_MATHS_LIGHT, LINES_MODE,
    LINES_SCROLLS_1, LINES_SCROLL_X_1, LINES_SCROLL_X_2, LINES_SCROLL_X_3,
    LINES_SCROLL_Y_1, LINES_SCROLL_Y_2, LINES_SCROLL_Y_3, LINES_SECOND_RIGHT,
    LINES_SHADING, LINE_VALUES, MENU_LINES, MENU_PAGES, MENU_ROW, PAGE_ROWS,
    ROW_STAYS, SCROLL_SHIFTS_FIRST, SCROLL_SHIFTS_SECOND, SCROLL_SHIFTS_SETTINGS,
    SCROLL_SHIFTS_THIRD, SCROLL_TOP, SHIFT_ROWS, SHIFTS_FIRST, SHIFTS_SECOND,
    SHIFTS_SETTINGS, SHIFTS_THIRD,
};
use crate::video::lines::{
    ColourRegion, LineSet, LINE_BLEND_LAYERS, LINE_BG3_PRIORITY, LINE_FIXED, LINE_HALF,
    LINE_MODE, LINE_SCROLL_X, LINE_SCROLL_Y, LINE_SUBTRACT, LINE_WIN1_LEFT,
    LINE_WIN1_RIGHT, LINE_WIN2_LEFT, LINE_WIN2_RIGHT,
};
use crate::video::picture::{
    Cell, Picture, TileMapId, TileSetId, VideoResources, LAYER_1, LAYER_2, LAYER_3,
    SCREEN_COLUMNS, SCREEN_LINES, SHOW_2,
};
use crate::video::view::View;

/// The parts of the pages that screens show, by their first and last row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MenuPart {
    Layer1 = 0,
    Layer1Screen = 1,
    Layer1Party = 2,
    Layer1Text = 3,
    Layer1Lower = 4,
    Layer1Middle = 5,
    Layer1Targets = 6,
    Layer1Second = 7,
    Layer2 = 8,
    Layer2Screen = 9,
    Layer2Lower = 10,
    Layer2Top = 11,
    Layer3 = 12,
    Layer3Screen = 13,
    Layer3Middle = 14,
    Layer3Slots = 15,
    Layer3Below = 16,
    Layer3Bottom = 17,
    Layer3Title = 18,
    Layer3Settings = 19,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShownPart {
    pub layer: usize,
    pub first_row: i32,
    pub rows: i32,
    pub seen_row: i32,
}

pub const SHOWN_PARTS: [ShownPart; 20] = [
    ShownPart { layer: 0, first_row: 0, rows: 48, seen_row: 0 },
    ShownPart { layer: 0, first_row: 0, rows: 32, seen_row: 0 },
    ShownPart { layer: 0, first_row: 16, rows: 9, seen_row: 16 },
    ShownPart { layer: 0, first_row: 2, rows: 25, seen_row: 2 },
    ShownPart { layer: 0, first_row: 32, rows: 32, seen_row: 32 },
    ShownPart { layer: 0, first_row: 24, rows: 24, seen_row: 24 },
    ShownPart { layer: 0, first_row: 2, rows: 8, seen_row: 2 },
    ShownPart { layer: 0, first_row: 32, rows: 16, seen_row: 32 },
    ShownPart { layer: 1, first_row: 0, rows: 64, seen_row: 0 },
    ShownPart { layer: 1, first_row: 2, rows: 26, seen_row: 2 },
    ShownPart { layer: 1, first_row: 32, rows: 32, seen_row: 32 },
    ShownPart { layer: 1, first_row: 2, rows: 12, seen_row: 2 },
    ShownPart { layer: 2, first_row: 0, rows: 64, seen_row: 0 },
    ShownPart { layer: 2, first_row: 0, rows: 26, seen_row: 0 },
    ShownPart { layer: 2, first_row: 4, rows: 18, seen_row: 4 },
    ShownPart { layer: 2, first_row: 3, rows: 17, seen_row: 3 },
    ShownPart { layer: 2, first_row: 16, rows: 16, seen_row: 16 },
    ShownPart { layer: 2, first_row: 60, rows: 4, seen_row: 60 },
    ShownPart { layer: 2, first_row: 0, rows: 2, seen_row: 62 },
    ShownPart { layer: 2, first_row: 0, rows: 16, seen_row: 48 },
];

/// `MenuShowRows`: has rows of a page shown, all as they are when the tasks
/// have had their turns in this frame. Where two ask for the same row the
/// first one counts.
pub fn menu_show_rows(state: &mut MenuState, layer: usize, first_row: i32, rows: i32, seen_row: i32) {
    if layer >= MENU_PAGES || rows <= 0 {
        return;
    }
    for row in 0..rows {
        let seen = (seen_row + row).rem_euclid(PAGE_ROWS as i32) as usize;
        let shown = &mut state.row_shown[layer][seen];
        if *shown == ROW_STAYS {
            *shown = (first_row + row).rem_euclid(PAGE_ROWS as i32) as i8;
        }
    }
}

/// `MenuShow`: asks for the rows of a named part of the pages.
pub fn menu_show(state: &mut MenuState, part: MenuPart, jp: bool) {
    let mut of = SHOWN_PARTS[part as usize];
    if part == MenuPart::Layer1Targets && jp {
        of = SHOWN_PARTS[MenuPart::Layer1Text as usize];
    }
    menu_show_rows(state, of.layer, of.first_row, of.rows, of.seen_row);
}

/// `MenuSendQueue`: copies the rows that were asked for to what is seen.
pub fn show_rows(state: &mut MenuState, resources: &mut VideoResources) {
    for layer in 0..MENU_PAGES {
        for row in 0..PAGE_ROWS {
            let from = state.row_shown[layer][row];
            if from == ROW_STAYS {
                continue;
            }
            let from_row = usize::try_from(from).unwrap_or(0) % PAGE_ROWS;
            let mut cells = [Cell::default(); MENU_ROW];
            for (column, slot) in cells.iter_mut().enumerate() {
                let at = menu_at(layer, column, from_row);
                *slot = state.cell(at);
            }
            let map = state.maps[layer];
            for (column, cell) in cells.into_iter().enumerate() {
                if let Some(slot) = resources.map_at(map, column as u32, row as u32) {
                    *slot = cell;
                }
            }
            resources.map_changed(map, row as u32, 1);
            state.row_shown[layer][row] = ROW_STAYS;
        }
    }
}

/// `MenuLinesPut`: so many runs into those of one of the lists; whatever is
/// behind them stays.
pub fn menu_lines_put(state: &mut MenuState, lines: u8, first: u8, from: &RunList, runs: u8) {
    let Some(to) = state.lines.get_mut(usize::from(lines)) else {
        return;
    };
    for n in 0..usize::from(runs) {
        let at = usize::from(first) + n;
        if at < 24
            && let (Some(slot), Some(source)) = (to.runs.run.get_mut(at), from.run.get(n))
        {
            *slot = *source;
        }
    }
    let want = usize::from(first) + usize::from(runs);
    if usize::from(to.runs.count) < want {
        to.runs.count = want.min(24) as u8;
    }
}

const LINE_FIELDS: [u32; 16] = [
    LINE_SCROLL_X + LAYER_1 as u32,
    LINE_SCROLL_X + LAYER_2 as u32,
    LINE_SCROLL_X + LAYER_3 as u32,
    LINE_SCROLL_Y + LAYER_1 as u32,
    LINE_SCROLL_Y + LAYER_2 as u32,
    LINE_SCROLL_Y + LAYER_3 as u32,
    LINE_MODE,
    LINE_BG3_PRIORITY,
    LINE_WIN1_LEFT,
    LINE_WIN1_RIGHT,
    LINE_WIN2_LEFT,
    LINE_WIN2_RIGHT,
    LINE_SUBTRACT,
    LINE_HALF,
    LINE_BLEND_LAYERS,
    LINE_FIXED,
];

const MATHS_LAYERS: u8 = 0x3F;
const GREY: i32 = 0x0421;

fn set_line(picture: &mut Picture, field: u32, line: i32, value: i32) {
    picture.lines(field).set(line, value);
}

fn maths_on_line(picture: &mut Picture, line: i32, maths: u8, light: i32) {
    picture
        .lines(LINE_BLEND_LAYERS)
        .set(line, i32::from(maths & MATHS_LAYERS));
    picture
        .lines(LINE_HALF)
        .set(line, i32::from((maths & crate::data::tables::menus::MATHS_HALF) != 0));
    picture.lines(LINE_SUBTRACT).set(
        line,
        i32::from((maths & crate::data::tables::menus::MATHS_DARKER) != 0),
    );
    if light >= 0 {
        picture.lines(LINE_FIXED).set(line, light * GREY);
    }
}

/// What a run says for one line.
fn line_is(kind: u8, line: i32, value: &[i16; 4], picture: &mut Picture) {
    const MODE_WITH_FRONT: i16 = 1;
    match kind {
        LINES_SCROLL_X_1 | LINES_SCROLL_X_2 | LINES_SCROLL_X_3 => {
            let layer = (kind - LINES_SCROLL_X_1) / 2;
            set_line(
                picture,
                LINE_SCROLL_X + u32::from(layer),
                line,
                i32::from(value[0]),
            );
        }
        LINES_SCROLL_Y_1 | LINES_SCROLL_Y_2 | LINES_SCROLL_Y_3 => {
            let layer = (kind - LINES_SCROLL_Y_1) / 2;
            set_line(
                picture,
                LINE_SCROLL_Y + u32::from(layer),
                line,
                i32::from(value[0]),
            );
        }
        LINES_SCROLLS_1 => {
            set_line(
                picture,
                LINE_SCROLL_X + LAYER_1 as u32,
                line,
                i32::from(value[0]),
            );
            set_line(
                picture,
                LINE_SCROLL_Y + LAYER_1 as u32,
                line,
                i32::from(value[1]),
            );
        }
        LINES_MODE => {
            set_line(picture, LINE_MODE, line, i32::from(value[0]));
            set_line(
                picture,
                LINE_BG3_PRIORITY,
                line,
                i32::from(value[0] == MODE_WITH_FRONT),
            );
        }
        LINES_LAYERS => {
            picture.line_set(LineSet::Main, line, value[0] as u8);
        }
        LINES_EDGES => {
            set_line(picture, LINE_WIN1_LEFT, line, i32::from(value[0]));
            set_line(picture, LINE_WIN1_RIGHT, line, i32::from(value[1]));
            set_line(picture, LINE_WIN2_LEFT, line, i32::from(value[2]));
            set_line(picture, LINE_WIN2_RIGHT, line, i32::from(value[3]));
        }
        LINES_SECOND_RIGHT => {
            set_line(picture, LINE_WIN2_RIGHT, line, i32::from(value[0]));
        }
        LINES_MATHS => {
            maths_on_line(picture, line, value[0] as u8, -1);
        }
        LINES_MATHS_LIGHT => {
            maths_on_line(picture, line, value[0] as u8, i32::from(value[1]));
        }
        _ => {}
    }
}

fn show_one_line_list(state: &MenuState, picture: &mut Picture, index: usize) {
    let Some(of) = state.lines.get(index).copied() else {
        return;
    };
    let shading_too = (of.kind == LINES_MATHS || of.kind == LINES_MATHS_LIGHT)
        && (state.lines_on & (1 << LINES_SHADING)) != 0;
    let mut holds = true;
    let mut line: usize = 0;
    let mut each: usize = 0;
    let mut value = [0i16; 4];

    if of.runs.count == 0 {
        return;
    }
    for n in 0..usize::from(of.runs.count) {
        let Some(run) = of.runs.run.get(n) else {
            break;
        };
        value = run.value;
        let total = usize::from(run.lines);
        for i in 0..total {
            if line >= SCREEN_LINES {
                break;
            }
            if run.each {
                let at = each % LINE_VALUES;
                value[0] = state.line_values[at];
                each += 1;
            }
            holds = i == 0
                || run.each
                || (holds && !(shading_too && state.strip_begins[line]));
            if holds {
                line_is(of.kind, line as i32, &value, picture);
            }
            line += 1;
        }
        if line >= SCREEN_LINES {
            break;
        }
    }
    while line < SCREEN_LINES {
        holds = holds && !(shading_too && state.strip_begins[line]);
        if holds {
            line_is(of.kind, line as i32, &value, picture);
        }
        line += 1;
    }
}

fn light_on_line(picture: &mut Picture, line: i32, light: i8) {
    let maths = SHOW_2 | if light < 0 { 0x80 } else { 0 };
    let level = if light < 0 { -i32::from(light) } else { i32::from(light) };
    maths_on_line(picture, line, maths, level);
}

/// `MenuBuildWindowShading`: shades the menus' windows, light at the top and
/// dark at the bottom, by shading_plan.
pub fn menu_build_window_shading(state: &mut MenuState) {
    const SHADES: i32 = 16;
    const LIGHTEST: i8 = 8;
    let mut line: i32 = 0;
    let mut sixteenths: i32 = 0;
    state.line_light.fill(0);
    state.strip_begins.fill(false);
    for n in 0..usize::from(state.shading_plan.count) {
        let Some(part) = state.shading_plan.part.get(n).copied() else {
            break;
        };
        if !part.window {
            if line < SCREEN_LINES as i32
                && line >= 0
                && let Some(slot) = state.strip_begins.get_mut(line as usize)
            {
                *slot = true;
            }
            line += i32::from(part.lines);
            continue;
        }
        for shade in 0..SHADES {
            sixteenths += i32::from(part.lines);
            if sixteenths >= SHADES
                && line < SCREEN_LINES as i32
                && line >= 0
                && let Some(slot) = state.strip_begins.get_mut(line as usize)
            {
                *slot = true;
            }
            while sixteenths >= SHADES {
                if line >= 0
                    && line < SCREEN_LINES as i32
                    && let Some(slot) = state.line_light.get_mut(line as usize)
                {
                    *slot = LIGHTEST - shade as i8;
                }
                sixteenths -= SHADES;
                line += 1;
            }
        }
    }
}

fn shade_ground(state: &MenuState, picture: &mut Picture, view: View) {
    const FIELDS: [u32; 4] = [LINE_BLEND_LAYERS, LINE_HALF, LINE_SUBTRACT, LINE_FIXED];
    let _ = state;
    let above = picture.rows_above(&view);
    let below = picture.rows_below(&view);
    for field in FIELDS {
        let mut beside = picture.lines_beside(field);
        for line in -above..SCREEN_LINES as i32 + below {
            beside.set(line, 0);
        }
    }
}

/// `MenuShiftColumns`: records a column shift for one row of shifts.
pub fn menu_shift_columns(
    state: &mut MenuState,
    row: usize,
    across: bool,
    first: u8,
    count: u8,
    layers: u8,
    scroll: i16,
) {
    if row >= SHIFT_ROWS {
        return;
    }
    let across_index = usize::from(across);
    for column in usize::from(first)..usize::from(first) + usize::from(count) {
        if column >= SCREEN_COLUMNS {
            break;
        }
        if let Some(slot) = state
            .shifted
            .get_mut(row)
            .and_then(|rows| rows.get_mut(across_index))
            .and_then(|columns| columns.get_mut(column))
        {
            *slot = ShiftedColumn { layers, scroll };
        }
    }
}

pub fn menu_shifts_off(state: &mut MenuState, row: usize, across: bool) {
    if row >= SHIFT_ROWS {
        return;
    }
    let across_index = usize::from(across);
    if let Some(columns) = state
        .shifted
        .get_mut(row)
        .and_then(|rows| rows.get_mut(across_index))
    {
        columns.fill(ShiftedColumn::default());
    }
}

fn shift_row(mode: i32, front_scroll: i32) -> Option<usize> {
    const MODE_WITH_SHIFTS: i32 = 2;
    const ROW_DOTS: i32 = 0x10;
    const SCROLLS: i32 = 0x200;
    if mode != MODE_WITH_SHIFTS {
        return None;
    }
    match (front_scroll & (SCROLLS - 1)) / ROW_DOTS * ROW_DOTS {
        SCROLL_SHIFTS_SETTINGS => Some(SHIFTS_SETTINGS),
        SCROLL_SHIFTS_FIRST => Some(SHIFTS_FIRST),
        SCROLL_SHIFTS_SECOND => Some(SHIFTS_SECOND),
        SCROLL_SHIFTS_THIRD => Some(SHIFTS_THIRD),
        _ => None,
    }
}

fn shift_lines(
    state: &MenuState,
    picture: &mut Picture,
    row: usize,
    across: bool,
    first: usize,
    end: usize,
) {
    if row >= SHIFT_ROWS {
        return;
    }
    let across_index = usize::from(across);
    let Some(columns) = state
        .shifted
        .get(row)
        .and_then(|rows| rows.get(across_index))
    else {
        return;
    };
    let mut column = 0usize;
    while column < SCREEN_COLUMNS {
        let mut next = column + 1;
        while next < SCREEN_COLUMNS
            && columns[next].layers == columns[column].layers
            && columns[next].scroll == columns[column].scroll
        {
            next += 1;
        }
        if columns[column].layers != 0 {
            picture.shift_lines(
                first as i32,
                end as i32,
                columns[column].layers,
                (column * 8) as i32,
                (next * 8) as i32,
                across,
                columns[column].scroll,
            );
        }
        column = next;
    }
}

fn show_shifts(state: &MenuState, picture: &mut Picture) {
    let mut line = 0usize;
    while line < SCREEN_LINES {
        let mode = picture.lines(LINE_MODE).get(line as i32).unwrap_or(0);
        let front_scroll = picture
            .lines(LINE_SCROLL_Y + LAYER_3 as u32)
            .get(line as i32)
            .unwrap_or(0);
        let row = shift_row(mode, front_scroll);
        let mut next = line + 1;
        while next < SCREEN_LINES {
            let mode_next = picture.lines(LINE_MODE).get(next as i32).unwrap_or(0);
            let scroll_next = picture
                .lines(LINE_SCROLL_Y + LAYER_3 as u32)
                .get(next as i32)
                .unwrap_or(0);
            if shift_row(mode_next, scroll_next) != row {
                break;
            }
            next += 1;
        }
        if let Some(row) = row {
            shift_lines(state, picture, row, false, line, next);
            shift_lines(state, picture, row, true, line, next);
        }
        line = next;
    }
}

fn show_mix(state: &mut MenuState, picture: &mut Picture) {
    picture.window_use = state.mix.window_use;
    for n in 0..picture.window.len() {
        if let Some(window) = state.mix.window.get(n) {
            picture.window[n].left = i32::from(window[0]);
            picture.window[n].right = i32::from(window[1]);
        }
    }
    picture.main = state.mix.main;
    picture.sub = state.mix.sub;
    picture.window_main = state.mix.window_main;
    picture.window_sub = state.mix.window_sub;
    picture.math_off = ColourRegion::from_i32(i32::from(state.mix.math_off));
    picture.math_with_sub = state.mix.math_with_sub;
    picture.math_layers = state.mix.maths & MATHS_LAYERS;
    picture.math_half = state.mix.maths & crate::data::tables::menus::MATHS_HALF != 0;
    picture.math_subtract = state.mix.maths & crate::data::tables::menus::MATHS_DARKER != 0;
    picture.fixed_colour = (i32::from(state.mix.light) * GREY) as u16;
}

/// `MenuCommit`: makes the picture as the screens have left all that says
/// what is on it.
#[allow(clippy::too_many_arguments)]
pub fn menu_commit(
    state: &mut MenuState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    view: View,
    exchange_waves: &[i16],
    name_notice_open: bool,
) {
    show_rows(state, resources);
    show_mix(state, picture);
    picture.line_sets_off(LineSet::Main);
    for field in LINE_FIELDS {
        picture.lines_off(field);
    }
    if state.lines_on & 1 != 0 {
        for (line, &light) in state.line_light.iter().enumerate() {
            light_on_line(picture, line as i32, light);
        }
    }
    for n in (LINES_SHADING as usize + 1)..MENU_LINES {
        if state.lines_on >> n & 1 != 0 {
            show_one_line_list(state, picture, n);
        }
    }
    shade_ground(state, picture, view);
    picture.shifts_off();
    show_shifts(state, picture);
    pictures_made::menu_party_lines(state, picture, view, exchange_waves, name_notice_open);
}

/// `MenuResetPicture`: the picture as every menu begins with: dark, three
/// empty pages, layer 3 in front, nothing that changes from line to line,
/// and black round the screen.
pub fn menu_transfers_reset(
    state: &mut MenuState,
    picture: &mut Picture,
    resources: &mut VideoResources,
    tiles: TileSetId,
    front_tiles: TileSetId,
    sprite_tiles: TileSetId,
) {
    const SMALL: u8 = 8;
    const LARGE: u8 = 16;
    picture.reset();
    picture.off = false;
    picture.brightness = 0;
    picture.mode = 1;
    picture.layer_3_front = true;
    picture.sprite_small = SMALL;
    picture.sprite_large = LARGE;
    picture.sprite_tiles = Some(sprite_tiles);
    for layer in 0..MENU_PAGES {
        picture.layer[layer].tiles = Some(if layer == LAYER_3 { front_tiles } else { tiles });
        picture.layer[layer].map = Some(state.maps[layer]);
        picture.layer[layer].scroll_y = SCROLL_TOP;
        let map: TileMapId = state.maps[layer];
        resources.map_fill(map, 0, 0, MENU_ROW as u32, PAGE_ROWS as u32, Cell::default());
    }
    state.cells.fill(Cell::default());
    state.row_shown = [[ROW_STAYS; PAGE_ROWS]; MENU_PAGES];
    state.lines = [MenuLines::default(); MENU_LINES];
    state.shifted = [[[ShiftedColumn::default(); SCREEN_COLUMNS]; 2]; SHIFT_ROWS];
    state.line_light.fill(0);
    state.strip_begins.fill(false);
    state.line_values.fill(0);
    state.slide_table = RunList::default();
    state.slide_table_before = RunList::default();
    state.edge_table = RunList::default();
    state.shading_plan = MenuShading::default();
    state.mix = crate::data::tables::menus::MenuMix::default();
    state.lines_on = 0;
    state.base = 0;
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::{LineRun, MenuMix, MenuShading, ShadedPart, SHADED_PARTS};
    use crate::menu::{MENU_FRONT_TILES, MENU_SPRITE_TILES, MENU_TILES};
    use crate::video::lines::LINE_MAIN;
    use crate::video::picture::{SHOW_1, VideoResources};
    use crate::video::view::View;

    fn fixture() -> (MenuState, Picture, VideoResources, TileSetId, TileSetId, TileSetId) {
        let mut resources = VideoResources::new();
        let tiles = resources.add_tile_set(16, MENU_TILES as u32);
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let sprite = resources.add_tile_set(16, MENU_SPRITE_TILES as u32);
        let state = MenuState::new(&mut resources);
        (state, Picture::new(), resources, tiles, front, sprite)
    }

    fn one_part_shading() -> MenuShading {
        let mut part = [ShadedPart::default(); SHADED_PARTS];
        part[0] = ShadedPart {
            window: true,
            lines: 16,
        };
        MenuShading { count: 1, part }
    }

    #[test]
    fn reset_and_show_rows_copy_pages_to_maps() {
        let (mut state, mut picture, mut resources, tiles, front, sprite) = fixture();
        menu_transfers_reset(
            &mut state,
            &mut picture,
            &mut resources,
            tiles,
            front,
            sprite,
        );
        assert!(!picture.off);
        assert_eq!(picture.mode, 1);
        assert!(picture.layer_3_front);
        assert_eq!(picture.layer[0].tiles, Some(tiles));
        assert_eq!(picture.layer[2].tiles, Some(front));
        assert_eq!(picture.layer[0].scroll_y, SCROLL_TOP);
        assert_eq!(picture.sprite_tiles, Some(sprite));
        assert_eq!(state.cell(0), Cell::default());
        assert_eq!(state.row_shown[0][0], ROW_STAYS);

        if let Some(slot) = state.cell_mut(menu_at(0, 3, 7)) {
            *slot = Cell {
                tile: 0x55,
                palette: 2,
                ..Cell::default()
            };
        }
        menu_show_rows(&mut state, 0, 7, 2, 10);
        assert_eq!(state.row_shown[0][10], 7);
        assert_eq!(state.row_shown[0][11], 8);
        menu_show(&mut state, MenuPart::Layer3Settings, false);
        assert_eq!(state.row_shown[2][48], 0);
        menu_show(&mut state, MenuPart::Layer1Targets, true);
        assert_eq!(state.row_shown[0][2], 2);

        menu_commit(&mut state, &mut picture, &mut resources, View::default(), &[], false);
        let map = state.maps[0];
        assert_eq!(resources.map_cell(map, 3, 10).map(|cell| cell.tile), Some(0x55));
        assert_eq!(state.row_shown[0][10], ROW_STAYS);
    }

    #[test]
    fn lines_shading_mix_and_shifts_reach_the_picture() {
        let (mut state, mut picture, mut resources, tiles, front, sprite) = fixture();
        let mut source = RunList {
            count: 1,
            ..RunList::default()
        };
        source.run[0] = LineRun {
            lines: SCREEN_LINES as u8,
            each: false,
            value: [3, 0, 0, 0],
        };
        menu_lines_put(&mut state, 1, 0, &source, 1);
        assert_eq!(state.lines[1].runs.count, 1);

        menu_transfers_reset(
            &mut state,
            &mut picture,
            &mut resources,
            tiles,
            front,
            sprite,
        );
        state.lines[1].kind = LINES_LAYERS;
        state.lines[1].runs.count = 1;
        state.lines[1].runs.run[0] = LineRun {
            lines: SCREEN_LINES as u8,
            each: false,
            value: [3, 0, 0, 0],
        };
        state.lines[2].kind = LINES_MODE;
        state.lines[2].runs.count = 1;
        state.lines[2].runs.run[0] = LineRun {
            lines: SCREEN_LINES as u8,
            each: false,
            value: [2, 0, 0, 0],
        };
        state.lines[3].kind = LINES_SCROLL_Y_3;
        state.lines[3].runs.count = 1;
        state.lines[3].runs.run[0] = LineRun {
            lines: SCREEN_LINES as u8,
            each: false,
            value: [SCROLL_SHIFTS_FIRST as i16, 0, 0, 0],
        };
        state.lines_on = (1 << 1) | (1 << 2) | (1 << 3) | 1;
        state.shading_plan = one_part_shading();
        menu_build_window_shading(&mut state);
        assert_eq!(state.line_light[0], 8);
        assert!(state.strip_begins[0]);
        state.mix = MenuMix {
            window_use: [1, 2, 3, 4, 5, 6],
            window: [[2, 200], [10, 100]],
            main: 0x1F,
            sub: 2,
            window_main: 3,
            window_sub: 4,
            math_off: 0,
            math_with_sub: true,
            maths: crate::data::tables::menus::MATHS_HALF | 3,
            light: 1,
        };
        let column = ShiftedColumn {
            layers: SHOW_1,
            scroll: 5,
        };
        state.shifted[SHIFTS_FIRST][0][0] = column;
        menu_commit(&mut state, &mut picture, &mut resources, View::default(), &[], false);
        assert_eq!(picture.main, 0x1F);
        assert_eq!(picture.window_use, [1, 2, 3, 4, 5, 6]);
        assert_eq!(picture.window[0].left, 2);
        assert_eq!(picture.window[0].right, 200);
        assert_eq!(picture.math_layers, 3);
        assert!(picture.math_half);
        assert_eq!(picture.fixed_colour, 0x0421);
        assert_eq!(picture.lines(LINE_BLEND_LAYERS).get(0), Some(i32::from(SHOW_2)));
        assert_eq!(picture.lines(LINE_MAIN).get(0), Some(1));
        assert_eq!(picture.shifts.len(), 1);
        assert_eq!(picture.shifts[0].layers, SHOW_1);
        assert_eq!(picture.shifts[0].scroll, 5);
        assert_eq!(picture.shifts[0].first_line, 0);
        assert_eq!(picture.shifts[0].end_line, 224);
        menu_shift_columns(&mut state, SHIFTS_SECOND, true, 2, 2, SHOW_2, 7);
        assert_eq!(state.shifted[SHIFTS_SECOND][1][3].scroll, 7);
        menu_shifts_off(&mut state, SHIFTS_SECOND, true);
        assert_eq!(state.shifted[SHIFTS_SECOND][1][3], ShiftedColumn::default());
    }
}
