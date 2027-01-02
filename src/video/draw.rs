//! `native/ct/src/video/picture_draw.c`, `picture_ground.c` and `picture_windows.c`
//! ported as a logical-resolution CPU picture renderer.
//!
//! The reference draws at the window's own resolution (with GPU geometry for
//! the turned ground, figures, Mode 7 and smooth window shapes).  This port
//! draws a deterministic RGBA8 framebuffer at the logical picture resolution
//! `256 + 2 * margin` by `224 + 2 * margin_rows`; the platform stretches it
//! preserving aspect.  Per-line overrides, window masking, colour mathematics
//! and brightness follow the SNES/nativeshvc rules ported from the reference;
//! geometry is sampled at logical pixel centres (a documented phase
//! limitation compared with window-resolution geometry).

use crate::platform::window::Framebuffer;
use crate::video::lines::{
    ColourRegion, LINES_FIRST, LINE_BLANK, LINE_BLEND_LAYERS, LINE_BG3_PRIORITY, LINE_BRIGHTNESS,
    LINE_BRIGHTNESS_SUB, LINE_CLIP, LINE_FIXED, LINE_HALF, LINE_MAIN, LINE_MASK_MAIN, LINE_MASK_SUB,
    LINE_MODE, LINE_MOSAIC, LINE_M7_A, LINE_M7_B, LINE_M7_C, LINE_M7_CENTRE_X, LINE_M7_CENTRE_Y,
    LINE_M7_D, LINE_M7_EXTBG, LINE_M7_FLIP_X, LINE_M7_FLIP_Y, LINE_M7_OUTSIDE, LINE_M7_SCROLL_X,
    LINE_M7_SCROLL_Y, LINE_PALETTE, LINE_PREVENT, LINE_SCROLL_X, LINE_SCROLL_X_SUB, LINE_SCROLL_Y,
    LINE_SCROLL_Y_SUB, LINE_SPRITES_MAIN, LINE_SPRITES_SUB, LINE_SUB, LINE_SUBTRACT, LINE_TILE_SIZE,
    LINE_USE_FIXED, LINE_WIN1_LEFT, LINE_WIN1_RIGHT, LINE_WIN2_LEFT, LINE_WIN2_RIGHT, LINE_WIN_USE,
    SIDE_GROUND_END, SIDE_GROUND_FIRST, SIDE_PICTURE_ABOVE, SIDE_PICTURE_COLUMNS, SIDE_PICTURE_ROWS,
    WINDOW_USE_COUNT,
};
use crate::video::picture::{
    Cell as MapCell, Ground, GroundEdge, Picture, Sprite, Tile, TileMap, TileSet, VideoResources,
    WindowEdge, WindowRow, GROUND_REPEATS, LAYER_1, LAYER_2, LAYER_3, LAYER_4, LAYER_BACKDROP, LAYER_SPRITES,
    LAYERS, PICTURE_LEFT, PICTURE_RIGHT, SCREEN_LINES, SCREEN_WIDTH, SHOW_BACKDROP, SHOW_SPRITES,
    WINDOW_HAS_COLUMNS,
};
use crate::video::view::View;

const BPP_OF: [[u8; 4]; 8] = [
    [2, 2, 2, 2],
    [4, 4, 2, 0],
    [4, 4, 0, 0],
    [8, 4, 0, 0],
    [8, 2, 0, 0],
    [4, 2, 0, 0],
    [4, 0, 0, 0],
    [8, 0, 0, 0],
];

const TILE_DOTS: i32 = 8;
const SHEET_TILES: i32 = 16;

fn floor_div(a: i32, b: i32) -> i32 {
    if b <= 0 {
        return 0;
    }
    if a >= 0 {
        a / b
    } else {
        -((-a + b - 1) / b)
    }
}

fn expand_part(value: u16) -> u8 {
    let v = value & 31;
    ((v << 3) | (v >> 2)) as u8
}

/// A 15-bit BGR colour (red lowest five bits) expanded to RGBA8 RGB, as
/// nativeshvc's `bgr15`.
fn expand_colour(colour: u16) -> [u8; 3] {
    [
        expand_part(colour),
        expand_part(colour >> 5),
        expand_part(colour >> 10),
    ]
}

fn round_u8(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round() as u8
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Val2 {
    side: i32,
    mid: i32,
}

impl Val2 {
    fn same(value: i32) -> Self {
        Self {
            side: value,
            mid: value,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LightRow {
    lit: Lit,
    window: [WindowRow; 2],
    use_bits: u8,
    fine: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Lit {
    #[default]
    Nowhere,
    Inside,
    Outside,
    All,
}

#[derive(Clone, Copy, Debug, Default)]
struct ShapesDrawn {
    light: bool,
    black: bool,
    cut: bool,
    black_shape: BlackShape,
}

#[derive(Clone, Copy, Debug, Default)]
struct BlackShape {
    window: usize,
    outside: bool,
    valid: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Init {
    branch_main: [bool; 4],
    branch_sub: [bool; 4],
    main_layer_initial: [bool; 4],
    sub_layer_initial: [bool; 4],
    mask_main_initial: [i32; 5],
    mask_sub_initial: [i32; 5],
    sprites_main_initial: i32,
    sprites_sub_initial: i32,
    use_fixed_initial: i32,
    fixed_initial: i32,
    clip_initial: i32,
    prevent_initial: i32,
    mosaic_initial: [i32; 4],
    light_shape: bool,
    cut: bool,
}

#[derive(Clone, Debug)]
struct PaletteRow {
    side: [u16; 256],
    mid: [u16; 256],
}

#[derive(Clone, Debug)]
struct RowState {
    mid_start_x: i32,
    mid_end_x: i32,
    scroll_x: [Val2; 4],
    scroll_y: [Val2; 4],
    scroll_x_sub: [Val2; 4],
    scroll_y_sub: [Val2; 4],
    main: [Val2; 4],
    sub: [Val2; 4],
    sprites_main: Val2,
    sprites_sub: Val2,
    mask_main: [Val2; 5],
    mask_sub: [Val2; 5],
    window_use: [Val2; 6],
    win_left: [Val2; 2],
    win_right: [Val2; 2],
    mosaic: [Val2; 4],
    tile_size: [Val2; 4],
    mode: Val2,
    bg3_priority: Val2,
    blank: Val2,
    brightness: Val2,
    brightness_sub: Val2,
    math_subtract: Val2,
    math_half: Val2,
    math_use_fixed: Val2,
    math_layers: Val2,
    math_clip: Val2,
    math_prevent: Val2,
    fixed_colour: Val2,
    m7_a: Val2,
    m7_b: Val2,
    m7_c: Val2,
    m7_d: Val2,
    m7_centre_x: Val2,
    m7_centre_y: Val2,
    m7_scroll_x: Val2,
    m7_scroll_y: Val2,
    m7_outside: Val2,
    m7_flip_x: Val2,
    m7_flip_y: Val2,
    m7_extbg: Val2,
    mosaic_anchor: [i32; 4],
    shifted: [Option<Vec<(i32, i32)>>; 4],
    palette: Option<PaletteRow>,
    line_on_mosaic: [bool; 4],
}

impl RowState {
    fn empty() -> Self {
        let v = Val2::default();
        Self {
            mid_start_x: 0,
            mid_end_x: 0,
            scroll_x: [v; 4],
            scroll_y: [v; 4],
            scroll_x_sub: [v; 4],
            scroll_y_sub: [v; 4],
            main: [v; 4],
            sub: [v; 4],
            sprites_main: v,
            sprites_sub: v,
            mask_main: [v; 5],
            mask_sub: [v; 5],
            window_use: [v; 6],
            win_left: [v; 2],
            win_right: [v; 2],
            mosaic: [v; 4],
            tile_size: [v; 4],
            mode: v,
            bg3_priority: v,
            blank: v,
            brightness: v,
            brightness_sub: v,
            math_subtract: v,
            math_half: v,
            math_use_fixed: v,
            math_layers: v,
            math_clip: v,
            math_prevent: v,
            fixed_colour: v,
            m7_a: v,
            m7_b: v,
            m7_c: v,
            m7_d: v,
            m7_centre_x: v,
            m7_centre_y: v,
            m7_scroll_x: v,
            m7_scroll_y: v,
            m7_outside: v,
            m7_flip_x: v,
            m7_flip_y: v,
            m7_extbg: v,
            mosaic_anchor: [0; 4],
            shifted: [None, None, None, None],
            palette: None,
            line_on_mosaic: [false; 4],
        }
    }

    fn in_mid(&self, x: i32) -> bool {
        x >= self.mid_start_x && x < self.mid_end_x
    }

    fn eval(&self, value: Val2, x: i32) -> i32 {
        if self.in_mid(x) { value.mid } else { value.side }
    }

    fn palette_entry(&self, picture: &Picture, x: i32, entry: usize) -> u16 {
        if entry >= 256 {
            return 0;
        }
        if let Some(palette) = &self.palette {
            let value = if self.in_mid(x) {
                palette.mid[entry]
            } else {
                palette.side[entry]
            };
            value & 0x7FFF
        } else {
            picture.colours.get(entry).copied().unwrap_or(0) & 0x7FFF
        }
    }

    fn palette_rgb(&self, picture: &Picture, x: i32, entry: usize) -> [u8; 3] {
        expand_colour(self.palette_entry(picture, x, entry))
    }

    fn palette_rgb_fast(
        &self,
        picture: &Picture,
        table: &[[u8; 3]; 256],
        x: i32,
        entry: usize,
    ) -> [u8; 3] {
        if self.palette.is_some() {
            self.palette_rgb(picture, x, entry)
        } else {
            table.get(entry).copied().unwrap_or([0, 0, 0])
        }
    }

    fn scroll_x_value(&self, layer: usize, x: i32, margin: i32) -> i32 {
        if layer < 2
            && let Some(segments) = &self.shifted[layer]
        {
            let _ = margin;
            return eval_segments(segments, x);
        }
        self.eval(self.scroll_x[layer], x)
    }

    fn scroll_y_value(&self, layer: usize, x: i32) -> i32 {
        if layer < 2
            && let Some(segments) = &self.shifted[2 + layer]
        {
            return eval_segments(segments, x);
        }
        self.eval(self.scroll_y[layer], x)
    }
}

fn eval_segments(segments: &[(i32, i32)], x: i32) -> i32 {
    let mut value = segments.first().map_or(0, |entry| entry.1);
    for &(start, entry_value) in segments {
        if start <= x {
            value = entry_value;
        } else {
            break;
        }
    }
    value
}

fn line_on(picture: &Picture, field: u32) -> bool {
    picture
        .lines
        .get(field as usize)
        .is_some_and(|table| table.on)
}

fn line_beside_on(picture: &Picture, field: u32) -> bool {
    picture
        .lines
        .get(field as usize)
        .is_some_and(|table| table.beside_on)
}

fn line_tall_on(picture: &Picture, field: u32) -> bool {
    picture
        .lines
        .get(field as usize)
        .is_some_and(|table| table.tall_on)
}

/// A line table's value at a picture line, with the reference's clamping when
/// the field is not tall.
fn table_value(picture: &Picture, field: u32, line: i32, beside: bool) -> i32 {
    let Some(table) = picture.lines.get(field as usize) else {
        return 0;
    };
    let line_used = if table.tall_on {
        line
    } else {
        line.clamp(0, SCREEN_LINES as i32 - 1)
    };
    let index = line_used - LINES_FIRST;
    let Ok(index) = usize::try_from(index) else {
        return 0;
    };
    let array = if beside { &table.beside } else { &table.values };
    array.get(index).copied().unwrap_or(0)
}

/// `screen_line_value`: a field's own screen-line table value, or its
/// present value when it has no lines.
fn screen_line_value_raw(picture: &Picture, field: u32, line: i32) -> i32 {
    if line_on(picture, field) {
        let index = line - LINES_FIRST;
        if let Ok(index) = usize::try_from(index)
            && let Some(table) = picture.lines.get(field as usize)
            && let Some(value) = table.values.get(index)
        {
            return *value;
        }
    }
    line_present_raw(picture, field)
}

/// `picture.c`'s `line_present_value`: the picture's own field value, before
/// the engine's window/scroll coordinate translations.
fn line_present_raw(picture: &Picture, field: u32) -> i32 {
    if field >= LINE_PALETTE {
        return i32::from(
            picture
                .colours
                .get((field - LINE_PALETTE) as usize)
                .copied()
                .unwrap_or(0),
        );
    }
    if (LINE_SCROLL_X..LINE_SCROLL_X + LAYERS as u32).contains(&field) {
        return i32::from(picture.layer[(field - LINE_SCROLL_X) as usize].scroll_x);
    }
    if (LINE_SCROLL_Y..LINE_SCROLL_Y + LAYERS as u32).contains(&field) {
        return i32::from(picture.layer[(field - LINE_SCROLL_Y) as usize].scroll_y);
    }
    if (LINE_MAIN..LINE_MAIN + LAYERS as u32).contains(&field) {
        return ((picture.main >> (field - LINE_MAIN)) & 1).into();
    }
    if (LINE_SUB..LINE_SUB + LAYERS as u32).contains(&field) {
        return ((picture.sub >> (field - LINE_SUB)) & 1).into();
    }
    if (LINE_MOSAIC..LINE_MOSAIC + LAYERS as u32).contains(&field) {
        return i32::from(picture.layer[(field - LINE_MOSAIC) as usize].mosaic);
    }
    if (LINE_TILE_SIZE..LINE_TILE_SIZE + LAYERS as u32).contains(&field) {
        return if picture.layer[(field - LINE_TILE_SIZE) as usize].big_tiles {
            16
        } else {
            8
        };
    }
    if (LINE_WIN_USE..LINE_WIN_USE + WINDOW_USE_COUNT as u32).contains(&field) {
        return i32::from(picture.window_use[(field - LINE_WIN_USE) as usize]);
    }
    if (LINE_MASK_MAIN..LINE_MASK_MAIN + 5).contains(&field) {
        return i32::from((picture.window_main >> (field - LINE_MASK_MAIN)) & 1);
    }
    if (LINE_MASK_SUB..LINE_MASK_SUB + 5).contains(&field) {
        return i32::from((picture.window_sub >> (field - LINE_MASK_SUB)) & 1);
    }
    match field {
        LINE_WIN1_LEFT => picture.window[0].left,
        LINE_WIN1_RIGHT => picture.window[0].right,
        LINE_WIN2_LEFT => picture.window[1].left,
        LINE_WIN2_RIGHT => picture.window[1].right,
        LINE_FIXED => i32::from(picture.fixed_colour),
        LINE_BRIGHTNESS => i32::from(picture.brightness),
        LINE_MODE => i32::from(picture.mode),
        LINE_M7_A => i32::from(picture.mode7.a),
        LINE_M7_B => i32::from(picture.mode7.b),
        LINE_M7_C => i32::from(picture.mode7.c),
        LINE_M7_D => i32::from(picture.mode7.d),
        LINE_M7_CENTRE_X => i32::from(picture.mode7.centre_x),
        LINE_M7_CENTRE_Y => i32::from(picture.mode7.centre_y),
        LINE_M7_SCROLL_X => i32::from(picture.mode7.scroll_x),
        LINE_M7_SCROLL_Y => i32::from(picture.mode7.scroll_y),
        LINE_M7_OUTSIDE => i32::from(picture.mode7.outside),
        LINE_M7_FLIP_X => i32::from(picture.mode7.flip_x),
        LINE_M7_FLIP_Y => i32::from(picture.mode7.flip_y),
        LINE_M7_EXTBG => i32::from(picture.mode7.two_priorities),
        LINE_BLANK => i32::from(picture.off),
        LINE_BG3_PRIORITY => i32::from(picture.layer_3_front),
        LINE_SUBTRACT => i32::from(picture.math_subtract),
        LINE_HALF => i32::from(picture.math_half),
        LINE_USE_FIXED => i32::from(!picture.math_with_sub),
        LINE_BLEND_LAYERS => i32::from(picture.math_layers),
        LINE_CLIP => picture.math_black as i32,
        LINE_PREVENT => picture.math_off as i32,
        LINE_SPRITES_MAIN => i32::from((picture.main >> LAYER_SPRITES) & 1),
        LINE_SPRITES_SUB => i32::from((picture.sub >> LAYER_SPRITES) & 1),
        _ => 0,
    }
}

fn for_engine(field: u32, margin: i32, rows_above: i32) -> i32 {
    if (LINE_WIN1_LEFT..=LINE_WIN2_RIGHT).contains(&field) {
        margin
    } else if (LINE_SCROLL_Y..LINE_SCROLL_Y + LAYERS as u32).contains(&field)
        || field == LINE_M7_SCROLL_Y
    {
        -rows_above
    } else {
        0
    }
}

fn side_ground_value_raw(
    picture: &Picture,
    field: u32,
    line: i32,
    inside: bool,
    layer2_height: Option<u16>,
) -> Option<i32> {
    match field {
        x if x == LINE_MAIN + LAYER_1 as u32 || x == LINE_MAIN + LAYER_3 as u32 => Some(0),
        x if x == LINE_SPRITES_MAIN => Some(if inside {
            screen_line_value_raw(picture, field, line)
        } else {
            0
        }),
        x if x == LINE_MAIN + LAYER_2 as u32 => Some(1),
        x if x == LINE_SCROLL_X + LAYER_2 as u32 => Some(if picture.side_picture.is_some() {
            0
        } else {
            i32::from(picture.layer[LAYER_2].scroll_x)
        }),
        x if x == LINE_SCROLL_Y + LAYER_2 as u32 => {
            let map_dots = i32::from(layer2_height.unwrap_or(0)) * TILE_DOTS;
            let offset = if picture.side_picture.is_some() {
                SIDE_PICTURE_ABOVE * TILE_DOTS
            } else {
                ((line - i32::from(picture.side_ground_line)) & 31) - (line + 1)
            };
            Some(map_dots + offset)
        }
        LINE_WIN1_LEFT => Some(PICTURE_LEFT),
        LINE_WIN1_RIGHT => Some(PICTURE_RIGHT),
        _ => None,
    }
}

fn field_replaced_by_light(field: u32) -> bool {
    (field >= LINE_SUB && field < LINE_SUB + LAYERS as u32)
        || field == LINE_SPRITES_SUB
        || field == LINE_FIXED
        || field == LINE_PREVENT
        || field == LINE_USE_FIXED
}

fn side_ground_at(picture: &Picture) -> bool {
    picture.side_ground_on && !picture.wide && picture.layer[LAYER_2].map.is_some()
}

fn window_has_edges(picture: &Picture, window: usize) -> bool {
    picture
        .window_has_edges
        .get(window)
        .copied()
        .unwrap_or(WINDOW_HAS_COLUMNS)
        != WINDOW_HAS_COLUMNS
}

struct RenderCtx<'a> {
    picture: &'a Picture,
    margin: i32,
    rows_above: i32,
    ground_sides: bool,
    layer2_height: Option<u16>,
    windows_active: bool,
    init: Init,
    shapes: ShapesDrawn,
    opt_tables: [Option<Vec<Option<i32>>>; 2],
    palette_rgb: [[u8; 3]; 256],
}

impl<'a> RenderCtx<'a> {
    fn present_engine(&self, field: u32) -> i32 {
        let p = self.picture;
        if field >= LINE_PALETTE {
            return line_present_raw(p, field);
        }
        if (LINE_SCROLL_X..LINE_SCROLL_X + LAYERS as u32).contains(&field) {
            return i32::from(p.layer[(field - LINE_SCROLL_X) as usize].scroll_x);
        }
        if (LINE_SCROLL_Y..LINE_SCROLL_Y + LAYERS as u32).contains(&field) {
            return i32::from(p.layer[(field - LINE_SCROLL_Y) as usize].scroll_y) - self.rows_above;
        }
        if (LINE_MAIN..LINE_MAIN + LAYERS as u32).contains(&field) {
            return i32::from(self.init.main_layer_initial[(field - LINE_MAIN) as usize]);
        }
        if (LINE_SUB..LINE_SUB + LAYERS as u32).contains(&field) {
            return i32::from(self.init.sub_layer_initial[(field - LINE_SUB) as usize]);
        }
        if (LINE_MOSAIC..LINE_MOSAIC + LAYERS as u32).contains(&field) {
            return self.init.mosaic_initial[(field - LINE_MOSAIC) as usize];
        }
        if (LINE_TILE_SIZE..LINE_TILE_SIZE + LAYERS as u32).contains(&field) {
            let idx = (field - LINE_TILE_SIZE) as usize;
            return if self.init.branch_main[idx] || self.init.branch_sub[idx] {
                if p.layer[idx].big_tiles { 16 } else { 8 }
            } else {
                8
            };
        }
        if (LINE_WIN_USE..LINE_WIN_USE + WINDOW_USE_COUNT as u32).contains(&field) {
            return i32::from(p.window_use[(field - LINE_WIN_USE) as usize]);
        }
        if (LINE_MASK_MAIN..LINE_MASK_MAIN + 5).contains(&field) {
            return self.init.mask_main_initial[(field - LINE_MASK_MAIN) as usize];
        }
        if (LINE_MASK_SUB..LINE_MASK_SUB + 5).contains(&field) {
            return self.init.mask_sub_initial[(field - LINE_MASK_SUB) as usize];
        }
        if (LINE_SCROLL_X_SUB..LINE_SCROLL_X_SUB + LAYERS as u32).contains(&field) {
            return i32::from(p.layer[(field - LINE_SCROLL_X_SUB) as usize].scroll_x_part);
        }
        if (LINE_SCROLL_Y_SUB..LINE_SCROLL_Y_SUB + LAYERS as u32).contains(&field) {
            return i32::from(p.layer[(field - LINE_SCROLL_Y_SUB) as usize].scroll_y_part);
        }
        match field {
            LINE_WIN1_LEFT => p.window[0].left + self.margin,
            LINE_WIN1_RIGHT => p.window[0].right + self.margin,
            LINE_WIN2_LEFT => p.window[1].left + self.margin,
            LINE_WIN2_RIGHT => p.window[1].right + self.margin,
            LINE_FIXED => self.init.fixed_initial,
            LINE_BRIGHTNESS => i32::from(p.brightness),
            LINE_MODE => i32::from(p.mode) & 7,
            LINE_M7_A => i32::from(p.mode7.a),
            LINE_M7_B => i32::from(p.mode7.b),
            LINE_M7_C => i32::from(p.mode7.c),
            LINE_M7_D => i32::from(p.mode7.d),
            LINE_M7_CENTRE_X => i32::from(p.mode7.centre_x),
            LINE_M7_CENTRE_Y => i32::from(p.mode7.centre_y),
            LINE_M7_SCROLL_X => i32::from(p.mode7.scroll_x),
            LINE_M7_SCROLL_Y => i32::from(p.mode7.scroll_y) - self.rows_above,
            LINE_M7_OUTSIDE => {
                if p.mode7.outside <= 2 {
                    i32::from(p.mode7.outside)
                } else {
                    0
                }
            }
            LINE_M7_FLIP_X => i32::from(p.mode7.flip_x),
            LINE_M7_FLIP_Y => i32::from(p.mode7.flip_y),
            LINE_M7_EXTBG => i32::from(p.mode7.two_priorities),
            LINE_BLANK => i32::from(p.off),
            LINE_BG3_PRIORITY => i32::from(p.layer_3_front),
            LINE_SUBTRACT => i32::from(p.math_subtract),
            LINE_HALF => i32::from(p.math_half),
            LINE_USE_FIXED => self.init.use_fixed_initial,
            LINE_BLEND_LAYERS => i32::from(p.math_layers),
            LINE_CLIP => self.init.clip_initial,
            LINE_PREVENT => self.init.prevent_initial,
            LINE_SPRITES_MAIN => self.init.sprites_main_initial,
            LINE_SPRITES_SUB => self.init.sprites_sub_initial,
            LINE_BRIGHTNESS_SUB => 0,
            _ => 0,
        }
    }

    fn screen_line_value_engine(&self, field: u32, line: i32) -> i32 {
        screen_line_value_raw(self.picture, field, line)
            + for_engine(field, self.margin, self.rows_above)
    }

    fn resolve_val2(&self, field: u32, line: i32) -> Val2 {
        let p = self.picture;
        // Window edges, when present, are rounded to whole columns and
        // replace the window's line fields.
        if (LINE_WIN1_LEFT..=LINE_WIN2_RIGHT).contains(&field) {
            let window = ((field - LINE_WIN1_LEFT) / 2) as usize;
            if window_has_edges(p, window) {
                let row = p.window_row(window, line);
                let from = (row.upper.left + row.lower.left) * 0.5;
                let to = (row.upper.right + row.lower.right) * 0.5;
                let value = if field == LINE_WIN1_LEFT || field == LINE_WIN2_LEFT {
                    (from - 0.5).ceil() as i32
                } else {
                    (to - 0.5).ceil() as i32 - 1
                };
                return Val2::same(value + self.margin);
            }
        }
        // Rows with the ground are in mode 3 (unless keeps_mode is set).
        if p.ground.on
            && !p.ground.keeps_mode
            && (field == LINE_MODE || field == LINE_BG3_PRIORITY)
        {
            let in_ground = line >= i32::from(p.ground.first) && line < i32::from(p.ground.end);
            let value = if in_ground {
                if field == LINE_MODE { 3 } else { 0 }
            } else {
                let own = line.clamp(0, SCREEN_LINES as i32 - 1);
                let query = if line_tall_on(p, field) { line } else { own };
                self.screen_line_value_engine(field, query)
            };
            let value = if field == LINE_MODE { value & 7 } else { i32::from(value != 0) };
            return Val2::same(value);
        }
        // Side-ground pattern (menus): fields the pattern supplies.
        if self.ground_sides {
            let inside = (SIDE_GROUND_FIRST..SIDE_GROUND_END).contains(&line);
            if let Some(side_raw) =
                side_ground_value_raw(p, field, line, inside, self.layer2_height)
            {
                let more = for_engine(field, self.margin, self.rows_above);
                let side = side_raw + more;
                let middle = if inside {
                    let mut value = screen_line_value_raw(p, field, line);
                    if field == LINE_SCROLL_Y + LAYER_2 as u32 {
                        let down = i32::from(self.layer2_height.unwrap_or(0)) * TILE_DOTS;
                        if down > 0 {
                            value = (value + line + 1).rem_euclid(down) - (line + 1);
                        }
                    }
                    value + more
                } else {
                    side
                };
                let value = if field == LINE_MODE { middle & 7 } else { middle };
                let side = if field == LINE_MODE { side & 7 } else { side };
                return Val2 { side, mid: value };
            }
        }
        let replaced = self.shapes.light && field_replaced_by_light(field);
        if line_on(p, field) && !replaced {
            let beside = line_beside_on(p, field);
            let other_sides = beside && (p.wide || self.ground_sides);
            let tall = line_tall_on(p, field);
            let mid_at = |l: i32| table_value(p, field, l, false);
            let side_at = |l: i32| {
                if other_sides {
                    table_value(p, field, l, true)
                } else {
                    table_value(p, field, l, false)
                }
            };
            let mut mid_raw = mid_at(line);
            let mut side_raw = side_at(line);
            if tall {
                // exact tall values
            } else {
                // The helpers clamp non-tall fields; no change needed.
            }
            if other_sides && p.lowered_by > 0 {
                let lowered_by = i32::from(p.lowered_by);
                let lowered_first = i32::from(p.lowered_first);
                let lowered_end = i32::from(p.lowered_end);
                let from = line - lowered_by;
                let lowered = from >= lowered_first && from < lowered_end;
                let field_window = (LINE_WIN1_LEFT..=LINE_WIN2_RIGHT).contains(&field)
                    || (LINE_WIN_USE..=LINE_WIN_USE + LAYER_BACKDROP as u32).contains(&field);
                let field_scroll = field >= LINE_SCROLL_Y && field < LINE_SCROLL_Y + LAYERS as u32;
                let new_side = if lowered && field_window {
                    side_at(from)
                } else {
                    side_at(line)
                };
                let new_mid = if lowered {
                    mid_at(from) + if field_scroll { from - line } else { 0 }
                } else if line < lowered_first {
                    mid_at(line)
                } else {
                    new_side
                };
                mid_raw = new_mid;
                side_raw = new_side;
                let _ = tall;
            }
            let more = for_engine(field, self.margin, self.rows_above);
            let mut mid = mid_raw + more;
            let mut side = if other_sides { side_raw + more } else { mid };
            if field == LINE_MODE {
                mid &= 7;
                side &= 7;
            }
            return Val2 { side, mid };
        }
        let value = self.present_engine(field);
        Val2::same(value)
    }
}

// ---- picture_windows.c: shapes with edges between the columns ----

fn shape_value_on(picture: &Picture, field: u32, row: i32, mut side: bool) -> i32 {
    let is_window = (LINE_WIN1_LEFT..=LINE_WIN2_RIGHT).contains(&field)
        || field == LINE_WIN_USE + LAYER_BACKDROP as u32;
    let mut line = row;
    if picture.lowered_by > 0 {
        let lowered_by = i32::from(picture.lowered_by);
        let from = row - lowered_by;
        let lowered = from >= i32::from(picture.lowered_first)
            && from < i32::from(picture.lowered_end);
        if lowered && (!side || is_window) {
            line = from;
        } else if row >= i32::from(picture.lowered_first) {
            side = true;
        }
    }
    let Some(table) = picture.lines.get(field as usize) else {
        return 0;
    };
    if !table.on {
        return line_present_raw(picture, field);
    }
    if !table.tall_on {
        line = line.clamp(0, SCREEN_LINES as i32 - 1);
    }
    let use_beside = side && picture.wide && table.beside_on;
    let array = if use_beside { &table.beside } else { &table.values };
    let index = line - LINES_FIRST;
    let Ok(index) = usize::try_from(index) else {
        return 0;
    };
    array.get(index).copied().unwrap_or(0)
}

fn shape_window_on(picture: &Picture, window: usize, row: i32, side: bool) -> WindowRow {
    if window_has_edges(picture, window) {
        return picture.window_row(window, row);
    }
    let (left_field, right_field) = if window == 0 {
        (LINE_WIN1_LEFT, LINE_WIN1_RIGHT)
    } else {
        (LINE_WIN2_LEFT, LINE_WIN2_RIGHT)
    };
    let edge = WindowEdge {
        left: shape_value_on(picture, left_field, row, side) as f32,
        right: (shape_value_on(picture, right_field, row, side) + 1) as f32,
    };
    WindowRow {
        upper: edge,
        lower: edge,
    }
}


fn light_on(picture: &Picture, row: i32, side: bool) -> Option<LightRow> {
    let region = shape_value_on(picture, LINE_PREVENT, row, side);
    let mut mode = shape_value_on(picture, LINE_MODE, row, side);
    let use_bits = shape_value_on(picture, LINE_WIN_USE + LAYER_BACKDROP as u32, row, side) as u8;
    let first = (use_bits & 1) != 0;
    let second = (use_bits & 4) != 0;
    let mut light = LightRow {
        lit: Lit::Nowhere,
        window: [WindowRow::default(); 2],
        use_bits: 0,
        fine: false,
    };
    if shape_value_on(picture, LINE_CLIP, row, side) != ColourRegion::Never as i32 {
        return None;
    }
    if shape_value_on(picture, LINE_BLEND_LAYERS, row, side) == 0
        || region == ColourRegion::Always as i32
    {
        return Some(light);
    }
    if picture.ground.on
        && row >= i32::from(picture.ground.first)
        && row < i32::from(picture.ground.end)
    {
        mode = 3;
    }
    if shape_value_on(picture, LINE_USE_FIXED, row, side) == 0 || mode == 0 || mode == 7 {
        return None;
    }
    if region == ColourRegion::Never as i32 {
        light.lit = Lit::All;
        return Some(light);
    }
    if !first && !second {
        light.lit = if region == ColourRegion::Inside as i32 {
            Lit::All
        } else {
            Lit::Nowhere
        };
        return Some(light);
    }
    let outside = !(first && second)
        && (use_bits
            & if second {
                8
            } else {
                2
            })
            != 0;
    light.lit = if outside == (region == ColourRegion::Inside as i32) {
        Lit::Inside
    } else {
        Lit::Outside
    };
    light.use_bits = use_bits;
    for window in 0..2 {
        let selected = if window == 0 { first } else { second };
        if selected {
            light.window[window] = shape_window_on(picture, window, row, side);
            light.fine = light.fine || window_has_edges(picture, window);
        }
    }
    Some(light)
}

fn shape_of(picture: &Picture, use_bits: u8) -> Option<BlackShape> {
    let first = (use_bits & 1) != 0;
    let second = (use_bits & 4) != 0;
    if first == second {
        return None;
    }
    let window = if second { 1 } else { 0 };
    let outside = (use_bits
        & if second {
            8
        } else {
            2
        })
        != 0;
    if !window_has_edges(picture, window) {
        return None;
    }
    Some(BlackShape {
        window,
        outside,
        valid: true,
    })
}

fn any_lines(picture: &Picture, first: u32, count: u32) -> bool {
    (first..first + count).any(|field| line_on(picture, field))
}

fn same_everywhere(picture: &Picture) -> bool {
    !any_lines(picture, LINE_WIN_USE + LAYER_BACKDROP as u32, 1)
        && !any_lines(picture, LINE_CLIP, 1)
        && !any_lines(picture, LINE_PREVENT, 1)
        && !any_lines(picture, LINE_SUBTRACT, 1)
        && !any_lines(picture, LINE_HALF, 1)
        && !any_lines(picture, LINE_USE_FIXED, 1)
        && picture.lowered_by == 0
        && (!picture.side_ground_on || picture.wide)
}

fn all_is_cut(picture: &Picture) -> Option<BlackShape> {
    if picture.main == 0
        || (picture.main & !picture.window_main) != 0
        || picture.colours[0] != 0
        || (picture.math_layers & SHOW_BACKDROP) != 0
        || any_lines(picture, LINE_MASK_MAIN, LAYER_SPRITES as u32 + 1)
        || any_lines(picture, LINE_WIN_USE, LAYER_SPRITES as u32 + 1)
        || any_lines(picture, LINE_MAIN, LAYERS as u32)
        || any_lines(picture, LINE_SPRITES_MAIN, 1)
        || line_on(picture, LINE_PALETTE)
    {
        return None;
    }
    let mut any = false;
    let mut shape = BlackShape::default();
    for layer in 0..=LAYER_SPRITES {
        if ((picture.main >> layer) & 1) == 0 {
            continue;
        }
        let own = shape_of(
            picture,
            picture.window_use.get(layer).copied().unwrap_or(0),
        )?;
        if any && (own.window != shape.window || own.outside != shape.outside) {
            return None;
        }
        shape = own;
        any = true;
    }
    if any { Some(shape) } else { None }
}

fn compute_shapes(picture: &Picture) -> ShapesDrawn {
    let mut drawn = ShapesDrawn::default();
    if picture.off {
        return drawn;
    }
    let by_window = picture.math_black == ColourRegion::Inside
        || picture.math_black == ColourRegion::Outside;
    if by_window
        && same_everywhere(picture)
        && let Some(mut inside) = shape_of(
            picture,
            picture
                .window_use
                .get(LAYER_BACKDROP)
                .copied()
                .unwrap_or(0),
        )
        && (picture.math_layers == 0
            || picture.math_off == picture.math_black
            || picture.math_off == ColourRegion::Always)
    {
        drawn.black = true;
        inside.outside ^= picture.math_black == ColourRegion::Outside;
        drawn.black_shape = inside;
        return drawn;
    }
    if let Some(cut) = all_is_cut(picture) {
        drawn.black = true;
        drawn.cut = true;
        drawn.black_shape = cut;
    }
    drawn
}

fn build_light_rows(
    picture: &Picture,
    rows_above: i32,
    rows_below: i32,
) -> Option<Vec<(LightRow, LightRow)>> {
    if !window_has_edges(picture, 0) && !window_has_edges(picture, 1) {
        return None;
    }
    if picture.side_ground_on && !picture.wide {
        return None;
    }
    let first = -rows_above;
    let end = SCREEN_LINES as i32 + rows_below;
    let mut fine = false;
    let mut rows = Vec::with_capacity((end - first).max(0) as usize);
    for row in first..end {
        let middle = light_on(picture, row, false)?;
        let sides = light_on(picture, row, true)?;
        fine = fine || middle.fine || sides.fine;
        rows.push((middle, sides));
    }
    if fine { Some(rows) } else { None }
}

fn light_pixel_lit(light: &LightRow, xc: f32, row: i32) -> bool {
    match light.lit {
        Lit::Nowhere => false,
        Lit::All => true,
        Lit::Inside | Lit::Outside => {
            let midpoint = |edge: &WindowEdge| (edge.left + edge.right) * 0.5;
            let _ = row;
            if (light.use_bits & 5) == 5 {
                let mut inside = [false; 2];
                for window in 0..2 {
                    let wr = &light.window[window];
                    let left = (wr.upper.left + wr.lower.left) * 0.5;
                    let right = (wr.upper.right + wr.lower.right) * 0.5;
                    let inverted = light.use_bits
                        & if window == 1 { 8 } else { 2 }
                        != 0;
                    inside[window] = (xc > left && xc < right) != inverted;
                }
                let joined = match (light.use_bits >> 4) & 3 {
                    1 => inside[0] && inside[1],
                    2 => inside[0] != inside[1],
                    3 => inside[0] == inside[1],
                    _ => inside[0] || inside[1],
                };
                let _ = midpoint;
                joined == (light.lit == Lit::Inside)
            } else {
                let window = if light.use_bits & 4 != 0 { 1 } else { 0 };
                let wr = &light.window[window];
                let left = (wr.upper.left + wr.lower.left) * 0.5;
                let right = (wr.upper.right + wr.lower.right) * 0.5;
                let geometric = xc >= left && xc < right;
                if light.lit == Lit::Outside {
                    !geometric
                } else {
                    geometric
                }
            }
        }
    }
}

// ---- per-row state ----

fn build_row(
    ctx: &RenderCtx<'_>,
    line: i32,
    last_outside: &mut i32,
) -> RowState {
    let p = ctx.picture;
    let mv = |field: u32| ctx.resolve_val2(field, line);
    let mut row = RowState::empty();
    let first = if p.middle_left == 0 && ctx.margin > 0 {
        1
    } else {
        i32::from(p.middle_left)
    };
    row.mid_start_x = if first == 0 { 0 } else { ctx.margin + first };
    row.mid_end_x = ctx.margin + i32::from(p.middle_right) + 1;

    row.scroll_x = [mv(0), mv(1), mv(2), mv(3)];
    row.scroll_y = [mv(4), mv(5), mv(6), mv(7)];
    row.main = [mv(8), mv(9), mv(10), mv(11)];
    row.sub = [mv(12), mv(13), mv(14), mv(15)];
    row.win_left = [mv(LINE_WIN1_LEFT), mv(LINE_WIN2_LEFT)];
    row.win_right = [mv(LINE_WIN1_RIGHT), mv(LINE_WIN2_RIGHT)];
    row.window_use = [
        mv(LINE_WIN_USE),
        mv(LINE_WIN_USE + 1),
        mv(LINE_WIN_USE + 2),
        mv(LINE_WIN_USE + 3),
        mv(LINE_WIN_USE + 4),
        mv(LINE_WIN_USE + 5),
    ];
    row.mask_main = [
        mv(LINE_MASK_MAIN),
        mv(LINE_MASK_MAIN + 1),
        mv(LINE_MASK_MAIN + 2),
        mv(LINE_MASK_MAIN + 3),
        mv(LINE_MASK_MAIN + 4),
    ];
    row.mask_sub = [
        mv(LINE_MASK_SUB),
        mv(LINE_MASK_SUB + 1),
        mv(LINE_MASK_SUB + 2),
        mv(LINE_MASK_SUB + 3),
        mv(LINE_MASK_SUB + 4),
    ];
    row.mosaic = [mv(64), mv(65), mv(66), mv(67)];
    row.tile_size = [mv(68), mv(69), mv(70), mv(71)];
    row.sprites_main = mv(LINE_SPRITES_MAIN);
    row.sprites_sub = mv(LINE_SPRITES_SUB);
    row.mode = mv(LINE_MODE);
    row.mode.side &= 7;
    row.mode.mid &= 7;
    row.bg3_priority = mv(LINE_BG3_PRIORITY);
    row.bg3_priority.side = i32::from(row.bg3_priority.side != 0);
    row.bg3_priority.mid = i32::from(row.bg3_priority.mid != 0);
    row.blank = mv(LINE_BLANK);
    row.blank.side = i32::from(row.blank.side != 0);
    row.blank.mid = i32::from(row.blank.mid != 0);
    row.brightness = mv(LINE_BRIGHTNESS);
    row.brightness.side &= 15;
    row.brightness.mid &= 15;
    row.brightness_sub = mv(LINE_BRIGHTNESS_SUB);
    row.brightness_sub.side &= 255;
    row.brightness_sub.mid &= 255;
    row.math_subtract = mv(LINE_SUBTRACT);
    row.math_subtract.side = i32::from((row.math_subtract.side as u8) != 0);
    row.math_subtract.mid = i32::from((row.math_subtract.mid as u8) != 0);
    row.math_half = mv(LINE_HALF);
    row.math_half.side = i32::from((row.math_half.side as u8) != 0);
    row.math_half.mid = i32::from((row.math_half.mid as u8) != 0);
    row.math_use_fixed = mv(LINE_USE_FIXED);
    row.math_use_fixed.side = i32::from((row.math_use_fixed.side as u8) != 0);
    row.math_use_fixed.mid = i32::from((row.math_use_fixed.mid as u8) != 0);
    row.math_layers = mv(LINE_BLEND_LAYERS);
    row.math_layers.side = i32::from(row.math_layers.side as u8);
    row.math_layers.mid = i32::from(row.math_layers.mid as u8);
    row.math_clip = mv(LINE_CLIP);
    row.math_clip.side = i32::from(row.math_clip.side as u8) & 3;
    row.math_clip.mid = i32::from(row.math_clip.mid as u8) & 3;
    row.math_prevent = mv(LINE_PREVENT);
    row.math_prevent.side = i32::from(row.math_prevent.side as u8) & 3;
    row.math_prevent.mid = i32::from(row.math_prevent.mid as u8) & 3;
    row.fixed_colour = mv(LINE_FIXED);
    row.fixed_colour.side &= 0x7FFF;
    row.fixed_colour.mid &= 0x7FFF;
    row.m7_a = mv(LINE_M7_A);
    row.m7_b = mv(LINE_M7_B);
    row.m7_c = mv(LINE_M7_C);
    row.m7_d = mv(LINE_M7_D);
    row.m7_centre_x = mv(LINE_M7_CENTRE_X);
    row.m7_centre_y = mv(LINE_M7_CENTRE_Y);
    row.m7_scroll_x = mv(LINE_M7_SCROLL_X);
    row.m7_scroll_y = mv(LINE_M7_SCROLL_Y);
    row.m7_outside = mv(LINE_M7_OUTSIDE);
    for value in [&mut row.m7_outside.side, &mut row.m7_outside.mid] {
        let v = *value;
        if (0..=2).contains(&v) {
            *last_outside = v;
        } else {
            *value = *last_outside;
        }
    }
    row.m7_flip_x = mv(LINE_M7_FLIP_X);
    row.m7_flip_y = mv(LINE_M7_FLIP_Y);
    row.m7_extbg = mv(LINE_M7_EXTBG);
    row.scroll_x_sub = [
        mv(LINE_SCROLL_X_SUB),
        mv(LINE_SCROLL_X_SUB + 1),
        mv(LINE_SCROLL_X_SUB + 2),
        mv(LINE_SCROLL_X_SUB + 3),
    ];
    row.scroll_y_sub = [
        mv(LINE_SCROLL_Y_SUB),
        mv(LINE_SCROLL_Y_SUB + 1),
        mv(LINE_SCROLL_Y_SUB + 2),
        mv(LINE_SCROLL_Y_SUB + 3),
    ];
    for idx in 0..4 {
        row.scroll_x_sub[idx].side = i32::from(row.scroll_x_sub[idx].side as i16);
        row.scroll_x_sub[idx].mid = i32::from(row.scroll_x_sub[idx].mid as i16);
        row.scroll_y_sub[idx].side = i32::from(row.scroll_y_sub[idx].side as i16);
        row.scroll_y_sub[idx].mid = i32::from(row.scroll_y_sub[idx].mid as i16);
        row.line_on_mosaic[idx] = line_on(p, LINE_MOSAIC + idx as u32);
        row.mosaic_anchor[idx] = if row.line_on_mosaic[idx] {
            line + ctx.rows_above
        } else {
            0
        };
    }

    // Palette entries changed by line (entries 0..255).
    let palette_line = (LINE_PALETTE..LINE_FIELD_END).any(|field| line_on(p, field));
    if palette_line {
        let mut side = [0u16; 256];
        let mut mid = [0u16; 256];
        for entry in 0..256 {
            let field = LINE_PALETTE + entry as u32;
            let value = ctx.resolve_val2(field, line);
            side[entry] = (value.side as u16) & 0x7FFF;
            mid[entry] = (value.mid as u16) & 0x7FFF;
        }
        row.palette = Some(PaletteRow { side, mid });
    }

    // picture_shift_lines on the screen's own lines.
    if !p.shifts.is_empty() && (0..SCREEN_LINES as i32).contains(&line) {
        let fields = [
            (LINE_SCROLL_X + LAYER_1 as u32, LAYER_1, true),
            (LINE_SCROLL_X + LAYER_2 as u32, LAYER_2, true),
            (LINE_SCROLL_Y + LAYER_1 as u32, LAYER_1, false),
            (LINE_SCROLL_Y + LAYER_2 as u32, LAYER_2, false),
        ];
        for (slot, &(field, layer, across)) in fields.iter().enumerate() {
            row.shifted[slot] = build_shift_segments(ctx, line, field, layer, across);
        }
    }
    row
}

const LINE_FIELD_END: u32 = LINE_PALETTE + 256;

fn build_shift_segments(
    ctx: &RenderCtx<'_>,
    line: i32,
    field: u32,
    layer: usize,
    across: bool,
) -> Option<Vec<(i32, i32)>> {
    let p = ctx.picture;
    let mut matched = false;
    let mut dots = [0i32; SCREEN_WIDTH];
    let own_raw = screen_line_value_raw(p, field, line);
    dots.fill(own_raw);
    for shift in &p.shifts {
        if shift.across != across
            || (shift.layers & (1 << layer)) == 0
            || line < i32::from(shift.first_line)
            || line >= i32::from(shift.end_line)
        {
            continue;
        }
        matched = true;
        let first_dot = i32::from(shift.first_dot).clamp(0, SCREEN_WIDTH as i32);
        let end_dot = i32::from(shift.end_dot).clamp(0, SCREEN_WIDTH as i32);
        let scroll = i32::from(shift.scroll);
        for dot in first_dot..end_dot {
            if let Some(slot) = dots.get_mut(dot as usize) {
                *slot = scroll;
            }
        }
    }
    if !matched {
        return None;
    }
    let ground = ctx.ground_sides;
    let first = if ground {
        i32::from(p.middle_left)
    } else {
        0
    };
    let end = if ground {
        i32::from(p.middle_right) + 1
    } else {
        SCREEN_WIDTH as i32
    };
    let mut beside_raw = own_raw;
    if ground {
        let inside = (SIDE_GROUND_FIRST..SIDE_GROUND_END).contains(&line);
        if let Some(value) =
            side_ground_value_raw(p, field, line, inside, ctx.layer2_height)
        {
            beside_raw = value;
        }
    }
    let more = for_engine(field, ctx.margin, ctx.rows_above);
    let base = ctx.resolve_val2(field, line);
    let mut changes: Vec<(i32, i32, i32)> = Vec::new();
    let mut seq = 0i32;
    changes.push((0, seq, base.side));
    seq += 1;
    if base.mid != base.side {
        let first_col = if p.middle_left == 0 && ctx.margin > 0 {
            1
        } else {
            i32::from(p.middle_left)
        };
        changes.push((first_col, seq, base.mid));
        seq += 1;
        changes.push((i32::from(p.middle_right) + 1, seq, base.side));
        seq += 1;
    }
    let mut before = own_raw;
    for dot in first..end {
        if dot >= 0 && dot < SCREEN_WIDTH as i32 {
            let value = dots[dot as usize];
            if value != before {
                changes.push((dot, seq, value + more));
                seq += 1;
                before = value;
            }
        }
    }
    if before != beside_raw {
        changes.push((end, seq, beside_raw + more));
        seq += 1;
    }
    let _ = seq;
    changes.sort_by_key(|&(col, sequence, _)| (col, sequence));
    let mut current = ctx.present_engine(field);
    let mut index = 0usize;
    while index < changes.len() && changes[index].0 <= 0 {
        current = changes[index].2;
        index += 1;
    }
    let mut segments: Vec<(i32, i32)> = vec![(0, current)];
    for &(col, _seq, value) in &changes[index..] {
        let threshold = ctx.margin + col;
        if let Some(last) = segments.last_mut()
            && last.0 == threshold
        {
            last.1 = value;
            continue;
        }
        segments.push((threshold, value));
    }
    Some(segments)
}

// ---- the ground and the figures (picture_ground.c) ----

struct GroundArt<'a> {
    tiles: &'a TileSet,
    map: &'a TileMap,
    width: i32,
    height: i32,
}

struct PreparedFigure<'a> {
    tiles: &'a TileSet,
    tile: u16,
    wide: i32,
    high: i32,
    first_colour: u8,
    layer: usize,
    corners: [[f32; 2]; 4],
}

struct PreparedSprite<'a> {
    tiles: &'a TileSet,
    x: f64,
    y: f64,
    width_px: i32,
    height_px: i32,
    tile: u16,
    palette: u8,
    priority: u8,
    hflip: bool,
    vflip: bool,
    order: usize,
}

struct Mode7Art<'a> {
    tiles: &'a TileSet,
    map: &'a TileMap,
    side: i32,
    whole_map: bool,
}

enum PreparedLayer<'a> {
    None,
    Turned {
        ground_here: bool,
        figures: Vec<usize>,
    },
    Tiles {
        tiles: &'a TileSet,
        map: &'a TileMap,
        first_tile: u16,
    },
}

fn side_cell_of(picture: &Picture, row: i32, column: i32) -> MapCell {
    if let Some(picture_cells) = &picture.side_picture {
        let row = row.clamp(0, SIDE_PICTURE_ROWS as i32 - 1);
        let column = column.rem_euclid(SIDE_PICTURE_COLUMNS as i32);
        let index = row as usize * SIDE_PICTURE_COLUMNS + column as usize;
        picture_cells.get(index).copied().unwrap_or_default()
    } else {
        let row = row.rem_euclid(4) as usize;
        let column = column.rem_euclid(4) as usize;
        picture
            .side_ground
            .get(row)
            .and_then(|r| r.get(column))
            .copied()
            .unwrap_or_default()
    }
}

fn cell_is_empty(cell: &MapCell) -> bool {
    cell.tile == 0 && cell.palette == 0
}

fn tile_cell_at(
    ctx: &RenderCtx<'_>,
    map: &TileMap,
    layer: usize,
    tx: i32,
    ty: i32,
) -> Option<MapCell> {
    let width = i32::from(map.width);
    let height = i32::from(map.height);
    if width <= 0 || height <= 0 {
        return None;
    }
    let column = tx.rem_euclid(width);
    if ctx.ground_sides && layer == LAYER_2 {
        let doubled = height * 2;
        let row = ty.rem_euclid(doubled);
        if row < height {
            let index = row as usize * width as usize + column as usize;
            let cell = map.cells.get(index).copied().unwrap_or_default();
            if cell_is_empty(&cell) {
                let side_row = if ctx.picture.side_picture.is_some() {
                    row + SIDE_PICTURE_ABOVE
                } else {
                    row
                };
                Some(side_cell_of(ctx.picture, side_row, column))
            } else {
                Some(cell)
            }
        } else {
            Some(side_cell_of(ctx.picture, row - height, column))
        }
    } else {
        let row = ty.rem_euclid(height);
        let index = row as usize * width as usize + column as usize;
        map.cells.get(index).copied()
    }
}

fn sharp_axis(t: f64) -> (i32, f64) {
    let b = (t + 0.5).floor() as i32;
    let w = ((t - b as f64) + 0.5).clamp(0.0, 1.0);
    (b, w)
}

/// `sharp_axis` on a coordinate in 256ths of a dot: the tap and its weight in
/// 256ths, without floating-point floor/division in the per-pixel tile path.
fn sharp_axis_units(units: i32) -> (i32, i32) {
    let shifted = units + 128;
    let b = floor_div(shifted, 256);
    let rem = shifted - b * 256;
    (b, rem.clamp(0, 256))
}

struct ColourAccum {
    r: f64,
    g: f64,
    b: f64,
    weight: f64,
}

impl ColourAccum {
    fn new() -> Self {
        Self {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            weight: 0.0,
        }
    }

    fn add(&mut self, rgb: [u8; 3], weight: f64) {
        if weight <= 0.0 {
            return;
        }
        self.r += f64::from(rgb[0]) * weight;
        self.g += f64::from(rgb[1]) * weight;
        self.b += f64::from(rgb[2]) * weight;
        self.weight += weight;
    }

    fn finish(&self) -> Option<[u8; 3]> {
        if self.weight <= 0.0 {
            None
        } else {
            Some([
                round_u8(self.r / self.weight),
                round_u8(self.g / self.weight),
                round_u8(self.b / self.weight),
            ])
        }
    }
}

fn tile_colour_entry(mode: u8, layer: usize, cell: &MapCell, dot: u8) -> usize {
    let palette = usize::from(cell.palette & 7);
    match BPP_OF[mode as usize & 7][layer.min(3)] {
        8 => usize::from(dot),
        4 => palette * 16 + usize::from(dot),
        _ => {
            let group = if mode == 0 { layer.min(3) * 32 } else { 0 };
            group + palette * 4 + usize::from(dot)
        }
    }
}

fn sample_tile_texel(tiles: &TileSet, tile_index: u32) -> Option<&Tile> {
    let slot = tiles.tiles.get(tile_index as usize)?;
    if tile_index >= tiles.count {
        None
    } else {
        Some(slot)
    }
}

#[allow(clippy::too_many_arguments)]
fn tile_rgb_at(
    ctx: &RenderCtx<'_>,
    row: &RowState,
    mode: u8,
    layer: usize,
    cell: &MapCell,
    tile: &Tile,
    qx: usize,
    qy: usize,
    x: i32,
) -> Option<[u8; 3]> {
    let dot = tile.dots[qy][qx];
    if dot == 0 {
        return None;
    }
    let entry = tile_colour_entry(mode, layer, cell, dot);
    Some(row.palette_rgb_fast(ctx.picture, &ctx.palette_rgb, x, entry))
}

fn by_column_scroll(
    ctx: &RenderCtx<'_>,
    row: &RowState,
    layer: usize,
    char_col: i32,
    sx_engine: i32,
) -> Option<i32> {
    let table = ctx.opt_tables.get(layer)?.as_ref()?;
    let mode = row.eval(row.mode, 0); // caller ensures mode is 2 or 6
    let _ = mode;
    let fine = sx_engine & 7;
    let value = (f64::from(char_col) * 8.0 + 4.0 - f64::from(sx_engine) + f64::from(fine)) / 8.0;
    let col = value.floor() as i32;
    let width = table.len() as i32;
    if width <= 0 {
        return None;
    }
    let bx = col.rem_euclid(width);
    table.get(bx as usize).copied().flatten()
}

#[allow(clippy::too_many_arguments)]
fn sample_tiles(
    ctx: &RenderCtx<'_>,
    prepared: &PreparedLayer<'_>,
    row: &RowState,
    layer: usize,
    x: i32,
    logical_y: i32,
    bg3: bool,
    best: Option<Candidate>,
) -> Option<(bool, [u8; 3])> {
    let PreparedLayer::Tiles {
        tiles,
        map,
        first_tile,
    } = prepared
    else {
        return None;
    };
    let mode = row.eval(row.mode, x) as u8 & 7;
    if mode == 7 {
        return None;
    }
    let bpp = BPP_OF[mode as usize][layer.min(3)];
    if bpp == 0 {
        return None;
    }
    let big = row.eval(row.tile_size[layer], x) as u8 == 16;
    let tw = if big { 16 } else { 8 };
    let chars = tw / 8;
    let tile_filter = ctx.ground_sides && layer == LAYER_2;
    let first_tile = u32::from(if tile_filter { 0 } else { *first_tile });
    let mosaic = row.eval(row.mosaic[layer], x) as u8;
    let sx_engine = row.scroll_x_value(layer, x, ctx.margin);
    let mut sy_engine = row.scroll_y_value(layer, x);
    let sub_x = f64::from(row.eval(row.scroll_x_sub[layer], x) as i16) / 256.0;

    if layer < 2
        && ctx.picture.layer[layer].by_column
        && (mode == 2 || mode == 6)
        && let Some(char_col_guess) = {
            let layer_center = (x - ctx.margin) as f64 + f64::from(sx_engine) + sub_x + 0.5;
            Some((layer_center / 8.0).floor() as i32)
        }
        && let Some(nsy) = by_column_scroll(ctx, row, layer, char_col_guess, sx_engine)
    {
        sy_engine = nsy;
    }

    if i32::from(mosaic) > 1 {
        let m = i32::from(mosaic);
        let gx = ctx.margin;
        let gy = row.mosaic_anchor[layer];
        let bx = gx + floor_div(x - gx, m) * m;
        let by = gy + floor_div(logical_y - gy, m) * m;
        let lx = (bx - ctx.margin) + sx_engine;
        let ly = by + 1 + sy_engine;
        let tx = floor_div(lx, tw);
        let ty = floor_div(ly, tw);
        let mut px = lx - tx * tw;
        let mut py = ly - ty * tw;
        let cell = tile_cell_at(ctx, map, layer, tx, ty)?;
        let order = TILE_ORDER_BASE + layer as i32;
        let z = zbg(mode, layer, cell.priority != 0, bg3);
        if let Some(current) = best
            && (current.z > z || (current.z == z && current.order <= order))
        {
            return None;
        }
        if cell.hflip != 0 {
            px = tw - 1 - px;
        }
        if cell.vflip != 0 {
            py = tw - 1 - py;
        }
        let subx = if big { px / 8 } else { 0 };
        let suby = if big { py / 8 } else { 0 };
        let base = u32::from(cell.tile.wrapping_add(first_tile as u16));
        let tile_index = base + subx as u32 + 16 * suby as u32;
        let tile = sample_tile_texel(tiles, tile_index)?;
        let dot = tile.dots[(py & 7) as usize][(px & 7) as usize];
        if dot == 0 {
            return None;
        }
        let entry = tile_colour_entry(mode, layer, &cell, dot);
        let rgb = row.palette_rgb_fast(ctx.picture, &ctx.palette_rgb, x, entry);
        return Some((cell.priority != 0, rgb));
    }

    let sx_sub = i32::from(row.eval(row.scroll_x_sub[layer], x) as i16);
    let sy_sub = i32::from(row.eval(row.scroll_y_sub[layer], x) as i16);
    let center_x = (x - ctx.margin + sx_engine) * 256 + 128 + sx_sub;
    let center_y = (logical_y + 1 + sy_engine) * 256 + 128 + sy_sub;
    let char_col = floor_div(center_x, 8 * 256);
    let char_row = floor_div(center_y, 8 * 256);
    let mut local_x = center_x - char_col * 8 * 256;
    let mut local_y = center_y - char_row * 8 * 256;
    let cell_x = floor_div(char_col, chars);
    let cell_y = floor_div(char_row, chars);
    let cell = tile_cell_at(ctx, map, layer, cell_x, cell_y)?;
    let order = TILE_ORDER_BASE + layer as i32;
    let z = zbg(mode, layer, cell.priority != 0, bg3);
    if let Some(current) = best
        && (current.z > z || (current.z == z && current.order <= order))
    {
        return None;
    }
    let mut subx = char_col - cell_x * chars;
    let mut suby = char_row - cell_y * chars;
    let hflip = cell.hflip != 0;
    let vflip = cell.vflip != 0;
    if hflip {
        subx = chars - 1 - subx;
        local_x = 8 * 256 - local_x;
    }
    if vflip {
        suby = chars - 1 - suby;
        local_y = 8 * 256 - local_y;
    }
    let base = u32::from(cell.tile.wrapping_add(first_tile as u16));
    let tile_index = base + subx as u32 + 16 * suby as u32;
    let tile = sample_tile_texel(tiles, tile_index)?;
    let (bx, wx) = sharp_axis_units(local_x);
    let (by, wy) = sharp_axis_units(local_y);
    let qxs = [bx - 1, bx].map(|v| v.clamp(0, 7) as usize);
    let qys = [by - 1, by].map(|v| v.clamp(0, 7) as usize);
    if wx == 0 && wy == 0 {
        // Whole-dot scrolling (the common case) samples exactly one texel;
        // skip the three zero-weight taps and the floating-point accumulator.
        let rgb = tile_rgb_at(ctx, row, mode, layer, &cell, tile, qxs[0], qys[0], x)?;
        return Some((cell.priority != 0, rgb));
    }
    let wxs = [256 - wx, wx];
    let wys = [256 - wy, wy];
    let mut acc = ColourAccum::new();
    for (j, qy) in qys.iter().enumerate() {
        if wys[j] == 0 {
            continue;
        }
        for (i, qx) in qxs.iter().enumerate() {
            if wxs[i] == 0 {
                continue;
            }
            let weight = (wxs[i] * wys[j]) as f64 / 65536.0;
            if let Some(rgb) =
                tile_rgb_at(ctx, row, mode, layer, &cell, tile, *qx, *qy, x)
            {
                acc.add(rgb, weight);
            }
        }
    }
    let rgb = acc.finish()?;
    Some((cell.priority != 0, rgb))
}

// ---- ground plane and figures ----

fn sample_ground_entry(
    ground: &GroundArt<'_>,
    outside: u8,
    px: i64,
    py: i64,
) -> Option<u8> {
    let width = ground.width;
    let height = ground.height;
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut px = px;
    let mut py = py;
    let w = i64::from(width);
    let h = i64::from(height);
    if px < 0 || py < 0 || px >= w || py >= h {
        match outside {
            0 => {
                px = px.rem_euclid(w);
                py = py.rem_euclid(h);
            }
            1 => return None,
            _ => {
                px = px.rem_euclid(8);
                py = py.rem_euclid(8);
            }
        }
    }
    let cell_width = width as usize / 8;
    let cell_height = height as usize / 8;
    let cell_x = (px as usize) / 8;
    let cell_y = (py as usize) / 8;
    if cell_x >= cell_width || cell_y >= cell_height {
        return None;
    }
    let index = cell_y * cell_width + cell_x;
    let cell = ground.map.cells.get(index).copied()?;
    let count = ground.tiles.count;
    if count == 0 {
        return None;
    }
    let tile_index = u32::from(cell.tile).wrapping_rem(count);
    let tile = ground.tiles.tiles.get(tile_index as usize)?;
    let mut lx = (px as usize) % 8;
    let mut ly = (py as usize) % 8;
    if cell.hflip != 0 {
        lx = 7 - lx;
    }
    if cell.vflip != 0 {
        ly = 7 - ly;
    }
    let dot = tile.dots[ly][lx];
    if dot == 0 {
        return None;
    }
    let colours = u32::from(ground.tiles.colours);
    let entry = if colours == 256 {
        u32::from(dot)
    } else {
        colours * u32::from(cell.palette) + u32::from(dot)
    };
    let entry = (entry & 0xFF) as u8;
    if entry == 0 { None } else { Some(entry) }
}

/// `shade` in `turned.shade`: bilinear coverage when an art dot is larger than
/// a pixel, or an even grid of area samples when the turned art is smaller.
/// `dot_at` gives opaque palette RGB for an integer art dot, `None` when
/// transparent or outside.
fn shade_turned<F>(
    uv: [f64; 2],
    right: [f64; 2],
    down: [f64; 2],
    mut dot_at: F,
) -> Option<[u8; 3]>
where
    F: FnMut(i64, i64) -> Option<[u8; 3]>,
{
    let span = [
        (right[0].abs() + down[0].abs()).max(1.0 / 256.0),
        (right[1].abs() + down[1].abs()).max(1.0 / 256.0),
    ];
    let mut sum = [0.0f64; 3];
    let mut alpha = 0.0f64;
    if span[0].max(span[1]) <= 1.0 {
        let edge = [(uv[0] + 0.5).floor(), (uv[1] + 0.5).floor()];
        let past = [
            ((uv[0] - edge[0]) / span[0] + 0.5).clamp(0.0, 1.0),
            ((uv[1] - edge[1]) / span[1] + 0.5).clamp(0.0, 1.0),
        ];
        for j in 0..2 {
            for i in 0..2 {
                let c = dot_at(
                    edge[0] as i64 - 1 + i as i64,
                    edge[1] as i64 - 1 + j as i64,
                );
                let weight = if i == 0 { 1.0 - past[0] } else { past[0] }
                    * if j == 0 { 1.0 - past[1] } else { past[1] };
                if let Some(c) = c {
                    for channel in 0..3 {
                        sum[channel] += f64::from(c[channel]) * weight;
                    }
                    alpha += weight;
                }
            }
        }
    } else {
        let across = (2.0 * right[0].hypot(right[1])).ceil().clamp(2.0, 10.0) as usize;
        let along = (2.0 * down[0].hypot(down[1])).ceil().clamp(2.0, 10.0) as usize;
        for j in 0..along {
            for i in 0..across {
                let wx = (i as f64 + 0.5) / across as f64 - 0.5;
                let wy = (j as f64 + 0.5) / along as f64 - 0.5;
                let at = [
                    uv[0] + right[0] * wx + down[0] * wy,
                    uv[1] + right[1] * wx + down[1] * wy,
                ];
                if let Some(c) = dot_at(at[0].floor() as i64, at[1].floor() as i64) {
                    for channel in 0..3 {
                        sum[channel] += f64::from(c[channel]);
                    }
                    alpha += 1.0;
                }
            }
        }
    }
    if alpha > 0.0 {
        Some([
            round_u8(sum[0] / alpha),
            round_u8(sum[1] / alpha),
            round_u8(sum[2] / alpha),
        ])
    } else {
        None
    }
}

// ---- Mode 7 ----

fn m7_coeffs(
    row: &RowState,
    ctx: &RenderCtx<'_>,
    whole_map: bool,
    y0: i32,
    x_eval: i32,
) -> ([f64; 3], [f64; 3]) {
    let p = ctx.picture;
    let a = (row.eval(row.m7_a, x_eval) as i16) as i32;
    let b = (row.eval(row.m7_b, x_eval) as i16) as i32;
    let c = (row.eval(row.m7_c, x_eval) as i16) as i32;
    let d = (row.eval(row.m7_d, x_eval) as i16) as i32;
    let cx = (row.eval(row.m7_centre_x, x_eval) as i16) as i32;
    let cy = (row.eval(row.m7_centre_y, x_eval) as i16) as i32;
    let scroll_x = (row.eval(row.m7_scroll_x, x_eval) as i16) as i32;
    let scroll_y = (row.eval(row.m7_scroll_y, x_eval) as i16) as i32;
    let flip_x = (row.eval(row.m7_flip_x, x_eval) as u8) != 0;
    let flip_y = (row.eval(row.m7_flip_y, x_eval) as u8) != 0;
    let mut x0 = scroll_x - cx;
    let mut yy0 = scroll_y - cy;
    let mut lineno = y0 + 1;
    if !whole_map {
        x0 = if x0 & 0x2000 != 0 { x0 | !0x3FF } else { x0 & 0x3FF };
        yy0 = if yy0 & 0x2000 != 0 { yy0 | !0x3FF } else { yy0 & 0x3FF };
    }
    if flip_y {
        lineno = 255 - lineno;
    }
    let round64 = |v: i64| -> i64 { v & !63 };
    let ox = round64(i64::from(a) * i64::from(x0))
        + round64(i64::from(b) * i64::from(lineno))
        + round64(i64::from(b) * i64::from(yy0))
        + i64::from(cx) * 256;
    let oy = round64(i64::from(c) * i64::from(x0))
        + round64(i64::from(d) * i64::from(lineno))
        + round64(i64::from(d) * i64::from(yy0))
        + i64::from(cy) * 256;
    let sx_sub = i64::from(p.mode7.scroll_x_part);
    let sy_sub = i64::from(p.mode7.scroll_y_part);
    let mut oxf = ox as f64 + (f64::from(a) * sx_sub as f64 + f64::from(b) * sy_sub as f64) / 256.0;
    let mut oyf = oy as f64 + (f64::from(c) * sx_sub as f64 + f64::from(d) * sy_sub as f64) / 256.0;
    let fx = if flip_x { -1.0 } else { 1.0 };
    let fy = if flip_y { -1.0 } else { 1.0 };
    let ux0 = if flip_x {
        256.0 + f64::from(ctx.margin)
    } else {
        -f64::from(ctx.margin)
    };
    let ey0 = if flip_y {
        1.0 + f64::from(y0)
    } else {
        -f64::from(y0)
    };
    let t0 = f64::from(a) * fx / 256.0;
    let t1 = f64::from(b) * fy / 256.0;
    let t2 = (oxf + f64::from(a) * ux0 + f64::from(b) * ey0) / 256.0;
    let t3 = f64::from(c) * fx / 256.0;
    let t4 = f64::from(d) * fy / 256.0;
    let t5 = (oyf + f64::from(c) * ux0 + f64::from(d) * ey0) / 256.0;
    oxf = t2;
    oyf = t5;
    ([t0, t1, oxf], [t3, t4, oyf])
}

fn m7_line_round(row: &RowState, ctx: &RenderCtx<'_>, whole_map: bool, y0: i32, row_y: i32, x_eval: i32) -> (f64, f64) {
    let _ = whole_map;
    let b = (row.eval(row.m7_b, x_eval) as i16) as i32;
    let d = (row.eval(row.m7_d, x_eval) as i16) as i32;
    let flip_y = (row.eval(row.m7_flip_y, x_eval) as u8) != 0;
    let line_of = |r: i32| -> i32 {
        if flip_y { 254 - r } else { 1 + r }
    };
    let lr = line_of(row_y);
    let l0 = line_of(y0);
    let round = |m: i32, line: i32| -> f64 {
        let v = i64::from(m) * i64::from(line);
        let cleaned = v & !63;
        ((cleaned - v) as f64) / 256.0
    };
    let _ = ctx;
    (round(b, lr) - round(b, l0), round(d, lr) - round(d, l0))
}

fn m7_plane_texel(art: &Mode7Art<'_>, px: i32, py: i32) -> u8 {
    let map_w = i32::from(art.map.width);
    let map_h = i32::from(art.map.height);
    let mx = floor_div(px, 8);
    let my = floor_div(py, 8);
    let tile_index = if map_w > 0 && map_h > 0 && mx >= 0 && my >= 0 && mx < map_w && my < map_h {
        let index = my as usize * map_w as usize + mx as usize;
        u32::from(art.map.cells.get(index).map_or(0, |cell| cell.tile) & 0xFF)
    } else {
        0
    };
    if tile_index >= art.tiles.count {
        return 0;
    }
    art.tiles
        .tiles
        .get(tile_index as usize)
        .map_or(0, |tile| tile.dots[(py & 7) as usize][(px & 7) as usize])
}

fn m7_texel(art: &Mode7Art<'_>, px: i32, py: i32, outside: u8) -> Option<u8> {
    let side = art.side;
    if side <= 0 {
        return None;
    }
    if (px | py) & !(side - 1) != 0 {
        if outside == 1 {
            return None;
        }
        if outside == 2 {
            let tile = art.tiles.tiles.first()?;
            let lx = (px & 7) as usize;
            let ly = (py & 7) as usize;
            return Some(tile.dots[ly][lx]);
        }
        let wrapped_x = px & (side - 1);
        let wrapped_y = py & (side - 1);
        return Some(m7_plane_texel(art, wrapped_x, wrapped_y));
    }
    Some(m7_plane_texel(art, px, py))
}

fn sample_mode7(
    ctx: &RenderCtx<'_>,
    art: &Mode7Art<'_>,
    row: &RowState,
    x: i32,
    logical_y: i32,
) -> Option<u8> {
    let mosaic = i32::from(row.eval(row.mosaic[LAYER_1], x) as u8);
    let (px, py, sample_row_y) = if mosaic > 1 {
        let gx = ctx.margin;
        let gy = row.mosaic_anchor[LAYER_1];
        let bx = gx + floor_div(x - gx, mosaic) * mosaic;
        let by = gy + floor_div(logical_y - gy, mosaic) * mosaic;
        (f64::from(bx), f64::from(by), by)
    } else {
        (f64::from(x) + 0.5, f64::from(logical_y) + 0.5, logical_y)
    };
    let (tx_coeff, ty_coeff) = m7_coeffs(row, ctx, art.whole_map, logical_y, x);
    let mut tx = tx_coeff[0] * px + tx_coeff[1] * py + tx_coeff[2];
    let mut ty = ty_coeff[0] * px + ty_coeff[1] * py + ty_coeff[2];
    let (rx, ry) = m7_line_round(row, ctx, art.whole_map, logical_y, sample_row_y, x);
    tx += rx;
    ty += ry;
    let ix = tx.floor() as i32;
    let iy = ty.floor() as i32;
    let outside = row.eval(row.m7_outside, x) as u8;
    m7_texel(art, ix, iy, outside)
}

// ---- sprites ----

fn sample_sprite(
    ctx: &RenderCtx<'_>,
    row: &RowState,
    sprite: &PreparedSprite<'_>,
    x: i32,
    logical_y: i32,
) -> Option<[u8; 3]> {
    let px = f64::from(x) + 0.5;
    let py = f64::from(logical_y) + 0.5;
    let mut tx = px - sprite.x;
    let mut ty = py - sprite.y;
    let width = f64::from(sprite.width_px);
    let height = f64::from(sprite.height_px);
    if tx < 0.0 || ty < 0.0 || tx >= width || ty >= height {
        return None;
    }
    if sprite.hflip {
        tx = width - tx;
    }
    if sprite.vflip {
        if sprite.height_px == 2 * sprite.width_px {
            let w = width;
            if ty < w {
                ty = w - ty;
            } else {
                ty = 3.0 * w - ty;
            }
        } else {
            ty = height - ty;
        }
    }
    let (bx, wx) = sharp_axis(tx);
    let (by, wy) = sharp_axis(ty);
    let max_x = sprite.width_px - 1;
    let max_y = sprite.height_px - 1;
    let qxs = [bx - 1, bx].map(|v| v.clamp(0, max_x));
    let qys = [by - 1, by].map(|v| v.clamp(0, max_y));
    let wxs = [1.0 - wx, wx];
    let wys = [1.0 - wy, wy];
    let mut acc = ColourAccum::new();
    for (j, qy) in qys.iter().enumerate() {
        if wys[j] <= 0.0 {
            continue;
        }
        for (i, qx) in qxs.iter().enumerate() {
            let weight = wxs[i] * wys[j];
            if weight <= 0.0 {
                continue;
            }
            let col = (*qx / 8) as u32;
            let srow = (*qy / 8) as u32;
            let tile_index = u32::from(sprite.tile & 0xFF00)
                | ((u32::from(sprite.tile & 0xF0).wrapping_add(srow.wrapping_mul(16))) & 0xF0)
                | ((u32::from(sprite.tile & 0xFF).wrapping_add(col)) & 0x0F);
            if tile_index >= sprite.tiles.count {
                continue;
            }
            let Some(tile) = sprite.tiles.tiles.get(tile_index as usize) else {
                continue;
            };
            let dot = tile.dots[(*qy % 8) as usize][(*qx % 8) as usize];
            if dot == 0 {
                continue;
            }
            let colour_number = usize::from(dot & 15);
            let palette = u32::from(sprite.palette);
            let rgb = if palette < 8 {
                let entry = 128 + palette as usize * 16 + colour_number;
                row.palette_rgb_fast(ctx.picture, &ctx.palette_rgb, x, entry)
            } else {
                let offset = (palette - 8) as usize * 16 + colour_number;
                let colour = ctx
                    .picture
                    .more_colours
                    .get(offset)
                    .copied()
                    .unwrap_or(0)
                    & 0x7FFF;
                expand_colour(colour)
            };
            acc.add(rgb, weight);
        }
    }
    acc.finish()
}

const TILE_ORDER_BASE: i32 = i32::MAX - 16;

fn layer_order(mode: u8, bg3: bool) -> [usize; 4] {
    if mode & 7 == 1 && bg3 {
        [2, 3, 0, 1]
    } else {
        [0, 1, 2, 3]
    }
}

fn zbg(mode: u8, layer: usize, priority: bool, bg3: bool) -> i32 {
    let prio = i32::from(priority);
    match mode & 7 {
        0 => match layer {
            0 => if prio != 0 { 11 } else { 8 },
            1 => if prio != 0 { 10 } else { 7 },
            2 => if prio != 0 { 5 } else { 2 },
            _ => if prio != 0 { 4 } else { 1 },
        },
        1 => match layer {
            0 => if prio != 0 { 9 } else { 6 },
            1 => if prio != 0 { 8 } else { 5 },
            2 => if prio != 0 { if bg3 { 11 } else { 3 } } else { 1 },
            _ => if prio != 0 { if bg3 { 11 } else { 3 } } else { 1 },
        },
        7 => if layer == 0 {
            3
        } else if prio != 0 {
            5
        } else {
            1
        },
        _ => if layer == 0 {
            if prio != 0 { 7 } else { 3 }
        } else if prio != 0 {
            5
        } else {
            1
        },
    }
}

fn zobj(mode: u8, priority: u8) -> i32 {
    let prio = priority & 3;
    match mode & 7 {
        0 => 3 + 3 * i32::from(prio),
        1 => match prio {
            0 => 2,
            1 => 4,
            2 => 7,
            _ => 10,
        },
        7 => match prio {
            0 => 2,
            1 => 4,
            2 => 6,
            _ => 7,
        },
        _ => 2 + 2 * i32::from(prio),
    }
}

fn inside_windows(use_bits: u8, left: [i32; 2], right: [i32; 2], x: i32) -> bool {
    let e1 = (use_bits & 1) != 0;
    let e2 = (use_bits & 4) != 0;
    if !e1 && !e2 {
        return false;
    }
    let mut w1 = x >= left[0] && x <= right[0];
    let mut w2 = x >= left[1] && x <= right[1];
    if use_bits & 2 != 0 {
        w1 = !w1;
    }
    if use_bits & 8 != 0 {
        w2 = !w2;
    }
    if e1 && !e2 {
        return w1;
    }
    if e2 && !e1 {
        return w2;
    }
    match (use_bits >> 4) & 3 {
        1 => w1 && w2,
        2 => w1 ^ w2,
        3 => !(w1 ^ w2),
        _ => w1 || w2,
    }
}

// ---- colour mathematics, brightness and blanking (maths.glsl) ----

fn nshvc_dim(z: u16, brightness: u32, fine: bool) -> u16 {
    let z = u32::from(z);
    let value = if fine {
        ((z * brightness + 7) * 4370) >> 16
    } else {
        ((((z >> 3) * brightness + 7) * 4370) >> 16) << 3
    };
    value.min(248) as u16
}

fn region_of_mode(mode: u8, inside: bool) -> bool {
    match mode & 3 {
        1 => !inside,
        2 => inside,
        3 => true,
        _ => false,
    }
}

fn sub_screen_bare(ctx: &RenderCtx<'_>, row: &RowState, x: i32, shapes_light: bool) -> bool {
    if shapes_light {
        return false;
    }
    let _ = ctx;
    let sprites_sub = (row.eval(row.sprites_sub, x) as u8) != 0;
    if sprites_sub {
        return false;
    }
    let mode = (row.eval(row.mode, x) as u8) & 7;
    if mode == 5 || mode == 6 {
        return false;
    }
    !(0..4).any(|layer| (row.eval(row.sub[layer], x) as u8) != 0)
}

struct MathSettingsAt {
    maths_of: bool,
    use_fixed: bool,
    sub_bare: bool,
    fixed_of: bool,
    clip_mode: u8,
    prevent_mode: u8,
    subtract: bool,
    half: bool,
    brightness: u8,
    brightness_sub: u8,
    fixed15: u16,
}

fn math_settings_at(
    ctx: &RenderCtx<'_>,
    row: &RowState,
    x: i32,
    windows: &WindowsAt,
) -> MathSettingsAt {
    let shapes_light = ctx.shapes.light;
    let layers = row.eval(row.math_layers, x) as u8;
    let maths_of = (layers & 63) != 0;
    let use_fixed = (row.eval(row.math_use_fixed, x) as u8) != 0;
    let sub_bare = if maths_of {
        sub_screen_bare(ctx, row, x, shapes_light)
    } else {
        false
    };
    let fixed_of = use_fixed || sub_bare;
    let clip_mode = (row.eval(row.math_clip, x) as u8) & 3;
    let prevent_mode = (row.eval(row.math_prevent, x) as u8) & 3;
    let subtract = (row.eval(row.math_subtract, x) as u8) != 0;
    let half = (row.eval(row.math_half, x) as u8) != 0;
    let brightness = (row.eval(row.brightness, x) as u8) & 15;
    let brightness_sub = row.eval(row.brightness_sub, x) as u8;
    let fixed15 = if maths_of && !shapes_light {
        (row.eval(row.fixed_colour, x) as u16) & 0x7FFF
    } else {
        0
    };
    let _ = windows;
    MathSettingsAt {
        maths_of,
        use_fixed,
        sub_bare,
        fixed_of,
        clip_mode,
        prevent_mode,
        subtract,
        half,
        brightness,
        brightness_sub,
        fixed15,
    }
}

fn apply_colour_math(
    colour: [u8; 3],
    flag: bool,
    sub_colour: Option<[u8; 3]>,
    settings: &MathSettingsAt,
    inside_colour_window: bool,
) -> [u8; 3] {
    let clip = region_of_mode(settings.clip_mode, inside_colour_window);
    let prevent = settings.maths_of && region_of_mode(settings.prevent_mode, inside_colour_window);
    let maths = settings.maths_of && flag && !prevent;
    let channels: [u8; 3] = if clip { [0, 0, 0] } else { colour };
    if !maths && settings.brightness == 15 {
        return channels;
    }
    let mut z = [0u16; 3];
    let mut fine = [false; 3];
    for ch in 0..3 {
        let c = u16::from(channels[ch]);
        z[ch] = c - (c >> 5);
        fine[ch] = (z[ch] & 7) != 0;
    }
    if maths {
        let half_bit = settings.half && !(!settings.use_fixed && settings.sub_bare);
        let mut halve = half_bit && !clip;
        let mut y = [0u16; 3];
        let fixed_y = [
            (settings.fixed15 & 31) << 3,
            ((settings.fixed15 >> 5) & 31) << 3,
            ((settings.fixed15 >> 10) & 31) << 3,
        ];
        if settings.fixed_of {
            y = fixed_y;
        } else if let Some(other) = sub_colour {
            for ch in 0..3 {
                let oc = u16::from(other[ch]);
                let value = oc - (oc >> 5);
                y[ch] = value;
                if value & 7 != 0 {
                    fine[ch] = true;
                }
            }
        } else {
            y = fixed_y;
            halve = false;
        }
        for ch in 0..3 {
            let mut value = if settings.subtract {
                z[ch].saturating_sub(y[ch])
            } else {
                z[ch] + y[ch]
            };
            if halve {
                value = if fine[ch] {
                    value >> 1
                } else {
                    (value >> 4) << 3
                };
            }
            z[ch] = value.min(248);
        }
    }
    if settings.brightness != 15 {
        let b = u32::from(settings.brightness);
        let sub = u32::from(settings.brightness_sub);
        for ch in 0..3 {
            let lo = nshvc_dim(z[ch], b, fine[ch]);
            if sub != 0 {
                let hi = if settings.brightness == 14 {
                    z[ch]
                } else {
                    nshvc_dim(z[ch], b + 1, fine[ch])
                };
                let diff = i32::from(hi) - i32::from(lo);
                let mixed = i32::from(lo) + ((diff * sub as i32 + 128) >> 8);
                z[ch] = mixed.clamp(0, 248) as u16;
            } else {
                z[ch] = lo;
            }
        }
    }
    [
        (z[0] + (z[0] >> 5)).min(255) as u8,
        (z[1] + (z[1] >> 5)).min(255) as u8,
        (z[2] + (z[2] >> 5)).min(255) as u8,
    ]
}

#[derive(Clone, Copy, Debug, Default)]
struct WindowsAt {
    use_bits: [u8; 6],
    left: [i32; 2],
    right: [i32; 2],
    mask_main: [bool; 5],
    mask_sub: [bool; 5],
}

impl WindowsAt {
    fn at(row: &RowState, x: i32) -> Self {
        Self {
            use_bits: [
                row.eval(row.window_use[0], x) as u8,
                row.eval(row.window_use[1], x) as u8,
                row.eval(row.window_use[2], x) as u8,
                row.eval(row.window_use[3], x) as u8,
                row.eval(row.window_use[4], x) as u8,
                row.eval(row.window_use[5], x) as u8,
            ],
            left: [row.eval(row.win_left[0], x), row.eval(row.win_left[1], x)],
            right: [row.eval(row.win_right[0], x), row.eval(row.win_right[1], x)],
            mask_main: std::array::from_fn(|i| (row.eval(row.mask_main[i], x) as u8) != 0),
            mask_sub: std::array::from_fn(|i| (row.eval(row.mask_sub[i], x) as u8) != 0),
        }
    }

    fn hidden(&self, layer: usize, screen_main: bool, x: i32) -> bool {
        let mask = if screen_main {
            self.mask_main.get(layer).copied().unwrap_or(false)
        } else {
            self.mask_sub.get(layer).copied().unwrap_or(false)
        };
        let use_bits = self.use_bits.get(layer).copied().unwrap_or(0);
        mask && (use_bits & 5) != 0 && inside_windows(use_bits, self.left, self.right, x)
    }

    fn inside_colour(&self, x: i32) -> bool {
        inside_windows(self.use_bits[5], self.left, self.right, x)
    }
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    z: i32,
    order: i32,
    rgb: [u8; 3],
    flag: bool,
}

fn consider(best: &mut Option<Candidate>, candidate: Candidate) {
    let replace = match best {
        None => true,
        Some(current) => {
            candidate.z > current.z
                || (candidate.z == current.z && candidate.order < current.order)
        }
    };
    if replace {
        *best = Some(candidate);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_screen(
    ctx: &RenderCtx<'_>,
    row: &RowState,
    prepared_layers: &[PreparedLayer<'_>; 4],
    figures: &[PreparedFigure<'_>],
    ground_art: Option<&GroundArt<'_>>,
    mode7_art: Option<&Mode7Art<'_>>,
    sprites: &[PreparedSprite<'_>],
    row_sprites: &[usize],
    windows: &WindowsAt,
    screen_main: bool,
    x: i32,
    logical_y: i32,
    light_rows: Option<&[(LightRow, LightRow)]>,
) -> Option<Candidate> {
    let p = ctx.picture;
    let mode = row.eval(row.mode, x) as u8 & 7;
    let bg3 = (row.eval(row.bg3_priority, x) as u8) != 0;
    let math_layers = row.eval(row.math_layers, x) as u8;
    let mut best: Option<Candidate> = if screen_main {
        Some(Candidate {
            z: 0,
            order: i32::MAX,
            rgb: row.palette_rgb_fast(p, &ctx.palette_rgb, x, 0),
            flag: (math_layers & SHOW_BACKDROP) != 0,
        })
    } else {
        None
    };
    for layer in layer_order(mode, bg3) {
        if ctx.shapes.light && layer == LAYER_4 {
            if screen_main {
                let enabled = (row.eval(row.main[layer], x) as u8) != 0;
                if enabled && !windows.hidden(layer, true, x)
                    && let Some(rgb) =
                        light_sample_rgb(p, ctx.margin, logical_y, ctx.rows_above, light_rows, x)
                {
                    consider(
                        &mut best,
                        Candidate {
                            z: zbg(mode, layer, false, bg3),
                            order: TILE_ORDER_BASE + layer as i32,
                            rgb,
                            flag: ((math_layers >> layer) & 1) != 0,
                        },
                    );
                }
            }
            continue;
        }
        let enabled = if screen_main {
            (row.eval(row.main[layer], x) as u8) != 0
        } else {
            (row.eval(row.sub[layer], x) as u8) != 0
        };
        if !enabled {
            continue;
        }
        if mode == 7 {
            continue;
        }
        if windows.hidden(layer, screen_main, x) {
            continue;
        }
        if let Some(current) = &best {
            let max_z = zbg(mode, layer, false, bg3)
                .max(zbg(mode, layer, true, bg3));
            if current.z >= max_z {
                continue;
            }
        }
        match &prepared_layers[layer] {
            PreparedLayer::None => {}
            PreparedLayer::Turned {
                ground_here,
                figures: figure_indices,
            } => {
                let mut rgb = None;
                if *ground_here
                    && let Some(art) = ground_art
                {
                    rgb = sample_ground_pixel_row(
                        ctx,
                        art,
                        &p.ground,
                        row,
                        x,
                        logical_y,
                    );
                }
                for &figure_index in figure_indices {
                    if let Some(figure) = figures.get(figure_index)
                        && let Some(figure_rgb) =
                            sample_figure_row(ctx, figure, row, x, logical_y)
                    {
                        rgb = Some(figure_rgb);
                    }
                }
                if let Some(rgb) = rgb {
                    consider(
                        &mut best,
                        Candidate {
                            z: zbg(mode, layer, false, bg3),
                            order: TILE_ORDER_BASE + layer as i32,
                            rgb,
                            flag: ((math_layers >> layer) & 1) != 0,
                        },
                    );
                }
            }
            PreparedLayer::Tiles { .. } => {
                if let Some((priority, rgb)) =
                    sample_tiles(ctx, &prepared_layers[layer], row, layer, x, logical_y, bg3, best)
                {
                    consider(
                        &mut best,
                        Candidate {
                            z: zbg(mode, layer, priority, bg3),
                            order: TILE_ORDER_BASE + layer as i32,
                            rgb,
                            flag: ((math_layers >> layer) & 1) != 0,
                        },
                    );
                }
            }
        }
    }
    if mode == 7
        && let Some(art) = mode7_art
        && let Some(value) = sample_mode7(ctx, art, row, x, logical_y)
    {
        let layer0_enabled = if screen_main {
            (row.eval(row.main[0], x) as u8) != 0
        } else {
            (row.eval(row.sub[0], x) as u8) != 0
        };
        if layer0_enabled && !windows.hidden(0, screen_main, x) && value != 0 {
            consider(
                &mut best,
                Candidate {
                    z: zbg(7, 0, false, bg3),
                    order: i32::MAX,
                    rgb: row.palette_rgb_fast(p, &ctx.palette_rgb, x, usize::from(value)),
                    flag: (math_layers & 1) != 0,
                },
            );
        }
        let extbg = (row.eval(row.m7_extbg, x) as u8) != 0;
        if extbg {
            let layer1_enabled = if screen_main {
                (row.eval(row.main[1], x) as u8) != 0
            } else {
                (row.eval(row.sub[1], x) as u8) != 0
            };
            let low = value & 0x7F;
            if layer1_enabled
                && !windows.hidden(1, screen_main, x)
                && low != 0
            {
                let high = (value & 0x80) != 0;
                consider(
                    &mut best,
                    Candidate {
                        z: zbg(7, 1, high, bg3),
                        order: i32::MAX,
                        rgb: row.palette_rgb_fast(p, &ctx.palette_rgb, x, usize::from(low)),
                        flag: (math_layers & (1 << 1)) != 0,
                    },
                );
            }
        }
    }
    let sprites_enabled = if screen_main {
        (row.eval(row.sprites_main, x) as u8) != 0
    } else if ctx.shapes.light {
        false
    } else {
        (row.eval(row.sprites_sub, x) as u8) != 0
    };
    if sprites_enabled && !windows.hidden(LAYER_SPRITES, screen_main, x) {
        for &index in row_sprites {
            let Some(sprite) = sprites.get(index) else {
                continue;
            };
            if let Some(rgb) = sample_sprite(ctx, row, sprite, x, logical_y) {
                let flag = if screen_main {
                    sprite.palette >= 4 && (math_layers & SHOW_SPRITES) != 0
                } else {
                    false
                };
                consider(
                    &mut best,
                    Candidate {
                        z: zobj(mode, sprite.priority),
                        order: sprite.order as i32,
                        rgb,
                        flag,
                    },
                );
            }
        }
    }
    best
}

fn light_sample_rgb(
    picture: &Picture,
    margin: i32,
    logical_y: i32,
    rows_above: i32,
    light_rows: Option<&[(LightRow, LightRow)]>,
    x: i32,
) -> Option<[u8; 3]> {
    let rows = light_rows?;
    let pair = rows.get(logical_y as usize)?;
    let mid_start = margin + i32::from(picture.middle_left);
    let mid_end = margin + i32::from(picture.middle_right) + 1;
    let use_side = !(x >= mid_start && x < mid_end);
    let light = if use_side { &pair.1 } else { &pair.0 };
    let line = logical_y - rows_above;
    let xc = x as f32 + 0.5 - margin as f32;
    if light_pixel_lit(light, xc, line) {
        let fixed = shape_value_on(picture, LINE_FIXED, line, use_side) as u16 & 0x7FFF;
        Some(expand_colour(fixed))
    } else {
        None
    }
}

fn light_sample_fixed15(
    picture: &Picture,
    margin: i32,
    logical_y: i32,
    rows_above: i32,
    light_rows: Option<&[(LightRow, LightRow)]>,
    x: i32,
) -> Option<u16> {
    let rows = light_rows?;
    let pair = rows.get(logical_y as usize)?;
    let mid_start = margin + i32::from(picture.middle_left);
    let mid_end = margin + i32::from(picture.middle_right) + 1;
    let use_side = !(x >= mid_start && x < mid_end);
    let light = if use_side { &pair.1 } else { &pair.0 };
    let line = logical_y - rows_above;
    let xc = x as f32 + 0.5 - margin as f32;
    if light_pixel_lit(light, xc, line) {
        Some(shape_value_on(picture, LINE_FIXED, line, use_side) as u16 & 0x7FFF)
    } else {
        None
    }
}

fn sample_ground_pixel_row(
    ctx: &RenderCtx<'_>,
    art: &GroundArt<'_>,
    ground: &Ground,
    row: &RowState,
    x: i32,
    logical_y: i32,
) -> Option<[u8; 3]> {
    let line = logical_y - ctx.rows_above;
    if line < i32::from(ground.first) || line >= i32::from(ground.end) || !ground.on {
        return None;
    }
    let upper = ctx.picture.ground_edge(line);
    let lower = ctx.picture.ground_edge(line + 1);
    let width = (SCREEN_WIDTH as i32 + 2 * ctx.margin) as f64;
    let left_col = -ctx.margin as f64;
    let right_col = (SCREEN_WIDTH as i32 + ctx.margin) as f64;
    let y_top = (line + ctx.rows_above) as f64;
    let (back_x, back_y) = if ground.outside == GROUND_REPEATS {
        let end = ctx.picture.ground_edge(i32::from(ground.end));
        (
            f64::from(art.width)
                * (f64::from(end.x) / f64::from(art.width.max(1))).floor(),
            f64::from(art.height)
                * (f64::from(end.y) / f64::from(art.height.max(1))).floor(),
        )
    } else {
        (0.0, 0.0)
    };
    let ul_u = f64::from(upper.x) + f64::from(upper.across_x) * left_col - back_x;
    let ul_v = f64::from(upper.y) + f64::from(upper.across_y) * left_col - back_y;
    let ur_u = f64::from(upper.x) + f64::from(upper.across_x) * right_col - back_x;
    let ur_v = f64::from(upper.y) + f64::from(upper.across_y) * right_col - back_y;
    let ll_u = f64::from(lower.x) + f64::from(lower.across_x) * left_col - back_x;
    let ll_v = f64::from(lower.y) + f64::from(lower.across_y) * left_col - back_y;
    let lr_u = f64::from(lower.x) + f64::from(lower.across_x) * right_col - back_x;
    let lr_v = f64::from(lower.y) + f64::from(lower.across_y) * right_col - back_y;
    let away = |edge: GroundEdge| -> f64 {
        let value = f64::from(edge.across_x).hypot(f64::from(edge.across_y));
        if value > 0.0 { value } else { 1.0 }
    };
    let w_upper = away(upper);
    let w_lower = away(lower);
    let uv_at = |px: f64, py: f64| -> Option<[f64; 2]> {
        let s = px / width;
        let t = py - y_top;
        if s + t <= 1.0 {
            let b0 = 1.0 - s - t;
            let b1 = s;
            let b2 = t;
            let inv = b0 / w_upper + b1 / w_upper + b2 / w_lower;
            if inv.abs() < 1e-30 {
                return None;
            }
            Some([
                (b0 * ul_u / w_upper + b1 * ur_u / w_upper + b2 * ll_u / w_lower) / inv,
                (b0 * ul_v / w_upper + b1 * ur_v / w_upper + b2 * ll_v / w_lower) / inv,
            ])
        } else {
            let b0 = 1.0 - t;
            let b1 = 1.0 - s;
            let b2 = s + t - 1.0;
            let inv = b0 / w_upper + b1 / w_lower + b2 / w_lower;
            if inv.abs() < 1e-30 {
                return None;
            }
            Some([
                (b0 * ur_u / w_upper + b1 * ll_u / w_lower + b2 * lr_u / w_lower) / inv,
                (b0 * ur_v / w_upper + b1 * ll_v / w_lower + b2 * lr_v / w_lower) / inv,
            ])
        }
    };
    let px = f64::from(x) + 0.5;
    let py = f64::from(logical_y) + 0.5;
    let uv = uv_at(px, py)?;
    let uv_right = uv_at(px + 1.0, py)?;
    let uv_down = uv_at(px, py + 1.0)?;
    let right = [uv_right[0] - uv[0], uv_right[1] - uv[1]];
    let down = [uv_down[0] - uv[0], uv_down[1] - uv[1]];
    let picture = ctx.picture;
    let table = &ctx.palette_rgb;
    shade_turned(uv, right, down, |px, py| {
        let entry = sample_ground_entry(art, ground.outside, px, py)?;
        Some(row.palette_rgb_fast(picture, table, x, usize::from(entry)))
    })
}

fn sample_figure_entry(figure: &PreparedFigure<'_>, px: i64, py: i64) -> Option<u8> {
    let width = i64::from(figure.wide) * 8;
    let height = i64::from(figure.high) * 8;
    if px < 0 || py < 0 || px >= width || py >= height {
        return None;
    }
    let tile_col = (px / 8) as u32;
    let tile_row = (py / 8) as u32;
    let tile_index =
        u32::from(figure.tile).wrapping_add(tile_row.wrapping_mul(SHEET_TILES as u32) + tile_col);
    if tile_index >= figure.tiles.count {
        return None;
    }
    let tile = figure.tiles.tiles.get(tile_index as usize)?;
    let dot = tile.dots[(py % 8) as usize][(px % 8) as usize];
    if dot == 0 {
        return None;
    }
    let entry = figure.first_colour.wrapping_add(dot);
    if entry == 0 { None } else { Some(entry) }
}

fn sample_figure_row(
    ctx: &RenderCtx<'_>,
    figure: &PreparedFigure<'_>,
    row: &RowState,
    x: i32,
    logical_y: i32,
) -> Option<[u8; 3]> {
    let px = f64::from(x) + 0.5;
    let py = f64::from(logical_y) + 0.5;
    let corners = figure.corners;
    let local_uv = |tri: [usize; 3], px: f64, py: f64, inside: bool| -> Option<[f64; 2]> {
        let p0 = corners[tri[0]];
        let p1 = corners[tri[1]];
        let p2 = corners[tri[2]];
        let x0 = f64::from(p0[0]);
        let y0 = f64::from(p0[1]);
        let x1 = f64::from(p1[0]);
        let y1 = f64::from(p1[1]);
        let x2 = f64::from(p2[0]);
        let y2 = f64::from(p2[1]);
        let den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2);
        if den.abs() < 1e-12 {
            return None;
        }
        let b0 = ((y1 - y2) * (px - x2) + (x2 - x1) * (py - y2)) / den;
        let b1 = ((y2 - y0) * (px - x2) + (x0 - x2) * (py - y2)) / den;
        let b2 = 1.0 - b0 - b1;
        if inside && (b0 < -1e-5 || b1 < -1e-5 || b2 < -1e-5) {
            return None;
        }
        let u_coords = [0.0, f64::from(figure.wide) * 8.0, 0.0, f64::from(figure.wide) * 8.0];
        let v_coords = [0.0, 0.0, f64::from(figure.high) * 8.0, f64::from(figure.high) * 8.0];
        let u = b0 * u_coords[tri[0]] + b1 * u_coords[tri[1]] + b2 * u_coords[tri[2]];
        let v = b0 * v_coords[tri[0]] + b1 * v_coords[tri[1]] + b2 * v_coords[tri[2]];
        Some([u, v])
    };
    let (tri, uv) = if let Some(uv) = local_uv([0, 1, 2], px, py, true) {
        ([0usize, 1, 2], uv)
    } else {
        let uv = local_uv([2, 1, 3], px, py, true)?;
        ([2usize, 1, 3], uv)
    };
    let uv_right = local_uv(tri, px + 1.0, py, false)?;
    let uv_down = local_uv(tri, px, py + 1.0, false)?;
    let right = [uv_right[0] - uv[0], uv_right[1] - uv[1]];
    let down = [uv_down[0] - uv[0], uv_down[1] - uv[1]];
    let picture = ctx.picture;
    let table = &ctx.palette_rgb;
    shade_turned(uv, right, down, |sx, sy| {
        let entry = sample_figure_entry(figure, sx, sy)?;
        Some(row.palette_rgb_fast(picture, table, x, usize::from(entry)))
    })
}

fn prepare_sprites<'r>(
    picture: &Picture,
    resources: &'r VideoResources,
    margin: i32,
    rows_above: i32,
) -> Vec<PreparedSprite<'r>> {
    let mut out = Vec::new();
    let Some(base_id) = picture.sprite_tiles else {
        return out;
    };
    let Some(base_tiles) = resources.tile_set(base_id) else {
        return out;
    };
    let mut push_sprite = |sprite: &Sprite| {
        let tiles = if sprite.set == 0 {
            Some(base_tiles)
        } else {
            let index = usize::from(sprite.set) - 1;
            picture
                .more_sprite_tiles
                .get(index)
                .copied()
                .flatten()
                .and_then(|id| resources.tile_set(id))
        };
        let Some(tiles) = tiles else {
            return;
        };
        let size = u32::from(if sprite.large {
            picture.sprite_large
        } else {
            picture.sprite_small
        }) / 8;
        let width_tiles = if sprite.wide != 0 {
            i32::from(sprite.wide)
        } else {
            size as i32
        };
        let height_tiles = if sprite.high != 0 {
            i32::from(sprite.high)
        } else {
            size as i32
        };
        if width_tiles <= 0 || height_tiles <= 0 {
            return;
        }
        let order = out.len();
        out.push(PreparedSprite {
            tiles,
            x: f64::from(sprite.x) + f64::from(margin) + f64::from(sprite.x_part) / 256.0,
            y: f64::from(sprite.y)
                + f64::from(rows_above)
                + f64::from(sprite.y_part) / 256.0,
            width_px: width_tiles * 8,
            height_px: height_tiles * 8,
            tile: sprite.tile,
            palette: sprite.palette,
            priority: sprite.priority,
            hflip: sprite.hflip,
            vflip: sprite.vflip,
            order,
        });
    };
    for sprite in &picture.sprites {
        if sprite.shown {
            push_sprite(sprite);
        }
    }
    if picture.wide {
        for sprite in &picture.side_sprites {
            push_sprite(sprite);
        }
    }
    out
}

fn make_opt_table(
    picture: &Picture,
    layer_index: usize,
    margin: i32,
    rows_above: i32,
) -> Option<Vec<Option<i32>>> {
    let layer = picture.layer.get(layer_index)?;
    if !layer.by_column || layer_index > LAYER_2 {
        return None;
    }
    let beside = margin / 8 + 2;
    let needed = SCREEN_WIDTH as i32 + 1 + 2 * beside;
    let mut width = 64i32;
    while width < needed {
        width = width.saturating_mul(2);
        if width <= 0 {
            return None;
        }
    }
    let mut table = vec![None; width as usize];
    let lowered_by = i32::from(picture.lowered_by);
    for column in -beside..SCREEN_WIDTH as i32 + beside {
        let own = (0..SCREEN_WIDTH as i32).contains(&column);
        if own || layer.side_scroll_y.is_some() {
            let scroll = if own {
                i32::from(layer.column_scroll_y[column as usize])
            } else if let Some(side_scroll_y) = &layer.side_scroll_y {
                i32::from(side_scroll_y.value(column))
            } else {
                0
            };
            let tile = (scroll - rows_above - lowered_by) & 0x3FF;
            let index = (column + 1).rem_euclid(width);
            if let Some(slot) = table.get_mut(index as usize) {
                *slot = Some(tile);
            }
        }
    }
    Some(table)
}

fn kept_between(value: i32, least: i32, most: i32) -> i32 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

/// Draw a picture into an RGBA8 logical-resolution framebuffer.
pub fn draw_picture(
    picture: &Picture,
    resources: &VideoResources,
    view: &View,
    framebuffer: &mut Framebuffer,
) {
    let margin = i32::from(view.margin).max(0);
    let margin_rows = i32::from(view.margin_rows).max(0);
    let width = (SCREEN_WIDTH as i32 + 2 * margin).max(1);
    let height = (SCREEN_LINES as i32 + 2 * margin_rows).max(1);
    let rows_above = picture.rows_above(view);
    let rows_below = picture.rows_below(view);
    framebuffer.width = width as u32;
    framebuffer.height = height as u32;
    let total = width as usize * height as usize * 4;
    if framebuffer.pixels.len() != total {
        framebuffer.pixels = vec![0; total];
    }
    for pixel in framebuffer.pixels.as_chunks_mut::<4>().0 {
        pixel[0] = 0;
        pixel[1] = 0;
        pixel[2] = 0;
        pixel[3] = 255;
    }

    let ground_sides = side_ground_at(picture);
    let layer2_height = picture.layer[LAYER_2]
        .map
        .and_then(|id| resources.tile_map(id))
        .map(|map| map.height);
    let mut shapes = compute_shapes(picture);
    let allow_light = !picture.off && !(shapes.black && shapes.black_shape.valid && !shapes.cut);
    let light_rows = if allow_light {
        build_light_rows(picture, rows_above, rows_below)
    } else {
        None
    };
    shapes.light = light_rows.is_some();

    let mut prepared_figures: Vec<PreparedFigure<'_>> = Vec::new();
    for figure in &picture.figures {
        if let Some(tiles_id) = figure.tiles
            && let Some(tiles) = resources.tile_set(tiles_id)
        {
            let mut corners = figure.corner;
            for corner in &mut corners {
                corner[0] += margin as f32;
                corner[1] += rows_above as f32;
            }
            prepared_figures.push(PreparedFigure {
                tiles,
                tile: figure.tile,
                wide: i32::from(figure.wide),
                high: i32::from(figure.high),
                first_colour: figure.first_colour,
                layer: usize::from(figure.layer),
                corners,
            });
        }
    }

    let ground_here_raw: [bool; 4] = std::array::from_fn(|layer: usize| {
        picture.ground.on && usize::from(picture.ground.layer) == layer
    });
    let turned_has: [bool; 4] = std::array::from_fn(|layer: usize| {
        ground_here_raw[layer]
            || picture
                .figures
                .iter()
                .any(|figure| usize::from(figure.layer) == layer)
    });
    let tiles_has: [bool; 4] = std::array::from_fn(|layer: usize| {
        picture.layer.get(layer).is_some_and(|layer| {
            layer.tiles.is_some() && layer.map.is_some()
        })
    });
    let mode7_branch: [bool; 4] = std::array::from_fn(|layer: usize| {
        picture.mode7.tiles.is_some()
            && (layer == LAYER_1
                || (layer == LAYER_2 && picture.mode7.two_priorities))
    });
    let branch: [bool; 4] = std::array::from_fn(|layer: usize| {
        turned_has[layer] || tiles_has[layer] || mode7_branch[layer]
    });

    let mut prepared_layers: [PreparedLayer<'_>; 4] = [
        PreparedLayer::None,
        PreparedLayer::None,
        PreparedLayer::None,
        PreparedLayer::None,
    ];
    for layer in 0..4 {
        if turned_has[layer] {
            let figures = prepared_figures
                .iter()
                .enumerate()
                .filter_map(|(index, figure)| (figure.layer == layer).then_some(index))
                .collect();
            prepared_layers[layer] = PreparedLayer::Turned {
                ground_here: ground_here_raw[layer],
                figures,
            };
        } else if let Some(source) = picture.layer.get(layer)
            && let (Some(tiles_id), Some(map_id)) = (source.tiles, source.map)
            && let (Some(tiles), Some(map)) = (
                resources.tile_set(tiles_id),
                resources.tile_map(map_id),
            )
        {
            prepared_layers[layer] = PreparedLayer::Tiles {
                tiles,
                map,
                first_tile: source.first_tile,
            };
        }
    }

    let mut init = Init::default();
    for layer in 0..4 {
        let present = branch[layer];
        init.branch_main[layer] = present;
        init.branch_sub[layer] = present;
        let mut main_initial = present && ((picture.main >> layer) & 1) != 0;
        let mut sub_initial = present && ((picture.sub >> layer) & 1) != 0;
        if shapes.light {
            if layer == LAYER_4 {
                main_initial = false;
                sub_initial = true;
            } else {
                sub_initial = false;
            }
        }
        init.main_layer_initial[layer] = main_initial;
        init.sub_layer_initial[layer] = sub_initial;
        init.mosaic_initial[layer] = if !turned_has[layer]
            && (tiles_has[layer] || mode7_branch[layer])
        {
            i32::from(picture.layer[layer].mosaic)
        } else {
            0
        };
    }
    for i in 0..5 {
        init.mask_main_initial[i] = if shapes.cut {
            0
        } else {
            i32::from((picture.window_main >> i) & 1)
        };
        init.mask_sub_initial[i] = if shapes.light {
            0
        } else {
            i32::from((picture.window_sub >> i) & 1)
        };
    }
    init.sprites_main_initial = i32::from((picture.main >> LAYER_SPRITES) & 1);
    init.sprites_sub_initial = if shapes.light {
        0
    } else {
        i32::from((picture.sub >> LAYER_SPRITES) & 1)
    };
    init.use_fixed_initial = if shapes.light {
        0
    } else {
        i32::from(!picture.math_with_sub)
    };
    init.fixed_initial = if shapes.light {
        0
    } else {
        i32::from(picture.fixed_colour)
    };
    init.clip_initial = if shapes.black && !shapes.cut {
        0
    } else {
        picture.math_black as i32
    };
    init.prevent_initial = if shapes.light
        || (shapes.black && !shapes.cut && picture.math_off == picture.math_black)
    {
        0
    } else {
        picture.math_off as i32
    };
    init.light_shape = shapes.light;
    init.cut = shapes.cut;

    let opt_tables = [
        make_opt_table(picture, LAYER_1, margin, rows_above),
        make_opt_table(picture, LAYER_2, margin, rows_above),
    ];
    let windows_active = picture.window.iter().any(|window| window.left <= window.right)
        || picture.window_use.iter().any(|&use_bits| use_bits != 0)
        || picture.window_main != 0
        || picture.window_sub != 0
        || picture.math_black != ColourRegion::Never
        || picture.math_off != ColourRegion::Never
        || any_lines(picture, LINE_WIN1_LEFT, 4)
        || any_lines(picture, LINE_WIN_USE, WINDOW_USE_COUNT as u32)
        || any_lines(picture, LINE_MASK_MAIN, 10);
    let palette_rgb = std::array::from_fn(|index| {
        expand_colour(picture.colours.get(index).copied().unwrap_or(0) & 0x7FFF)
    });
    let ctx = RenderCtx {
        picture,
        margin,
        rows_above,
        ground_sides,
        layer2_height,
        windows_active,
        init,
        shapes,
        opt_tables,
        palette_rgb,
    };

    let ground_art = if picture.ground.on {
        match (
            picture.ground.tiles.and_then(|id| resources.tile_set(id)),
            picture.ground.map.and_then(|id| resources.tile_map(id)),
        ) {
            (Some(tiles), Some(map)) => Some(GroundArt {
                tiles,
                map,
                width: i32::from(map.width) * 8,
                height: i32::from(map.height) * 8,
            }),
            _ => None,
        }
    } else {
        None
    };
    let mode7_art = match (
        picture.mode7.tiles.and_then(|id| resources.tile_set(id)),
        picture.mode7.map.and_then(|id| resources.tile_map(id)),
    ) {
        (Some(tiles), Some(map)) => {
            let whole_map = map.width > 128;
            let tiles_dim = i32::from(map.width.max(map.height));
            let mut side = 1024i32;
            while whole_map && side < 16384 && side / 8 < tiles_dim {
                side *= 2;
            }
            Some(Mode7Art {
                tiles,
                map,
                side,
                whole_map,
            })
        }
        _ => None,
    };

    let sprites = prepare_sprites(picture, resources, margin, rows_above);
    let mut row_sprites: Vec<Vec<usize>> = vec![Vec::new(); height as usize];
    for (index, sprite) in sprites.iter().enumerate() {
        let y0 = (sprite.y - 0.5).ceil() as i32;
        let y1 = (sprite.y + f64::from(sprite.height_px) - 0.5).ceil() as i32;
        for row in y0.max(0)..y1.min(height) {
            if let Some(list) = row_sprites.get_mut(row as usize) {
                list.push(index);
            }
        }
    }

    let mut row_states = Vec::with_capacity(height as usize);
    let mut last_outside = if picture.mode7.outside <= 2 {
        i32::from(picture.mode7.outside)
    } else {
        0
    };
    for y in 0..height {
        let line = y - rows_above;
        row_states.push(build_row(&ctx, line, &mut last_outside));
    }

    let wide_eff = picture.wide || ground_sides;
    let tall_eff = picture.tall || ground_sides;
    let margin_rows_raw = i32::from(view.margin_rows);
    let mut show_left = if wide_eff { 0 } else { margin };
    let mut show_right = SCREEN_WIDTH as i32 + if wide_eff { 2 * margin } else { margin };
    let mut show_top = if tall_eff { 0 } else { rows_above };
    let mut show_bottom = SCREEN_LINES as i32
        + if tall_eff {
            2 * margin_rows_raw
        } else {
            rows_above
        };
    if picture.cut_on {
        show_left = kept_between(margin + i32::from(picture.cut.left), show_left, show_right);
        show_right = kept_between(
            margin + i32::from(picture.cut.right) + 1,
            show_left,
            show_right,
        );
        show_top = kept_between(rows_above + i32::from(picture.cut.top), show_top, show_bottom);
        show_bottom = kept_between(
            rows_above + i32::from(picture.cut.foot) + 1,
            show_top,
            show_bottom,
        );
    }
    let render_left = show_left.clamp(0, width);
    let render_right = show_right.clamp(0, width);
    let render_top = show_top.clamp(0, height);
    let render_bottom = show_bottom.clamp(0, height);
    if render_left >= render_right || render_top >= render_bottom {
        return;
    }

    let render_row = |y: usize, out: &mut [u8]| {
        let Some(row) = row_states.get(y) else {
            return;
        };
        let line = y as i32 - rows_above;
        let black_edge = if ctx.shapes.black && ctx.shapes.black_shape.valid {
            let wr = picture.window_row(ctx.shapes.black_shape.window, line);
            Some((
                (wr.upper.left + wr.lower.left) * 0.5,
                (wr.upper.right + wr.lower.right) * 0.5,
            ))
        } else {
            None
        };
        let sprites_on_row: &[usize] = row_sprites.get(y).map_or(&[], Vec::as_slice);
        for x in render_left..render_right {
            if (row.eval(row.blank, x) as u8) != 0 {
                continue;
            }
            if let Some((left, right)) = black_edge {
                let xc = x as f32 + 0.5 - margin as f32;
                let inside = left < right && xc >= left && xc <= right;
                let shape = ctx.shapes.black_shape;
                let covered = if shape.outside { !inside } else { inside };
                if covered {
                    continue;
                }
            }
            let windows = if ctx.windows_active {
                WindowsAt::at(row, x)
            } else {
                WindowsAt::default()
            };
            let settings = math_settings_at(&ctx, row, x, &windows);
            let Some(main) = render_screen(
                &ctx,
                row,
                &prepared_layers,
                &prepared_figures,
                ground_art.as_ref(),
                mode7_art.as_ref(),
                &sprites,
                sprites_on_row,
                &windows,
                true,
                x,
                y as i32,
                light_rows.as_deref(),
            ) else {
                continue;
            };
            let need_sub = settings.maths_of && !settings.fixed_of && main.flag;
            let sub_colour = if need_sub {
                if ctx.shapes.light {
                    light_sample_fixed15(
                        picture,
                        margin,
                        y as i32,
                        rows_above,
                        light_rows.as_deref(),
                        x,
                    )
                    .map(expand_colour)
                } else {
                    render_screen(
                        &ctx,
                        row,
                        &prepared_layers,
                        &prepared_figures,
                        ground_art.as_ref(),
                        mode7_art.as_ref(),
                        &sprites,
                        sprites_on_row,
                        &windows,
                        false,
                        x,
                        y as i32,
                        light_rows.as_deref(),
                    )
                    .map(|candidate| candidate.rgb)
                }
            } else {
                None
            };
            let inside_colour = windows.inside_colour(x);
            let rgb = apply_colour_math(
                main.rgb,
                main.flag,
                sub_colour,
                &settings,
                inside_colour,
            );
            let index = x as usize * 4;
            if let Some(pixel) = out.get_mut(index..index + 4) {
                pixel[0] = rgb[0];
                pixel[1] = rgb[1];
                pixel[2] = rgb[2];
                pixel[3] = 255;
            }
        }
    };

    let row_bytes = width as usize * 4;
    let rows = (render_bottom - render_top) as usize;
    let byte_start = render_top as usize * row_bytes;
    let byte_end = render_bottom as usize * row_bytes;
    let Some(rows_slice) = framebuffer.pixels.get_mut(byte_start..byte_end) else {
        return;
    };
    let threads = if rows >= 8 {
        std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(rows)
            .min(8)
    } else {
        1
    };
    if threads <= 1 {
        for (index, out) in rows_slice.chunks_mut(row_bytes).enumerate() {
            render_row(render_top as usize + index, out);
        }
    } else {
        let chunk_rows = rows.div_ceil(threads);
        std::thread::scope(|scope| {
            for (chunk_index, chunk) in rows_slice.chunks_mut(chunk_rows * row_bytes).enumerate() {
                let base_y = render_top as usize + chunk_index * chunk_rows;
                let render_row_ref = &render_row;
                scope.spawn(move || {
                    for (row_index, out) in chunk.chunks_mut(row_bytes).enumerate() {
                        render_row_ref(base_y + row_index, out);
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::lines::{
        LINE_BLANK, LINE_MAIN, LINE_SCROLL_Y,
    };
    use crate::video::picture::{
        Cell, GroundEdge, Picture, Tile, TileMap, TileSet, VideoResources, WindowEdge, WindowRow,
        GROUND_ENDS, SHOW_1, SHOW_2,
    };
    use crate::video::view::View;

    fn view() -> View {
        View::default()
    }

    fn draw(picture: &Picture, resources: &VideoResources) -> Framebuffer {
        draw_view(picture, resources, &view())
    }

    fn draw_view(picture: &Picture, resources: &VideoResources, view: &View) -> Framebuffer {
        let mut framebuffer = Framebuffer::default();
        draw_picture(picture, resources, view, &mut framebuffer);
        framebuffer
    }

    fn pixel(fb: &Framebuffer, x: u32, y: u32) -> [u8; 4] {
        let index = (y as usize * fb.width as usize + x as usize) * 4;
        let slice = fb.pixels.get(index..index + 4).unwrap_or(&[0; 4]);
        [slice[0], slice[1], slice[2], slice[3]]
    }

    fn solid_tile(value: u8) -> Tile {
        Tile {
            dots: [[value; 8]; 8],
        }
    }

    fn pattern_tile() -> Tile {
        let mut tile = Tile::default();
        for (y, row) in tile.dots.iter_mut().enumerate() {
            for (x, dot) in row.iter_mut().enumerate() {
                *dot = (((y * 8 + x) % 4) + 1) as u8;
            }
        }
        tile
    }

    fn picture_on() -> Picture {
        let mut picture = Picture::new();
        picture.off = false;
        picture.brightness = 15;
        picture.mode = 1;
        picture.main = 0;
        picture.sub = 0;
        picture
    }

    fn add_full_layer(
        resources: &mut VideoResources,
        picture: &mut Picture,
        layer: usize,
        tile_value: u8,
        palette: u8,
    ) {
        let set = resources.add_tile_set(16, 2);
        resources.tiles_write(set, 0, &[Tile::default(), solid_tile(tile_value)]);
        let map = resources.add_tile_map(2, 2);
        for y in 0..2 {
            for x in 0..2 {
                resources.map_put(
                    map,
                    x,
                    y,
                    Cell {
                        tile: 1,
                        palette,
                        ..Cell::default()
                    },
                );
            }
        }
        picture.layer[layer].tiles = Some(set);
        picture.layer[layer].map = Some(map);
    }

    #[test]
    fn backdrop_brightness_and_palette() {
        let resources = VideoResources::new();
        let mut picture = picture_on();
        picture.colours[0] = 0x7FFF;
        let fb = draw(&picture, &resources);
        assert_eq!((fb.width, fb.height), (256, 224));
        assert_eq!(pixel(&fb, 0, 0), [255, 255, 255, 255]);

        picture.brightness = 8;
        let fb = draw(&picture, &resources);
        // 15-bit 31 (248) dimmed by 8: ((31*8+7)*4370)>>16 = 17, then 17<<3=136, 136+4=140.
        assert_eq!(pixel(&fb, 0, 0), [140, 140, 140, 255]);

        picture.brightness = 0;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [0, 0, 0, 255]);

        picture.brightness = 15;
        picture.colours[0] = 0x001F; // red 31
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [255, 0, 0, 255]);

        picture.colours[0] = 0x03E0; // green 31
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [0, 255, 0, 255]);

        picture.colours[0] = 0x7C00; // blue 31
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [0, 0, 255, 255]);
    }

    #[test]
    fn tile_layer_scroll_and_flip() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 2);
        resources.tiles_write(set, 0, &[Tile::default(), pattern_tile()]);
        let map = resources.add_tile_map(2, 2);
        for y in 0..2 {
            for x in 0..2 {
                resources.map_put(
                    map,
                    x,
                    y,
                    Cell {
                        tile: 1,
                        palette: 0,
                        ..Cell::default()
                    },
                );
            }
        }
        let mut picture = picture_on();
        picture.main = SHOW_1;
        picture.layer[0].tiles = Some(set);
        picture.layer[0].map = Some(map);
        picture.layer[0].scroll_x = 3;
        picture.layer[0].scroll_y = 2;
        picture.colours[1] = 0x001F;
        picture.colours[2] = 0x03E0;
        picture.colours[3] = 0x7C00;
        picture.colours[4] = 0x7FFF;
        let colours = [
            [0u8, 0, 0],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 255, 255],
        ];
        let fb = draw(&picture, &resources);
        for (sx, sy) in [(0, 0), (5, 7), (13, 2), (42, 100)] {
            let layer_x: i32 = sx + 3;
            let layer_y: i32 = sy + 1 + 2;
            let dot = ((layer_y.rem_euclid(8) * 8 + layer_x.rem_euclid(8)) % 4 + 1) as usize;
            let rgb = colours[dot];
            assert_eq!(
                pixel(&fb, sx as u32, sy as u32),
                [rgb[0], rgb[1], rgb[2], 255],
                "pixel {sx},{sy} dot {dot}"
            );
        }

        // Flip a cell horizontally and vertically.
        let mut flipped = picture;
        flipped.layer[0].scroll_x = 0;
        flipped.layer[0].scroll_y = 0;
        let mut resources2 = resources;
        let map2 = resources2.add_tile_map(1, 1);
        resources2.map_put(
            map2,
            0,
            0,
            Cell {
                tile: 1,
                palette: 0,
                priority: 0,
                hflip: 1,
                vflip: 1,
            },
        );
        flipped.layer[0].map = Some(map2);
        let fb = draw(&flipped, &resources2);
        let expected = pattern_tile().dots[6][7]; // screen (0,0) -> flipped texel (7,6)
        let rgb = colours[expected as usize];
        assert_eq!(pixel(&fb, 0, 0), [rgb[0], rgb[1], rgb[2], 255]);
    }

    #[test]
    fn tile_priority_and_sprites_palette() {
        let mut resources = VideoResources::new();
        let mut picture = picture_on();
        picture.colours[0] = 0;
        add_full_layer(&mut resources, &mut picture, 0, 1, 0);
        picture.colours[1] = 0x001F; // tile red
        let sprite_set = resources.add_tile_set(16, 2);
        resources.tiles_write(sprite_set, 0, &[solid_tile(1), solid_tile(2)]);
        picture.sprite_tiles = Some(sprite_set);
        picture.main = SHOW_1 | SHOW_SPRITES;
        picture.colours[129] = 0x03E0; // sprite palette 0 colour 1 green
        picture.colours[130] = 0x7C00;
        picture.colours[131] = 0x7FFF;
        picture.more_colours[1] = 0x7C00; // palette 8 colour 1 blue
        let sprite = Sprite {
            x: 10,
            y: 10,
            tile: 0,
            palette: 0,
            priority: 2,
            shown: true,
            ..Sprite::default()
        };
        picture.sprites[0] = sprite;
        // Mode 1 BG1 priority 0 has z 6; sprite priority 2 has z 7, so it is in front.
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 10, 10), [0, 255, 0, 255]);
        assert_eq!(pixel(&fb, 5, 5), [255, 0, 0, 255]);

        // Priority 0 sprite (z 2) is behind BG1 (z 6).
        picture.sprites[0].priority = 0;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 10, 10), [255, 0, 0, 255]);

        // Priority 3 (z 10) is in front; palette 8 reads more_colours.
        picture.sprites[0].priority = 3;
        picture.sprites[0].palette = 8;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 10, 10), [0, 0, 255, 255]);

        // Sprite off shows the tile layer.
        picture.sprites[0].shown = false;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 10, 10), [255, 0, 0, 255]);
    }

    #[test]
    fn per_line_scroll_and_main_changes() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(4, 2);
        let tile = solid_tile(1);
        resources.tiles_write(set, 0, &[Tile::default(), tile]);
        let map = resources.add_tile_map(1, 1);
        resources.map_put(
            map,
            0,
            0,
            Cell {
                tile: 1,
                ..Cell::default()
            },
        );
        let mut picture = picture_on();
        picture.main = SHOW_1;
        picture.colours[0] = 0;
        picture.colours[1] = 0x001F; // tile red
        picture.layer[0].tiles = Some(set);
        picture.layer[0].map = Some(map);
        for line in 0..SCREEN_LINES as i32 {
            picture.lines(LINE_SCROLL_Y).set(line, 0);
        }
        picture.lines(LINE_SCROLL_Y).set(2, 1);
        // Change the palette entry by line: line 3 is green instead of red.
        // The layer's scroll tables are read-only from the renderer.
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 0, 2), [255, 0, 0, 255]);

        // Main bit off on lines 1..3: backdrop shows there.
        for line in 0..SCREEN_LINES as i32 {
            picture.lines(LINE_MAIN).set(line, 1);
        }
        picture.lines(LINE_MAIN).set(1, 0);
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 0, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 0, 2), [255, 0, 0, 255]);

        // Line palette entry: change colour 1 on line 3 to green.
        for line in 0..SCREEN_LINES as i32 {
            picture.lines(LINE_PALETTE + 1).set(line, 0x001F);
        }
        picture.lines(LINE_PALETTE + 1).set(3, 0x03E0);
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 3), [0, 255, 0, 255]);
        assert_eq!(pixel(&fb, 0, 4), [255, 0, 0, 255]);
    }

    #[test]
    fn turned_shade_blends_coverage_and_area_samples() {
        let uv = [1.0, 1.0];
        let right = [0.25, 0.0];
        let down = [0.0, 0.25];
        let blended = shade_turned(uv, right, down, |x, y| match (x, y) {
            (0, 0) => Some([200, 0, 0]),
            (1, 0) => Some([0, 200, 0]),
            (0, 1) => Some([0, 0, 200]),
            (1, 1) => Some([200, 200, 200]),
            _ => None,
        });
        assert_eq!(blended, Some([100, 100, 100]));
        let filtered = shade_turned([0.5, 0.5], [2.0, 0.0], [0.0, 2.0], |x, y| {
            if (x + y) % 2 == 0 { Some([255, 0, 0]) } else { None }
        });
        assert_eq!(filtered, Some([255, 0, 0]));
        assert_eq!(
            shade_turned([0.5, 0.5], [1.0, 0.0], [0.0, 1.0], |_, _| None),
            None
        );
    }

    #[test]
    fn picture_shapes_identify_cut_and_sloped_light_windows() {
        let mut picture = picture_on();
        picture.main = 1;
        picture.window_main = 1;
        picture.window_use[0] = 1;
        picture.colours[0] = 0;
        picture.window_edges(0);
        let shapes = compute_shapes(&picture);
        assert!(shapes.black);
        assert!(shapes.cut);
        assert_eq!(shapes.black_shape.window, 0);
        assert!(!shapes.black_shape.outside);

        let light = LightRow {
            lit: Lit::Inside,
            use_bits: 5,
            window: [
                WindowRow {
                    upper: WindowEdge { left: 1.0, right: 8.0 },
                    lower: WindowEdge { left: 3.0, right: 6.0 },
                },
                WindowRow {
                    upper: WindowEdge { left: 10.0, right: 20.0 },
                    lower: WindowEdge { left: 10.0, right: 20.0 },
                },
            ],
            fine: true,
        };
        // At the logical row centre the sloped window edge is its upper/lower
        // average: x=3 lies inside [2,7] and inside [10,20], so XNOR is true.
        assert!(light_pixel_lit(&light, 3.0, 0));
        assert!(!light_pixel_lit(&light, 8.0, 0));
    }

    #[test]
    fn windows_mask_layers() {
        let mut resources = VideoResources::new();
        let mut picture = picture_on();
        picture.colours[0] = 0x7C00; // backdrop blue
        add_full_layer(&mut resources, &mut picture, 0, 1, 0);
        picture.colours[1] = 0x001F; // layer red
        picture.main = SHOW_1;
        picture.window[0] = crate::video::picture::Window { left: 4, right: 7 };
        picture.window_use[0] = 1; // WIN1
        picture.window_main = SHOW_1;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 3, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 5, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb, 8, 10), [255, 0, 0, 255]);

        // Inverted window hides outside.
        picture.window_use[0] = 1 | 2;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 3, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb, 5, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 8, 10), [0, 0, 255, 255]);
    }

    #[test]
    fn colour_math_add_subtract_and_half_with_fixed() {
        let resources = VideoResources::new();
        let mut picture = picture_on();
        picture.main = 0;
        picture.main = 0;
        picture.colours[0] = 0x0004; // red 5-bit 4
        picture.fixed_colour = 0x0002; // red 5-bit 2
        picture.math_layers = SHOW_BACKDROP;
        picture.math_with_sub = false; // use fixed colour
        let fb = draw(&picture, &resources);
        // z=32, y=16 => 48, r=48+1=49
        assert_eq!(pixel(&fb, 0, 0), [49, 0, 0, 255]);

        picture.math_subtract = true;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [16, 0, 0, 255]);

        picture.math_subtract = false;
        picture.math_half = true;
        let fb = draw(&picture, &resources);
        // 48 halved in 5-bit steps -> 24
        assert_eq!(pixel(&fb, 0, 0), [24, 0, 0, 255]);

        // Half with another layer (with_sub) uses its colour.
        let mut resources2 = VideoResources::new();
        let mut picture2 = picture_on();
        picture2.colours[0] = 0x0004;
        picture2.main = SHOW_2;
        picture2.sub = SHOW_2;
        picture2.math_layers = SHOW_2;
        picture2.math_with_sub = true;
        picture2.math_half = true;
        let set = resources2.add_tile_set(16, 2);
        resources2.tiles_write(set, 0, &[solid_tile(1), solid_tile(1)]);
        let map = resources2.add_tile_map(1, 1);
        resources2.map_put(
            map,
            0,
            0,
            Cell {
                tile: 1,
                palette: 0,
                ..Cell::default()
            },
        );
        picture2.layer[1].tiles = Some(set);
        picture2.layer[1].map = Some(map);
        picture2.colours[1] = 0x0200; // green 5-bit 16
        // main layer z=128, sub same -> 256, half in whole 5-bit steps -> 128, r=132
        let fb = draw(&picture2, &resources2);
        assert_eq!(pixel(&fb, 0, 0), [0, 132, 0, 255]);
    }

    #[test]
    fn mode7_affine_projection() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(256, 5);
        resources.tiles_write(
            set,
            0,
            &[
                Tile::default(),
                solid_tile(1),
                solid_tile(2),
                solid_tile(3),
                solid_tile(4),
            ],
        );
        let map = resources.add_tile_map(2, 2);
        for y in 0..2 {
            for x in 0..2 {
                resources.map_put(
                    map,
                    x,
                    y,
                    Cell {
                        tile: (1 + y * 2 + x) as u16,
                        ..Cell::default()
                    },
                );
            }
        }
        let mut picture = picture_on();
        picture.mode = 7;
        picture.main = SHOW_1;
        picture.colours[0] = 0;
        picture.colours[1] = 0x001F; // red
        picture.colours[2] = 0x03E0; // green
        picture.colours[3] = 0x7C00; // blue
        picture.colours[4] = 0x7FFF; // white
        picture.mode7.tiles = Some(set);
        picture.mode7.map = Some(map);
        picture.mode7.a = 256;
        picture.mode7.d = 256;
        let fb = draw(&picture, &resources);
        // Row 0 of the screen shows plane row 1; plane x = screen x.
        assert_eq!(pixel(&fb, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 8, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&fb, 0, 8), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb, 8, 8), [255, 255, 255, 255]);
        // Beyond the 2 x 2 map, tile 0 is blank -> backdrop black.
        assert_eq!(pixel(&fb, 0, 16), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 16, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn ground_interpolation_and_figure_quad() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(256, 5);
        resources.tiles_write(
            set,
            0,
            &[
                Tile::default(),
                solid_tile(1),
                solid_tile(2),
                solid_tile(3),
                solid_tile(4),
            ],
        );
        let ground_map = resources.add_tile_map(2, 2);
        for y in 0..2 {
            for x in 0..2 {
                resources.map_put(
                    ground_map,
                    x,
                    y,
                    Cell {
                        tile: (1 + y * 2 + x) as u16,
                        ..Cell::default()
                    },
                );
            }
        }
        let mut picture = picture_on();
        picture.main = SHOW_1;
        picture.colours[0] = 0;
        picture.colours[1] = 0x001F;
        picture.colours[2] = 0x03E0;
        picture.colours[3] = 0x7C00;
        picture.colours[4] = 0x7FFF;
        picture.ground.layer = LAYER_1 as u8;
        picture.ground.outside = GROUND_ENDS;
        let edges = picture.ground(set, ground_map, 0, 224);
        for row in 0..=224 {
            edges[(row - LINES_FIRST) as usize] = GroundEdge {
                x: 0.0,
                y: row as f32,
                across_x: 1.0,
                across_y: 0.0,
            };
        }
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 8, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&fb, 0, 8), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb, 8, 8), [255, 255, 255, 255]);
        // Outside the plane is transparent.
        assert_eq!(pixel(&fb, 0, 40), [0, 0, 0, 255]);

        // Figures: a 1x1 block of tile 1 centred at (10, 10) covers logical 6..14.
        let mut picture2 = picture_on();
        picture2.main = SHOW_1;
        picture2.colours[0] = 0;
        picture2.colours[128] = 0;
        picture2.colours[129] = 0x7C00; // first_colour 128 + dot 1 = blue
        let mut figure = Picture::figure(set, 1, 1, 1, 0, 10.0, 10.0, 1.0, 0.0);
        figure.layer = LAYER_1 as u8;
        picture2.figures = vec![figure];
        let fb2 = draw(&picture2, &resources);
        assert_eq!(pixel(&fb2, 10, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb2, 4, 4), [0, 0, 0, 255]);
    }

    #[test]
    fn side_ground_and_side_picture() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 4);
        resources.tiles_write(
            set,
            0,
            &[
                Tile::default(),
                solid_tile(1),
                solid_tile(2),
                solid_tile(3),
            ],
        );
        let map = resources.add_tile_map(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                resources.map_put(
                    map,
                    x,
                    y,
                    Cell {
                        tile: 1,
                        ..Cell::default()
                    },
                );
            }
        }
        let mut picture = picture_on();
        picture.main = SHOW_2;
        picture.sub = 0;
        picture.colours[0] = 0;
        picture.colours[1] = 0x001F; // layer 2 map red
        picture.colours[2] = 0x03E0; // side pattern green
        picture.colours[3] = 0x7C00; // side picture blue
        picture.layer[1].tiles = Some(set);
        picture.layer[1].map = Some(map);
        picture.side_ground_on = true;
        picture.side_ground_line = 0;
        let pattern_cell = Cell {
            tile: 2,
            ..Cell::default()
        };
        picture.side_ground = [[pattern_cell; 4]; 4];
        let v = View {
            margin: 8,
            margin_rows: 0,
            shape: 0.0,
            top: 0,
            high: 0,
        };
        let fb = draw_view(&picture, &resources, &v);
        assert_eq!((fb.width, fb.height), (272, 224));
        // Middle screen column 8 at line 10 shows the map; the side shows the pattern.
        assert_eq!(pixel(&fb, 16, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(&fb, 0, 10), [0, 255, 0, 255]);

        picture.side_picture = Some(vec![
            Cell {
                tile: 3,
                ..Cell::default()
            };
            SIDE_PICTURE_COLUMNS * SIDE_PICTURE_ROWS
        ]);
        let fb = draw_view(&picture, &resources, &v);
        assert_eq!(pixel(&fb, 0, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&fb, 16, 10), [255, 0, 0, 255]);
    }

    #[test]
    fn shifted_lines_override_scroll_in_range() {
        let mut resources = VideoResources::new();
        let set = resources.add_tile_set(16, 2);
        resources.tiles_write(set, 0, &[Tile::default(), pattern_tile()]);
        let map = resources.add_tile_map(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                resources.map_put(
                    map,
                    x,
                    y,
                    Cell {
                        tile: 1,
                        ..Cell::default()
                    },
                );
            }
        }
        let mut picture = picture_on();
        picture.main = SHOW_1;
        picture.colours[1] = 0x001F;
        picture.colours[2] = 0x03E0;
        picture.colours[3] = 0x7C00;
        picture.colours[4] = 0x7FFF;
        picture.layer[0].tiles = Some(set);
        picture.layer[0].map = Some(map);
        picture.shift_lines(0, 1, SHOW_1, 10, 20, true, 4);
        let fb = draw(&picture, &resources);
        let unshifted = pattern_tile().dots[1][1];
        let shifted = pattern_tile().dots[1][(10 + 4) % 8];
        let colour = |dot: u8| -> [u8; 4] {
            match dot {
                1 => [255, 0, 0, 255],
                2 => [0, 255, 0, 255],
                3 => [0, 0, 255, 255],
                _ => [255, 255, 255, 255],
            }
        };
        assert_eq!(pixel(&fb, 9, 0), colour(unshifted));
        assert_eq!(pixel(&fb, 10, 0), colour(shifted));
        // Row 1 is not in the shift's line range.
        assert_eq!(pixel(&fb, 10, 1), colour(pattern_tile().dots[2][10 % 8]));
    }

    #[test]
    fn cut_blank_and_off() {
        let resources = VideoResources::new();
        let mut picture = picture_on();
        picture.colours[0] = 0x7FFF;
        picture.cut_on = true;
        picture.cut = crate::video::picture::PictureCut {
            left: 10,
            right: 20,
            top: 5,
            foot: 7,
        };
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 10, 5), [255, 255, 255, 255]);
        assert_eq!(pixel(&fb, 20, 7), [255, 255, 255, 255]);
        assert_eq!(pixel(&fb, 9, 5), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 21, 5), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 10, 4), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 10, 8), [0, 0, 0, 255]);

        picture.cut_on = false;
        picture.lines(LINE_BLANK).set(3, 1);
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 2), [255, 255, 255, 255]);
        assert_eq!(pixel(&fb, 0, 3), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb, 0, 4), [255, 255, 255, 255]);

        picture.lines_off(LINE_BLANK);
        picture.off = true;
        let fb = draw(&picture, &resources);
        assert_eq!(pixel(&fb, 0, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn shape_light_and_cut() {
        let resources = VideoResources::new();
        let mut picture = picture_on();
        picture.main = 0;
        picture.colours[0] = 0x0004; // backdrop red 4
        picture.fixed_colour = 0x0002; // fixed red 2
        picture.math_layers = SHOW_BACKDROP;
        picture.math_with_sub = false;
        picture.math_off = ColourRegion::Inside;
        picture.window_use[LAYER_BACKDROP] = 1;
        let edges = picture.window_edges(0);
        for edge in edges.iter_mut() {
            *edge = WindowEdge {
                left: 10.0,
                right: 20.0,
            };
        }
        let fb = draw(&picture, &resources);
        // Outside the window the fixed colour is added to the backdrop.
        assert_eq!(pixel(&fb, 25, 10), [49, 0, 0, 255]);
        // Inside the window math is prevented.
        assert_eq!(pixel(&fb, 15, 10), [33, 0, 0, 255]);

        // all_is_cut: all main layers are cut by one window, backdrop black.
        let mut resources2 = VideoResources::new();
        let mut picture2 = picture_on();
        picture2.main = SHOW_1;
        picture2.window[0] = crate::video::picture::Window { left: 10, right: 20 };
        picture2.window_use[0] = 1;
        picture2.window_main = SHOW_1;
        let set = resources2.add_tile_set(16, 2);
        resources2.tiles_write(set, 0, &[Tile::default(), solid_tile(1)]);
        let map = resources2.add_tile_map(1, 1);
        resources2.map_put(
            map,
            0,
            0,
            Cell {
                tile: 1,
                ..Cell::default()
            },
        );
        picture2.layer[0].tiles = Some(set);
        picture2.layer[0].map = Some(map);
        picture2.colours[1] = 0x001F;
        let fb2 = draw(&picture2, &resources2);
        assert_eq!(pixel(&fb2, 15, 10), [0, 0, 0, 255]);
        assert_eq!(pixel(&fb2, 25, 10), [255, 0, 0, 255]);
    }

    #[test]
    fn window_row_shape_helper_types() {
        let _ = WindowRow::default();
        let _ = TileMap::new(1, 1);
        let _ = TileSet::new(4, 1);
    }
}
