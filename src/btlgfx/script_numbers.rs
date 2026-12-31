//! `script_numbers.c`: the animation scripts' command that lets the numbers
//! of hits and cures bounce over the fighters.

use crate::btlgfx::art::{COMMON_TILES, PALETTE_GAIN, PALETTE_LOSS};
use crate::btlgfx::fighter_records::battle_gfx_number_tiles;
use crate::btlgfx::figures::{FIGHTERS, FigurePicture};
use crate::btlgfx::scripts::{COLOUR_LOOPS, ScriptState};
use crate::btlgfx::ways::WaysState;
use crate::video::picture::Sprite;

pub const SHOWN_PAGES: usize = 6;
pub const POINTS_NONE: u8 = 0;
pub const POINTS_HP_GAIN: u8 = 1;
pub const POINTS_MP_GAIN: u8 = 2;
pub const POINTS_HP_LOSS: u8 = 3;
pub const POINTS_MP_LOSS: u8 = 4;
pub const POINTS_MISS: u8 = 5;

const DIGITS: usize = 4;
const SECOND_HALF: u16 = 0x100;
const TILE_MISS_LEFT: u16 = 0x9A;
const TILE_MISS_RIGHT: u16 = 0x9B;

const DIGIT_COLUMNS: [[i8; DIGITS]; DIGITS] = [
    [-16, -8, 0, 8],
    [-20, -12, -4, 4],
    [-24, -16, -8, 0],
    [-28, -20, -12, -4],
];

/// `ShownPoints`: the points and kind over one fighter for one blow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShownPoints {
    pub points: u16,
    pub kind: u8,
}

fn clear_numbers(state: &mut ScriptState, pictures: &mut [FigurePicture; FIGHTERS]) {
    for figure in pictures.iter_mut() {
        figure.number.on = false;
    }
    for loop_state in state.colour_loops.iter_mut().take(COLOUR_LOOPS) {
        loop_state.on = false;
    }
}

fn number_place(figure: &FigurePicture, ways: &WaysState, number: usize) -> (i16, i16) {
    let mover = ways
        .figure_mover(number)
        .copied()
        .unwrap_or_default();
    if !figure.number_on_body {
        (mover.x, mover.y)
    } else {
        (
            (i32::from(mover.x) + i32::from(figure.body_x)) as i16,
            (i32::from(mover.y) + i32::from(figure.body_y)) as i16,
        )
    }
}

fn places_left_out(points: u16) -> usize {
    if points < 10 {
        3
    } else if points < 100 {
        2
    } else if points < 1000 {
        1
    } else {
        0
    }
}

fn make_number(
    figure: &mut FigurePicture,
    ways: &WaysState,
    number: usize,
    shown: &ShownPoints,
) {
    if shown.kind == POINTS_NONE {
        return;
    }
    let place = number_place(figure, ways, number);
    let mut tiles: [u16; DIGITS] = [0, 0, TILE_MISS_LEFT, TILE_MISS_RIGHT];
    let mut left_out = 2;
    let gain = shown.kind == POINTS_HP_GAIN || shown.kind == POINTS_MP_GAIN;
    if shown.kind != POINTS_MISS {
        battle_gfx_number_tiles(u32::from(shown.points), &mut tiles);
        left_out = places_left_out(shown.points);
    }
    if shown.kind == POINTS_MP_GAIN || shown.kind == POINTS_MP_LOSS {
        figure.number_bounces_low = true;
    }
    for n in 0..DIGITS {
        let column = DIGIT_COLUMNS
            .get(left_out)
            .and_then(|line| line.get(n))
            .copied()
            .unwrap_or(0);
        figure.number.digits[n] = Sprite {
            x: (i32::from(place.0) + i32::from(column)) as i16,
            y: place.1,
            tile: (COMMON_TILES as u16).wrapping_add(tiles[n] | SECOND_HALF),
            palette: if gain { PALETTE_GAIN } else { PALETTE_LOSS },
            priority: 3,
            shown: n >= left_out,
            ..Sprite::default()
        };
    }
    figure.number.on = true;
}

/// `BattleGfxScriptNumbers`: shows the numbers of points over all fighters,
/// staying at the command until they have bounced and gone.
pub fn battle_gfx_script_numbers(
    state: &mut ScriptState,
    pictures: &mut [FigurePicture; FIGHTERS],
    ways: &WaysState,
    _part: usize,
    command: &[u8],
    shown_points: &[[ShownPoints; FIGHTERS]],
) -> u8 {
    const PAGE: u8 = 0x07;
    if !state.action_show.numbers_shown {
        state.action_show.numbers_shown = true;
        state.numbers_made = false;
        clear_numbers(state, pictures);
        return 0;
    }
    if !state.numbers_made {
        state.numbers_made = true;
        state.action_show.number_step = 0;
        let page = command.first().copied().unwrap_or(0) & PAGE;
        state.action_show.number_page = page;
        let page_points = shown_points.get(usize::from(page));
        for (fighter, picture) in pictures.iter_mut().enumerate() {
            if let Some(shown) = page_points.and_then(|page| page.get(fighter)) {
                make_number(picture, ways, fighter, shown);
            }
        }
        state.action_show.numbers_bounce = true;
        return 0;
    }
    if state.action_show.numbers_bounce {
        return 0;
    }
    state.action_show.numbers_shown = false;
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::{ActionShow, ScriptState};
    use crate::btlgfx::ways::{Facing, Mover};

    #[test]
    fn numbers_clear_make_and_finish_in_three_steps() {
        let mut state = ScriptState {
            action_show: ActionShow {
                actor: 0,
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        state.colour_loops[1].on = true;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].number.on = true;
        let mut ways = WaysState::default();
        for mover in ways.movers.iter_mut().take(3) {
            *mover = Mover {
                x: 100,
                y: 50,
                facing: Facing::Right,
                ..Mover::default()
            };
        }
        let mut page = [ShownPoints::default(); FIGHTERS];
        page[0] = ShownPoints {
            points: 42,
            kind: POINTS_HP_LOSS,
        };
        page[1] = ShownPoints {
            points: 0,
            kind: POINTS_MISS,
        };
        page[2] = ShownPoints {
            points: 305,
            kind: POINTS_MP_GAIN,
        };
        let mut shown_points = [[ShownPoints::default(); FIGHTERS]; SHOWN_PAGES];
        shown_points[2] = page;
        assert_eq!(
            battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[2], &shown_points),
            0
        );
        assert!(state.action_show.numbers_shown);
        assert!(!pictures[0].number.on);
        assert!(!state.colour_loops[1].on);
        assert_eq!(
            battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[2], &shown_points),
            0
        );
        assert_eq!(state.action_show.number_page, 2);
        assert!(state.action_show.numbers_bounce);
        assert!(pictures[0].number.on);
        let number = pictures[0].number;
        assert!(!number.digits[0].shown);
        assert!(!number.digits[1].shown);
        assert!(number.digits[2].shown);
        assert_eq!(number.digits[2].x, 100 - 8);
        assert_eq!(number.digits[3].x, 100);
        assert_eq!(number.digits[2].tile, 0x194);
        assert_eq!(number.digits[3].tile, 0x192);
        assert_eq!(number.digits[2].palette, PALETTE_LOSS);
        assert_eq!(number.digits[2].priority, 3);
        assert!(pictures[1].number.on);
        assert_eq!(pictures[1].number.digits[2].tile, 0x19A);
        assert_eq!(pictures[1].number.digits[3].tile, 0x19B);
        assert_eq!(pictures[1].number.digits[2].x, 92);
        assert!(pictures[2].number.on);
        assert!(pictures[2].number_bounces_low);
        assert!(!pictures[2].number.digits[0].shown);
        assert!(pictures[2].number.digits[1].shown);
        assert_eq!(pictures[2].number.digits[1].x, 100 - 12);
        assert_eq!(pictures[2].number.digits[1].tile, 0x193);
        assert_eq!(pictures[2].number.digits[2].tile, 0x190);
        assert_eq!(pictures[2].number.digits[3].tile, 0x195);
        assert_eq!(pictures[2].number.digits[1].palette, PALETTE_GAIN);
        assert_eq!(
            battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[2], &shown_points),
            0
        );
        state.action_show.numbers_bounce = false;
        assert_eq!(
            battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[2], &shown_points),
            1
        );
        assert!(!state.action_show.numbers_shown);
    }

    #[test]
    fn numbers_on_body_follow_the_body_offset() {
        let mut state = ScriptState::default();
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].number_on_body = true;
        pictures[0].body_x = 5;
        pictures[0].body_y = -10;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 30,
            y: 40,
            ..Mover::default()
        };
        let mut page = [ShownPoints::default(); FIGHTERS];
        page[0] = ShownPoints {
            points: 7,
            kind: POINTS_HP_GAIN,
        };
        let shown_points = [page];
        battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[0], &shown_points);
        battle_gfx_script_numbers(&mut state, &mut pictures, &ways, 0, &[0], &shown_points);
        assert_eq!(pictures[0].number.digits[3].x, 31);
        assert_eq!(pictures[0].number.digits[3].y, 30);
        assert_eq!(pictures[0].number.digits[3].tile, 0x197);
    }
}
