//! `way_measures.c`: a way over the field measured before a script sends
//! somebody along it.

use crate::btlgfx::ways::{Point, WayMeasure, WaysState};

const DOT: i32 = 256;

/// `BattleGfxWayQuarter`: the point at the end of the first quarter of a
/// way.
#[must_use]
pub fn battle_gfx_way_quarter(from: Point, to: Point) -> Point {
    Point {
        x: (i32::from(from.x) + (i32::from(to.x) - i32::from(from.x)) / 4) as i16,
        y: (i32::from(from.y) + (i32::from(to.y) - i32::from(from.y)) / 4) as i16,
    }
}

fn share_of(way: i32, longer: i32) -> i16 {
    let share = way.abs() * DOT / longer;
    if way < 0 { -share as i16 } else { share as i16 }
}

/// `BattleGfxWaySteps`: divides a way into one-dot steps along its longer
/// side.
#[must_use]
pub fn battle_gfx_way_steps(from: Point, to: Point) -> WayMeasure {
    let across = i32::from(to.x) - i32::from(from.x);
    let down = i32::from(to.y) - i32::from(from.y);
    let longer_down = down.abs() > across.abs();
    let longer = if longer_down { down.abs() } else { across.abs() };
    if longer == 0 {
        return WayMeasure::default();
    }
    WayMeasure {
        step_x: share_of(across, longer),
        step_y: share_of(down, longer),
        longer: longer as u16,
        longer_down,
    }
}

/// `BattleGfxWayPeak`: divides a high leap into 64 steps and records the
/// peak and wait in the shared ways state.
pub fn battle_gfx_way_peak(ways: &mut WaysState, from: Point, to: Point) -> WayMeasure {
    const STEPS: i32 = 64;
    const HEIGHT: i32 = 64;
    const FRAMES_UP: u16 = 36;
    let across = i32::from(to.x) - i32::from(from.x);
    let down = i32::from(to.y) - i32::from(from.y);
    let peak = i32::from(from.y) + down / 2 - HEIGHT;
    ways.leap_peak = Point {
        x: (i32::from(from.x) + across / 2) as i16,
        y: peak.max(0) as i16,
    };
    ways.leap_wait = FRAMES_UP;
    WayMeasure {
        step_x: (across * (DOT / STEPS)) as i16,
        step_y: (down * (DOT / STEPS)) as i16,
        longer: STEPS as u16,
        longer_down: down.abs() > across.abs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_and_steps_measure_a_way() {
        let from = Point { x: 10, y: 20 };
        let to = Point { x: 50, y: 20 };
        assert_eq!(battle_gfx_way_quarter(from, to), Point { x: 20, y: 20 });
        let steps = battle_gfx_way_steps(from, to);
        assert_eq!(steps.step_x, 256);
        assert_eq!(steps.step_y, 0);
        assert_eq!(steps.longer, 40);
        assert!(!steps.longer_down);
        let steps = battle_gfx_way_steps(Point { x: 0, y: 0 }, Point { x: 10, y: -20 });
        assert_eq!(steps.step_x, 128);
        assert_eq!(steps.step_y, -256);
        assert_eq!(steps.longer, 20);
        assert!(steps.longer_down);
        assert_eq!(battle_gfx_way_steps(from, from).longer, 0);
    }

    #[test]
    fn peak_sets_leap_state_and_clamps_to_the_field() {
        let mut ways = WaysState::default();
        let peak = battle_gfx_way_peak(
            &mut ways,
            Point { x: 20, y: 10 },
            Point { x: 80, y: 90 },
        );
        assert_eq!(ways.leap_peak, Point { x: 50, y: 0 });
        assert_eq!(ways.leap_wait, 36);
        assert_eq!(peak.step_x, 240);
        assert_eq!(peak.step_y, 320);
        assert_eq!(peak.longer, 64);
        assert!(peak.longer_down);
        let _peak = battle_gfx_way_peak(
            &mut ways,
            Point { x: 20, y: 100 },
            Point { x: 80, y: 200 },
        );
        assert_eq!(ways.leap_peak.x, 50);
        assert_eq!(ways.leap_peak.y, 86);
    }
}
