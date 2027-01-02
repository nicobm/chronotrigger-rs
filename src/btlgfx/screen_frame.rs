//! `screen_frame.c`: a frame of a battle's screen: what is moved on, and how
//! all of it lies over the field's picture.

use std::ops::{Deref, DerefMut};

use crate::btlgfx::art::{BattleArt, EFFECT_WINDOW_ROWS};
use crate::btlgfx::battle_palettes::{
    MovingColours, BATTLE_MOVES, MOVING_COLOURS, SPRITE_COLOURS,
};
use crate::btlgfx::battle_screen_end::battle_gfx_move_windows;
use crate::btlgfx::battle_state::{
    LAYOUT_BAND, LAYOUT_CLOSING, LAYOUT_LEAVING, LAYOUT_NO_WINDOWS, LAYOUT_OPENING,
    STAGE_LEAVING, STAGE_SETTING_UP, STAGE_WHOLE, WINDOWS_STAND,
};
use crate::btlgfx::figures::SpecialEnemy;
use crate::btlgfx::menus::{
    BattleButtons, FIELD_BATTLE_ROWS, MAP_ROW_FRAME, MAP_ROW_MESSAGE,
    MAP_ROW_MESSAGE_FRAME, MAP_ROW_TEXT,
};
use crate::btlgfx::screen::{
    battle_window_places, edge_nothing, BattleBounds,
    BattleScreen, LivingScene,
};
use crate::input::pads::PadButtons;
use crate::input::{BUTTON_A, BUTTON_Y};
use crate::video::lines::{
    ColourRegion, LINE_BG3_PRIORITY, LINE_BLEND_LAYERS, LINE_CLIP,
    LINE_FIXED, LINE_HALF, LINE_MAIN, LINE_MASK_MAIN, LINE_MASK_SUB, LINE_MOSAIC,
    LINE_PREVENT, LINE_SCROLL_X, LINE_SCROLL_Y, LINE_SPRITES_MAIN, LINE_SPRITES_SUB,
    LINE_SUB, LINE_SUBTRACT, LINE_USE_FIXED, LINES_FIRST, LINES_LAST,
};
use crate::video::picture::{
    Picture, WindowEdge, WindowRow, PICTURE_LEFT, PICTURE_RIGHT,
    SCREEN_LINES, SCREEN_WIDTH, SHOW_1,
};
use crate::btlgfx::scroll_tables::FieldScroll;
use crate::runtime::battle::BattleGfxState;

const FIRST_PAUSE: u8 = 15;
const NEXT_PAUSE: u8 = 1;
const LONG_PAUSE: u8 = 24;
const BAND_THIRD: usize = 32;
const BAND_LINES: usize = 3 * BAND_THIRD;
const BAND_WINDOW_LINES: i32 = 24;
const WINDOW_LINES_I: i32 = 48;
const ROWS: i32 = FIELD_BATTLE_ROWS as i32 * 8;
const EFFECT_ROWS: i32 = EFFECT_WINDOW_ROWS as i32 * 8;
const WINDOW_FIELDS: [u32; 26] = [
    LINE_SCROLL_X,
    LINE_SCROLL_X + 2,
    LINE_SCROLL_Y,
    LINE_SCROLL_Y + 2,
    LINE_MAIN,
    LINE_MAIN + 1,
    LINE_MAIN + 2,
    LINE_SPRITES_MAIN,
    LINE_SUB,
    LINE_SUB + 1,
    LINE_SUB + 2,
    LINE_SPRITES_SUB,
    LINE_MASK_MAIN,
    LINE_MASK_MAIN + 2,
    LINE_MASK_SUB,
    LINE_MASK_SUB + 2,
    LINE_MOSAIC,
    LINE_MOSAIC + 2,
    LINE_FIXED,
    LINE_SUBTRACT,
    LINE_HALF,
    LINE_USE_FIXED,
    LINE_BLEND_LAYERS,
    LINE_CLIP,
    LINE_PREVENT,
    LINE_BG3_PRIORITY,
];

/// What laying out a battle screen and moving its frame asks of other
/// modules.
pub trait ScreenFrameHost {
    fn field_battle_picture(&mut self, picture: &mut Picture);
    fn field_battle_lines(&mut self, picture: &mut Picture);
    fn field_cut_show(&mut self, picture: &mut Picture);
    fn build_scroll_tables(&mut self, gfx: &mut BattleGfxState, field: &FieldScroll);
    fn shake_screen(&mut self, gfx: &mut BattleGfxState, field: &FieldScroll);
    fn hold_palette_animations(&mut self, gfx: &mut BattleGfxState);
    fn field_move_colours(&mut self, gfx: &mut BattleGfxState);
    fn frame_sprites(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        request: &crate::system::game::BattleRequest,
        picture: &mut Picture,
        buttons: &PadButtons,
    );
    fn window_rows_note(&mut self, gfx: &mut BattleGfxState, bounds: BattleBounds);
    fn run_screen_scripts(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        field: &FieldScroll,
        picture: &mut Picture,
    );
    fn scene_waves(&mut self, gfx: &mut BattleGfxState);
    fn run_scene_colours(
        &mut self,
        gfx: &mut BattleGfxState,
        fighters: &crate::btlgfx::battle_state::FightersState,
    );
    fn touch_step(&mut self);
}

/// The state and tables that laying out a battle frame needs.
pub struct ScreenFrameContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub picture: &'a mut Picture,
    pub art: BattleArt,
    pub field_over_tiles: crate::video::picture::TileSetId,
    pub field_layer3_map: crate::video::picture::TileMapId,
    pub buttons: &'a PadButtons,
    pub field: &'a FieldScroll,
    pub bounds: BattleBounds,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub request: &'a crate::system::game::BattleRequest,
    pub host: &'a mut dyn ScreenFrameHost,
}

impl Deref for ScreenFrameContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for ScreenFrameContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleGfxRepeatButtons`: makes held buttons repeat, and collects the
/// presses for the battle menu.
pub fn battle_gfx_repeat_buttons(buttons: &PadButtons, battle_buttons: &mut BattleButtons) {
    let before = battle_buttons.held;
    let held = buttons.held;
    let mut count = held & !before;
    battle_buttons.held = held;
    if held | before == 0 {
        battle_buttons.repeat = FIRST_PAUSE;
        return;
    }
    if held & before != 0 {
        battle_buttons.repeat = battle_buttons.repeat.wrapping_sub(1);
        if battle_buttons.repeat == 0 {
            battle_buttons.repeat = NEXT_PAUSE;
            count = held;
        }
    }
    battle_buttons.presses |= count;
    if count & BUTTON_A != 0 {
        battle_buttons.repeat = LONG_PAUSE;
    }
}

fn other_layout(screen: &mut BattleScreen) {
    screen.windows_low = !screen.windows_low;
    screen.windows_low_wanted = screen.windows_low;
}

/// The player can put the windows at the other edge with a button.
pub fn battle_gfx_choose_layout(screen: &mut BattleScreen, battle_buttons: &BattleButtons) {
    if screen.frames & 1 != 0 || screen.windows_move != WINDOWS_STAND {
        return;
    }
    if screen.windows_low_wanted != screen.windows_low {
        other_layout(screen);
    }
    if screen.demo || battle_buttons.held & BUTTON_Y == 0 {
        screen.window_button_held = false;
        return;
    }
    if !screen.window_button_held {
        other_layout(screen);
        screen.window_button_held = true;
    }
}

/// `BattleGfxStepSceneCount`: counts from 13 down to 0 and round again, a
/// step whenever the first moving colour takes one.
pub fn battle_gfx_step_scene_count(
    living_scene: &mut LivingScene,
    moving_colours: &[MovingColours; MOVING_COLOURS],
) {
    if moving_colours.first().map_or(0, |move_| move_.clock) != 0 {
        return;
    }
    living_scene.count = if living_scene.count == 0 {
        13
    } else {
        living_scene.count - 1
    };
}

/// `BattleGfxLimitColourChanges`: keeps colour changes below a special enemy's
/// own colours.
pub fn battle_gfx_limit_colour_changes(
    special_enemy: &SpecialEnemy,
    moving_colours: &mut [MovingColours; MOVING_COLOURS],
) {
    if special_enemy.kind == 0 || special_enemy.ends {
        return;
    }
    for move_ in moving_colours.iter_mut().skip(BATTLE_MOVES) {
        // The original compared the plain 8-bit end of a move with the
        // enemy's first colour; it did not allow for a turn having one more
        // colour than its count says, so a turn ending right before the
        // enemy's colours still drew the enemy's first one in.
        let limit = i32::from(special_enemy.first_colour);
        let first = i32::from(move_.first);
        let end = i32::from(move_.first.wrapping_add(move_.count));
        if move_.kind == 0 || first >= SPRITE_COLOURS as i32 || end <= limit {
            continue;
        }
        move_.count = special_enemy.first_colour.wrapping_sub(move_.first);
    }
}

fn move_colours(context: &mut ScreenFrameContext<'_>) {
    battle_gfx_limit_colour_changes(
        &context.gfx.figures.special_enemy,
        &mut context.gfx.moving_colours,
    );
    let ScreenFrameContext { gfx, host, .. } = context;
    host.hold_palette_animations(gfx);
    host.field_move_colours(gfx);
    battle_gfx_step_scene_count(&mut gfx.living_scene, &gfx.moving_colours);
}

/// The fixed colour's three parts alike.
#[must_use]
pub fn screen_frame_white(level: u8) -> u16 {
    let strength = u16::from(level & 31);
    strength | (strength << 5) | (strength << 10)
}

/// What the battle has made of the place, the same on all lines.
fn show_look(context: &mut ScreenFrameContext<'_>) {
    let ScreenFrameContext {
        gfx,
        picture,
        art,
        field_over_tiles,
        field_layer3_map,
        ..
    } = context;
    let look = gfx.look.battle_look;
    picture.brightness = look.brightness;
    picture.off = look.brightness == 0;
    picture.main = look.main;
    picture.sub = look.sub;
    picture.layer_3_front = look.layer_3_front;
    picture.math_with_sub = look.with_sub;
    picture.math_layers = look.math_layers;
    picture.math_subtract = look.subtract;
    picture.math_half = look.half;
    picture.math_black = look.black;
    picture.math_off = look.unmixed;
    picture.fixed_colour = look.tint.parts as u16 & 7;
    picture.fixed_colour = screen_tint_colour(look.tint);
    picture.window_main = look.window_main;
    picture.window_sub = look.window_sub;
    for use_index in 0..6 {
        picture.window_use[use_index] =
            look.window_use[use_index] | look.window_join[use_index];
    }
    for (layer, slot) in picture.layer.iter_mut().enumerate().take(3) {
        slot.mosaic = if look.mosaic_layers >> layer & 1 != 0 {
            look.mosaic + 1
        } else {
            0
        };
    }
    if gfx.effect.layers_taken {
        picture.layer[2].tiles = Some(art.effect_layer_tiles);
        picture.layer[2].map = Some(art.effect_layer_map);
    } else {
        picture.layer[2].tiles = Some(*field_over_tiles);
        picture.layer[2].map = Some(*field_layer3_map);
    }
}

fn screen_tint_colour(tint: crate::btlgfx::screen::Tint) -> u16 {
    let strength = u16::from(tint.strength & 31);
    let mut colour = 0u16;
    if tint.parts & 1 != 0 {
        colour |= strength;
    }
    if tint.parts & 2 != 0 {
        colour |= strength << 5;
    }
    if tint.parts & 4 != 0 {
        colour |= strength << 10;
    }
    colour
}

/// The band that repeats itself down the picture.
fn show_colour_band(context: &mut ScreenFrameContext<'_>) {
    const PARTS: [u8; 3] = [1, 2, 4];
    let mut strength = [0u8; 3];
    context.picture.math_layers = context.specials.colour_band_layers;
    context.picture.math_with_sub = false;
    context.picture.math_subtract = false;
    context.picture.math_half = false;
    context.picture.math_black = ColourRegion::Never;
    context.picture.math_off = ColourRegion::Never;
    let first = context.bounds.first_line;
    let last = context.bounds.last_line;
    let slide_y = i32::from(context.field.slide_y);
    let mut lines = vec![0i32; (last - first + 1 + BAND_LINES as i32 * 2).max(1) as usize];
    let start_line = first - BAND_LINES as i32;
    for line in start_line..=last {
        let mut entry = (line - slide_y) % BAND_LINES as i32;
        if entry < 0 {
            entry += BAND_LINES as i32;
        }
        let tint = context
            .specials
            .colour_band
            .get(entry as usize)
            .copied()
            .unwrap_or_default();
        let mut colour = 0u16;
        for (part_index, &part) in PARTS.iter().enumerate() {
            if tint.parts & part != 0 {
                strength[part_index] = tint.strength;
            }
            colour |= screen_tint_colour(crate::btlgfx::screen::Tint {
                parts: part,
                strength: strength[part_index],
            });
        }
        if line >= first && line <= last {
            let index = (line - first) as usize;
            if let Some(slot) = lines.get_mut(index) {
                *slot = i32::from(colour);
            }
        }
    }
    let mut fixed = context.picture.lines_tall(LINE_FIXED);
    for line in first..=last {
        if let Some(value) = lines.get((line - first) as usize).copied() {
            fixed.set(line, value);
        }
    }
}

fn layout_has_shapes(screen: &BattleScreen) -> bool {
    screen.layout != LAYOUT_OPENING
        && screen.layout != LAYOUT_CLOSING
        && screen.layout != LAYOUT_LEAVING
}

fn edge_in_picture(edge: WindowEdge, slide_x: i16) -> WindowEdge {
    if edge.left >= edge.right {
        return edge_nothing();
    }
    WindowEdge {
        left: if edge.left <= PICTURE_LEFT as f32 {
            PICTURE_LEFT as f32
        } else {
            edge.left + f32::from(slide_x)
        },
        right: if edge.right >= PICTURE_RIGHT as f32 {
            PICTURE_RIGHT as f32
        } else {
            edge.right + f32::from(slide_x)
        },
    }
}

fn show_shape(context: &mut ScreenFrameContext<'_>, window: usize) {
    let first = context.bounds.first_line;
    let last = context.bounds.last_line;
    let slide_x = context.field.slide_x;
    let slide_y = i32::from(context.field.slide_y);
    let rows: Vec<WindowRow> = (first..=last)
        .map(|line| {
            let own = context
                .windows
                .window_row(window, line - slide_y)
                .copied()
                .unwrap_or_default();
            WindowRow {
                upper: edge_in_picture(own.upper, slide_x),
                lower: edge_in_picture(own.lower, slide_x),
            }
        })
        .collect();
    if let Some(rows_slice) = context.picture.window_rows.get_mut(window) {
        *rows_slice = rows;
    }
}

fn show_rest(context: &mut ScreenFrameContext<'_>, window: usize) {
    let edge = context.look.battle_look.rest[window];
    context.picture.window[window] = if edge.left >= edge.right {
        crate::video::picture::Window { left: 1, right: 0 }
    } else {
        crate::video::picture::Window {
            left: edge.left as i32,
            right: (edge.right - 1.0) as i32,
        }
    };
}

fn open_window_fields(context: &mut ScreenFrameContext<'_>) {
    context.picture.middle(0, SCREEN_WIDTH as i32 - 1);
    for &field in &WINDOW_FIELDS {
        let values = context
            .bounds
            .first_line
            .max(LINES_FIRST)
            ..=context.bounds.last_line.min(LINES_LAST);
        let copied: Vec<(i32, i32)> = {
            let middle = context.picture.lines_tall(field);
            values.clone().filter_map(|line| middle.get(line).map(|value| (line, value))).collect()
        };
        let mut beside = context.picture.lines_beside(field);
        for (line, value) in copied {
            beside.set(line, value);
        }
    }
}

fn put_line(context: &mut ScreenFrameContext<'_>, field: u32, line: i32, value: i32) {
    context.picture.lines_tall(field).set(line, value);
}

/// A line of a window: which rows of dots of the frames' map and of the
/// letters' it shows.
fn show_window_line(
    context: &mut ScreenFrameContext<'_>,
    line: i32,
    frame_row: i32,
    text_row: i32,
    light: u16,
    darker: bool,
    mixed: bool,
) {
    for &field in &WINDOW_FIELDS {
        put_line(context, field, line, 0);
    }
    put_line(context, LINE_SCROLL_Y, line, ROWS + frame_row - line - 1);
    put_line(
        context,
        LINE_SCROLL_Y + 2,
        line,
        if context.effect.layers_taken {
            EFFECT_ROWS
        } else {
            ROWS
        } + text_row
            - line
            - 1,
    );
    put_line(context, LINE_MAIN, line, 1);
    put_line(context, LINE_MAIN + 2, line, 1);
    put_line(context, LINE_SUB, line, 1);
    put_line(context, LINE_SUB + 2, line, 1);
    put_line(context, LINE_FIXED, line, i32::from(light));
    put_line(context, LINE_SUBTRACT, line, i32::from(darker));
    put_line(context, LINE_USE_FIXED, line, 1);
    put_line(
        context,
        LINE_BLEND_LAYERS,
        line,
        if mixed { i32::from(SHOW_1) } else { 0 },
    );
    put_line(context, LINE_BG3_PRIORITY, line, 1);
}

/// A window's row, 0 the uppermost: lit in its upper half and darkened in
/// its lower one.
fn show_shaded_line(
    context: &mut ScreenFrameContext<'_>,
    line: i32,
    row: i32,
    rows: i32,
    frame_row: i32,
    text_row: i32,
) {
    let half = rows / 2;
    let step = 0x55 * WINDOW_LINES_I / rows;
    let level = if row < half {
        0x900 - step - row * step
    } else {
        step + (row - half) * step
    };
    show_window_line(
        context,
        line,
        frame_row,
        text_row,
        screen_frame_white((level as u32 >> 8) as u8),
        row >= half,
        row < rows - 1,
    );
}

/// The row of the letters' map seen on a row of the command windows.
fn text_row_of(row: i32) -> i32 {
    const FIRST: i32 = (MAP_ROW_TEXT - FIELD_BATTLE_ROWS) as i32;
    const FIRST_LINE: i32 = 19;
    const LINE: i32 = 12;
    const LEFT_OUT: i32 = 4;
    let line = if row < FIRST_LINE {
        0
    } else {
        1 + (row - FIRST_LINE) / LINE
    };
    FIRST * 8 + row + (line - 1) * LEFT_OUT + 1
}

fn line_is_seen(line: i32, bounds: BattleBounds) -> bool {
    line >= bounds.first_line && line <= bounds.last_line
}

/// Lays the battle's windows over the lines they stand on.
fn show_windows(context: &mut ScreenFrameContext<'_>) {
    let frame_row = (MAP_ROW_FRAME - FIELD_BATTLE_ROWS) as i32 * 8;
    let band_frame_row = (MAP_ROW_MESSAGE_FRAME - FIELD_BATTLE_ROWS) as i32 * 8;
    let band_text_row = (MAP_ROW_MESSAGE - FIELD_BATTLE_ROWS) as i32 * 8 + 6;
    let places = battle_window_places(
        &context.screen,
        context.bounds,
        context.field.cut_top,
        context.field.cut_foot,
    );
    let moving = context.screen.layout == LAYOUT_OPENING
        || context.screen.layout == LAYOUT_CLOSING;
    let rows = if moving {
        i32::from(context.screen.windows_rows)
    } else {
        WINDOW_LINES_I
    };
    let first = (WINDOW_LINES_I - rows) / 2;
    if context.screen.layout == LAYOUT_LEAVING
        || context.screen.layout == LAYOUT_NO_WINDOWS
    {
        return;
    }
    if rows == 0 && !context.screen.band_shown {
        return;
    }
    open_window_fields(context);
    for row in first..first + rows {
        let line = i32::from(places.windows) + row;
        if line_is_seen(line, context.bounds) {
            show_shaded_line(
                context,
                line,
                row,
                WINDOW_LINES_I,
                frame_row + row,
                text_row_of(row),
            );
        }
    }
    if context.screen.band_shown && !moving {
        for row in 0..BAND_WINDOW_LINES {
            let line = i32::from(places.band) + row;
            if line_is_seen(line, context.bounds) {
                show_shaded_line(
                    context,
                    line,
                    row,
                    BAND_WINDOW_LINES,
                    band_frame_row + row,
                    band_text_row + row,
                );
            }
        }
    }
}

/// `BattleGfxShowScreen`: shows the frame: the place as the field has it,
/// what the battle and its effects change, and the battle's windows.
pub fn battle_gfx_show_screen(context: &mut ScreenFrameContext<'_>) {
    context.host.field_battle_picture(context.picture);
    if context.screen.stage != STAGE_WHOLE {
        context.host.field_battle_lines(context.picture);
    }
    show_look(context);
    if context.screen.stage == STAGE_WHOLE {
        let ScreenFrameContext { gfx, field, host, .. } = context;
        host.build_scroll_tables(gfx, field);
        if gfx.screen.layout == LAYOUT_BAND {
            show_colour_band(context);
        }
        for window in 0..2 {
            if layout_has_shapes(&context.screen) {
                show_shape(context, window);
            } else {
                show_rest(context, window);
            }
        }
        show_windows(context);
    }
    context.host.field_cut_show(context.picture);
}

/// `BattleGfxScreenFrame`: a battle's work in each frame.
fn battle_gfx_screen_frame(context: &mut ScreenFrameContext<'_>) {
    battle_gfx_move_windows(&mut context.screen);
    battle_gfx_move_windows(&mut context.screen);
    let ScreenFrameContext { gfx, field, host, .. } = context;
    host.shake_screen(gfx, field);
    battle_gfx_choose_layout(&mut gfx.screen, &gfx.menus.battle_buttons);
    if gfx.living_scene.darkened {
        host.scene_waves(gfx);
        if gfx.screen.frames & gfx.living_scene.pace == 0 {
            let ScreenFrameContext {
                gfx,
                battle,
                host,
                ..
            } = context;
            host.run_scene_colours(gfx, &battle.fighters);
        }
    }
    let ScreenFrameContext {
        gfx,
        picture,
        buttons,
        host,
        bounds,
        battle,
        request,
        ..
    } = context;
    host.frame_sprites(gfx, battle, request, picture, buttons);
    host.window_rows_note(gfx, *bounds);
    let ScreenFrameContext {
        gfx,
        battle,
        field,
        picture,
        host,
        ..
    } = context;
    host.run_screen_scripts(gfx, battle, field, picture);
    gfx.figures.sprites_held = gfx.screen.effect_holds_figures;
    move_colours(context);
}

/// `BattleGfxFrameByKind`: the frame's work, by how far the battle's screen
/// is.
pub fn battle_gfx_frame_by_kind(context: &mut ScreenFrameContext<'_>) {
    match context.screen.stage {
        STAGE_SETTING_UP => move_colours(context),
        STAGE_WHOLE => {
            let ScreenFrameContext { gfx, buttons, host, .. } = context;
            battle_gfx_repeat_buttons(buttons, &mut gfx.menus.battle_buttons);
            host.touch_step();
            battle_gfx_screen_frame(context);
        }
        STAGE_LEAVING => {
            let ScreenFrameContext { gfx, host, .. } = context;
            host.field_move_colours(gfx);
        }
        _ => {}
    }
}

/// Keep the screen edge constants visible.
pub const SCREEN_LINE_COUNT: usize = SCREEN_LINES;
pub const LEFT_EDGE: f32 = PICTURE_LEFT as f32;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::{LAYOUT_PLAIN, STAGE_WHOLE};
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::menus::BattleButtons;
    use crate::btlgfx::screen::{
        BattleLook, EffectState, ScreenLookState,
    };
    use crate::btlgfx::screen_specials::SpecialsState;
    use crate::btlgfx::scripts::ScriptState;
            use crate::data::tables::battle_gfx::DissolveFade;
    use crate::system::game::BattleRequest;
    use crate::video::picture::{Layer, Picture, PictureCut, VideoResources, SHOW_3};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        calls: Vec<&'static str>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScreenFrameHost for SharedHost {
        fn field_battle_picture(&mut self, _picture: &mut Picture) {
            self.0.borrow_mut().calls.push("picture");
        }
        fn field_battle_lines(&mut self, _picture: &mut Picture) {
            self.0.borrow_mut().calls.push("lines");
        }
        fn field_cut_show(&mut self, _picture: &mut Picture) {
            self.0.borrow_mut().calls.push("cut");
        }
        fn build_scroll_tables(&mut self, _gfx: &mut BattleGfxState, _field: &FieldScroll) {
            self.0.borrow_mut().calls.push("scroll");
        }
        fn shake_screen(&mut self, _gfx: &mut BattleGfxState, _field: &FieldScroll) {
            self.0.borrow_mut().calls.push("shake");
        }
        fn hold_palette_animations(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().calls.push("hold");
        }
        fn field_move_colours(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().calls.push("move");
        }
        fn frame_sprites(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _request: &crate::system::game::BattleRequest,
            _picture: &mut Picture,
            _buttons: &PadButtons,
        ) {
            self.0.borrow_mut().calls.push("sprites");
        }
        fn window_rows_note(&mut self, _gfx: &mut BattleGfxState, _bounds: BattleBounds) {
            self.0.borrow_mut().calls.push("note");
        }
        fn run_screen_scripts(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _field: &FieldScroll,
            _picture: &mut Picture,
        ) {
            self.0.borrow_mut().calls.push("scripts");
        }
        fn scene_waves(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().calls.push("waves");
        }
        fn run_scene_colours(
            &mut self,
            _gfx: &mut BattleGfxState,
            _fighters: &crate::btlgfx::battle_state::FightersState,
        ) {
            self.0.borrow_mut().calls.push("colours");
        }
        fn touch_step(&mut self) {
            self.0.borrow_mut().calls.push("touch");
        }
    }

    #[test]
    fn buttons_layout_look_screen_and_frame_by_kind_work() {
        let mut buttons = BattleButtons::default();
        let pads = PadButtons {
            held: BUTTON_A,
            ..PadButtons::default()
        };
        battle_gfx_repeat_buttons(&pads, &mut buttons);
        assert_eq!(buttons.held, BUTTON_A);
        assert_eq!(buttons.presses, BUTTON_A);
        assert_eq!(buttons.repeat, LONG_PAUSE);
        let pads = PadButtons {
            held: BUTTON_A,
            ..PadButtons::default()
        };
        battle_gfx_repeat_buttons(&pads, &mut buttons);
        assert_eq!(buttons.repeat, LONG_PAUSE - 1);

        let mut screen = BattleScreen {
            frames: 0,
            windows_move: WINDOWS_STAND,
            windows_low: true,
            windows_low_wanted: false,
            ..BattleScreen::default()
        };
        battle_gfx_choose_layout(&mut screen, &buttons);
        assert!(!screen.windows_low);
        assert!(!screen.windows_low_wanted);

        let mut living = LivingScene::default();
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        living.count = 0;
        battle_gfx_step_scene_count(&mut living, &moving);
        assert_eq!(living.count, 13);
        moving[BATTLE_MOVES].kind = 2;
        moving[BATTLE_MOVES].first = 100;
        moving[BATTLE_MOVES].count = 20;
        let special = SpecialEnemy {
            kind: 1,
            ends: false,
            first_colour: 110,
        };
        battle_gfx_limit_colour_changes(&special, &mut moving);
        assert_eq!(moving[BATTLE_MOVES].count, 10);
        // A turn that ends right before the enemy's own colours keeps its
        // count in the original, and so still draws the first one in.
        moving[BATTLE_MOVES].kind = 3;
        moving[BATTLE_MOVES].first = 100;
        moving[BATTLE_MOVES].count = 10;
        battle_gfx_limit_colour_changes(&special, &mut moving);
        assert_eq!(moving[BATTLE_MOVES].count, 10);

        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let field_over = resources.add_tile_set(4, 512);
        let field_map = resources.add_tile_map(128, 192);
        let mut picture = Picture::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.look = ScreenLookState {
            battle_look: BattleLook {
                main: 0x13,
                sub: 2,
                window_main: 1,
                window_sub: 2,
                with_sub: true,
                math_layers: 3,
                half: true,
                tint: crate::btlgfx::screen::Tint {
                    parts: 7,
                    strength: 4,
                },
                layer_3_front: true,
                mosaic: 2,
                mosaic_layers: 1,
                ..BattleLook::default()
            },
            ..ScreenLookState::default()
        };
        gfx.screen = screen;
        gfx.effect = EffectState::default();
        gfx.specials = SpecialsState {
            colour_band_layers: SHOW_3,
            ..SpecialsState::default()
        };
        gfx.specials.colour_band[0].parts = 1;
        gfx.specials.colour_band[0].strength = 5;
        gfx.figures = FigureMotionState::default();
        gfx.script = ScriptState::default();
        gfx.menus.battle_buttons = BattleButtons::default();
        gfx.moving_colours = [MovingColours::default(); MOVING_COLOURS];
        gfx.figures.special_enemy = special;
        let field = FieldScroll::default();
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 223,
            first_column: 0,
            last_column: 255,
        };
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut battle = crate::battle::state::BattleState::default();
        let request = crate::system::game::BattleRequest::default();
        let mut context = ScreenFrameContext {
            gfx: &mut gfx,
            picture: &mut picture,
            art,
            field_over_tiles: field_over,
            field_layer3_map: field_map,
            buttons: &pads,
            field: &field,
            bounds,
            battle: &mut battle,
            request: &request,
            host: &mut host,
        };
        context.screen.stage = STAGE_WHOLE;
        context.screen.layout = LAYOUT_PLAIN;
        context.screen.band_shown = false;
        context.screen.windows_rows = 48;
        battle_gfx_show_screen(&mut context);
        assert_eq!(context.picture.main, 0x13);
        assert_eq!(context.picture.window_main, 1);
        assert_eq!(context.picture.window_use[0], 0);
        assert_eq!(context.picture.layer[2].tiles, Some(field_over));
        assert_eq!(context.picture.layer[2].map, Some(field_map));
        assert_eq!(shared.borrow().calls, vec!["picture", "scroll", "cut"]);
        shared.borrow_mut().calls.clear();
        battle_gfx_frame_by_kind(&mut context);
        let calls = shared.borrow().calls.clone();
        assert!(calls.contains(&"shake"));
        assert!(calls.contains(&"sprites"));
        assert!(calls.contains(&"note"));
        assert!(calls.contains(&"scripts"));
        assert!(calls.contains(&"hold"));
        assert_eq!(screen_frame_white(3), 3 | (3 << 5) | (3 << 10));
        let _ = (Layer::default(), PictureCut::default(), DissolveFade::default(), FigurePicture::default(), BattleRequest::default(), FigureMotionState::default(), SCREEN_LINE_COUNT, LEFT_EDGE);
    }
}
