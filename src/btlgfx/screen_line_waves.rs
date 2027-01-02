//! `screen_line_waves.c`: effects that shift the effect's picture line by
//! line, bend the edges of the windows, and two moves of a script's layer.

use crate::btlgfx::effect_arithmetic::battle_gfx_effect_sine_times;
use crate::btlgfx::screen::{
    BattleBounds, BattleWindows, LineScroll, ScreenScript,
};
use crate::btlgfx::ways::Point;
use crate::video::picture::{PICTURE_LEFT, PICTURE_RIGHT, WindowEdge, WindowRow};

pub const DRIFT_LINES: usize = 256;

/// The wave counters and drift/edge tables that the screen-line effects use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineWavesState {
    pub wave_count: u8,
    pub wave_clock: u8,
    pub line_drifts: [i16; DRIFT_LINES],
    pub line_drifts_on: [bool; DRIFT_LINES],
    pub edge_waves: [i8; 256],
}

impl Default for LineWavesState {
    fn default() -> Self {
        Self {
            wave_count: 0,
            wave_clock: 0,
            line_drifts: [0; DRIFT_LINES],
            line_drifts_on: [false; DRIFT_LINES],
            edge_waves: [0; 256],
        }
    }
}

/// `BattleGfxScatteredByte`: a number that looks random and changes every
/// frame.
#[must_use]
pub fn battle_gfx_scattered_byte(random_numbers: &[u8], frames: u8, at: u8) -> u8 {
    random_numbers
        .get(usize::from(at.wrapping_add(frames)))
        .copied()
        .unwrap_or(0)
}

fn pair_of(line: i32) -> i32 {
    (line + 1) >> 1
}

fn shrink_wave(state: &mut LineWavesState, by: u8) -> u8 {
    const AT_FIRST: u8 = 96;
    state.wave_count = state.wave_count.wrapping_add(by);
    AT_FIRST.wrapping_sub(state.wave_count)
}

fn place_of_layer(scripts: &[ScreenScript; 2]) -> Point {
    let first = &scripts[0];
    Point {
        x: (i32::from(first.layer_x) + i32::from(first.moved_x)) as i16,
        y: (i32::from(first.layer_y) + i32::from(first.moved_y)) as i16,
    }
}

/// `BattleGfxSmearLines`: smears the effect's picture upwards from a line
/// that rises by one each frame.
pub fn battle_gfx_smear_lines(
    windows: &mut BattleWindows,
    state: &mut LineWavesState,
    bounds: BattleBounds,
) {
    const LOWEST: i32 = 191;
    let start = LOWEST - i32::from(state.wave_count);
    let mut line = start;
    while line >= bounds.first_line {
        if let Some(scroll) = windows.effect_line_scroll_mut(line) {
            scroll.y = (start - line) as i16;
        }
        line -= 1;
    }
    state.wave_count = state.wave_count.wrapping_add(1);
}

/// `BattleGfxWaveOverLines`: waves the effect's picture about the drifted
/// places across the lines, while the wave gets smaller.
pub fn battle_gfx_wave_over_lines(
    windows: &mut BattleWindows,
    state: &mut LineWavesState,
    bounds: BattleBounds,
    frames: u8,
    scripts: &[ScreenScript; 2],
    battle_sines: &[u8],
    shrink: u8,
) {
    let size = shrink_wave(state, shrink);
    let frame = frames;
    let place = place_of_layer(scripts);
    for line in bounds.first_line..=bounds.last_line {
        let pair = pair_of(line);
        let drift = state
            .line_drifts
            .get((2 * pair) as usize & (DRIFT_LINES - 1))
            .copied()
            .unwrap_or(0);
        let across = i32::from(battle_gfx_effect_sine_times(
            battle_sines,
            (2 * i32::from(frame) + pair) as u8,
            size,
        ));
        let down = i32::from(battle_gfx_effect_sine_times(
            battle_sines,
            (4 * i32::from(frame) + pair) as u8,
            size / 2,
        ));
        if let Some(scroll) = windows.effect_line_scroll_mut(line) {
            *scroll = LineScroll {
                x: (i32::from(drift) + across) as i16,
                y: (i32::from(place.y) + down) as i16,
            };
        }
    }
}

fn battle_gfx_wave_whole(
    windows: &mut BattleWindows,
    state: &mut LineWavesState,
    bounds: BattleBounds,
    scripts: &[ScreenScript; 2],
    angle: u8,
    shrink: u8,
    battle_sines: &[u8],
) {
    let size = shrink_wave(state, shrink);
    let place = place_of_layer(scripts);
    for line in bounds.first_line..=bounds.last_line {
        let pair = pair_of(line);
        let across = i32::from(battle_gfx_effect_sine_times(
            battle_sines,
            angle.wrapping_add(pair as u8),
            size,
        ));
        let down = i32::from(battle_gfx_effect_sine_times(
            battle_sines,
            (2 * i32::from(angle) + pair) as u8,
            size,
        ));
        if let Some(scroll) = windows.effect_line_scroll_mut(line) {
            *scroll = LineScroll {
                x: (i32::from(place.x) + across) as i16,
                y: (i32::from(place.y) + down) as i16,
            };
        }
    }
}

/// `BattleGfxWaveOwnClock`: waves the picture by a count of its own.
pub fn battle_gfx_wave_own_clock(
    windows: &mut BattleWindows,
    state: &mut LineWavesState,
    bounds: BattleBounds,
    scripts: &[ScreenScript; 2],
    battle_sines: &[u8],
    shrink: u8,
) {
    const BEGINS_AT: u8 = 168;
    let angle = (state.wave_clock.wrapping_add(BEGINS_AT)).wrapping_mul(2);
    state.wave_clock = state.wave_clock.wrapping_add(1);
    battle_gfx_wave_whole(windows, state, bounds, scripts, angle, shrink, battle_sines);
}

/// `BattleGfxWaveByFrame`: waves the picture by the battle's count of
/// frames.
pub fn battle_gfx_wave_by_frame(
    windows: &mut BattleWindows,
    state: &mut LineWavesState,
    bounds: BattleBounds,
    scripts: &[ScreenScript; 2],
    battle_sines: &[u8],
    frames: u8,
    shrink: u8,
) {
    let angle = frames.wrapping_mul(2);
    battle_gfx_wave_whole(windows, state, bounds, scripts, angle, shrink, battle_sines);
}

fn bent(mut edge: WindowEdge, by: i32, carry: &mut bool) -> WindowEdge {
    if edge.left >= edge.right {
        return edge;
    }
    let wave = by as u8;
    let mut add = |value: f32| -> f32 {
        let sum = (value.round() as i32 as u8 as u32)
            + u32::from(wave)
            + u32::from(*carry);
        *carry = sum > 0xFF;
        (sum & 0xFF) as f32
    };
    if edge.left > PICTURE_LEFT as f32 {
        edge.left = add(edge.left);
    }
    if edge.right < PICTURE_RIGHT as f32 {
        edge.right = add(edge.right);
    }
    edge
}

/// `BattleGfxBendWindows`: bends the edges of both windows in the middle of
/// the screen, on 128 lines.
pub fn battle_gfx_bend_windows(
    windows: &mut BattleWindows,
    state: &LineWavesState,
    frames: u8,
) {
    const FIRST: i32 = 48;
    const END: i32 = 176;
    const WAVE: usize = 64;
    const HALF: usize = 32;
    let ahead = if frames & 1 != 0 { WAVE } else { HALF };
    // The original's carry was never cleared between sums: an edge could
    // be one further on after a sum that ran over.
    let mut carry = false;
    // The original bent both halves of the stretch in each turn: line 48+k
    // then line 112+k, each window in turn.
    for k in FIRST..FIRST + WAVE as i32 {
        let here = ((k - FIRST) as usize) % WAVE;
        let next = (here + 1) % WAVE;
        for line in [k, k + WAVE as i32] {
            if line >= END {
                continue;
            }
            for window in 0..2 {
                let base = window * ahead;
                let up = i32::from(state.edge_waves.get(base + here).copied().unwrap_or(0));
                let down = i32::from(state.edge_waves.get(base + next).copied().unwrap_or(0));
                if let Some(row) = windows.window_row_mut(window, line) {
                    let row_value = *row;
                    *row = WindowRow {
                        upper: bent(row_value.upper, up, &mut carry),
                        lower: bent(row_value.lower, down, &mut carry),
                    };
                }
            }
        }
    }
}

/// `BattleGfxScreenJitter`: puts a script's layer near a place, by chance
/// across and down.
pub fn battle_gfx_screen_jitter(
    script: &mut ScreenScript,
    place: Point,
    mask: u8,
    random_numbers: &[u8],
    frames: u8,
) {
    let across = i32::from(place.x)
        + i32::from(battle_gfx_scattered_byte(random_numbers, frames, mask) & mask);
    let down = i32::from(place.y)
        + i32::from(
            battle_gfx_scattered_byte(random_numbers, frames, across as u8) & mask,
        );
    script.layer_x = (-across) as i16;
    script.layer_y = (-down) as i16;
}

/// `BattleGfxScreenSwayDown`: a frame of a layer's swaying up and down about
/// where it began.
pub fn battle_gfx_screen_sway_down(script: &mut ScreenScript, number: usize) {
    const PART_BITS: i32 = 16;
    const WHOLE_DOT: i32 = 1 << PART_BITS;
    if script.swing_grows {
        let speed = i32::from(script.swing_speed) + i32::from(script.swing_change);
        if speed >= WHOLE_DOT {
            script.swing_grows = false;
        } else {
            script.swing_speed = speed as u16;
        }
        script.swing_way -= i32::from(script.swing_speed);
    } else {
        if script.swing_speed < script.swing_change {
            script.swing_grows = true;
        } else {
            script.swing_speed -= script.swing_change;
        }
        script.swing_way += i32::from(script.swing_speed);
    }
    let way = script.swing_way >> PART_BITS;
    script.moved_y = (i32::from(script.swing_middle) + if number == 0 { way } else { -way })
        as i16;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> BattleBounds {
        BattleBounds {
            first_line: 0,
            last_line: 223,
            first_column: 0,
            last_column: 255,
        }
    }

    #[test]
    fn smear_and_waves_move_line_scrolls() {
        let mut windows = BattleWindows::default();
        let mut state = LineWavesState::default();
        battle_gfx_smear_lines(&mut windows, &mut state, bounds());
        assert_eq!(state.wave_count, 1);
        assert_eq!(windows.effect_line_scroll(191).map(|s| s.y), Some(0));
        assert_eq!(windows.effect_line_scroll(0).map(|s| s.y), Some(191));
        assert_eq!(windows.effect_line_scroll(192).map(|s| s.y), Some(0));
        battle_gfx_smear_lines(&mut windows, &mut state, bounds());
        assert_eq!(state.wave_count, 2);
        assert_eq!(windows.effect_line_scroll(190).map(|s| s.y), Some(0));
        assert_eq!(windows.effect_line_scroll(0).map(|s| s.y), Some(190));

        let mut windows = BattleWindows::default();
        let mut state = LineWavesState::default();
        state.line_drifts[0] = 7;
        let mut scripts = [ScreenScript::default(); 2];
        scripts[0].layer_x = -3;
        scripts[0].moved_y = 4;
        let sines = vec![0u8; 256];
        let small = BattleBounds {
            first_line: 0,
            last_line: 3,
            ..BattleBounds::default()
        };
        battle_gfx_wave_over_lines(
            &mut windows,
            &mut state,
            small,
            0,
            &scripts,
            &sines,
            1,
        );
        assert_eq!(state.wave_count, 1);
        assert_eq!(
            windows.effect_line_scroll(0),
            Some(&LineScroll { x: 7, y: 4 })
        );
        battle_gfx_wave_own_clock(
            &mut windows,
            &mut state,
            small,
            &scripts,
            &sines,
            1,
        );
        assert_eq!(state.wave_clock, 1);
        battle_gfx_wave_by_frame(
            &mut windows,
            &mut state,
            small,
            &scripts,
            &sines,
            2,
            1,
        );
        assert_eq!(state.wave_count, 3);
    }

    #[test]
    fn bend_windows_jitter_and_sway_move_rows_and_layers() {
        let mut windows = BattleWindows::default();
        let mut state = LineWavesState::default();
        state.edge_waves[0] = 5;
        state.edge_waves[1] = 7;
        state.edge_waves[32] = -2;
        for window in 0..2 {
            if let Some(row) = windows.window_row_mut(window, 48) {
                *row = WindowRow {
                    upper: WindowEdge {
                        left: 10.0,
                        right: 20.0,
                    },
                    lower: WindowEdge {
                        left: 10.0,
                        right: 20.0,
                    },
                };
            }
        }
        battle_gfx_bend_windows(&mut windows, &state, 0);
        let first = windows.window_row(0, 48).copied().unwrap_or_default();
        assert_eq!((first.upper.left, first.upper.right), (15.0, 25.0));
        assert_eq!((first.lower.left, first.lower.right), (17.0, 27.0));
        let second = windows.window_row(1, 48).copied().unwrap_or_default();
        assert_eq!((second.upper.left, second.upper.right), (8.0, 19.0));

        let random: Vec<u8> = (0..256).map(|n| n as u8).collect();
        let mut script = ScreenScript::default();
        battle_gfx_screen_jitter(&mut script, Point { x: 10, y: 20 }, 3, &random, 4);
        assert_eq!(script.layer_x, -13);
        assert_eq!(script.layer_y, -21);

        script.swing_grows = true;
        script.swing_middle = 30;
        script.swing_change = 65535;
        script.swing_speed = 1;
        script.swing_way = 65536;
        battle_gfx_screen_sway_down(&mut script, 0);
        assert_eq!(script.moved_y, 30);
        assert!(!script.swing_grows);
        battle_gfx_screen_sway_down(&mut script, 1);
        assert_eq!(script.moved_y, 29);
        assert!(script.swing_grows);
    }
}
