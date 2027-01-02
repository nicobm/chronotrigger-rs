//! `screen_specials.c`: the special effects. One opcode of the screen's
//! scripts does something else for each value of its operand.

use crate::btlgfx::art::EFFECT_TILES;
use crate::btlgfx::battle_palettes::{
    MOVING_COLOURS, MovingColours, PLACE_COLOUR_RECORDS, SPRITE_COLOURS,
    battle_gfx_load_scene_palettes, battle_gfx_move_scene_palettes,
    battle_gfx_white_scene, battle_gfx_white_upper_sprites,
};
use crate::btlgfx::figures::{
    ENEMIES, FIGHTERS, FIRST_ENEMY, FigureHiding, FigureMotionState, FigurePicture,
};
use crate::btlgfx::screen::{
    BattleBounds, BattleScreen, BattleWindows, EffectState, FinePoint, LineScroll,
    LivingScene, ScreenScript, Tint,
};
use crate::btlgfx::screen_line_waves::{
    LineWavesState, battle_gfx_bend_windows,
};
use crate::btlgfx::screen_script_scroll::ScreenWaveState;
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{HALF_TURN, QUARTER_TURN};
use crate::data::tables::battle_gfx::{
    EffectLayout, EffectPiece, FALL_STEPS, LAYOUTS_IN_SET, SINGLE_PIECES,
};
use crate::video::picture::{SCREEN_WIDTH, SHOW_3, SHOW_SPRITES, Sprite};

pub const BAND_THIRD: usize = 32;
pub const BAND_LINES: usize = 3 * BAND_THIRD;
const SHAPES_FOOT: i32 = 212;

/// The colour-band state of the screen specials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialsState {
    pub colour_band: [Tint; BAND_LINES],
    pub colour_band_dimming: u8,
    pub colour_band_layers: u8,
}

impl Default for SpecialsState {
    fn default() -> Self {
        Self {
            colour_band: [Tint::default(); BAND_LINES],
            colour_band_dimming: 0,
            colour_band_layers: 0,
        }
    }
}

/// Where large sprites drawn in front of the fighters are put
/// (`battle_sprites_in_front` in `battle_sprite_list.c`).
pub trait SpriteFrontSink {
    fn put_in_front(&mut self, sprites: &[Sprite]);
}

/// A sink that keeps the sprites, for tests and callers that build the list
/// later.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollectedSprites {
    pub sprites: Vec<Sprite>,
}

impl SpriteFrontSink for CollectedSprites {
    fn put_in_front(&mut self, sprites: &[Sprite]) {
        self.sprites.clear();
        self.sprites.extend_from_slice(sprites);
    }
}

/// The state that the screen special opcodes read and change.
pub struct SpecialsContext<'a> {
    pub script: &'a mut ScriptState,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub effect: &'a mut EffectState,
    pub windows: &'a mut BattleWindows,
    pub living_scene: &'a mut LivingScene,
    pub screen: &'a mut BattleScreen,
    pub scripts: &'a mut [ScreenScript; 2],
    pub own_index: usize,
    pub moving_colours: &'a mut [MovingColours; MOVING_COLOURS],
    pub kept_colour_kinds: &'a mut [u8; PLACE_COLOUR_RECORDS],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub scene_other_colours: &'a [[u16; 16]],
    pub line_waves: &'a mut LineWavesState,
    pub wave_state: &'a mut ScreenWaveState,
    pub specials: &'a mut SpecialsState,
    pub battle_sines: &'a [u8],
    pub random_numbers: &'a [u8],
    pub fall_curve: &'a [i8],
    pub effect_layouts: &'a [EffectLayout],
    pub effect_pieces: &'a [EffectPiece],
    pub front_sprites: &'a mut dyn SpriteFrontSink,
    pub bounds: BattleBounds,
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn battle_gfx_draw_colour_band(context: &mut SpecialsContext<'_>, layers: u8) {
    const PARTS: [u8; 3] = [4, 2, 1];
    if context.specials.colour_band_dimming != 0 {
        context.specials.colour_band_dimming -= 1;
    }
    let dimming = i32::from(context.specials.colour_band_dimming);
    for line in 0..BAND_LINES {
        let within = line % BAND_THIRD;
        let height = 2 * (if within < BAND_THIRD / 2 {
            within
        } else {
            BAND_THIRD - 1 - within
        }) as i32;
        if let Some(slot) = context.specials.colour_band.get_mut(line) {
            *slot = Tint {
                parts: PARTS[line / BAND_THIRD],
                strength: if height > dimming {
                    (height - dimming) as u8
                } else {
                    0
                },
            };
        }
    }
    context.specials.colour_band_layers = layers;
}

fn special_band_full(context: &mut SpecialsContext<'_>) {
    context.specials.colour_band_dimming = 0;
    battle_gfx_draw_colour_band(context, SHOW_3);
}

fn special_band_grow(context: &mut SpecialsContext<'_>) {
    battle_gfx_draw_colour_band(context, SHOW_3);
}

fn special_band_on_sprites(context: &mut SpecialsContext<'_>) {
    const VARIABLE_BAND_SHOWS: usize = 26;
    if let Some(slot) = context.script.script.variables.get_mut(VARIABLE_BAND_SHOWS) {
        *slot = 1;
    }
    battle_gfx_draw_colour_band(context, SHOW_3 | SHOW_SPRITES);
}

fn special_band_scroll(context: &mut SpecialsContext<'_>) {
    let first = context.specials.colour_band[0];
    for line in 0..BAND_LINES - 1 {
        context.specials.colour_band[line] = context.specials.colour_band[line + 1];
    }
    context.specials.colour_band[BAND_LINES - 1] = first;
}

fn special_band_black(context: &mut SpecialsContext<'_>) {
    context.specials.colour_band.fill(Tint {
        parts: 1 | 2 | 4,
        strength: 0,
    });
}

fn set_corners(effect: &mut EffectState, first: FinePoint, second: FinePoint, third: FinePoint) {
    if let Some(triangle) = effect.screen_triangles.first_mut() {
        triangle.corners = [first, second, third];
    }
}

fn special_closed_cone(context: &mut SpecialsContext<'_>) {
    let foot = FinePoint {
        x: SCREEN_WIDTH as f32 / 2.0,
        y: SHAPES_FOOT as f32,
    };
    set_corners(
        context.effect,
        FinePoint {
            x: SCREEN_WIDTH as f32 / 2.0,
            y: 0.0,
        },
        foot,
        foot,
    );
}

fn special_open_cone(context: &mut SpecialsContext<'_>) {
    if let Some(triangle) = context.effect.screen_triangles.first_mut() {
        triangle.corners[1].x += 2.0;
        triangle.corners[2].x -= 2.0;
    }
}

fn special_rotate_corners(context: &mut SpecialsContext<'_>) {
    let corners = context
        .effect
        .screen_triangles
        .first()
        .map_or([FinePoint::default(); 3], |triangle| triangle.corners);
    set_corners(context.effect, corners[2], corners[0], corners[1]);
}

fn special_triangle_from_left(context: &mut SpecialsContext<'_>) {
    set_corners(
        context.effect,
        FinePoint { x: 0.0, y: 1.0 },
        FinePoint { x: 0.0, y: 159.0 },
        FinePoint { x: 192.0, y: 80.0 },
    );
}

fn special_close_in_two(context: &mut SpecialsContext<'_>) {
    if let Some(triangle) = context.effect.screen_triangles.first_mut() {
        triangle.corners[0].y += 2.0;
        triangle.corners[1].y -= 2.0;
    }
}

fn special_clear_angles(context: &mut SpecialsContext<'_>) {
    for triangle in &mut context.effect.screen_triangles {
        triangle.angles = [0; 3];
    }
}

fn special_clear_ripple(context: &mut SpecialsContext<'_>) {
    for line in context.bounds.first_line..=context.bounds.last_line {
        if let Some(scroll) = context.windows.effect_line_scroll_mut(line) {
            *scroll = LineScroll::default();
        }
    }
    context.wave_state.wave_angle = 0;
}

fn fall_step(context: &mut SpecialsContext<'_>) -> i32 {
    let own_index = context.own_index;
    let Some(own) = context.scripts.get_mut(own_index) else {
        return 0;
    };
    if usize::from(own.curve_step) < FALL_STEPS {
        let value = context
            .fall_curve
            .get(usize::from(own.curve_step))
            .copied()
            .unwrap_or(0);
        own.curve_step = own.curve_step.wrapping_add(1);
        i32::from(value)
    } else {
        0
    }
}

fn special_layer_curve_down(context: &mut SpecialsContext<'_>) {
    let step = fall_step(context);
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        own.moved_y = (i32::from(own.moved_y) - step) as i16;
    }
}

fn special_layer_curve_up(context: &mut SpecialsContext<'_>) {
    let step = fall_step(context);
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        own.moved_y = (i32::from(own.moved_y) + step) as i16;
    }
}

fn special_lines_drift(context: &mut SpecialsContext<'_>) {
    const LOOSENED: usize = 3;
    const DRIFT: i32 = 16;
    for _ in 0..LOOSENED {
        let index = context.line_waves.wave_clock;
        context.line_waves.wave_clock = context.line_waves.wave_clock.wrapping_add(1);
        let line = context
            .random_numbers
            .get(usize::from(index))
            .copied()
            .unwrap_or(0);
        if let Some(slot) = context.line_waves.line_drifts_on.get_mut(usize::from(line)) {
            *slot = true;
        }
    }
    for line in 0..context.line_waves.line_drifts.len() {
        if context
            .line_waves
            .line_drifts_on
            .get(line)
            .copied()
            .unwrap_or(false)
        {
            context.line_waves.line_drifts[line] =
                (i32::from(context.line_waves.line_drifts[line]) - DRIFT) as i16;
        }
    }
}

fn special_lines_reset(context: &mut SpecialsContext<'_>) {
    context.line_waves.line_drifts = [0; 256];
    context.line_waves.line_drifts_on = [false; 256];
}

fn special_wave_table(context: &mut SpecialsContext<'_>) {
    const HEIGHT: i32 = 12;
    const WAVES: i32 = 4;
    for line in 0..context.line_waves.edge_waves.len() {
        let angle = (line * WAVES as usize) as u8;
        let table = i32::from(
            context
                .battle_sines
                .get(usize::from(angle))
                .copied()
                .unwrap_or(0),
        );
        let way = (table * HEIGHT) >> 8;
        context.line_waves.edge_waves[line] =
            (if angle >= HALF_TURN { -way } else { way }) as i8;
    }
}

fn special_window_waves(context: &mut SpecialsContext<'_>) {
    let frames = context.screen.frames;
    battle_gfx_bend_windows(context.windows, context.line_waves, frames);
}

fn special_sprites_white(context: &mut SpecialsContext<'_>) {
    battle_gfx_white_upper_sprites(context.screen_colours, context.shown_colours);
}

fn special_all_white(context: &mut SpecialsContext<'_>) {
    battle_gfx_white_scene(context.screen_colours, context.shown_colours);
}

fn special_colors_away(context: &mut SpecialsContext<'_>) {
    battle_gfx_move_scene_palettes(
        context.screen_colours,
        context.shown_colours,
        context.moving_colours,
        context.kept_colour_kinds,
        &mut context.living_scene.waves_off,
        &mut context.screen.place_colours_held,
    );
}

fn special_other_colors(context: &mut SpecialsContext<'_>) {
    let mut other = [0u16; 48];
    for (n, line) in context.scene_other_colours.iter().take(3).enumerate() {
        let start = n * 16;
        if start + 16 <= other.len() {
            other[start..start + 16].copy_from_slice(line);
        }
    }
    battle_gfx_load_scene_palettes(
        context.screen_colours,
        context.shown_colours,
        context.moving_colours,
        context.kept_colour_kinds,
        &other,
        &mut context.living_scene.waves_off,
        &mut context.screen.place_colours_held,
    );
}

fn special_free_colors(context: &mut SpecialsContext<'_>) {
    const CHANGES: usize = 2;
    context.figures.special_enemy.ends = true;
    let first = context.figures.special_enemy.first_colour;
    let count = (SPRITE_COLOURS as i32 - i32::from(first)) as u8;
    for slot in MOVING_COLOURS - CHANGES..MOVING_COLOURS {
        if let Some(moving) = context.moving_colours.get_mut(slot) {
            moving.first = first;
            moving.count = count;
        }
    }
}

fn special_count_enemies(context: &mut SpecialsContext<'_>) {
    for enemy in 0..ENEMIES {
        let figure = FIRST_ENEMY + enemy;
        if let Some(hiding) = context.figures.hiding.get_mut(figure)
            && *hiding == FigureHiding::Seen
        {
            *hiding = FigureHiding::Hidden;
        }
    }
}

fn special_no_dissolve(context: &mut SpecialsContext<'_>) {
    let dissolving = usize::from(context.effect.dissolving);
    if dissolving < FIGHTERS
        && let Some(picture) = context.pictures.get_mut(dissolving)
    {
        picture.priority = 0;
    }
}

fn special_sprites_in_front(context: &mut SpecialsContext<'_>) {
    const PIECES: usize = 16;
    const IN_FRONT: u8 = 3;
    const HIDDEN: u8 = 0xF0;
    let set = context.script.action_look.layouts;
    let layout_index = SINGLE_PIECES + usize::from(set) * LAYOUTS_IN_SET;
    let layout = context
        .effect_layouts
        .get(layout_index)
        .copied()
        .unwrap_or_default();
    let count = usize::from(layout.count).min(PIECES);
    let own_index = context.own_index;
    let own = context.scripts.get(own_index).copied().unwrap_or_default();
    // The original worked with bytes: a sprite past the right edge came in
    // on the left on its own, and one past the bottom was hidden from line
    // 213 on, eleven lines before the picture's foot.
    let across = (own.layer_x.wrapping_add(own.moved_x) as u16 & 0xFF) as u8;
    let down_sum = own.layer_y.wrapping_add(own.moved_y) as u16;
    let base_down = (down_sum & 0xFF) as u8;
    let down_high = (down_sum >> 8) as u8;
    let first = usize::from(layout.first);
    let mut sprites = [Sprite::default(); PIECES];
    for (n, slot) in sprites.iter_mut().enumerate().take(count) {
        let Some(piece) = context.effect_pieces.get(first + n).copied() else {
            continue;
        };
        let sum = u16::from(base_down) + u16::from(piece.y);
        let mut down = (sum & 0xFF) as u8;
        let carry = sum > 0xFF;
        if down_high.wrapping_add(carry as u8) & 1 != 0 {
            if down < HIDDEN {
                down = HIDDEN;
            }
        } else if down >= 0xD5 {
            down = HIDDEN;
        }
        *slot = Sprite {
            x: i16::from(across.wrapping_add(piece.x)),
            y: i16::from(down),
            tile: (EFFECT_TILES + u32::from(piece.tile)) as u16,
            palette: piece.palette,
            priority: IN_FRONT,
            hflip: piece.hflip,
            vflip: piece.vflip,
            large: true,
            shown: true,
            ..Sprite::default()
        };
    }
    context.front_sprites.put_in_front(&sprites[..count]);
}

fn special_preset_counters(context: &mut SpecialsContext<'_>) {
    context.line_waves.wave_count = 0x60;
    context.line_waves.wave_clock = 0;
    context.screen.frames = QUARTER_TURN;
}

fn special_keep_point_down(context: &mut SpecialsContext<'_>) {
    const HIGHEST: i16 = 49;
    if let Some(point) = context.script.action_show.points.first_mut() {
        point.y = point.y.clamp(HIGHEST, SHAPES_FOOT as i16);
    }
}

fn special_signal(context: &mut SpecialsContext<'_>) {
    context.effect.signal = true;
}

/// `BattleGfxScreenSpecial`: does one of the 29 special effects.
pub fn battle_gfx_screen_special(
    context: &mut SpecialsContext<'_>,
    operands: &[u8],
) {
    let number = operand(operands, 0);
    match number {
        0 => special_band_full(context),
        1 => special_band_scroll(context),
        2 => special_closed_cone(context),
        3 => special_open_cone(context),
        4 => special_clear_ripple(context),
        5 => special_rotate_corners(context),
        6 => special_triangle_from_left(context),
        7 => special_close_in_two(context),
        8 => special_clear_angles(context),
        9 => special_sprites_in_front(context),
        10 => special_layer_curve_up(context),
        11 => special_layer_curve_down(context),
        12 => special_wave_table(context),
        13 => special_window_waves(context),
        14 => special_band_grow(context),
        15 => special_no_dissolve(context),
        16 => special_band_black(context),
        17 => special_free_colors(context),
        18 => special_keep_point_down(context),
        19 => special_band_on_sprites(context),
        20 => special_preset_counters(context),
        21 => special_lines_reset(context),
        22 => special_lines_drift(context),
        23 => special_other_colors(context),
        24 => special_colors_away(context),
        25 => special_signal(context),
        26 => special_all_white(context),
        27 => special_count_enemies(context),
        28 => special_sprites_white(context),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_band_triangle_and_counters_work() {
        let mut script = ScriptState::default();
        let mut figures = FigureMotionState::default();
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        let mut effect = EffectState::default();
        let mut windows = BattleWindows::default();
        let mut living_scene = LivingScene::default();
        let mut screen = BattleScreen::default();
        let mut scripts = [ScreenScript::default(); 2];
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        let mut kept = [0u8; PLACE_COLOUR_RECORDS];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let scene_other = vec![[0u16; 16]; 3];
        let mut line_waves = LineWavesState::default();
        let mut wave_state = ScreenWaveState::default();
        let mut specials = SpecialsState::default();
        let battle_sines = vec![0u8; 256];
        let random_numbers: Vec<u8> = (0..256).map(|n| n as u8).collect();
        let fall_curve = vec![1i8; FALL_STEPS];
        let mut layouts = vec![
            EffectLayout {
                first: 0,
                count: 0,
            };
            SINGLE_PIECES + LAYOUTS_IN_SET
        ];
        layouts[SINGLE_PIECES] = EffectLayout { first: 0, count: 2 };
        let pieces = vec![
            EffectPiece {
                x: 10,
                y: 20,
                tile: 3,
                palette: 2,
                priority: 0,
                hflip: true,
                vflip: false,
            },
            EffectPiece {
                x: 20,
                y: 30,
                tile: 4,
                palette: 1,
                priority: 0,
                hflip: false,
                vflip: true,
            },
        ];
        let mut front = CollectedSprites::default();
        {
            let mut context = SpecialsContext {
                script: &mut script,
                figures: &mut figures,
                pictures: &mut pictures,
                effect: &mut effect,
                windows: &mut windows,
                living_scene: &mut living_scene,
                screen: &mut screen,
                scripts: &mut scripts,
                own_index: 0,
                moving_colours: &mut moving,
                kept_colour_kinds: &mut kept,
                screen_colours: &mut screen_colours,
                shown_colours: &mut shown_colours,
                scene_other_colours: &scene_other,
                line_waves: &mut line_waves,
                wave_state: &mut wave_state,
                specials: &mut specials,
                battle_sines: &battle_sines,
                random_numbers: &random_numbers,
                fall_curve: &fall_curve,
                effect_layouts: &layouts,
                effect_pieces: &pieces,
                front_sprites: &mut front,
                bounds: BattleBounds {
                    first_column: 0,
                    last_column: 255,
                    first_line: 0,
                    last_line: 223,
                },
            };
            battle_gfx_screen_special(&mut context, &[0]);
            assert_eq!(context.specials.colour_band_layers, SHOW_3);
            assert_eq!(context.specials.colour_band[1].strength, 2);
            battle_gfx_screen_special(&mut context, &[19]);
            assert_eq!(context.script.script.variables[26], 1);
            assert_eq!(context.specials.colour_band_layers, SHOW_3 | SHOW_SPRITES);
            battle_gfx_screen_special(&mut context, &[1]);
            assert_eq!(context.specials.colour_band[0].strength, 2);
            battle_gfx_screen_special(&mut context, &[16]);
            assert_eq!(context.specials.colour_band[0].strength, 0);
            battle_gfx_screen_special(&mut context, &[2]);
            assert_eq!(
                context.effect.screen_triangles[0].corners[1],
                FinePoint { x: 128.0, y: 212.0 }
            );
            battle_gfx_screen_special(&mut context, &[3]);
            assert_eq!(context.effect.screen_triangles[0].corners[1].x, 130.0);
            battle_gfx_screen_special(&mut context, &[5]);
            assert_eq!(
                context.effect.screen_triangles[0].corners[0],
                FinePoint { x: 126.0, y: 212.0 }
            );
            battle_gfx_screen_special(&mut context, &[8]);
            assert_eq!(context.effect.screen_triangles[0].angles, [0; 3]);
            context.scripts[0].layer_x = 250;
            context.scripts[0].layer_y = 210;
            battle_gfx_screen_special(&mut context, &[9]);
        }
        assert_eq!(front.sprites.len(), 2);
        assert_eq!(front.sprites[0].tile, (EFFECT_TILES + 3) as u16);
        assert_eq!(front.sprites[0].priority, 3);
        assert!(front.sprites[0].hflip);
        assert!(front.sprites[1].vflip);
        // A sprite past the right edge comes in on the left, and one past
        // line 213 is hidden eleven lines before the foot.
        assert_eq!(front.sprites[0].x, 4);
        assert_eq!(front.sprites[0].y, 0xF0);
    }
}
