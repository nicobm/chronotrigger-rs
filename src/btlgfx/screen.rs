//! The battle screen's window rows and the shared shape state
//! (`btlgfx_screen_state.c`, `btlgfx_screen.h`).

use crate::btlgfx::ways::Point;
use crate::video::lines::{ColourRegion, LINES_FIRST, LINES_KEPT, LINES_LAST};
use crate::video::picture::{WindowEdge, WindowRow};

pub const WINDOW_USES: usize = 6;
pub const WINDOW_JOIN_OR: u8 = 0;
pub const WINDOW_JOIN_AND: u8 = 1;
pub const WINDOW_JOIN_XOR: u8 = 2;
pub const WINDOW_JOIN_XNOR: u8 = 3;

/// `Tint`: the fixed colour that is mixed in (`field_video.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tint {
    pub parts: u8,
    pub strength: u8,
}

/// `ColourMixing`: which layers are mixed, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourMixing {
    pub layers: u8,
    pub subtract: bool,
    pub half: bool,
}

/// `FieldMixingOf`: the mixing bits of a place's record or a script.
#[must_use]
pub const fn field_mixing_of(setting: u8) -> ColourMixing {
    ColourMixing {
        layers: setting & 0x3F,
        subtract: setting & 0x80 != 0,
        half: setting & 0x40 != 0,
    }
}

/// `BattleLook`: how the place is shown in a battle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BattleLook {
    pub main: u8,
    pub sub: u8,
    pub window_main: u8,
    pub window_sub: u8,
    pub with_sub: bool,
    pub black: ColourRegion,
    pub unmixed: ColourRegion,
    pub math_layers: u8,
    pub subtract: bool,
    pub half: bool,
    pub tint: Tint,
    pub layer_3_front: bool,
    pub mosaic: u8,
    pub mosaic_layers: u8,
    pub window_use: [u8; WINDOW_USES],
    pub window_join: [u8; WINDOW_USES],
    pub rest: [WindowEdge; 2],
    pub brightness: u8,
}

impl Default for BattleLook {
    fn default() -> Self {
        Self {
            main: 0,
            sub: 0,
            window_main: 0,
            window_sub: 0,
            with_sub: false,
            black: ColourRegion::Never,
            unmixed: ColourRegion::Never,
            math_layers: 0,
            subtract: false,
            half: false,
            tint: Tint::default(),
            layer_3_front: false,
            mosaic: 0,
            mosaic_layers: 0,
            window_use: [0; WINDOW_USES],
            window_join: [0; WINDOW_USES],
            rest: [WindowEdge::default(); 2],
            brightness: 0,
        }
    }
}

/// `battle_look` and `look_layers_allowed`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenLookState {
    pub battle_look: BattleLook,
    pub look_layers_allowed: u8,
}

/// `look_take_control`: the bytes that scripts give for mixing control.
pub fn look_take_control(look: &mut BattleLook, control: u8) {
    look.with_sub = control & 0x02 != 0;
    look.unmixed = ColourRegion::from_i32(i32::from((control >> 4) & 3));
    look.black = ColourRegion::from_i32(i32::from(control >> 6));
}

/// `look_take_math`: the layers that are mixed and how.
pub fn look_take_math(look: &mut BattleLook, math: u8) {
    let mixing = field_mixing_of(math);
    look.math_layers = mixing.layers;
    look.half = mixing.half;
    look.subtract = mixing.subtract;
}

/// `look_take_tint`: the fixed colour and its strength.
pub fn look_take_tint(look: &mut BattleLook, tint: u8) {
    look.tint = Tint {
        parts: tint >> 5,
        strength: tint & 31,
    };
}

/// `look_take_windows`: four bits for each of two layers' window use.
pub fn look_take_windows(look: &mut BattleLook, first_layer: usize, mut use_bits: u8) {
    const OUTSIDE_1: u8 = 1;
    const IN_1: u8 = 2;
    const OUTSIDE_2: u8 = 4;
    const IN_2: u8 = 8;
    for layer in first_layer..first_layer.saturating_add(2) {
        let first = if use_bits & IN_1 != 0 {
            crate::video::picture::WINDOW_WIN1
        } else {
            0
        } | if use_bits & OUTSIDE_1 != 0 {
            crate::video::picture::WINDOW_WIN1_INVERT
        } else {
            0
        };
        let second = if use_bits & IN_2 != 0 {
            crate::video::picture::WINDOW_WIN2
        } else {
            0
        } | if use_bits & OUTSIDE_2 != 0 {
            crate::video::picture::WINDOW_WIN2_INVERT
        } else {
            0
        };
        if let Some(slot) = look.window_use.get_mut(layer) {
            *slot = first | second;
        }
        use_bits >>= 4;
    }
}

/// `FinePoint`: a corner between dots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FinePoint {
    pub x: f32,
    pub y: f32,
}

/// `SlantingLine`: the point on the picture's border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlantingLine {
    pub border: Point,
}

/// The battle's own first and last picture lines and columns (with the
/// field slide).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleBounds {
    pub first_line: i32,
    pub last_line: i32,
    pub first_column: i32,
    pub last_column: i32,
}

/// `WindowPlaces`: where the battle's command windows and message band
/// stand on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowPlaces {
    pub windows: i16,
    pub band: i16,
}

/// `battle_window_places`: where the windows and the band stand from the
/// picture bounds and the field's cut.
#[must_use]
pub fn battle_window_places(
    screen: &BattleScreen,
    bounds: BattleBounds,
    cut_top: i32,
    cut_foot: i32,
) -> WindowPlaces {
    const HEAD: i32 = 8;
    const FOOT: i32 = 208;
    const SCREEN_LINES: i32 = crate::video::picture::SCREEN_LINES as i32;
    const WINDOW_LINES: i32 = crate::btlgfx::battle_state::WINDOW_LINES as i32;
    const BAND_WINDOW_LINES: i32 = 24;
    let top = bounds.first_line.max(cut_top);
    let last = bounds.last_line.min(cut_foot);
    let head = HEAD + top;
    let foot = FOOT + last - (SCREEN_LINES - 1);
    if screen.windows_low {
        WindowPlaces {
            windows: (foot - WINDOW_LINES) as i16,
            band: head as i16,
        }
    } else {
        WindowPlaces {
            windows: head as i16,
            band: (foot - BAND_WINDOW_LINES) as i16,
        }
    }
}

/// `WAVE_LINES`: the living background's waves.
pub const WAVE_LINES: usize = 32;

/// `LineScroll`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineScroll {
    pub x: i16,
    pub y: i16,
}

/// `LivingScene`: the last battle's living background.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LivingScene {
    pub darkened: bool,
    pub own_colour_changes: bool,
    pub set: [u16; 14],
    pub count: u8,
    pub moving: bool,
    pub step: u8,
    pub shown: u8,
    pub frames: u8,
    pub order: u8,
    pub pace: u8,
    pub wave_step: u8,
    pub waves_off: bool,
    pub waves: [LineScroll; WAVE_LINES],
    pub picture: u8,
    pub picture_wanted: u8,
    pub loads: bool,
    pub asked: bool,
}

/// The part of `LivingScene` that holds the battlefield's living waves.
pub type LivingSceneWaves = LivingScene;

/// `ScreenCircle`: a circle drawn by the screen's effect scripts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenCircle {
    pub x: i16,
    pub y: i16,
    pub radius: u8,
    pub style: u8,
}

/// `ScreenScript`: one of the screen effect's two scripts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenScript {
    pub running: bool,
    pub place: u32,
    pub step_frames: u8,
    pub countdown: u8,
    pub frame_offset: u16,
    pub layer_x: i16,
    pub layer_y: i16,
    pub moved_x: i16,
    pub moved_y: i16,
    pub swing_grows: bool,
    pub swing_middle: i16,
    pub swing_speed: u16,
    pub swing_change: u16,
    pub swing_way: i32,
    pub path_angles: [u8; 3],
    pub scattered: [u8; 6],
    pub loop_start: u32,
    pub loop_count: u8,
    pub return_place: u32,
    pub line_ends: [u8; 2],
    pub kept_ends: [[u8; 2]; 4],
    pub curve_step: u8,
}

/// `ScreenTriangle` (`btlgfx_screen.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenTriangle {
    pub x: i16,
    pub y: i16,
    pub depth: u8,
    pub distances: [u8; 3],
    pub angles: [u8; 3],
    pub squeeze_x: u8,
    pub squeeze_y: u8,
    pub corners: [FinePoint; 3],
    pub turns: [u8; 3],
    pub scale: u8,
}

/// A shake, across or down (`Shake`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shake {
    pub on: bool,
    pub distance: u8,
    pub count: u8,
    pub period: u8,
    pub fade_count: u8,
    pub fade_period: u8,
    pub strength: u8,
    pub goal: u8,
}

/// `ScreenShake`: both ways and the layers that move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenShake {
    pub across: Shake,
    pub down: Shake,
    pub layers: u8,
    pub x: [i16; crate::scene::video::FIELD_LAYERS],
    pub y: [i16; crate::scene::video::FIELD_LAYERS],
}

/// `BattleScreen`: how far the battle's screen is, its windows and what an
/// effect asks of the frame's work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleScreen {
    pub stage: u8,
    pub frames: u8,
    pub layout: u8,
    pub windows_low: bool,
    pub windows_low_wanted: bool,
    pub window_button_held: bool,
    pub windows_move: u8,
    pub windows_steps: u8,
    pub windows_rows: u8,
    pub band_shown: bool,
    pub demo: bool,
    pub demo_ends: bool,
    pub effect_holds_figures: bool,
    pub effect_keeps_sprites: bool,
    pub effect_no_line_wait: bool,
    pub holds_place_colours: bool,
    pub place_colours_held: bool,
}

/// The screen effect counters and the action points that window effects use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectState {
    pub running: bool,
    pub number: u16,
    pub layers_to_restore: bool,
    pub layers_taken: bool,
    pub keeps_picture: bool,
    pub map: u8,
    pub map_quarter: u8,
    pub map_waits: bool,
    pub shown_map: [u8; 4],
    pub signal: bool,
    pub sound_waits: bool,
    pub sound: u8,
    pub sound_place: u8,
    pub colour_sets: [u8; 2],
    pub colour_count: u8,
    pub dissolving: u8,
    pub screen_triangles: [ScreenTriangle; 2],
    pub saved_triangles: [[ScreenTriangle; 2]; 8],
    pub frames: u8,
    pub band_half_height: u8,
    pub band_side: u8,
    pub bar_across: u8,
    pub bar_upright: u8,
}

/// `WindowRow` tables for the two windows, current and before the frame.
#[derive(Clone, Debug)]
pub struct BattleWindows {
    pub rows: [Vec<WindowRow>; 2],
    pub before: [Vec<WindowRow>; 2],
    pub scroll: Vec<LineScroll>,
    pub slanting_line: SlantingLine,
    pub beam_corners: [[FinePoint; 4]; 2],
}

impl Default for BattleWindows {
    fn default() -> Self {
        Self {
            rows: [
                vec![WindowRow::default(); LINES_KEPT],
                vec![WindowRow::default(); LINES_KEPT],
            ],
            before: [
                vec![WindowRow::default(); LINES_KEPT],
                vec![WindowRow::default(); LINES_KEPT],
            ],
            scroll: vec![LineScroll::default(); LINES_KEPT],
            slanting_line: SlantingLine::default(),
            beam_corners: [[FinePoint::default(); 4]; 2],
        }
    }
}

fn line_index(line: i32) -> usize {
    let within = line.clamp(LINES_FIRST, LINES_LAST);
    (within - LINES_FIRST) as usize
}

#[must_use]
pub const fn edge_whole() -> WindowEdge {
    WindowEdge {
        left: crate::video::picture::PICTURE_LEFT as f32,
        right: crate::video::picture::PICTURE_RIGHT as f32,
    }
}

#[must_use]
pub const fn edge_nothing() -> WindowEdge {
    WindowEdge {
        left: 0.0,
        right: 0.0,
    }
}

#[must_use]
pub const fn window_straight(edge: WindowEdge) -> WindowRow {
    WindowRow {
        upper: edge,
        lower: edge,
    }
}

impl BattleWindows {
    #[must_use]
    pub fn window_row(&self, window: usize, line: i32) -> Option<&WindowRow> {
        self.rows.get(window)?.get(line_index(line))
    }

    pub fn window_row_mut(&mut self, window: usize, line: i32) -> Option<&mut WindowRow> {
        self.rows.get_mut(window)?.get_mut(line_index(line))
    }

    #[must_use]
    pub fn window_row_before(&self, window: usize, line: i32) -> Option<&WindowRow> {
        self.before.get(window)?.get(line_index(line))
    }

    #[must_use]
    pub fn effect_line_scroll(&self, line: i32) -> Option<&LineScroll> {
        self.scroll.get(line_index(line))
    }

    pub fn effect_line_scroll_mut(&mut self, line: i32) -> Option<&mut LineScroll> {
        self.scroll.get_mut(line_index(line))
    }

    /// `window_rows_note`: copies the rows for the next frame's echoes.
    pub fn window_rows_note(&mut self, bounds: BattleBounds) {
        for window in 0..2 {
            for line in bounds.first_line..=bounds.last_line {
                let index = line_index(line);
                if let (Some(&value), Some(slot)) = (
                    self.rows.get(window).and_then(|rows| rows.get(index)),
                    self.before.get_mut(window).and_then(|rows| rows.get_mut(index)),
                ) {
                    *slot = value;
                }
            }
        }
    }

    /// `window_rows_fill`: straight edges on the rows from `first` up to `end`.
    pub fn window_rows_fill(
        &mut self,
        window: usize,
        first: i32,
        end: i32,
        edge: WindowEdge,
        bounds: BattleBounds,
    ) {
        let from = first.max(bounds.first_line);
        let to = end.min(bounds.last_line + 1);
        for line in from..to {
            if let Some(row) = self.window_row_mut(window, line) {
                *row = window_straight(edge);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_bytes_and_window_places_follow_reference_calculations() {
        let mut look = BattleLook::default();
        look_take_control(&mut look, 0xE2);
        assert!(look.with_sub);
        assert_eq!(look.unmixed, ColourRegion::from_i32(2));
        assert_eq!(look.black, ColourRegion::from_i32(3));
        look_take_math(&mut look, 0xD5);
        assert_eq!(look.math_layers, 0x15);
        assert!(look.half);
        assert!(look.subtract);
        look_take_tint(&mut look, 0xE3);
        assert_eq!(look.tint.parts, 7);
        assert_eq!(look.tint.strength, 3);
        look_take_windows(&mut look, 1, 0x9A);
        assert_eq!(look.window_use[1] & 0x0F, 5);
        assert_eq!(look.window_use[2] & 0x0F, 6);
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 223,
            ..BattleBounds::default()
        };
        let screen = BattleScreen::default();
        assert_eq!(
            battle_window_places(&screen, bounds, -8, 231),
            WindowPlaces {
                windows: 8,
                band: 184
            }
        );
        let low = BattleScreen {
            windows_low: true,
            ..BattleScreen::default()
        };
        assert_eq!(
            battle_window_places(&low, bounds, -8, 231),
            WindowPlaces {
                windows: 160,
                band: 8
            }
        );
    }

    #[test]
    fn rows_fill_clamp_to_bounds_and_note_copies() {
        let bounds = BattleBounds {
            first_line: 4,
            last_line: 8,
            ..BattleBounds::default()
        };
        let mut windows = BattleWindows::default();
        let edge = WindowEdge {
            left: 2.0,
            right: 30.0,
        };
        windows.window_rows_fill(1, 0, 20, edge, bounds);
        assert_eq!(windows.window_row(1, 4), Some(&window_straight(edge)));
        assert_eq!(windows.window_row(1, 8), Some(&window_straight(edge)));
        assert_eq!(
            windows.window_row(1, 3),
            Some(&WindowRow::default())
        );
        windows.window_rows_note(bounds);
        assert_eq!(windows.window_row_before(1, 5), Some(&window_straight(edge)));
        assert_eq!(
            windows.window_row_before(1, 3),
            Some(&WindowRow::default())
        );
    }
}
