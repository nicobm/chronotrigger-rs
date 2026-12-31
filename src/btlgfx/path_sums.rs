//! `path_sums.c`: whether a mover has come close to its goal.

use crate::btlgfx::ways::Point;

/// `BattleGfxIsNear`: whether a place is less than so many dots from a
/// goal, both across and down.
#[must_use]
pub fn battle_gfx_is_near(place: Point, goal: Point, limit: i32) -> bool {
    (i32::from(place.x) - i32::from(goal.x)).abs() < limit
        && (i32::from(place.y) - i32::from(goal.y)).abs() < limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_checks_both_axes_strictly() {
        let goal = Point { x: 10, y: 20 };
        assert!(battle_gfx_is_near(Point { x: 11, y: 19 }, goal, 2));
        assert!(!battle_gfx_is_near(Point { x: 12, y: 20 }, goal, 2));
        assert!(!battle_gfx_is_near(Point { x: 10, y: 22 }, goal, 2));
        assert!(battle_gfx_is_near(Point { x: 10, y: 20 }, goal, 1));
    }
}
