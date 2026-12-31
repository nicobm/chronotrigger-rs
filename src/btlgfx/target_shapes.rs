//! `target_shapes.c`: areas on the battlefield: who stands in a row, a
//! triangle, a line or a circle.

use crate::btlgfx::figures::{
    FIGHTER_NONE, FigureMotionState, FigureHiding, MEMBERS, FIGHTERS,
    FIRST_ENEMY,
};
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_sine_times};
use crate::btlgfx::target_groups::{
    battle_gfx_close_list_gap, battle_gfx_put_middle_first,
};
use crate::btlgfx::ways::{HALF_TURN, Point, QUARTER_TURN, WaysData, WaysState, mover_place};

pub const AREA_LINE: u8 = 0;
pub const AREA_CIRCLE: u8 = 1;
pub const AREA_TRIANGLE: u8 = 2;
pub const AREA_ROW: u8 = 3;

/// `SearchArea`: the area that target groups and the rules look in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchArea {
    pub shape: u8,
    pub of_members: bool,
    pub fighters: [u8; 2],
    pub size: u8,
    pub ends_at_second: bool,
}

pub struct TargetShapesContext<'a> {
    pub figures: &'a FigureMotionState,
    pub ways: &'a WaysState,
    pub data: &'a WaysData<'a>,
    pub search_area: &'a SearchArea,
    pub member_sits_out: &'a [bool; MEMBERS],
}

fn can_be_hit(context: &TargetShapesContext<'_>, fighter: usize) -> bool {
    context.figures.present.get(fighter).copied().unwrap_or(false)
        && context.figures.hiding.get(fighter).copied().unwrap_or_default()
            != FigureHiding::KeptBack
        && !context.figures.is_out.get(fighter).copied().unwrap_or(false)
        && !(fighter < MEMBERS
            && context
                .member_sits_out
                .get(fighter)
                .copied()
                .unwrap_or(false))
}

fn list_those_inside(
    context: &TargetShapesContext<'_>,
    list: &mut [u8; FIGHTERS + 1],
    of_members: bool,
    left_out: u8,
    is_inside: impl Fn(Point) -> bool,
) {
    let mut found = 1;
    list.fill(FIGHTER_NONE);
    let (first, end) = if of_members {
        (0, MEMBERS)
    } else {
        (FIRST_ENEMY, FIGHTERS)
    };
    for n in first..end {
        if n as u8 != left_out
            && can_be_hit(context, n)
            && let Some(mover) = context.ways.figure_mover(n)
            && is_inside(mover_place(mover))
        {
            if let Some(slot) = list.get_mut(found) {
                *slot = n as u8;
            }
            found += 1;
        }
    }
}

fn list_length(list: &[u8; FIGHTERS + 1]) -> usize {
    let mut length = 0;
    while length < list.len() && list[length] != FIGHTER_NONE {
        length += 1;
    }
    length
}

fn empty_list(list: &mut [u8; FIGHTERS + 1]) -> usize {
    list.fill(FIGHTER_NONE);
    0
}

fn is_in_row(height: i32, place: Point) -> bool {
    const REACH: i32 = 32;
    let y = i32::from(place.y);
    (height - REACH..=height + REACH).contains(&y)
}

/// `BattleGfxFindInRow`: lists those at about the same height as a fighter.
pub fn battle_gfx_find_in_row(
    context: &TargetShapesContext<'_>,
    list: &mut [u8; FIGHTERS + 1],
) -> usize {
    let middle = context.search_area.fighters[0];
    if usize::from(middle) >= FIGHTERS {
        return empty_list(list);
    }
    let height = context
        .ways
        .figure_mover(usize::from(middle))
        .map_or(0, |mover| i32::from(mover.y));
    list_those_inside(
        context,
        list,
        context.search_area.of_members,
        middle,
        |place| is_in_row(height, place),
    );
    list[0] = middle;
    list_length(list)
}

#[derive(Clone, Copy, Debug, Default)]
struct Sector {
    from: Point,
    first: u8,
    last: u8,
}

fn is_in_sector(
    sector: &Sector,
    place: Point,
    data: &WaysData<'_>,
) -> bool {
    let angle = battle_gfx_angle_between(sector.from, place, data.quarter_directions);
    if sector.last < sector.first {
        angle <= sector.last || angle >= sector.first
    } else {
        angle >= sector.first && angle <= sector.last
    }
}

fn swap_points(one: &mut Point, other: &mut Point) {
    std::mem::swap(one, other);
}

fn order_corners(a: &mut Point, b: &mut Point, c: &mut Point) {
    if c.x >= a.x {
        swap_points(c, a);
    }
    if c.x >= b.x {
        swap_points(c, b);
    }
    if a.x >= b.x {
        swap_points(a, b);
    }
    if c.x == a.x {
        if c.y < a.y {
            swap_points(c, a);
        }
    } else if a.x == b.x {
        if b.y < a.y {
            swap_points(b, a);
        }
    } else if a.y > b.y || a.y > c.y {
        swap_points(c, b);
    }
}

fn corner_sector(corner: Point, first: Point, last: Point, data: &WaysData<'_>) -> Sector {
    Sector {
        from: corner,
        first: battle_gfx_angle_between(corner, first, data.quarter_directions),
        last: battle_gfx_angle_between(corner, last, data.quarter_directions),
    }
}

/// `BattleGfxFindInTriangle`: lists enemies inside the party's triangle.
pub fn battle_gfx_find_in_triangle(
    context: &TargetShapesContext<'_>,
    list: &mut [u8; FIGHTERS + 1],
) -> usize {
    let mut a = context
        .ways
        .figure_mover(0)
        .map_or(Point::default(), mover_place);
    let mut b = context
        .ways
        .figure_mover(1)
        .map_or(Point::default(), mover_place);
    let mut c = context
        .ways
        .figure_mover(2)
        .map_or(Point::default(), mover_place);
    order_corners(&mut a, &mut b, &mut c);
    let sectors = [
        corner_sector(a, b, c, context.data),
        corner_sector(b, c, a, context.data),
        corner_sector(c, a, b, context.data),
    ];
    list_those_inside(context, list, false, FIGHTER_NONE, |place| {
        sectors
            .iter()
            .all(|sector| is_in_sector(sector, place, context.data))
    });
    battle_gfx_close_list_gap(list);
    list_length(list)
}

fn point_beside(place: Point, angle: u8, far: i32, data: &WaysData<'_>) -> Point {
    Point {
        x: (i32::from(place.x)
            + i32::from(battle_gfx_sine_times(
                angle.wrapping_add(QUARTER_TURN),
                far,
                data.fine_sine_table,
            ))) as i16,
        y: (i32::from(place.y)
            + i32::from(battle_gfx_sine_times(
                angle,
                far,
                data.fine_sine_table,
            ))) as i16,
    }
}

/// `BattleGfxFindInLine`: lists those on a line through two fighters.
pub fn battle_gfx_find_in_line(
    context: &TargetShapesContext<'_>,
    list: &mut [u8; FIGHTERS + 1],
) -> usize {
    const SIZE_STEP: i32 = 8;
    let one = context.search_area.fighters[0];
    let other = context.search_area.fighters[1];
    if usize::from(one) >= FIGHTERS || usize::from(other) >= FIGHTERS {
        return empty_list(list);
    }
    let half_width = i32::from(context.search_area.size) * SIZE_STEP;
    let from = context
        .ways
        .figure_mover(usize::from(one))
        .map_or(Point::default(), mover_place);
    let to = context
        .ways
        .figure_mover(usize::from(other))
        .map_or(Point::default(), mover_place);
    let angle = battle_gfx_angle_between(from, to, context.data.quarter_directions);
    let first_edge = Sector {
        from: point_beside(from, angle.wrapping_sub(QUARTER_TURN), half_width, context.data),
        first: angle,
        last: angle.wrapping_add(QUARTER_TURN),
    };
    let second_edge = if context.search_area.ends_at_second {
        Sector {
            from: point_beside(to, angle.wrapping_add(QUARTER_TURN), half_width, context.data),
            first: angle.wrapping_add(HALF_TURN),
            last: angle.wrapping_sub(QUARTER_TURN),
        }
    } else {
        Sector {
            from: point_beside(from, angle.wrapping_add(QUARTER_TURN), half_width, context.data),
            first: angle.wrapping_sub(QUARTER_TURN),
            last: angle,
        }
    };
    let edges = [first_edge, second_edge];
    list_those_inside(
        context,
        list,
        context.search_area.of_members,
        other,
        |place| {
            edges
                .iter()
                .all(|sector| is_in_sector(sector, place, context.data))
        },
    );
    battle_gfx_put_middle_first(list, other, context.search_area);
    list_length(list)
}

fn squares_apart(one: i32, other: i32) -> i32 {
    const FURTHEST: i32 = 15;
    let squares = ((one >> 4) - (other >> 4)).abs();
    squares.min(FURTHEST)
}

fn is_in_circle(middle: Point, size: u8, place: Point) -> bool {
    let across = squares_apart(i32::from(place.x), i32::from(middle.x));
    let down = squares_apart(i32::from(place.y), i32::from(middle.y));
    (across * across + down * down) as u8 <= size
}

/// `BattleGfxFindInCircle`: lists those near a fighter.
pub fn battle_gfx_find_in_circle(
    context: &TargetShapesContext<'_>,
    list: &mut [u8; FIGHTERS + 1],
) -> usize {
    let fighter = context.search_area.fighters[0];
    if usize::from(fighter) >= FIGHTERS {
        return empty_list(list);
    }
    let middle = context
        .ways
        .figure_mover(usize::from(fighter))
        .map_or(Point::default(), mover_place);
    let size = context.search_area.size;
    list_those_inside(
        context,
        list,
        context.search_area.of_members,
        fighter,
        |place| is_in_circle(middle, size, place),
    );
    battle_gfx_put_middle_first(list, fighter, context.search_area);
    list_length(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::btlgfx::ways::{Mover, WaysData};
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn row_and_circle_find_the_expected_fighters() {
        let figures = FigureMotionState {
            present: [true; FIGHTERS],
            ..FigureMotionState::default()
        };
        let mut ways = WaysState::default();
        for (n, mover) in ways.movers.iter_mut().enumerate().take(FIGHTERS) {
            *mover = Mover {
                x: 20 + n as i16 * 16,
                y: if n == 4 { 120 } else { 40 },
                ..Mover::default()
            };
        }
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let sits_out = [false; MEMBERS];
        let area = SearchArea {
            shape: AREA_ROW,
            of_members: false,
            fighters: [3, 0],
            size: 0,
            ends_at_second: false,
        };
        let context = TargetShapesContext {
            figures: &figures,
            ways: &ways,
            data: &data,
            search_area: &area,
            member_sits_out: &sits_out,
        };
        let mut list = [FIGHTER_NONE; FIGHTERS + 1];
        assert_eq!(battle_gfx_find_in_row(&context, &mut list), 7);
        assert_eq!(list[0], 3);
        assert!(!list[..7].contains(&4));
        let area = SearchArea {
            shape: AREA_CIRCLE,
            of_members: false,
            fighters: [3, 0],
            size: 4,
            ends_at_second: false,
        };
        let context = TargetShapesContext {
            search_area: &area,
            ..context
        };
        assert!(battle_gfx_find_in_circle(&context, &mut list) >= 2);
        assert_eq!(list[0], 3);
    }
}
