//! `screen_script_layers.c`: opcodes of the screen's scripts for how the
//! layers are shown: which there are, how they are mixed, where windows cut
//! them, the mosaic, and single colours.

use crate::btlgfx::screen::{
    WINDOW_JOIN_AND, WINDOW_JOIN_OR, WINDOW_JOIN_XNOR, WINDOW_JOIN_XOR,
    ScreenLookState, edge_nothing, edge_whole, look_take_control, look_take_math,
    look_take_tint, look_take_windows,
};
use crate::scene::video::FIELD_LAYERS;
use crate::video::picture::{LAYER_1, LAYER_3, LAYER_SPRITES, SHOW_1, SHOW_2, SHOW_3};

pub const NSHVC_WIN_OR: u8 = WINDOW_JOIN_OR;
pub const NSHVC_WIN_AND: u8 = WINDOW_JOIN_AND;
pub const NSHVC_WIN_XOR: u8 = WINDOW_JOIN_XOR;
pub const NSHVC_WIN_XNOR: u8 = WINDOW_JOIN_XNOR;

/// The look state and colour arrays that the layer opcodes change.
pub struct LayerScriptContext<'a> {
    pub look: &'a mut ScreenLookState,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
}

fn operand(operands: &[u8], at: usize) -> u8 {
    operands.get(at).copied().unwrap_or(0)
}

fn allowed(look: &ScreenLookState, layers: u8) -> u8 {
    layers & look.look_layers_allowed
}

fn set_colour(context: &mut LayerScriptContext<'_>, number: u8, meant: u16, shown: u16) {
    let index = usize::from(number);
    context.screen_colours[index] = meant;
    context.shown_colours[index] = shown;
}

/// `BattleGfxScreenCopyColor`: gives one colour the value of another.
pub fn battle_gfx_screen_copy_color(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    let source = usize::from(operand(operands, 0));
    let meant = context.screen_colours[source];
    let shown = context.shown_colours[source];
    set_colour(context, operand(operands, 1), meant, shown);
}

/// `BattleGfxScreenBackdropColor`: sets the colour where no layer has a dot.
pub fn battle_gfx_screen_backdrop_color(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    let colour = u16::from(operand(operands, 0)) | (u16::from(operand(operands, 1)) << 8);
    set_colour(context, 0, colour, colour);
}

/// `BattleGfxScreenLayerMask`: says which layers the opcodes behind may
/// switch on.
pub fn battle_gfx_screen_layer_mask(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    context.look.look_layers_allowed = operand(operands, 0);
}

/// `BattleGfxScreenMainLayers`: sets the layers that are seen.
pub fn battle_gfx_screen_main_layers(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    let layers = allowed(context.look, operand(operands, 0));
    context.look.battle_look.main = layers;
}

/// `BattleGfxScreenMode`: sets whether the effect's layer lies over
/// everything else.
pub fn battle_gfx_screen_mode(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    const IN_FRONT: u8 = 0x08;
    context.look.battle_look.layer_3_front = operand(operands, 0) & IN_FRONT != 0;
}

/// `BattleGfxScreenMosaicStep`: makes the blocks of the mosaic larger or
/// smaller.
pub fn battle_gfx_screen_mosaic_step(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    const SMALLER: u8 = 0x80;
    const LARGEST: i32 = 15;
    let value = operand(operands, 0);
    let change = i32::from(value & 0x0F);
    let size = i32::from(context.look.battle_look.mosaic)
        + if value & SMALLER != 0 { -change } else { change };
    context.look.battle_look.mosaic = size.clamp(0, LARGEST) as u8;
    context.look.battle_look.mosaic_layers =
        (value >> 4) & (SHOW_1 | SHOW_2 | SHOW_3);
}

/// `BattleGfxScreenLayersAndMath`: sets the sub screen's layers and what
/// is mixed.
pub fn battle_gfx_screen_layers_and_math(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    context.look.battle_look.sub = operand(operands, 0);
    look_take_control(&mut context.look.battle_look, operand(operands, 1));
    let math = allowed(context.look, operand(operands, 2));
    look_take_math(&mut context.look.battle_look, math);
}

/// `BattleGfxScreenMathControl`: sets where the mixing is done.
pub fn battle_gfx_screen_math_control(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    look_take_control(&mut context.look.battle_look, operand(operands, 0));
}

/// `BattleGfxScreenMathLayers`: sets the layers that are mixed.
pub fn battle_gfx_screen_math_layers(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    let math = allowed(context.look, operand(operands, 0));
    look_take_math(&mut context.look.battle_look, math);
}

/// `BattleGfxScreenFixedColor`: sets the fixed colour or changes its
/// strength.
pub fn battle_gfx_screen_fixed_color(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    const STRONGEST: i32 = 31;
    let change = i32::from(operand(operands, 1) as i8);
    if change == 0 {
        look_take_tint(&mut context.look.battle_look, operand(operands, 0));
        return;
    }
    let strength = i32::from(context.look.battle_look.tint.strength) + change;
    context.look.battle_look.tint.strength = strength.clamp(0, STRONGEST) as u8;
}

/// `BattleGfxScreenWindowsBg12`: sets what the windows do to layers 1
/// and 2.
pub fn battle_gfx_screen_windows_bg12(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    const LAYER_1_BY_SECOND: u8 = 0x08;
    let value = operand(operands, 0);
    let edge = if value & LAYER_1_BY_SECOND != 0 {
        edge_nothing()
    } else {
        edge_whole()
    };
    context.look.battle_look.rest = [edge; 2];
    look_take_windows(&mut context.look.battle_look, LAYER_1, value);
}

/// `BattleGfxScreenWindowsBg34`: sets what the windows do to the effect's
/// layer.
pub fn battle_gfx_screen_windows_bg34(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    look_take_windows(&mut context.look.battle_look, LAYER_3, operand(operands, 0));
}

/// `BattleGfxScreenWindowsSprites`: sets what the windows do to the sprites
/// and to the mixing.
pub fn battle_gfx_screen_windows_sprites(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    look_take_windows(
        &mut context.look.battle_look,
        LAYER_SPRITES,
        operand(operands, 0),
    );
}

fn join_windows(
    context: &mut LayerScriptContext<'_>,
    first_layer: usize,
    layers: usize,
    ways: u8,
) {
    const JOINS: [u8; 4] = [
        NSHVC_WIN_OR,
        NSHVC_WIN_AND,
        NSHVC_WIN_XOR,
        NSHVC_WIN_XNOR,
    ];
    for n in 0..layers {
        let way = (ways >> (2 * n)) & 3;
        if let Some(slot) = context.look.battle_look.window_join.get_mut(first_layer + n) {
            *slot = JOINS[usize::from(way)];
        }
    }
}

/// `BattleGfxScreenWindowLogic`: sets how the two windows are joined on the
/// layers.
pub fn battle_gfx_screen_window_logic(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    const SECOND_IS_EMPTY: u8 = 0x80;
    const LAYER_3_LAST_WAY: u8 = 0x30;
    let value = operand(operands, 0);
    let second_empty = value & SECOND_IS_EMPTY != 0;
    if !second_empty && (value & LAYER_3_LAST_WAY) == LAYER_3_LAST_WAY {
        context.look.battle_look.rest[0] = edge_nothing();
    } else {
        context.look.battle_look.rest[0] = edge_whole();
    }
    if second_empty {
        context.look.battle_look.rest[1] = edge_nothing();
    }
    join_windows(context, LAYER_1, FIELD_LAYERS, value);
}

/// `BattleGfxScreenWindowLogicSprites`: sets how the windows are joined on
/// the sprites and the mixing.
pub fn battle_gfx_screen_window_logic_sprites(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    join_windows(context, LAYER_SPRITES, 2, operand(operands, 0));
}

/// `BattleGfxScreenSubLayers`: sets the layers of the second screen, which
/// are mixed in.
pub fn battle_gfx_screen_sub_layers(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    context.look.battle_look.sub = allowed(context.look, operand(operands, 0));
}

/// `BattleGfxScreenMainWindowLayers`: sets on which layers of the main
/// screen windows act.
pub fn battle_gfx_screen_main_window_layers(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    context.look.battle_look.window_main = allowed(context.look, operand(operands, 0));
}

/// `BattleGfxScreenSubWindowLayers`: sets the layers of the sub screen that
/// the windows cut.
pub fn battle_gfx_screen_sub_window_layers(
    context: &mut LayerScriptContext<'_>,
    operands: &[u8],
) {
    let layers = allowed(context.look, operand(operands, 0));
    context.look.battle_look.window_sub = layers;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::picture::{
        WINDOW_WIN1, WINDOW_WIN1_INVERT, WINDOW_WIN2, WINDOW_WIN2_INVERT,
    };

    fn context<'a>(
        look: &'a mut ScreenLookState,
        screen: &'a mut [u16; 256],
        shown: &'a mut [u16; 256],
    ) -> LayerScriptContext<'a> {
        LayerScriptContext {
            look,
            screen_colours: screen,
            shown_colours: shown,
        }
    }

    #[test]
    fn layer_colours_modes_and_mixing_opcodes_work() {
        let mut look = ScreenLookState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        screen[4] = 0x1234;
        shown[4] = 0x5678;
        let mut context = context(&mut look, &mut screen, &mut shown);
        battle_gfx_screen_copy_color(&mut context, &[4, 5]);
        assert_eq!(context.screen_colours[5], 0x1234);
        assert_eq!(context.shown_colours[5], 0x5678);
        battle_gfx_screen_backdrop_color(&mut context, &[0x7F, 0x7F]);
        assert_eq!(context.screen_colours[0], 0x7F7F);
        battle_gfx_screen_layer_mask(&mut context, &[0b0000_0101]);
        assert_eq!(context.look.look_layers_allowed, 0b101);
        battle_gfx_screen_main_layers(&mut context, &[0xFF]);
        assert_eq!(context.look.battle_look.main, 0b101);
        battle_gfx_screen_mode(&mut context, &[0x08]);
        assert!(context.look.battle_look.layer_3_front);
        battle_gfx_screen_mosaic_step(&mut context, &[0x30]);
        assert_eq!(context.look.battle_look.mosaic, 0);
        assert_eq!(context.look.battle_look.mosaic_layers, 3);
        battle_gfx_screen_mosaic_step(&mut context, &[0x37]);
        assert_eq!(context.look.battle_look.mosaic, 7);
        battle_gfx_screen_mosaic_step(&mut context, &[0x89]);
        assert_eq!(context.look.battle_look.mosaic, 0);
        battle_gfx_screen_layers_and_math(&mut context, &[0x02, 0x9A, 0x3F]);
        assert_eq!(context.look.battle_look.sub, 0x02);
        assert!(context.look.battle_look.with_sub);
        assert_eq!(context.look.battle_look.math_layers, 0b101);
        assert_eq!(context.look.battle_look.unmixed, crate::video::lines::ColourRegion::Outside);
        assert_eq!(context.look.battle_look.black, crate::video::lines::ColourRegion::Inside);
        assert!(!context.look.battle_look.half);
        assert!(!context.look.battle_look.subtract);
        battle_gfx_screen_fixed_color(&mut context, &[0xE3, 0]);
        assert_eq!(context.look.battle_look.tint.parts, 7);
        assert_eq!(context.look.battle_look.tint.strength, 3);
        battle_gfx_screen_fixed_color(&mut context, &[0, 10]);
        assert_eq!(context.look.battle_look.tint.strength, 13);
        battle_gfx_screen_fixed_color(&mut context, &[0, 0xF0]);
        assert_eq!(context.look.battle_look.tint.strength, 0);
    }

    #[test]
    fn window_use_and_joins_follow_the_opcodes() {
        let mut look = ScreenLookState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut context = context(&mut look, &mut screen, &mut shown);
        battle_gfx_screen_layer_mask(&mut context, &[0xFF]);
        battle_gfx_screen_windows_bg12(&mut context, &[0x22]);
        assert_eq!(context.look.battle_look.window_use[0], WINDOW_WIN1);
        assert_eq!(context.look.battle_look.window_use[1], WINDOW_WIN1);
        assert_eq!(
            context.look.battle_look.rest[0].left,
            crate::video::picture::PICTURE_LEFT as f32
        );
        battle_gfx_screen_windows_bg12(&mut context, &[0x2B]);
        assert_eq!(
            context.look.battle_look.window_use[0],
            WINDOW_WIN1 | WINDOW_WIN1_INVERT | WINDOW_WIN2
        );
        assert_eq!(context.look.battle_look.window_use[1], WINDOW_WIN1);
        assert_eq!(context.look.battle_look.rest[0].left, 0.0);
        battle_gfx_screen_windows_bg34(&mut context, &[0x48]);
        assert_eq!(context.look.battle_look.window_use[2], WINDOW_WIN2);
        assert_eq!(context.look.battle_look.window_use[3], WINDOW_WIN2_INVERT);
        battle_gfx_screen_windows_sprites(&mut context, &[0x84]);
        assert_eq!(context.look.battle_look.window_use[4], WINDOW_WIN2_INVERT);
        assert_eq!(context.look.battle_look.window_use[5], WINDOW_WIN2);
        battle_gfx_screen_window_logic(&mut context, &[0x30]);
        assert_eq!(context.look.battle_look.rest[0].left, 0.0);
        assert_eq!(context.look.battle_look.window_join[0], NSHVC_WIN_OR);
        assert_eq!(context.look.battle_look.window_join[1], NSHVC_WIN_OR);
        assert_eq!(context.look.battle_look.window_join[2], NSHVC_WIN_XNOR);
        battle_gfx_screen_window_logic(&mut context, &[0xE4]);
        assert_eq!(context.look.battle_look.rest[1].left, 0.0);
        assert_eq!(context.look.battle_look.window_join[0], NSHVC_WIN_OR);
        assert_eq!(context.look.battle_look.window_join[1], NSHVC_WIN_AND);
        assert_eq!(context.look.battle_look.window_join[2], NSHVC_WIN_XOR);
        battle_gfx_screen_window_logic_sprites(&mut context, &[0x09]);
        assert_eq!(context.look.battle_look.window_join[4], NSHVC_WIN_AND);
        assert_eq!(context.look.battle_look.window_join[5], NSHVC_WIN_XOR);
        battle_gfx_screen_sub_window_layers(&mut context, &[0x0F]);
        assert_eq!(context.look.battle_look.window_sub, 0x0F);
    }
}
