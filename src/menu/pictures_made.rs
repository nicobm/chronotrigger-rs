//! `pictures_made.c`: what changes on every line of the picture by a rule
//! of its own: the pattern behind the exchange of members, which drifts and
//! waves, and the shading of the window that explains the entering of a name.

use crate::data::tables::menus::LineRun;
use crate::menu::{
    menu_at, menu_cell, menu_colours, menu_show, MenuPart, MenuState, FRONT_EXCHANGE,
    LOOK_FIRST_PALETTE, MENU_ROW,
};
use crate::video::lines::{
    LineSet, LINE_BLEND_LAYERS, LINE_FIXED, LINE_HALF, LINE_SCROLL_X, LINE_SCROLL_X_SUB,
    LINE_SCROLL_Y, LINE_SCROLL_Y_SUB, LINE_SUBTRACT,
};
use crate::video::picture::{
    Picture, LAYER_3, SCREEN_LINES, SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES,
};
use crate::video::view::View;

const BANDS: usize = 6;
const BAND_TILES: usize = 16;
const TILE_DOTS: usize = 8;
/// The original map is 32 rows high, while the six-band pattern repeats
/// every six rows, so its vertical scroll wraps at the map's 256 lines.
const MAP_ROWS: usize = 32;
const MAP_LINES: usize = MAP_ROWS * TILE_DOTS;
const PARTS: i32 = 256;
const LINES_WHILE_GLIDING: usize = 2;
const EDGE_LINES: usize = 20;

fn round_at(value: i32, period: i32) -> i32 {
    let left = value % period;
    if left < 0 { left + period } else { left }
}

/// `MenuExchangeBackground`: makes the picture behind the exchange of
/// members: its map, its colours, and which layers are seen where.
#[allow(clippy::too_many_arguments)]
pub fn menu_exchange_background(
    state: &mut MenuState,
    picture: &mut Picture,
    exchange_colours: &[u16],
    jp: bool,
) {
    const COLOURS: usize = 24;
    const COLOUR_COUNT: usize = 8;
    let palettes = [6u8, 7, 6, 6, 7, 6];
    for row in 0..MAP_ROWS {
        let band = row % BANDS;
        for column in 0..MENU_ROW {
            let tile = FRONT_EXCHANGE + (band * BAND_TILES + column % BAND_TILES) as u16;
            let at = menu_at(LAYER_3, column, row);
            if let Some(slot) = state.cell_mut(at) {
                *slot = menu_cell(
                    tile,
                    palettes.get(band).copied().unwrap_or(0) * LOOK_FIRST_PALETTE,
                );
            }
        }
    }
    menu_colours(picture, COLOURS, exchange_colours.get(..COLOUR_COUNT).unwrap_or(&[]));
    menu_show(state, MenuPart::Layer3, jp);
    let seen = &mut state.lines[LINES_WHILE_GLIDING].runs;
    seen.run[0] = LineRun {
        lines: EDGE_LINES as u8,
        each: false,
        value: [i16::from(SHOW_2 | SHOW_3), 0, 0, 0],
    };
    seen.run[1] = LineRun {
        lines: (SCREEN_LINES - 2 * EDGE_LINES) as u8,
        each: false,
        value: [i16::from(SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES), 0, 0, 0],
    };
    seen.run[2] = seen.run[0];
    seen.count = 3;
    state.mix.main = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
    picture.wide = true;
    picture.tall = true;
    state.pattern_frames = 0;
}

/// `MenuExchangeWaves`: moves the picture behind the exchange of members on
/// by a frame.
pub fn menu_exchange_waves(state: &mut MenuState) {
    state.pattern_frames = state.pattern_frames.wrapping_add(1);
}

const WAVE_ENTRIES: i32 = 32;
const A_LINE: i32 = 2 * PARTS;
const A_FRAME: i32 = PARTS / 4;

fn wave_on(state: &MenuState, waves: &[i16], line: i32) -> i32 {
    let phase = round_at(
        ((state.pattern_frames % (WAVE_ENTRIES as u32 * PARTS as u32)) as i32) * A_FRAME
            + line * A_LINE,
        WAVE_ENTRIES * PARTS,
    );
    let from = waves
        .get((phase / PARTS) as usize)
        .copied()
        .map_or(0, i32::from);
    let to = waves
        .get((phase / PARTS + 1) as usize)
        .copied()
        .map_or(0, i32::from);
    from * PARTS + (to - from) * (phase % PARTS)
}

fn show_pattern(state: &MenuState, picture: &mut Picture, view: View, waves: &[i16]) {
    const A_FRAME_DOTS: i32 = PARTS / 8;
    const ACROSS_DOTS: i32 = (BAND_TILES * TILE_DOTS) as i32;
    let across = ((state.pattern_frames as i32).wrapping_mul(A_FRAME_DOTS))
        .rem_euclid(ACROSS_DOTS * PARTS);
    let down = round_at(
        -PARTS - (state.pattern_frames as i32 * A_FRAME_DOTS)
            .rem_euclid(MAP_LINES as i32 * PARTS),
        MAP_LINES as i32 * PARTS,
    );
    let first = picture.first_line(&view);
    let last = picture.last_line(&view);
    for line in first..=last {
        let x = round_at(across + wave_on(state, waves, line), ACROSS_DOTS * PARTS);
        let scroll_x = x / PARTS;
        let scroll_x_part = x % PARTS;
        let scroll_y = round_at(line + down / PARTS, MAP_LINES as i32) - line;
        let scroll_y_part = down % PARTS;
        picture
            .lines_tall(LINE_SCROLL_X + LAYER_3 as u32)
            .set(line, scroll_x);
        picture
            .lines_tall(LINE_SCROLL_X_SUB + LAYER_3 as u32)
            .set(line, scroll_x_part);
        picture
            .lines_tall(LINE_SCROLL_Y + LAYER_3 as u32)
            .set(line, scroll_y);
        picture
            .lines_tall(LINE_SCROLL_Y_SUB + LAYER_3 as u32)
            .set(line, scroll_y_part);
        if line < 0 || line >= SCREEN_LINES as i32 {
            picture.line_set_tall(LineSet::Main, line, SHOW_3);
        }
    }
    for line in first..=last {
        picture.line_set_beside(LineSet::Main, line, SHOW_3);
    }
}

/// `MenuNameLineTable`: shades the window that explains the entering of a
/// name, from its top to its foot sixteen strips, each a shade darker than
/// the one above.
pub fn menu_name_line_table(picture: &mut Picture) {
    const FIRST_LINE: i32 = 96;
    const STRIP_LINES: i32 = 3;
    const STRIPS: i32 = 16;
    const LIGHTEST: i32 = 8;
    const GREY: i32 = 0x0421;
    for n in 0..STRIPS * STRIP_LINES {
        let light = LIGHTEST - n / STRIP_LINES;
        let line = FIRST_LINE + n;
        picture.lines(LINE_BLEND_LAYERS).set(line, i32::from(SHOW_2));
        picture.lines(LINE_HALF).set(line, 0);
        picture.lines(LINE_SUBTRACT).set(line, i32::from(light < 0));
        picture.lines(LINE_FIXED).set(line, if light < 0 { -light } else { light } * GREY);
    }
}

/// `MenuPartyLines`: the last word on the picture's lines, at the end of
/// `MenuCommit`: the pattern behind the exchange, up to the window's edges,
/// and the shading of the notice over the letters of a name.
pub fn menu_party_lines(
    state: &mut MenuState,
    picture: &mut Picture,
    view: View,
    exchange_waves: &[i16],
    name_notice_open: bool,
) {
    if picture.wide {
        show_pattern(state, picture, view, exchange_waves);
    }
    if name_notice_open {
        menu_name_line_table(picture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::ROW_STAYS;
    use crate::video::picture::{Picture, VideoResources};

    #[test]
    fn exchange_background_and_waves_fill_pattern_and_scroll_lines() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let waves: Vec<i16> = (0..64).map(|n| (n % 5) as i16).collect();
        let colours = [0x1111u16; 8];
        menu_exchange_background(&mut state, &mut picture, &colours, false);
        assert!(picture.wide);
        assert!(picture.tall);
        assert_eq!(state.mix.main, SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES);
        assert_eq!(state.lines[2].runs.count, 3);
        assert_eq!(state.cell(menu_at(LAYER_3, 0, 0)).tile, FRONT_EXCHANGE);
        assert_eq!(state.cell(menu_at(LAYER_3, 0, 1)).tile, FRONT_EXCHANGE + 16);
        assert_eq!(picture.colours[24], 0x1111);
        assert_eq!(state.row_shown[2][0], 0);
        let view = View {
            margin_rows: 12,
            ..View::default()
        };
        menu_exchange_waves(&mut state);
        assert_eq!(state.pattern_frames, 1);
        let mut state_for_lines = state.clone();
        state_for_lines.row_shown = [[ROW_STAYS; crate::menu::PAGE_ROWS]; 3];
        menu_party_lines(&mut state_for_lines, &mut picture, view, &waves, true);
        let first = picture.first_line(&view);
        let scroll_x = picture
            .lines_tall(LINE_SCROLL_X + LAYER_3 as u32)
            .get(first)
            .unwrap_or(0);
        assert_eq!(scroll_x, 3);
        // The original wraps the six-row pattern at the 32-row map, not at
        // the pattern's own six rows.
        assert_eq!(
            picture
                .lines_tall(LINE_SCROLL_Y + LAYER_3 as u32)
                .get(0)
                .unwrap_or(0),
            254
        );
        assert_eq!(
            picture
                .lines(LINE_BLEND_LAYERS)
                .get(96)
                .unwrap_or(0),
            i32::from(SHOW_2)
        );
        assert_eq!(picture.lines(LINE_SUBTRACT).get(96).unwrap_or(1), 0);
    }
}

