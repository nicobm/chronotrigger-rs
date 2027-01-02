//! `screen_script_scroll.c`: opcodes of the screen's scripts that move the
//! effect's picture, let it and the place wave, and shake them.

use crate::btlgfx::effect_arithmetic::{
    battle_gfx_effect_cosine_times, battle_gfx_effect_sine_times,
};
use crate::btlgfx::figures::{FIRST_ENEMY, SpecialEnemy};
use crate::btlgfx::screen::{
    BattleBounds, BattleScreen, BattleWindows, EffectState, LineScroll, ScreenScript,
    ScreenShake, Shake, WAVE_LINES as SCREEN_WAVE_LINES,
};
use crate::btlgfx::screen_line_waves::battle_gfx_scattered_byte;
use crate::btlgfx::screen_script_beams::battle_gfx_keep_first_pair_on_screen;
use crate::btlgfx::screen_script_triangle::battle_gfx_triangle_middle;
use crate::btlgfx::scripts::{ACTION_POINTS, ScriptState};
use crate::btlgfx::ways::{HALF_TURN, Point, WaysState};
use crate::video::picture::{LAYER_1, LAYER_2, LAYER_3};

pub const TALL_WAVE_LINES: usize = 64;
pub const SCROLL_PLACE: u8 = 0;
pub const SCROLL_EFFECT: u8 = 1;
pub const SCROLL_WAVES: u8 = 2;
pub const SCROLL_TALL_WAVES: u8 = 3;

/// The wave direction, layer flags and line-wave tables of `btlgfx_screen_state.c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenWaveState {
    pub scroll_way: u8,
    pub layer_waves: [bool; crate::scene::video::FIELD_LAYERS],
    pub line_waves: [i16; TALL_WAVE_LINES],
    pub wave_angle: u8,
    pub spiral_count: u8,
    pub line_split_distance: u8,
}

impl Default for ScreenWaveState {
    fn default() -> Self {
        Self {
            scroll_way: SCROLL_EFFECT,
            layer_waves: [false; crate::scene::video::FIELD_LAYERS],
            line_waves: [0; TALL_WAVE_LINES],
            wave_angle: 0,
            spiral_count: 0,
            line_split_distance: 0,
        }
    }
}

/// The state that the scroll/wave/shake opcodes read and change.
pub struct ScrollScriptContext<'a> {
    pub script: &'a mut ScriptState,
    pub ways: &'a WaysState,
    pub windows: &'a mut BattleWindows,
    pub scripts: &'a mut [ScreenScript; 2],
    pub own_index: usize,
    pub screen: &'a BattleScreen,
    pub effect: &'a mut EffectState,
    pub special_enemy: &'a SpecialEnemy,
    pub waves: &'a mut ScreenWaveState,
    pub screen_shake: &'a mut ScreenShake,
    pub random_numbers: &'a [u8],
    pub battle_sines: &'a [u8],
    pub bounds: BattleBounds,
    pub margin: i16,
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn pin_layer(own: &mut ScreenScript, point: Point) {
    own.layer_x = point.x.wrapping_neg();
    own.layer_y = point.y.wrapping_neg();
}

fn move_layer(own: &mut ScreenScript, right: i32, down: i32) {
    own.moved_x = (i32::from(own.moved_x) - right) as i16;
    own.moved_y = (i32::from(own.moved_y) - down) as i16;
}

/// `BattleGfxScreenMoveLayer`: moves the layer in one of eight directions.
pub fn battle_gfx_screen_move_layer(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const WAYS: [(i32, i32); 8] = [
        (-1, 1),
        (0, 1),
        (1, 1),
        (-1, 0),
        (1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let value = operand(operands, 0);
    let distance = i32::from(value & 0x1F) + 1;
    let way = usize::from(value >> 5);
    let (right, down) = WAYS.get(way).copied().unwrap_or((0, 0));
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        move_layer(own, right * distance, down * distance);
    }
}

/// `BattleGfxScreenToEnemyHeight`: moves the layer to the height of the
/// first enemy.
pub fn battle_gfx_screen_to_enemy_height(
    context: &mut ScrollScriptContext<'_>,
    _operands: &[u8],
) {
    const DRAWN_FOR: i32 = 111;
    let y = context
        .ways
        .figure_mover(FIRST_ENEMY)
        .map_or(0, |mover| i32::from(mover.y) & 0xFF);
    // The original took the difference as an unsigned byte and added it to
    // the scroll: an enemy above line 111 goes the right way, below it the
    // scroll is 256 lines off.
    let difference = (DRAWN_FOR - y) as u8;
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        own.moved_y = own.moved_y.wrapping_add(i16::from(difference));
    }
}

/// `BattleGfxScreenScatter`: rolls six random distances, or moves the layer
/// by two of them.
pub fn battle_gfx_screen_scatter(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const ROLLS: u8 = 0x80;
    const BACK: u8 = 0x40;
    const WHICH: u8 = 0x03;
    const ACROSS: usize = 3;
    const MOST: u8 = 0x1F;
    let value = operand(operands, 0);
    let which = usize::from(value & WHICH);
    let way = if value & BACK != 0 { -1 } else { 1 };
    if value & ROLLS != 0 {
        let frames = context.screen.frames;
        let random = context.random_numbers;
        let mut at = value;
        let mut scattered = [0u8; 6];
        for slot in &mut scattered {
            at = battle_gfx_scattered_byte(random, frames, at) & MOST;
            *slot = at;
        }
        if let Some(own) = context.scripts.get_mut(context.own_index) {
            own.scattered = scattered;
        }
        return;
    }
    if which < ACROSS
        && let Some(own) = context.scripts.get_mut(context.own_index)
    {
        let across = own.scattered.get(which + ACROSS).copied().unwrap_or(0);
        let down = own.scattered.get(which).copied().unwrap_or(0);
        move_layer(own, way * i32::from(across), way * i32::from(down));
    }
}

/// `BattleGfxScreenStartSwing`: gets the layer ready to bob up and down.
pub fn battle_gfx_screen_start_swing(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const WHOLE_DOT: u16 = 0xFFFF;
    let value = u16::from(operand(operands, 0));
    let change = WHOLE_DOT.checked_div(value).unwrap_or(WHOLE_DOT);
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        own.swing_grows = false;
        own.swing_speed = WHOLE_DOT;
        own.swing_change = change;
        own.swing_way = i32::from(WHOLE_DOT);
        own.swing_middle = own.moved_y;
    }
}

/// `BattleGfxScreenPinToTarget`: pins the layer to one of the action's
/// points.
pub fn battle_gfx_screen_pin_to_target(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    battle_gfx_keep_first_pair_on_screen(
        context.script,
        context.bounds,
        context.margin,
    );
    let index = usize::from(operand(operands, 0)) % ACTION_POINTS;
    let point = context
        .script
        .action_show
        .points
        .get(index)
        .copied()
        .unwrap_or_default();
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        pin_layer(own, point);
    }
}

/// `BattleGfxScreenPinToTriangle`: pins the layer to the middle of a
/// triangle.
pub fn battle_gfx_screen_pin_to_triangle(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    let number = usize::from(operand(operands, 0) & 1);
    if let Some(triangle) = context.effect.screen_triangles.get_mut(number) {
        battle_gfx_triangle_middle(triangle);
        let point = Point {
            x: triangle.x,
            y: triangle.y,
        };
        if let Some(own) = context.scripts.get_mut(context.own_index) {
            pin_layer(own, point);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PathSizes {
    across: u8,
    down: u8,
    more_across: u8,
    more_down: u8,
}

const PATH_CIRCLE_SIZES: [PathSizes; 2] = [
    PathSizes {
        across: 32,
        down: 32,
        more_across: 75,
        more_down: 32,
    },
    PathSizes {
        across: 8,
        down: 8,
        more_across: 16,
        more_down: 8,
    },
];

fn battle_gfx_circle_path_step(
    own: &mut ScreenScript,
    middle: Point,
    sizes: PathSizes,
    battle_sines: &[u8],
) -> Point {
    const SPEED: u8 = 2;
    const SPEED_DOWN: u8 = 5;
    const SPEED_ACROSS: u8 = 6;
    own.path_angles[0] = own.path_angles[0].wrapping_add(SPEED);
    own.path_angles[1] = own.path_angles[1].wrapping_add(SPEED_DOWN);
    own.path_angles[2] = own.path_angles[2].wrapping_add(SPEED_ACROSS);
    let angles = own.path_angles;
    // The original added the two ways to the middle in a byte, so a place
    // past an edge came round on the other side.
    let x = (middle.x as u8)
        .wrapping_add(
            battle_gfx_effect_cosine_times(battle_sines, angles[0], sizes.across) as u8,
        )
        .wrapping_add(
            battle_gfx_effect_cosine_times(battle_sines, angles[2], sizes.more_across) as u8,
        );
    let y = (middle.y as u8)
        .wrapping_add(
            battle_gfx_effect_sine_times(battle_sines, angles[0], sizes.down) as u8,
        )
        .wrapping_add(
            battle_gfx_effect_sine_times(battle_sines, angles[1], sizes.more_down) as u8,
        );
    Point {
        x: i16::from(x),
        y: i16::from(y),
    }
}

/// `BattleGfxScreenCircleTarget`: lets the layer go round the first point of
/// the action.
pub fn battle_gfx_screen_circle_target(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    battle_gfx_keep_first_pair_on_screen(
        context.script,
        context.bounds,
        context.margin,
    );
    let middle = context
        .script
        .action_show
        .points
        .first()
        .copied()
        .unwrap_or_default();
    let sizes = PATH_CIRCLE_SIZES[usize::from(operand(operands, 0)) % PATH_CIRCLE_SIZES.len()];
    let sines = context.battle_sines;
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        let place = battle_gfx_circle_path_step(own, middle, sizes, sines);
        pin_layer(own, place);
    }
}

/// `BattleGfxScreenSpiral`: lets the layer wander round the middle of the
/// screen in wider and wider rounds.
pub fn battle_gfx_screen_spiral(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const MIDDLE: Point = Point { x: 128, y: 135 };
    let frames = context.screen.frames;
    if frames & 3 == 0 {
        context.waves.spiral_count = context.waves.spiral_count.wrapping_add(1);
    }
    let count = context.waves.spiral_count;
    let sizes = if operand(operands, 0) != 0 {
        PathSizes {
            across: count,
            down: count,
            more_across: count.wrapping_mul(2),
            more_down: count,
        }
    } else {
        PATH_CIRCLE_SIZES[0]
    };
    let sines = context.battle_sines;
    if let Some(own) = context.scripts.get_mut(context.own_index) {
        let mut place = battle_gfx_circle_path_step(own, MIDDLE, sizes, sines);
        if frames & 1 != 0 {
            // The original turned the low byte of the pinned place over:
            // 256 - x in a byte, so x = 0 stays 0.
            place = Point {
                x: i16::from((place.x as u8).wrapping_neg()),
                y: i16::from((place.y as u8).wrapping_neg()),
            };
        }
        pin_layer(own, place);
    }
}

fn wave_height(angle: u8, strength: u8, battle_sines: &[u8]) -> i16 {
    let table = i32::from(battle_sines.get(usize::from(angle)).copied().unwrap_or(0));
    let height = (table * i32::from(strength)) >> 8;
    (if angle >= HALF_TURN { -height } else { height }) as i16
}

/// `BattleGfxScreenWave`: lets layers sway from side to side in waves that
/// run along the lines.
pub fn battle_gfx_screen_wave(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const WAVES_3: u8 = 0x80;
    const WAVES_2: u8 = 0x40;
    const WAVES_1: u8 = 0x20;
    const FRAMES: u8 = 0x1F;
    const TALL: u8 = 0x80;
    const PART_OF_LAYER_1: u8 = 1;
    let value = operand(operands, 0);
    let strength = operand(operands, 1);
    let speed = operand(operands, 2);
    let tall = speed & TALL != 0;
    let lines = if tall {
        TALL_WAVE_LINES
    } else {
        SCREEN_WAVE_LINES
    };
    let frames = context.screen.frames;
    if frames & value & FRAMES == 0 {
        context.waves.wave_angle = context
            .waves
            .wave_angle
            .wrapping_add(speed & !TALL);
    }
    let wave_angle = context.waves.wave_angle;
    let sines = context.battle_sines;
    for line in 0..lines {
        let angle = wave_angle.wrapping_add((line * (256 / lines)) as u8);
        if let Some(slot) = context.waves.line_waves.get_mut(line) {
            *slot = wave_height(angle, strength, sines);
        }
    }
    context.waves.scroll_way = if tall {
        SCROLL_TALL_WAVES
    } else {
        SCROLL_WAVES
    };
    context.waves.layer_waves[LAYER_3] = value & WAVES_3 != 0;
    context.waves.layer_waves[LAYER_2] = value & WAVES_2 != 0;
    context.waves.layer_waves[LAYER_1] =
        value & WAVES_1 != 0 && context.special_enemy.kind != PART_OF_LAYER_1;
}

/// `BattleGfxScreenSplitLines`: draws the lines of the effect's layer apart.
pub fn battle_gfx_screen_split_lines(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const NOT_FURTHER: u8 = 0x80;
    const STAY: u8 = 0xFF;
    let value = operand(operands, 0);
    context.waves.scroll_way = SCROLL_TALL_WAVES;
    context.waves.layer_waves[LAYER_3] = value != 0;
    if value & NOT_FURTHER != 0 && value != STAY {
        context.waves.line_split_distance = 0;
    }
    let distance = i32::from(context.waves.line_split_distance)
        + if value & NOT_FURTHER != 0 {
            0
        } else {
            i32::from(value)
        };
    context.waves.line_split_distance = distance as u8;
    for (line, slot) in context.waves.line_waves.iter_mut().enumerate() {
        *slot = if line < TALL_WAVE_LINES / 2 {
            distance as i16
        } else {
            (-distance) as i16
        };
    }
}

/// `BattleGfxScreenRipple`: lets the effect's picture ripple line by line.
pub fn battle_gfx_screen_ripple(
    context: &mut ScrollScriptContext<'_>,
    _operands: &[u8],
) {
    const ACROSS: u8 = 50;
    const DOWN: u8 = 15;
    const LOWER: i32 = 32;
    let first = context.scripts.first().copied().unwrap_or_default();
    let frame = context.screen.frames;
    let sines = context.battle_sines;
    let bounds = context.bounds;
    for line in bounds.first_line..=bounds.last_line {
        let pair = (line + 1) >> 1;
        let across = wave_height((4 * i32::from(frame) + pair) as u8, ACROSS, sines);
        let down = wave_height((i32::from(frame) + pair) as u8, DOWN, sines);
        let y = i32::from(first.layer_y) + i32::from(first.moved_y) + LOWER + i32::from(down);
        if let Some(scroll) = context.windows.effect_line_scroll_mut(line) {
            *scroll = LineScroll {
                x: across,
                y: y as i16,
            };
        }
    }
}

fn shake_of(strength: u8, goal: u8, fade_period: u8) -> Shake {
    Shake {
        on: (strength | goal) != 0,
        period: 1,
        fade_period,
        strength,
        goal,
        ..Shake::default()
    }
}

/// `BattleGfxScreenShake`: begins or ends a shaking of the layers.
pub fn battle_gfx_screen_shake(
    context: &mut ScrollScriptContext<'_>,
    operands: &[u8],
) {
    const ENDS: u8 = 0x80;
    if operand(operands, 0) & ENDS != 0 {
        context.screen_shake.across.on = false;
        context.screen_shake.down.on = false;
        context.screen_shake.layers = 0;
        return;
    }
    context.screen_shake.across = shake_of(
        operand(operands, 1),
        operand(operands, 2),
        operand(operands, 3),
    );
    context.screen_shake.down = shake_of(
        operand(operands, 4),
        operand(operands, 5),
        operand(operands, 6),
    );
    context.screen_shake.layers = operand(operands, 7);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::scripts::ActionShow;
    use crate::btlgfx::ways::Mover;

    struct Fixture {
        script: ScriptState,
        ways: WaysState,
        windows: BattleWindows,
        scripts: [ScreenScript; 2],
        screen: BattleScreen,
        effect: EffectState,
        special_enemy: SpecialEnemy,
        waves: ScreenWaveState,
        screen_shake: ScreenShake,
        random_numbers: Vec<u8>,
        battle_sines: Vec<u8>,
        bounds: BattleBounds,
    }

    impl Fixture {
        fn new() -> Self {
            let script = ScriptState {
                action_show: ActionShow {
                    points: [
                        Point { x: 30, y: 40 },
                        Point { x: 50, y: 40 },
                        Point::default(),
                        Point::default(),
                        Point::default(),
                        Point::default(),
                    ],
                    ..ActionShow::default()
                },
                ..ScriptState::default()
            };
            let mut ways = WaysState::default();
            ways.movers[crate::btlgfx::figures::FIRST_ENEMY] = Mover {
                x: 20,
                y: 150,
                ..Mover::default()
            };
            let mut sines = vec![0u8; 256];
            for (angle, slot) in sines.iter_mut().enumerate() {
                *slot = angle as u8;
            }
            let random_numbers: Vec<u8> = (0..256).map(|n| ((n + 1) % 32) as u8).collect();
            Self {
                script,
                ways,
                windows: BattleWindows::default(),
                scripts: [ScreenScript::default(); 2],
                screen: BattleScreen::default(),
                effect: EffectState::default(),
                special_enemy: SpecialEnemy::default(),
                waves: ScreenWaveState::default(),
                screen_shake: ScreenShake::default(),
                random_numbers,
                battle_sines: sines,
                bounds: BattleBounds {
                    first_column: 0,
                    last_column: 255,
                    first_line: 0,
                    last_line: 223,
                },
            }
        }

        fn run(&mut self, action: impl FnOnce(&mut ScrollScriptContext<'_>)) {
            let mut context = ScrollScriptContext {
                script: &mut self.script,
                ways: &self.ways,
                windows: &mut self.windows,
                scripts: &mut self.scripts,
                own_index: 0,
                screen: &self.screen,
                effect: &mut self.effect,
                special_enemy: &self.special_enemy,
                waves: &mut self.waves,
                screen_shake: &mut self.screen_shake,
                random_numbers: &self.random_numbers,
                battle_sines: &self.battle_sines,
                bounds: self.bounds,
                margin: 0,
            };
            action(&mut context);
        }
    }

    #[test]
    fn layer_moves_pins_scatters_and_sways() {
        let mut fixture = Fixture::new();
        fixture.run(|context| {
            battle_gfx_screen_move_layer(context, &[0x00]);
            assert_eq!((context.scripts[0].moved_x, context.scripts[0].moved_y), (1, -1));
            battle_gfx_screen_move_layer(context, &[0xE0]);
            assert_eq!((context.scripts[0].moved_x, context.scripts[0].moved_y), (0, 0));
            battle_gfx_screen_to_enemy_height(context, &[]);
            // Enemy at line 150: 111 - 150 wraps to 217 in the original.
            assert_eq!(context.scripts[0].moved_y, 217);
            battle_gfx_screen_start_swing(context, &[2]);
            assert_eq!(context.scripts[0].swing_change, 32767);
            assert_eq!(context.scripts[0].swing_middle, 217);
            battle_gfx_screen_scatter(context, &[0x80, 0]);
            assert_eq!(context.scripts[0].scattered[0], 1);
            assert_eq!(context.scripts[0].scattered[1], 2);
            context.scripts[0].moved_x = 0;
            context.scripts[0].moved_y = 0;
            battle_gfx_screen_scatter(context, &[0]);
            assert_eq!((context.scripts[0].moved_x, context.scripts[0].moved_y), (-4, -1));
            context.script.action_show.points[0] = Point { x: 30, y: 40 };
            battle_gfx_screen_pin_to_target(context, &[0]);
            assert_eq!((context.scripts[0].layer_x, context.scripts[0].layer_y), (-30, -40));
            context.effect.screen_triangles[0].corners = [
                crate::btlgfx::screen::FinePoint { x: 10.0, y: 20.0 },
                crate::btlgfx::screen::FinePoint { x: 20.0, y: 20.0 },
                crate::btlgfx::screen::FinePoint { x: 30.0, y: 30.0 },
            ];
            battle_gfx_screen_pin_to_triangle(context, &[0]);
            assert_eq!((context.effect.screen_triangles[0].x, context.effect.screen_triangles[0].y), (13, 19));
            assert_eq!((context.scripts[0].layer_x, context.scripts[0].layer_y), (-13, -19));
        });
    }

    #[test]
    fn paths_waves_ripple_and_shake_change_screen_state() {
        let mut fixture = Fixture::new();
        fixture.screen.frames = 0;
        fixture.run(|context| {
            battle_gfx_screen_circle_target(context, &[0]);
            assert_eq!(context.scripts[0].path_angles, [2, 5, 6]);
            battle_gfx_screen_spiral(context, &[1]);
            assert_eq!(context.waves.spiral_count, 1);
            battle_gfx_screen_wave(context, &[0xE0, 16, 0x80]);
            assert_eq!(context.waves.scroll_way, SCROLL_TALL_WAVES);
            assert!(context.waves.layer_waves[LAYER_3]);
            assert!(context.waves.layer_waves[LAYER_2]);
            assert!(context.waves.layer_waves[LAYER_1]);
            assert_eq!(context.waves.line_waves[0], 0);
            assert_eq!(context.waves.line_waves[64 - 1], -(63 * 4 * 16 / 256) as i16);
            battle_gfx_screen_split_lines(context, &[2]);
            assert_eq!(context.waves.line_split_distance, 2);
            assert_eq!(context.waves.line_waves[0], 2);
            assert_eq!(context.waves.line_waves[32], -2);
            context.scripts[0].layer_y = 10;
            context.scripts[0].moved_y = 5;
            battle_gfx_screen_ripple(context, &[]);
            assert_eq!(
                context.windows.effect_line_scroll(0).map(|s| s.y),
                Some(47)
            );
            battle_gfx_screen_shake(context, &[0, 2, 3, 4, 5, 6, 7, 0x0F]);
            assert_eq!(context.screen_shake.across.strength, 2);
            assert_eq!(context.screen_shake.across.goal, 3);
            assert_eq!(context.screen_shake.across.fade_period, 4);
            assert_eq!(context.screen_shake.down.strength, 5);
            assert_eq!(context.screen_shake.layers, 0x0F);
            assert!(context.screen_shake.across.on);
            battle_gfx_screen_shake(context, &[0x80]);
            assert!(!context.screen_shake.across.on);
            assert_eq!(context.screen_shake.layers, 0);
        });
    }
}
