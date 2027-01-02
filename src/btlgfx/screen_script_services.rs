//! `screen_script_services.c`: opcodes of the screen's scripts that ask
//! other parts of the display for something: sounds, colours, loading, the
//! layout of the screen, switches of the frame's work, and those whose work
//! is done by a routine elsewhere.

use crate::btlgfx::art::{
    PALETTE_ACTION, PALETTE_ENEMIES, PALETTE_MEMBERS, PALETTE_ROUND,
};
use crate::btlgfx::battle_palettes::{
    BATTLE_MOVES, MOVING_COLOURS, MovingColours, battle_gfx_swap_sprite_palettes,
};
use crate::btlgfx::effect_tile_maps::battle_gfx_load_effect_colours;
use crate::btlgfx::figures::{FIGHTERS, FigureMotionState, FigurePicture};
use crate::btlgfx::screen::{
    BattleBounds, BattleScreen, BattleWindows, EffectState, LivingScene, ScreenScript,
};
use crate::btlgfx::screen_line_waves::{
    LineWavesState, battle_gfx_scattered_byte, battle_gfx_screen_jitter,
    battle_gfx_screen_sway_down, battle_gfx_smear_lines, battle_gfx_wave_by_frame,
    battle_gfx_wave_over_lines, battle_gfx_wave_own_clock,
};
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::Point;
use crate::btlgfx::window_effects::{
    battle_gfx_echo_window, battle_gfx_fill_windows, battle_gfx_screen_cross_bar,
    battle_gfx_screen_keep_points, battle_gfx_screen_middle_band,
    battle_gfx_screen_mirror_window, battle_gfx_screen_narrow_band,
    battle_gfx_screen_swing_beam,
};
use crate::btlgfx::window_table_copies::battle_gfx_repeat_window;
use crate::data::tables::field::ColourMove;
use crate::sound::SOUND_MIDDLE;

const NO_OBJECT: u8 = 0xFF;

/// The state that the service opcodes read and change.
pub struct ServicesContext<'a> {
    pub script: &'a mut ScriptState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a mut FigureMotionState,
    pub screen: &'a mut BattleScreen,
    pub effect: &'a mut EffectState,
    pub windows: &'a mut BattleWindows,
    pub living_scene: &'a mut LivingScene,
    pub moving_colours: &'a mut [MovingColours; MOVING_COLOURS],
    pub scripts: &'a mut [ScreenScript; 2],
    pub own_index: usize,
    pub line_waves: &'a mut LineWavesState,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub effect_colours: &'a [[u16; 3]],
    pub random_numbers: &'a [u8],
    pub battle_sines: &'a [u8],
    pub bounds: BattleBounds,
    pub scene_marks: u8,
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

/// `BattleGfxScreenColorStage`: chooses the stage of the background colours
/// that change during a battle.
pub fn battle_gfx_screen_color_stage(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.living_scene.order = operand(operands, 0);
}

/// `BattleGfxScreenNoLineWait`: turns off the wait for raster line 64
/// before the effect's work, or turns it on again.
pub fn battle_gfx_screen_no_line_wait(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.screen.effect_no_line_wait = operand(operands, 0) != 0;
}

/// `BattleGfxScreenSavePositions`: remembers where the two turning lines of
/// the script stand, in one of four places.
pub fn battle_gfx_screen_save_positions(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let slot = usize::from(operand(operands, 0)) % 4;
    if let Some(own) = context.scripts.get_mut(context.own_index)
        && let Some(saved) = own.kept_ends.get_mut(slot)
    {
        *saved = own.line_ends;
    }
}

/// `BattleGfxScreenLoadPositions`: puts the two turning lines back where
/// they were remembered.
pub fn battle_gfx_screen_load_positions(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let slot = usize::from(operand(operands, 0)) % 4;
    if let Some(own) = context.scripts.get_mut(context.own_index)
        && let Some(saved) = own.kept_ends.get(slot).copied()
    {
        own.line_ends = saved;
    }
}

/// `BattleGfxScreenEchoWindow`: gives the second window the shape the first
/// one had a frame ago.
pub fn battle_gfx_screen_echo_window(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    battle_gfx_echo_window(context.windows);
}

/// `BattleGfxScreenEchoWindowOpposite`: the same, turned left for right.
pub fn battle_gfx_screen_echo_window_opposite(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    battle_gfx_screen_mirror_window(context.windows, operands);
}

/// `BattleGfxScreenWaitLine`: waits until the picture is drawn down to a
/// line. This port's frame-based renderer applies an effect script's changes
/// to the frame as a whole; there is no mid-frame raster to wait for.
pub fn battle_gfx_screen_wait_line(
    _context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
}

/// `BattleGfxScreenLayout`: asks for another layout of the screen.
pub fn battle_gfx_screen_layout(context: &mut ServicesContext<'_>, operands: &[u8]) {
    context.screen.layout = operand(operands, 0);
}

/// `BattleGfxScreenHoldFighters`: lets the fighters stand still as they are
/// drawn, or go on again.
pub fn battle_gfx_screen_hold_fighters(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.screen.effect_holds_figures = operand(operands, 0) != 0;
}

/// `BattleGfxScreenKeepSprites`: lets the sprites of a frame stay behind those
/// of the next one, or be taken away again.
pub fn battle_gfx_screen_keep_sprites(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.screen.effect_keeps_sprites = operand(operands, 0) != 0;
}

/// `BattleGfxScreenLoadGraphics`: asks for one of the pictures behind the
/// last battle.
pub fn battle_gfx_screen_load_graphics(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.living_scene.picture_wanted = operand(operands, 0);
    context.living_scene.asked = true;
}

fn ask_sound(effect: &mut EffectState, sound: u8, place: u8) {
    effect.sound = sound;
    effect.sound_place = place;
    effect.sound_waits = true;
}

/// `BattleGfxScreenSound`: asks for a sound from the middle.
pub fn battle_gfx_screen_sound(context: &mut ServicesContext<'_>, operands: &[u8]) {
    ask_sound(context.effect, operand(operands, 0), SOUND_MIDDLE);
}

/// `BattleGfxScreenSoundAtPoint`: asks for a sound from where the action's
/// first point is.
pub fn battle_gfx_screen_sound_at_point(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let across = context
        .script
        .action_show
        .points
        .first()
        .map_or(0, |point| i32::from(point.x));
    let place = across.clamp(0, 255) as u8;
    ask_sound(context.effect, operand(operands, 0), place);
}

fn load_colours(context: &mut ServicesContext<'_>, set: u8) {
    context.effect.colour_sets[0] = set;
    context.effect.colour_sets[1] = set;
    let sets = context.effect.colour_sets;
    battle_gfx_load_effect_colours(
        context.screen_colours,
        context.shown_colours,
        &sets,
        context.effect_colours,
    );
}

/// `BattleGfxScreenColors`: loads a set of colours for both of the effect's
/// palettes.
pub fn battle_gfx_screen_colors(context: &mut ServicesContext<'_>, operands: &[u8]) {
    load_colours(context, operand(operands, 0));
}

/// `BattleGfxScreenColorsFromVariable`: the same with the set that a shared
/// variable gives.
pub fn battle_gfx_screen_colors_from_variable(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    const COLOURS: usize = 10;
    let set = context.script.script.variables[COLOURS] as u8;
    load_colours(context, set);
}

/// `BattleGfxScreenColorChange`: starts a change of a run of colours.
pub fn battle_gfx_screen_color_change(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    const WHICH_SLOT: u8 = 0x07;
    const LOWER_HALF: u8 = 0x0F;
    let slot = MOVING_COLOURS - 1 - usize::from(operand(operands, 5) & WHICH_SLOT);
    if let Some(moving) = context.moving_colours.get_mut(slot) {
        *moving = MovingColours {
            kind: operand(operands, 0) >> 4,
            steps: 1,
            parts: operand(operands, 0) & LOWER_HALF,
            first: operand(operands, 1),
            count: operand(operands, 2),
            level: operand(operands, 3),
            end_level: operand(operands, 4),
            step: operand(operands, 5) & !WHICH_SLOT,
            frames: operand(operands, 6) & LOWER_HALF,
            clock: operand(operands, 6) >> 4,
            object: NO_OBJECT,
            ..MovingColours::default()
        };
    }
}

/// `BattleGfxScreenColorsCount`: ends the last four changes of colours when
/// run for the 256th time in an effect.
pub fn battle_gfx_screen_colors_count(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    context.effect.colour_count = context.effect.colour_count.wrapping_add(1);
    if context.effect.colour_count == 0 {
        for moving in context
            .moving_colours
            .iter_mut()
            .skip(BATTLE_MOVES)
            .take(MOVING_COLOURS.saturating_sub(BATTLE_MOVES))
        {
            moving.kind = ColourMove::Rest as u8;
        }
    }
}

/// `BattleGfxScreenHoldColorCycles`: stops the moving colours of the place,
/// or lets them go on.
pub fn battle_gfx_screen_hold_color_cycles(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    context.screen.holds_place_colours = operand(operands, 0) != 0;
}

/// `BattleGfxScreenFightersOtherPalettes`: gives all fighters the sprite
/// palettes four places on, or gives them back their own.
pub fn battle_gfx_screen_fighters_other_palettes(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    const PLACES_ON: u8 = PALETTE_MEMBERS - PALETTE_ENEMIES;
    context.figures.palettes_swapped = !context.figures.palettes_swapped;
    // The original counted the calls up and never counted them back down:
    // the members' glow stayed off until the palettes were exchanged.
    context.figures.other_palettes_count = context.figures.other_palettes_count.wrapping_add(1);
    for picture in context.pictures.iter_mut() {
        if picture.palette != PALETTE_ACTION && picture.palette != PALETTE_ROUND {
            picture.palette ^= PLACES_ON;
        }
    }
}

/// `BattleGfxScreenSwapSpritePalettes`: lets the colours of the fighters'
/// palettes change places with those four places on.
pub fn battle_gfx_screen_swap_sprite_palettes(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    let palettes_swapped = &mut context.figures.palettes_swapped;
    battle_gfx_swap_sprite_palettes(
        context.screen_colours,
        context.shown_colours,
        palettes_swapped,
        context.moving_colours,
        context.scene_marks,
    );
    context.figures.other_palettes_count = 0;
}

/// `BattleGfxScreenClearWindow`: closes or opens the windows on the whole
/// picture.
pub fn battle_gfx_screen_clear_window(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    battle_gfx_fill_windows(context.windows, operand(operands, 0), context.bounds);
}

/// `BattleGfxScreenKeepWindow`: lets a window have the shape of the frame
/// before.
pub fn battle_gfx_screen_keep_window(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let window = usize::from(operand(operands, 0) & 1);
    battle_gfx_repeat_window(context.windows, window, context.bounds);
}

/// `BattleGfxScreenSwayingBeam`: draws a beam from above that sways from side
/// to side.
pub fn battle_gfx_screen_swaying_beam(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let window = usize::from(operand(operands, 0) & 1);
    let action_points = context.script.action_show.points;
    battle_gfx_screen_swing_beam(
        context.windows,
        context.effect,
        window,
        context.bounds,
        &action_points,
    );
}

/// `BattleGfxScreenCurtain`: opens one of the two bars of a cross over the
/// action's first point.
pub fn battle_gfx_screen_curtain(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let action_points = context.script.action_show.points;
    battle_gfx_screen_cross_bar(
        context.windows,
        context.effect,
        operand(operands, 0) != 0,
        context.bounds,
        &action_points,
    );
}

/// `BattleGfxScreenBandHeight`: draws the band across the middle of the
/// picture.
pub fn battle_gfx_screen_band_height(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    battle_gfx_screen_middle_band(
        context.windows,
        context.effect,
        operand(operands, 0) as i8,
        context.bounds,
    );
}

/// `BattleGfxScreenBandWidth`: changes how far that band leaves the sides
/// free.
pub fn battle_gfx_screen_band_width(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    battle_gfx_screen_narrow_band(context.effect, operand(operands, 0) as i8);
}

/// `BattleGfxScreenTriangleOnTargetsFar`: puts a triangle's corners on the
/// action's first three points.
pub fn battle_gfx_screen_triangle_on_targets_far(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let action_points = context.script.action_show.points;
    battle_gfx_screen_keep_points(
        context.effect,
        usize::from(operand(operands, 0) & 1),
        &action_points,
    );
}

/// `BattleGfxScreenPinAtRandom`: pins the layer to a place near a point,
/// another one each time.
pub fn battle_gfx_screen_pin_at_random(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let own_index = context.own_index;
    let frames = context.screen.frames;
    let random = context.random_numbers;
    if let Some(own) = context.scripts.get_mut(own_index) {
        battle_gfx_screen_jitter(
            own,
            Point {
                x: i16::from(operand(operands, 0)),
                y: i16::from(operand(operands, 1)),
            },
            operand(operands, 2),
            random,
            frames,
        );
    }
}

/// `BattleGfxScreenSwingStep`: takes the layer one step on in its bobbing up
/// and down.
pub fn battle_gfx_screen_swing_step(
    context: &mut ServicesContext<'_>,
    _operands: &[u8],
) {
    let own_index = context.own_index;
    if let Some(own) = context.scripts.get_mut(own_index) {
        battle_gfx_screen_sway_down(own, own_index);
    }
}

/// `BattleGfxScreenSwirl`: bends the layer's lines in waves that run with the
/// frames.
pub fn battle_gfx_screen_swirl(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let frames = context.screen.frames;
    let bounds = context.bounds;
    let sines = context.battle_sines;
    battle_gfx_wave_by_frame(
        context.windows,
        context.line_waves,
        bounds,
        context.scripts,
        sines,
        frames,
        operand(operands, 0),
    );
}

/// `BattleGfxScreenSwirlRunning`: the same with waves that run by a count of
/// their own.
pub fn battle_gfx_screen_swirl_running(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let bounds = context.bounds;
    let sines = context.battle_sines;
    battle_gfx_wave_own_clock(
        context.windows,
        context.line_waves,
        bounds,
        context.scripts,
        sines,
        operand(operands, 0),
    );
}

/// `BattleGfxScreenDriftWave`: lets the layer's lines sway while each also
/// drifts by itself.
pub fn battle_gfx_screen_drift_wave(
    context: &mut ServicesContext<'_>,
    operands: &[u8],
) {
    let frames = context.screen.frames;
    let bounds = context.bounds;
    let sines = context.battle_sines;
    battle_gfx_wave_over_lines(
        context.windows,
        context.line_waves,
        bounds,
        frames,
        context.scripts,
        sines,
        operand(operands, 0),
    );
}

/// `BattleGfxScreenStretch`: draws the layer out over the upper lines of the
/// screen, further each time.
pub fn battle_gfx_screen_stretch(context: &mut ServicesContext<'_>) {
    battle_gfx_smear_lines(context.windows, context.line_waves, context.bounds);
}

/// `BattleGfxScatteredByte` used by callers that share the screen's frames.
#[must_use]
pub fn battle_gfx_scattered_for_screen(
    random_numbers: &[u8],
    frames: u8,
    at: u8,
) -> u8 {
    battle_gfx_scattered_byte(random_numbers, frames, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::btlgfx::screen::{BattleScreen, EffectState, LivingScene, ScreenScript};
    use crate::btlgfx::scripts::ActionShow;

    #[test]
    fn service_opcodes_change_screen_sound_and_colour_state() {
        let mut script = ScriptState {
            action_show: ActionShow {
                points: [
                    Point { x: 300, y: 0 },
                    Point::default(),
                    Point::default(),
                    Point::default(),
                    Point::default(),
                    Point::default(),
                ],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script.variables[10] = 1;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].palette = 1;
        pictures[1].palette = PALETTE_ROUND;
        let mut figures = FigureMotionState::default();
        let mut screen = BattleScreen::default();
        let mut effect = EffectState::default();
        let mut windows = BattleWindows::default();
        let mut living_scene = LivingScene::default();
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        let mut scripts = [ScreenScript::default(); 2];
        let mut line_waves = LineWavesState::default();
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        screen_colours[144] = 7;
        shown_colours[144] = 7;
        screen_colours[208] = 8;
        shown_colours[208] = 8;
        let effect_colours = vec![[10, 11, 12], [20, 21, 22]];
        let random_numbers = vec![0u8; 256];
        let battle_sines = vec![0u8; 256];
        let bounds = BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        };
        let mut context = ServicesContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &mut figures,
            screen: &mut screen,
            effect: &mut effect,
            windows: &mut windows,
            living_scene: &mut living_scene,
            moving_colours: &mut moving,
            scripts: &mut scripts,
            own_index: 0,
            line_waves: &mut line_waves,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            effect_colours: &effect_colours,
            random_numbers: &random_numbers,
            battle_sines: &battle_sines,
            bounds,
            scene_marks: 0x02,
        };
        battle_gfx_screen_layout(&mut context, &[4]);
        assert_eq!(context.screen.layout, 4);
        battle_gfx_screen_hold_fighters(&mut context, &[1]);
        assert!(context.screen.effect_holds_figures);
        battle_gfx_screen_keep_sprites(&mut context, &[1]);
        assert!(context.screen.effect_keeps_sprites);
        battle_gfx_screen_load_graphics(&mut context, &[2]);
        assert_eq!(context.living_scene.picture_wanted, 2);
        assert!(context.living_scene.asked);
        battle_gfx_screen_sound(&mut context, &[5]);
        assert_eq!(context.effect.sound, 5);
        assert_eq!(context.effect.sound_place, SOUND_MIDDLE);
        assert!(context.effect.sound_waits);
        battle_gfx_screen_sound_at_point(&mut context, &[6]);
        assert_eq!(context.effect.sound_place, 255);
        battle_gfx_screen_colors_from_variable(&mut context, &[]);
        assert_eq!(context.shown_colours[29], 20);
        assert_eq!(context.screen_colours[31], 22);
        battle_gfx_screen_color_change(&mut context, &[0x54, 1, 2, 3, 4, 0x20, 0x35]);
        let changed = context.moving_colours[MOVING_COLOURS - 1];
        assert_eq!(changed.kind, 5);
        assert_eq!(changed.first, 1);
        assert_eq!(changed.count, 2);
        assert_eq!((changed.level, changed.end_level), (3, 4));
        assert_eq!((changed.step, changed.clock, changed.frames), (0x20, 3, 5));
        assert_eq!(changed.object, NO_OBJECT);
        context.effect.colour_count = 255;
        battle_gfx_screen_colors_count(&mut context, &[]);
        assert_eq!(context.moving_colours[9].kind, ColourMove::Rest as u8);
        battle_gfx_screen_hold_color_cycles(&mut context, &[1]);
        assert!(context.screen.holds_place_colours);
        battle_gfx_screen_fighters_other_palettes(&mut context, &[]);
        assert!(context.figures.palettes_swapped);
        assert_eq!(context.figures.other_palettes_count, 1);
        assert_eq!(context.pictures[0].palette, 5);
        assert_eq!(context.pictures[1].palette, PALETTE_ROUND);
        // A second call gives the palettes back but leaves the count behind.
        battle_gfx_screen_fighters_other_palettes(&mut context, &[]);
        assert!(!context.figures.palettes_swapped);
        assert_eq!(context.figures.other_palettes_count, 2);
        context.figures.palettes_swapped = true;
        battle_gfx_screen_swap_sprite_palettes(&mut context, &[]);
        assert!(!context.figures.palettes_swapped);
        assert_eq!(context.figures.other_palettes_count, 0);
        assert_eq!(context.shown_colours[144], 8);
        assert_eq!(context.shown_colours[208], 7);
        assert_eq!(context.moving_colours[7].first, 64);
    }
}
