//! `fighter_boxes.c`: the boxes that fighters take up on the field, and
//! whether they touch each other or something in the way.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureFront, FigureHiding, FigureMotionState, FigurePicture,
};
use crate::btlgfx::ways::{Point, WaysState};
use crate::video::picture::SCREEN_WIDTH;

pub const FIELD_SQUARES: usize = 256;
pub const SQUARE_WALL: u8 = 0x40;
pub const SQUARE_HOLE: u8 = 0x80;
pub const SETUP_PARTY_SQUARES_FREE: u8 = 0x04;

/// `Box`: a fighter's box on the field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FighterBox {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}

/// The field squares, boxes and places that the box checks share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxesState {
    pub box_places: [Point; FIGHTERS],
    pub boxes: [FighterBox; FIGHTERS],
    pub ground_map: [u8; FIELD_SQUARES],
    pub taken_squares: [u8; FIELD_SQUARES],
    pub ground_free: bool,
}

impl Default for BoxesState {
    fn default() -> Self {
        Self {
            box_places: [Point::default(); FIGHTERS],
            boxes: [FighterBox::default(); FIGHTERS],
            ground_map: [0; FIELD_SQUARES],
            taken_squares: [0; FIELD_SQUARES],
            ground_free: false,
        }
    }
}

fn on_the_field(edge: i32) -> i16 {
    let most = SCREEN_WIDTH as i32 - 1;
    edge.clamp(0, most) as i16
}

/// `square_of`: the field square that a place is in, held on the field.
#[must_use]
pub fn square_of(place: Point) -> u8 {
    let column = (i32::from(place.x).clamp(0, 255)) >> 4;
    let row = (i32::from(place.y).clamp(0, 255)) >> 4;
    (row * 16 + column) as u8
}

/// `BattleGfxFindBox`: works out one fighter's box from the place it is
/// tried at.
pub fn battle_gfx_find_box(
    pictures: &[FigurePicture; FIGHTERS],
    boxes: &mut BoxesState,
    figure: usize,
    setup: u8,
) {
    const MARGIN: i32 = 8;
    let Some(own) = pictures.get(figure) else {
        return;
    };
    let Some(place) = boxes.box_places.get(figure).copied() else {
        return;
    };
    let below = if setup & SETUP_PARTY_SQUARES_FREE != 0 {
        0
    } else {
        MARGIN
    };
    let half = i32::from(own.half_width);
    let height = i32::from(own.box_height);
    let place_x = i32::from(place.x);
    let place_y = i32::from(place.y);
    if let Some(slot) = boxes.boxes.get_mut(figure) {
        *slot = FighterBox {
            left: on_the_field(place_x - half),
            top: on_the_field(place_y - height),
            right: on_the_field(place_x + half),
            bottom: on_the_field(place_y + below),
        };
    }
}

/// `BattleGfxFindAllBoxes`: notes where every present fighter stands and
/// works out its box.
pub fn battle_gfx_find_all_boxes(
    pictures: &[FigurePicture; FIGHTERS],
    figures: &FigureMotionState,
    ways: &WaysState,
    boxes: &mut BoxesState,
    setup: u8,
) {
    for n in 0..FIGHTERS {
        if figures.present.get(n).copied().unwrap_or(false)
            && let Some(mover) = ways.figure_mover(n)
            && let Some(place) = boxes.box_places.get_mut(n)
        {
            *place = Point {
                x: mover.x,
                y: mover.y,
            };
            battle_gfx_find_box(pictures, boxes, n, setup);
        }
    }
}

/// `BattleGfxTouchesFighter`: whether a fighter's box touches another's.
#[must_use]
pub fn battle_gfx_touches_fighter(
    figures: &FigureMotionState,
    boxes: &BoxesState,
    figure: usize,
    other: usize,
) -> bool {
    let Some(one) = boxes.boxes.get(figure) else {
        return false;
    };
    let Some(two) = boxes.boxes.get(other) else {
        return false;
    };
    if other == figure
        || !figures.present.get(other).copied().unwrap_or(false)
        || figures.hiding.get(other).copied().unwrap_or_default() == FigureHiding::KeptBack
        || figures.front.get(other).copied().unwrap_or_default() == FigureFront::Free
    {
        return false;
    }
    one.left <= two.right
        && two.left <= one.right
        && one.top <= two.bottom
        && two.top <= one.bottom
}

/// `BattleGfxTouchesAnybody`: the first of all others whose box a fighter's
/// touches, or `FIGHTER_NONE`.
#[must_use]
pub fn battle_gfx_touches_anybody(
    figures: &FigureMotionState,
    boxes: &BoxesState,
    figure: usize,
) -> u8 {
    for other in 0..FIGHTERS {
        if battle_gfx_touches_fighter(figures, boxes, figure, other) {
            return other as u8;
        }
    }
    FIGHTER_NONE
}

/// `BattleGfxTouchesObstacle`: whether a fighter's box lies over a square
/// it cannot stand on.
#[must_use]
pub fn battle_gfx_touches_obstacle(boxes: &BoxesState, figure: usize) -> bool {
    const SQUARE: i32 = 16;
    const ROW: i32 = 16;
    let Some(one) = boxes.boxes.get(figure) else {
        return false;
    };
    let closed = if boxes.ground_free {
        SQUARE_WALL
    } else {
        SQUARE_WALL | SQUARE_HOLE
    };
    let top = i32::from(one.top) / SQUARE;
    let bottom = i32::from(one.bottom) / SQUARE;
    let left = i32::from(one.left) / SQUARE;
    let right = i32::from(one.right) / SQUARE;
    for row in top..=bottom {
        for column in left..=right {
            let index = row * ROW + column;
            if let Some(square) = boxes
                .ground_map
                .get(usize::try_from(index).unwrap_or(usize::MAX))
                && square & closed != 0
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::ways::Mover;

    fn fixture() -> ([FigurePicture; FIGHTERS], FigureMotionState, WaysState, BoxesState) {
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].half_width = 10;
        pictures[0].box_height = 20;
        pictures[1].half_width = 8;
        pictures[1].box_height = 12;
        let mut figures = FigureMotionState::default();
        figures.present[0] = true;
        figures.present[1] = true;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 4,
            y: 10,
            ..Mover::default()
        };
        ways.movers[1] = Mover {
            x: 14,
            y: 12,
            ..Mover::default()
        };
        (pictures, figures, ways, BoxesState::default())
    }

    #[test]
    fn boxes_are_found_clamped_and_touch_by_overlap() {
        let (pictures, mut figures, ways, mut boxes) = fixture();
        battle_gfx_find_all_boxes(&pictures, &figures, &ways, &mut boxes, 0);
        assert_eq!(
            boxes.boxes[0],
            FighterBox {
                left: 0,
                top: 0,
                right: 14,
                bottom: 18
            }
        );
        assert_eq!(
            boxes.boxes[1],
            FighterBox {
                left: 6,
                top: 0,
                right: 22,
                bottom: 20
            }
        );
        assert!(battle_gfx_touches_fighter(&figures, &boxes, 0, 1));
        assert_eq!(battle_gfx_touches_anybody(&figures, &boxes, 0), 1);
        assert_eq!(battle_gfx_touches_anybody(&figures, &boxes, 1), 0);
        figures.front[1] = FigureFront::Free;
        assert!(!battle_gfx_touches_fighter(&figures, &boxes, 0, 1));
        figures.front[1] = FigureFront::Usual;
        figures.hiding[1] = FigureHiding::KeptBack;
        assert!(!battle_gfx_touches_fighter(&figures, &boxes, 0, 1));
        figures.hiding[1] = FigureHiding::Seen;
        figures.present[1] = false;
        assert!(!battle_gfx_touches_fighter(&figures, &boxes, 0, 1));
        assert_eq!(battle_gfx_touches_anybody(&figures, &boxes, 0), FIGHTER_NONE);
        battle_gfx_find_all_boxes(&pictures, &figures, &ways, &mut boxes, SETUP_PARTY_SQUARES_FREE);
        assert_eq!(boxes.boxes[0].bottom, 10);
    }

    #[test]
    fn obstacles_check_squares_and_ground_free() {
        let (_pictures, _figures, _ways, mut boxes) = fixture();
        boxes.boxes[0] = FighterBox {
            left: 0,
            top: 0,
            right: 31,
            bottom: 15,
        };
        boxes.ground_map[1] = SQUARE_HOLE;
        assert!(battle_gfx_touches_obstacle(&boxes, 0));
        boxes.ground_free = true;
        assert!(!battle_gfx_touches_obstacle(&boxes, 0));
        boxes.ground_map[1] = SQUARE_WALL;
        assert!(battle_gfx_touches_obstacle(&boxes, 0));
        boxes.ground_map[1] = 0;
        boxes.boxes[0] = FighterBox::default();
        assert!(!battle_gfx_touches_obstacle(&boxes, 0));
    }
}
