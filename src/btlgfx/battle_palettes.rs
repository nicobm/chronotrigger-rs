//! `battle_palettes.c`: changes to whole lines of colours during a battle,
//! and holding the place's moving colours.

use crate::data::tables::field::ColourMove;

const LINE: usize = 16;
const THREE_LINES: usize = 3 * LINE;
const WHITE: u16 = 0x7FFF;
const LOWER_LINES: usize = 2 * LINE;
const UPPER_LINES: usize = 5 * LINE;
const SCENE_MOVES: usize = 3;
const LINES_APART: u8 = (UPPER_LINES - LOWER_LINES) as u8;
pub const SPRITE_COLOURS: usize = 128;
pub const EVENT_COLOUR_MOVES: usize = 8;
pub const BATTLE_MOVES: usize = EVENT_COLOUR_MOVES;
pub const FLASH_MOVE: usize = BATTLE_MOVES;
pub const FADE_MOVE: usize = BATTLE_MOVES + 2;
pub const MOVING_COLOURS: usize = 12;
pub const PLACE_COLOUR_RECORDS: usize = 8;
pub const SCENE_KEEPS_COLOUR_MOVES: u8 = 0x02;

/// `MovingColours` (`field/field_colours.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovingColours {
    pub kind: u8,
    pub steps: u8,
    pub first: u8,
    pub count: u8,
    pub step: u8,
    pub clock: u8,
    pub frames: u8,
    pub level_fixed: bool,
    pub parts: u8,
    pub level: u8,
    pub end_level: u8,
    pub pictures: u16,
    pub list: u16,
    pub object: u8,
}

fn exchange(colours: &mut [u16; 256], one: usize, other: usize) {
    for n in 0..THREE_LINES {
        colours.swap(one + n, other + n);
    }
}

/// `BattleGfxSwapSpritePalettes`: exchanges sprites' colour lines 1 to 3
/// with 5 to 7.
pub fn battle_gfx_swap_sprite_palettes(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    palettes_swapped: &mut bool,
    moving_colours: &mut [MovingColours; MOVING_COLOURS],
    scene_marks: u8,
) {
    const FIRST: usize = SPRITE_COLOURS + LINE;
    const OTHER: usize = SPRITE_COLOURS + 5 * LINE;
    const SPRITES_MOVE: usize = 7;
    const FOUR_LINES: u8 = 4 * LINE as u8;
    *palettes_swapped = false;
    if scene_marks & SCENE_KEEPS_COLOUR_MOVES != 0
        && let Some(moving) = moving_colours.get_mut(SPRITES_MOVE)
    {
        moving.first ^= FOUR_LINES;
    }
    exchange(shown_colours, FIRST, OTHER);
    exchange(screen_colours, FIRST, OTHER);
}

fn make_white(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    first: usize,
    count: usize,
) {
    for n in first..first + count {
        if let (Some(screen), Some(shown)) =
            (screen_colours.get_mut(n), shown_colours.get_mut(n))
        {
            *screen = WHITE;
            *shown = WHITE;
        }
    }
}

/// `BattleGfxWhiteScene`: makes the place's lines 2 to 7 and the sprites'
/// lines 1 to 3 white.
pub fn battle_gfx_white_scene(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
) {
    make_white(screen_colours, shown_colours, LOWER_LINES, 2 * THREE_LINES);
    make_white(screen_colours, shown_colours, SPRITE_COLOURS + LINE, THREE_LINES);
}

/// `BattleGfxWhiteUpperSprites`: makes the sprites' lines 5 to 7 white.
pub fn battle_gfx_white_upper_sprites(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
) {
    make_white(screen_colours, shown_colours, SPRITE_COLOURS + 5 * LINE, THREE_LINES);
}

fn note_scene_moves(kept_colour_kinds: &mut [u8; PLACE_COLOUR_RECORDS], first: usize, kind: ColourMove) {
    for n in first..first + SCENE_MOVES {
        if let Some(slot) = kept_colour_kinds.get_mut(n) {
            *slot = kind as u8;
        }
    }
}

/// `BattleGfxMoveScenePalettes`: moves the place's lines 2 to 4 up to 5
/// to 7, leaving black behind.
pub fn battle_gfx_move_scene_palettes(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    moving_colours: &mut [MovingColours; MOVING_COLOURS],
    kept_colour_kinds: &mut [u8; PLACE_COLOUR_RECORDS],
    waves_off: &mut bool,
    place_colours_held: &mut bool,
) {
    for n in 0..THREE_LINES {
        let source = screen_colours[LOWER_LINES + n];
        screen_colours[UPPER_LINES + n] = source;
        shown_colours[UPPER_LINES + n] = source;
        screen_colours[LOWER_LINES + n] = 0;
        shown_colours[LOWER_LINES + n] = 0;
    }
    for n in 0..SCENE_MOVES {
        if let Some(source) = moving_colours.get(SCENE_MOVES + n).copied()
            && let Some(slot) = moving_colours.get_mut(n)
        {
            *slot = source;
            slot.first = slot.first.wrapping_add(LINES_APART);
            slot.kind = ColourMove::TurnRight as u8;
        }
    }
    note_scene_moves(kept_colour_kinds, 0, ColourMove::TurnRight);
    note_scene_moves(kept_colour_kinds, SCENE_MOVES, ColourMove::Rest);
    *waves_off = false;
    *place_colours_held = true;
}

/// `BattleGfxLoadScenePalettes`: gives the place's lines 2 to 4 the colours
/// of the last battle's other picture.
pub fn battle_gfx_load_scene_palettes(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    moving_colours: &mut [MovingColours; MOVING_COLOURS],
    kept_colour_kinds: &mut [u8; PLACE_COLOUR_RECORDS],
    scene_other_colours: &[u16; THREE_LINES],
    waves_off: &mut bool,
    place_colours_held: &mut bool,
) {
    *waves_off = true;
    for (n, &colour) in scene_other_colours.iter().enumerate() {
        screen_colours[LOWER_LINES + n] = colour;
        shown_colours[LOWER_LINES + n] = colour;
    }
    for n in 0..SCENE_MOVES {
        if let Some(source) = moving_colours.get(n).copied()
            && let Some(slot) = moving_colours.get_mut(SCENE_MOVES + n)
        {
            let mut moving = source;
            moving.first = moving.first.wrapping_sub(LINES_APART);
            moving.clock = 0;
            moving.frames = 1;
            moving.level_fixed = false;
            moving.kind = ColourMove::TurnRight as u8;
            *slot = moving;
        }
    }
    note_scene_moves(kept_colour_kinds, SCENE_MOVES, ColourMove::TurnRight);
    *place_colours_held = true;
}

/// `BattleGfxNotePaletteStates`: notes the kinds of the place's moving
/// colours.
pub fn battle_gfx_note_palette_states(
    moving_colours: &[MovingColours; MOVING_COLOURS],
    kept_colour_kinds: &mut [u8; PLACE_COLOUR_RECORDS],
) {
    for n in 0..PLACE_COLOUR_RECORDS {
        kept_colour_kinds[n] = moving_colours[n].kind;
    }
}

/// `BattleGfxHoldPaletteAnimations`: holds moving colours while an effect
/// asks for it.
pub fn battle_gfx_hold_palette_animations(
    moving_colours: &mut [MovingColours; MOVING_COLOURS],
    kept_colour_kinds: &mut [u8; PLACE_COLOUR_RECORDS],
    holds_place_colours: bool,
    place_colours_held: &mut bool,
) {
    if holds_place_colours == *place_colours_held {
        return;
    }
    *place_colours_held = holds_place_colours;
    if !holds_place_colours {
        for (moving, kept) in moving_colours
            .iter_mut()
            .take(PLACE_COLOUR_RECORDS)
            .zip(kept_colour_kinds.iter().copied())
        {
            moving.kind = kept;
        }
        return;
    }
    battle_gfx_note_palette_states(moving_colours, kept_colour_kinds);
    for moving in moving_colours.iter_mut().take(PLACE_COLOUR_RECORDS) {
        if moving.kind == ColourMove::InOrder as u8 || moving.kind >= ColourMove::ByList as u8 {
            moving.kind = ColourMove::Rest as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swapping_white_and_moving_scene_lines() {
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        for (index, slot) in shown.iter_mut().enumerate() {
            *slot = index as u16;
        }
        for (index, slot) in screen.iter_mut().enumerate() {
            *slot = index as u16;
        }
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        moving[7].first = 0;
        let mut swapped = true;
        battle_gfx_swap_sprite_palettes(
            &mut screen,
            &mut shown,
            &mut swapped,
            &mut moving,
            SCENE_KEEPS_COLOUR_MOVES,
        );
        assert!(!swapped);
        assert_eq!(moving[7].first, 64);
        assert_eq!(shown[144], 208);
        assert_eq!(screen[144], 208);
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        battle_gfx_white_scene(&mut screen, &mut shown);
        assert_eq!(screen[32], WHITE);
        assert_eq!(shown[32], WHITE);
        assert_eq!(shown[127], WHITE);
        assert_eq!(shown[144], WHITE);
        assert_eq!(shown[191], WHITE);
        battle_gfx_white_upper_sprites(&mut screen, &mut shown);
        assert_eq!(shown[208], WHITE);
        assert_eq!(shown[255], WHITE);
    }

    #[test]
    fn scene_palette_moves_and_holds() {
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        for n in 0..THREE_LINES {
            screen[LOWER_LINES + n] = 100 + n as u16;
            shown[LOWER_LINES + n] = 200 + n as u16;
        }
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        moving[3].first = 32;
        moving[3].kind = ColourMove::TurnLeft as u8;
        let mut kept = [0u8; PLACE_COLOUR_RECORDS];
        let mut waves_off = true;
        let mut held = false;
        battle_gfx_move_scene_palettes(
            &mut screen,
            &mut shown,
            &mut moving,
            &mut kept,
            &mut waves_off,
            &mut held,
        );
        assert_eq!(screen[UPPER_LINES], 100);
        assert_eq!(shown[UPPER_LINES], 100);
        assert_eq!(screen[LOWER_LINES], 0);
        assert_eq!(moving[0].first, 32 + LINES_APART);
        assert_eq!(moving[0].kind, ColourMove::TurnRight as u8);
        assert_eq!(kept[0], ColourMove::TurnRight as u8);
        assert_eq!(kept[3], ColourMove::Rest as u8);
        assert!(!waves_off);
        assert!(held);

        let other = [7u16; THREE_LINES];
        let mut waves_off = false;
        let mut held = false;
        battle_gfx_load_scene_palettes(
            &mut screen,
            &mut shown,
            &mut moving,
            &mut kept,
            &other,
            &mut waves_off,
            &mut held,
        );
        assert!(waves_off);
        assert_eq!(screen[LOWER_LINES], 7);
        assert_eq!(shown[LOWER_LINES + 2], 7);
        assert_eq!(moving[3].first, 32);
        assert_eq!(moving[3].frames, 1);
        assert_eq!(kept[3], ColourMove::TurnRight as u8);
        assert!(held);

        moving[0].kind = ColourMove::ByList as u8;
        moving[1].kind = ColourMove::Darken as u8;
        kept = [0; PLACE_COLOUR_RECORDS];
        battle_gfx_note_palette_states(&moving, &mut kept);
        battle_gfx_hold_palette_animations(&mut moving, &mut kept, false, &mut held);
        assert!(!held);
        assert_eq!(moving[0].kind, ColourMove::ByList as u8);
        assert_eq!(moving[1].kind, ColourMove::Darken as u8);
        battle_gfx_hold_palette_animations(&mut moving, &mut kept, true, &mut held);
        assert!(held);
        assert_eq!(moving[0].kind, ColourMove::Rest as u8);
        assert_eq!(moving[1].kind, ColourMove::Darken as u8);
        assert_eq!(kept[1], ColourMove::Darken as u8);
    }
}
