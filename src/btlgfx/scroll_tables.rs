//! `scroll_tables.c`: where the layers stand, line by line: the place, its
//! shaking and its waves, and the picture of a screen effect.

use crate::btlgfx::art::{
    EFFECT_MAP_CELLS, EFFECT_PICTURE_ROWS, EFFECT_ROUND_ROWS,
};
use crate::btlgfx::battle_palettes::{
    BATTLE_MOVES, FADE_MOVE, FLASH_MOVE, MOVING_COLOURS, MovingColours,
};
use crate::btlgfx::screen::{
    BattleBounds, BattleLook, BattleScreen, BattleWindows, EffectState, LineScroll,
    LivingScene, ScreenShake, ScreenScript, Shake, Tint, WAVE_LINES,
};
use crate::btlgfx::screen_line_waves::battle_gfx_scattered_byte;
use crate::btlgfx::screen_script_scroll::{
    SCROLL_TALL_WAVES, SCROLL_WAVES, ScreenWaveState,
};
use crate::scene::video::{FIELD_LAYERS, FIELD_MAP_CELLS};
use crate::video::picture::{LAYER_1, LAYER_2, LAYER_3, SCREEN_WIDTH};

const DOTS: i32 = FIELD_MAP_CELLS as i32 * 8;
const EFFECT_DOTS: i32 = EFFECT_MAP_CELLS as i32 * 8;
const TALL_WAVE_LINES: i32 = 64;
const WAVES_MOST: i32 = 96;
const FULL: u8 = 15;
const TINT_RED: u8 = 1;
const TINT_GREEN: u8 = 2;
const TINT_BLUE: u8 = 4;
const PLACE_DOWN: i32 = 0x40;

/// The subset of the field screen that the battle's scroll tables read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldScroll {
    pub scroll_x: [i32; FIELD_LAYERS],
    pub scroll_y: [i32; FIELD_LAYERS],
    pub main: u8,
    pub sub: u8,
    pub mixing_layers: u8,
    pub subtract: bool,
    pub half: bool,
    pub shake_x: i16,
    pub shake_y: i16,
    pub on_its_own: [bool; FIELD_LAYERS],
    pub half_speed: [bool; FIELD_LAYERS],
    pub slide_x: i16,
    pub slide_y: i16,
    pub cut_top: i32,
    pub cut_foot: i32,
}

impl Default for FieldScroll {
    fn default() -> Self {
        Self {
            scroll_x: [0; FIELD_LAYERS],
            scroll_y: [0; FIELD_LAYERS],
            main: 0,
            sub: 0,
            mixing_layers: 0,
            subtract: false,
            half: false,
            shake_x: 0,
            shake_y: 0,
            on_its_own: [false; FIELD_LAYERS],
            half_speed: [false; FIELD_LAYERS],
            slide_x: 0,
            slide_y: 0,
            cut_top: crate::video::lines::LINES_FIRST,
            cut_foot: crate::video::lines::LINES_LAST,
        }
    }
}

impl FieldScroll {
    #[must_use]
    pub fn layer_slide_x(&self, layer: usize) -> i32 {
        if self.on_its_own.get(layer).copied().unwrap_or(false) {
            0
        } else if self.half_speed.get(layer).copied().unwrap_or(false) {
            i32::from(self.slide_x) / 2
        } else {
            i32::from(self.slide_x)
        }
    }

    #[must_use]
    pub fn layer_slide_y(&self, layer: usize) -> i32 {
        if self.on_its_own.get(layer).copied().unwrap_or(false) {
            0
        } else if self.half_speed.get(layer).copied().unwrap_or(false) {
            i32::from(self.slide_y) / 2
        } else {
            i32::from(self.slide_y)
        }
    }
}

/// The three layers' scroll for each picture line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrollTables {
    pub first_line: i32,
    pub last_line: i32,
    pub across: [Vec<i32>; FIELD_LAYERS],
    pub down: [Vec<i32>; FIELD_LAYERS],
}

impl ScrollTables {
    #[must_use]
    pub fn new(bounds: BattleBounds) -> Self {
        let count = if bounds.last_line >= bounds.first_line {
            (bounds.last_line - bounds.first_line + 1) as usize
        } else {
            0
        };
        Self {
            first_line: bounds.first_line,
            last_line: bounds.last_line,
            across: std::array::from_fn(|_| vec![0; count]),
            down: std::array::from_fn(|_| vec![0; count]),
        }
    }

    fn index(&self, line: i32) -> Option<usize> {
        if line < self.first_line || line > self.last_line {
            return None;
        }
        usize::try_from(line - self.first_line).ok()
    }

    #[must_use]
    pub fn across_at(&self, layer: usize, line: i32) -> Option<i32> {
        self.across.get(layer)?.get(self.index(line)?).copied()
    }

    #[must_use]
    pub fn down_at(&self, layer: usize, line: i32) -> Option<i32> {
        self.down.get(layer)?.get(self.index(line)?).copied()
    }

    fn set(&mut self, layer: usize, line: i32, across: i32, down: i32) {
        let Some(index) = self.index(line) else {
            return;
        };
        if let Some(slot) = self.across.get_mut(layer).and_then(|values| values.get_mut(index)) {
            *slot = across;
        }
        if let Some(slot) = self.down.get_mut(layer).and_then(|values| values.get_mut(index)) {
            *slot = down;
        }
    }
}

/// What the scroll-table builder asks of the effect picture.
pub trait ScrollTablesHost {
    fn spread_effect_picture(&mut self, across: i32, down: i32, by_line: bool);
}

/// The state that building the scroll tables reads and changes.
pub struct ScrollTablesContext<'a> {
    pub tables: &'a mut ScrollTables,
    pub field: &'a FieldScroll,
    pub screen: &'a BattleScreen,
    pub screen_shake: &'a mut ScreenShake,
    pub living_scene: &'a LivingScene,
    pub effect: &'a EffectState,
    pub scripts: &'a [ScreenScript; 2],
    pub windows: &'a BattleWindows,
    pub waves: &'a ScreenWaveState,
    pub place_drift_x: i16,
    pub place_drift_y: i16,
    pub random_numbers: &'a [u8],
    pub moving_colours: &'a mut [MovingColours; MOVING_COLOURS],
    pub ordered_flash: &'a [MovingColours; 2],
    pub ordered_fade: &'a MovingColours,
    pub flash_ordered: &'a mut bool,
    pub fade_ordered: &'a mut bool,
    pub host: &'a mut dyn ScrollTablesHost,
}

/// `FieldRowScroll`: the row scroll of a layer on a line within the place's
/// rows.
#[must_use]
pub fn field_row_scroll(scroll: i32, line: i32, rows: i32) -> i32 {
    let dots = rows * 8;
    let row = (scroll + line + 1) & (dots - 1);
    row - line - 1
}

/// `BattleGfxScatteredByte`: a number that looks random and changes every
/// frame.
#[must_use]
pub fn battle_gfx_scattered_byte_value(random_numbers: &[u8], frames: u8, at: u8) -> u8 {
    battle_gfx_scattered_byte(random_numbers, frames, at)
}

fn wave_on_line(context: &ScrollTablesContext<'_>, layer: usize, line: i32) -> i32 {
    let tall = layer == LAYER_3
        && context.waves.scroll_way == SCROLL_TALL_WAVES
        && context.screen.layout == crate::btlgfx::battle_state::LAYOUT_TALL_WAVES;
    if (context.waves.scroll_way != SCROLL_WAVES && context.waves.scroll_way != SCROLL_TALL_WAVES)
        || !context.waves.layer_waves.get(layer).copied().unwrap_or(false)
    {
        return 0;
    }
    let mask = (if tall { TALL_WAVE_LINES } else { WAVE_LINES as i32 }) - 1;
    let index = ((line - i32::from(context.field.slide_y)) & mask) as usize;
    i32::from(context.waves.line_waves.get(index).copied().unwrap_or(0))
}

/// A layer of the place: where the field has it, with the shaking, its
/// waves, and the drift of layer 1.
fn place_lines(context: &mut ScrollTablesContext<'_>, layer: usize) {
    let goes_along = !context.field.on_its_own.get(layer).copied().unwrap_or(false);
    let mut across = context.field.scroll_x[layer] - context.field.layer_slide_x(layer)
        + i32::from(context.screen_shake.x[layer]);
    let mut down = context.field.scroll_y[layer] - context.field.layer_slide_y(layer)
        + i32::from(context.screen_shake.y[layer]);
    if goes_along {
        across += i32::from(context.field.shake_x);
        down += i32::from(context.field.shake_y);
    }
    if layer == LAYER_1 {
        across += i32::from(context.place_drift_x);
        down += i32::from(context.place_drift_y);
    }
    let first = context.tables.first_line;
    let last = context.tables.last_line;
    for line in first..=last {
        let wave = wave_on_line(context, layer, line);
        let value_across = (across + wave) & (DOTS - 1);
        let value_down = field_row_scroll(down, line, FIELD_MAP_CELLS as i32);
        context.tables.set(layer, line, value_across, value_down);
    }
}

/// Whether layer 2 is the living background of the last battle on its own
/// waves now.
fn scene_waves_now(context: &ScrollTablesContext<'_>) -> bool {
    context.living_scene.darkened
        && context.screen.layout != crate::btlgfx::battle_state::LAYOUT_OPENING
        && context.screen.layout != crate::btlgfx::battle_state::LAYOUT_LEAVING
        && context.screen.layout != crate::btlgfx::battle_state::LAYOUT_CLOSING
}

fn nearest_corner(scroll: i32) -> i32 {
    (scroll + SCREEN_WIDTH as i32 / 2) & !(SCREEN_WIDTH as i32 - 1)
}

fn scene_lines(context: &mut ScrollTablesContext<'_>) {
    let across =
        nearest_corner(context.field.scroll_x[LAYER_2]) - context.field.layer_slide_x(LAYER_2);
    let down =
        nearest_corner(context.field.scroll_y[LAYER_2]) - context.field.layer_slide_y(LAYER_2);
    let first = context.tables.first_line;
    let last = context.tables.last_line;
    for line in first..=last {
        let index = ((line - i32::from(context.field.slide_y)) & (WAVE_LINES as i32 - 1)) as usize;
        let wave = context
            .living_scene
            .waves
            .get(index)
            .copied()
            .unwrap_or_default();
        let value_across = (across + i32::from(wave.x)) & (DOTS - 1);
        let value_down = field_row_scroll(down + i32::from(wave.y), line, FIELD_MAP_CELLS as i32);
        context.tables.set(LAYER_2, line, value_across, value_down);
    }
}

/// Layer 3 with the picture of an effect.
fn effect_lines(context: &mut ScrollTablesContext<'_>) {
    let first_script = &context.scripts[0];
    let mut across = i32::from(first_script.layer_x) + i32::from(first_script.moved_x);
    let mut down = i32::from(first_script.layer_y) + i32::from(first_script.moved_y);
    let by_line = context.screen.layout == crate::btlgfx::battle_state::LAYOUT_LINES;
    context.host.spread_effect_picture(across, down, by_line);
    across += i32::from(context.screen_shake.x[LAYER_3]);
    down += i32::from(context.screen_shake.y[LAYER_3]);
    let first = context.tables.first_line;
    let last = context.tables.last_line;
    let slide_x = i32::from(context.field.slide_x);
    let slide_y = i32::from(context.field.slide_y);
    for line in first..=last {
        let wave = wave_on_line(context, LAYER_3, line);
        let mut scroll = LineScroll {
            x: (across + wave) as i16,
            y: down as i16,
        };
        let mut rows = 0;
        if by_line {
            let key = line - slide_y;
            if let Some(found) = context.windows.effect_line_scroll(key).copied() {
                scroll = found;
            }
            rows = if (i32::from(scroll.x) - across).abs() > WAVES_MOST {
                EFFECT_ROUND_ROWS as i32 * 8
            } else {
                0
            };
        }
        let value_across = (i32::from(scroll.x) - slide_x) & (EFFECT_DOTS - 1);
        let value_down =
            rows + field_row_scroll(i32::from(scroll.y) - slide_y, line, EFFECT_PICTURE_ROWS as i32);
        context.tables.set(LAYER_3, line, value_across, value_down);
    }
}

/// `BattleGfxBuildScrollTables`: gives the three layers their scroll on every
/// line of the picture.
pub fn battle_gfx_build_scroll_tables(context: &mut ScrollTablesContext<'_>) {
    place_lines(context, LAYER_1);
    if scene_waves_now(context) {
        scene_lines(context);
    } else {
        place_lines(context, LAYER_2);
    }
    if context.effect.layers_taken {
        effect_lines(context);
    } else {
        place_lines(context, LAYER_3);
    }
}

/// One step of the strength toward what is wanted.
fn step_strength(shake: &mut Shake) {
    if shake.strength < shake.goal {
        shake.strength += 1;
    } else if shake.strength > shake.goal {
        shake.strength -= 1;
        shake.on = shake.strength != 0;
    }
}

/// How far one direction of the shake is off in this frame.
fn step_shake(random_numbers: &[u8], frames: u8, shake: &mut Shake, place: i32) -> i16 {
    shake.count = shake.count.wrapping_add(1);
    if shake.count >= shake.period {
        let at = if place < 0 {
            shake.count
        } else {
            place as u8
        };
        shake.distance = battle_gfx_scattered_byte(random_numbers, frames, at.wrapping_add(1));
        shake.count = 0;
    }
    shake.fade_count = shake.fade_count.wrapping_add(1);
    if shake.fade_count >= shake.fade_period {
        shake.fade_count = 0;
        step_strength(shake);
    }
    ((i32::from(shake.distance) * i32::from(shake.strength)) >> 8) as i16
}

fn hand_over_colours(context: &mut ScrollTablesContext<'_>) {
    if *context.fade_ordered {
        if let Some(slot) = context.moving_colours.get_mut(FADE_MOVE) {
            *slot = *context.ordered_fade;
        }
        *context.fade_ordered = false;
    } else if *context.flash_ordered {
        for (n, colour) in context.ordered_flash.iter().enumerate() {
            if let Some(slot) = context.moving_colours.get_mut(FLASH_MOVE + n) {
                *slot = *colour;
            }
        }
        *context.flash_ordered = false;
    }
}

/// `BattleGfxShakeScreen`: shakes the picture.
pub fn battle_gfx_shake_screen(context: &mut ScrollTablesContext<'_>) {
    const MARKS_ACROSS: [u8; FIELD_LAYERS] = [0x80, 0x20, 0x08];
    const MARKS_DOWN: [u8; FIELD_LAYERS] = [0x40, 0x10, 0x04];
    let across_on = context.screen_shake.across.on;
    let down_on = context.screen_shake.down.on;
    let frames = context.screen.frames;
    let random = context.random_numbers;
    let across = if across_on {
        step_shake(random, frames, &mut context.screen_shake.across, -1)
    } else {
        0
    };
    let down = if down_on {
        step_shake(random, frames, &mut context.screen_shake.down, PLACE_DOWN)
    } else {
        0
    };
    for layer in 0..FIELD_LAYERS {
        if !across_on || context.screen_shake.layers & MARKS_ACROSS[layer] != 0 {
            context.screen_shake.x[layer] = across;
        }
        if !down_on || context.screen_shake.layers & MARKS_DOWN[layer] != 0 {
            context.screen_shake.y[layer] = down;
        }
    }
    hand_over_colours(context);
}

/// `BattleGfxSetLayerDefaults`: shows the layers, their windows and the
/// mixing of colours as the place has them.
pub fn battle_gfx_set_layer_defaults(look: &mut BattleLook, field: &FieldScroll) {
    look.main = field.main;
    look.sub = field.sub;
    look.window_main = 0;
    look.window_sub = 0;
    look.with_sub = true;
    look.black = crate::video::lines::ColourRegion::Never;
    look.unmixed = crate::video::lines::ColourRegion::Never;
    look.math_layers = field.mixing_layers;
    look.subtract = field.subtract;
    look.half = field.half;
    look.layer_3_front = true;
    look.mosaic = 0;
    look.mosaic_layers = 0;
    look.tint = Tint {
        parts: TINT_RED | TINT_GREEN | TINT_BLUE,
        strength: 0,
    };
    look.brightness = FULL;
}

/// `BattleGfxScrollPlain` helper: keeps the plain-place layer selection.
pub const PLAIN_LAYERS: usize = FIELD_LAYERS;

/// `BATTLE_MOVES` re-export for callers that place ordered colours.
pub const ORDERED_FLASH_FIRST: usize = BATTLE_MOVES;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::LAYOUT_PLAIN;

    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        spreads: Vec<(i32, i32, bool)>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScrollTablesHost for SharedHost {
        fn spread_effect_picture(&mut self, across: i32, down: i32, by_line: bool) {
            self.0.borrow_mut().spreads.push((across, down, by_line));
        }
    }

    #[test]
    fn place_and_effect_scroll_tables_are_built_and_shaken() {
        let bounds = BattleBounds {
            first_line: 0,
            last_line: 3,
            first_column: 0,
            last_column: 255,
        };
        let mut tables = ScrollTables::new(bounds);
        let field = FieldScroll {
            scroll_x: [100, 200, 0],
            scroll_y: [30, 40, 0],
            slide_x: 8,
            slide_y: 4,
            ..FieldScroll::default()
        };
        let screen = BattleScreen {
            layout: LAYOUT_PLAIN,
            ..BattleScreen::default()
        };
        let mut screen_shake = ScreenShake::default();
        let living_scene = LivingScene::default();
        let effect = EffectState::default();
        let scripts = [ScreenScript::default(); 2];
        let windows = BattleWindows::default();
        let waves = ScreenWaveState::default();
        let random = vec![0u8; 256];
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        let flash = [MovingColours::default(); 2];
        let fade = MovingColours::default();
        let mut flash_ordered = false;
        let mut fade_ordered = false;
        let shared_host = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared_host));
        let mut context = ScrollTablesContext {
            tables: &mut tables,
            field: &field,
            screen: &screen,
            screen_shake: &mut screen_shake,
            living_scene: &living_scene,
            effect: &effect,
            scripts: &scripts,
            windows: &windows,
            waves: &waves,
            place_drift_x: 0,
            place_drift_y: 0,
            random_numbers: &random,
            moving_colours: &mut moving,
            ordered_flash: &flash,
            ordered_fade: &fade,
            flash_ordered: &mut flash_ordered,
            fade_ordered: &mut fade_ordered,
            host: &mut host,
        };
        battle_gfx_build_scroll_tables(&mut context);
        assert_eq!(context.tables.across_at(0, 0), Some(92));
        assert_eq!(context.tables.down_at(0, 0), Some(26));
        assert_eq!(context.tables.across_at(1, 0), Some(192));
        assert_eq!(context.tables.across_at(2, 0), Some(1016));
        let mut living_scene = LivingScene {
            darkened: true,
            ..LivingScene::default()
        };
        living_scene.waves[28] = LineScroll { x: 5, y: 6 };
        context.living_scene = &living_scene;
        battle_gfx_build_scroll_tables(&mut context);
        assert_eq!(context.tables.across_at(1, 0), Some(253));
        assert_eq!(context.tables.down_at(1, 0), Some(2));
        let effect2 = EffectState {
            layers_taken: true,
            ..EffectState::default()
        };
        context.effect = &effect2;
        let scripts = [
            ScreenScript {
                layer_x: 10,
                moved_x: 5,
                layer_y: 20,
                moved_y: 2,
                ..ScreenScript::default()
            },
            ScreenScript::default(),
        ];
        context.scripts = &scripts;
        context.screen_shake.x[LAYER_3] = 1;
        context.screen_shake.y[LAYER_3] = 2;
        battle_gfx_build_scroll_tables(&mut context);
        assert_eq!(shared_host.borrow().spreads, vec![(15, 22, false)]);
        assert_eq!(context.tables.across_at(2, 0), Some(8));
        assert_eq!(context.tables.down_at(2, 0), Some(20));
        context.screen_shake.across.on = true;
        context.screen_shake.across.period = 1;
        context.screen_shake.across.strength = 255;
        context.screen_shake.across.goal = 255;
        context.screen_shake.layers = 0xFF;
        let mut random = vec![0u8; 256];
        random[2] = 200;
        context.random_numbers = &random;
        battle_gfx_shake_screen(&mut context);
        assert_eq!(context.screen_shake.across.distance, 200);
        assert_eq!(context.screen_shake.x[0], 199);
        let mut look = BattleLook::default();
        battle_gfx_set_layer_defaults(&mut look, &field);
        assert_eq!(look.main, field.main);
        assert_eq!(look.brightness, 15);
        assert_eq!(ORDERED_FLASH_FIRST, BATTLE_MOVES);
    }
}
