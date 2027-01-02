//! `screen_lines.c`: what changes from line to line in the picture of a place:
//! the dialogue window, and the waves that bend layers 2 and 3.

use crate::field::dialogue_shades::field_dialogue_shade;
use crate::field::field_video::FieldVideo;
use crate::field::field_view::field_layer_slide_y;
use crate::field::{
    field_tint_colour, Dialogue, FieldEffect, FieldMap, FieldScreen, DIALOGUE_BOTTOM,
    DIALOGUE_LINES, FIELD_DIALOGUE_ROWS, FIELD_LAYERS, LAYER_1, LAYER_2, LAYER_3, Tint,
};
use crate::video::lines::{
    LINE_BLEND_LAYERS, LINE_FIXED, LINE_HALF, LINE_MAIN, LINE_SCROLL_X, LINE_SCROLL_X_SUB,
    LINE_SCROLL_Y, LINE_SPRITES_MAIN, LINE_SPRITES_SUB, LINE_SUB, LINE_SUBTRACT, LINE_USE_FIXED,
};
use crate::video::picture::{Picture, SCREEN_WIDTH, SHOW_1};
use crate::video::view::View;

#[derive(Clone, Copy)]
struct LineRange {
    first: i32,
    end: i32,
}

fn window_lines(dialogue: &Dialogue) -> LineRange {
    const TOP_MIDDLE: i32 = 48;
    const BOTTOM_MIDDLE: i32 = 171;
    let middle = if dialogue.place == DIALOGUE_BOTTOM {
        BOTTOM_MIDDLE
    } else {
        TOP_MIDDLE
    };
    if !dialogue.is_open() {
        return LineRange { first: 0, end: 0 };
    }
    LineRange {
        first: middle - i32::from(dialogue.open_lines),
        end: middle + i32::from(dialogue.open_lines),
    }
}

fn middle_of(picture: &mut Picture, view: &View, field: u32) {
    let first = picture.first_line(view);
    let last = picture.last_line(view);
    let mut values = Vec::new();
    {
        let middle = picture.lines_tall(field);
        for line in first..=last {
            values.push(middle.get(line).unwrap_or(0));
        }
    }
    let mut sides = picture.lines_beside(field);
    for (offset, value) in values.into_iter().enumerate() {
        sides.set(first + offset as i32, value);
    }
}

fn lines_are(picture: &mut Picture, view: &View, lines: LineRange, field: u32, value: i32) {
    middle_of(picture, view, field);
    let mut middle = picture.lines_tall(field);
    for line in lines.first..lines.end {
        middle.set(line, value);
    }
}

/// `FieldDialogueLinesAre`: sets a line field over the window's lines.
pub fn field_dialogue_lines_are(
    picture: &mut Picture,
    view: &View,
    dialogue: &Dialogue,
    field: u32,
    value: i32,
) {
    let lines = window_lines(dialogue);
    if lines.first < lines.end {
        lines_are(picture, view, lines, field, value);
    }
}

fn show_rows(picture: &mut Picture, view: &View, lines: LineRange, layer: usize, line: i32) {
    const TILE: i32 = 8;
    let layer = layer as u32;
    lines_are(picture, view, lines, LINE_SCROLL_X + layer, 0);
    lines_are(picture, view, lines, LINE_SCROLL_X_SUB + layer, 0);
    lines_are(
        picture,
        view,
        lines,
        LINE_SCROLL_Y + layer,
        FIELD_DIALOGUE_ROWS as i32 * TILE - line - 1,
    );
}

fn show_layers(picture: &mut Picture, view: &View, lines: LineRange, dialogue: &Dialogue) {
    const EDGE_LINES: i32 = 10;
    let edge = if i32::from(dialogue.open_lines) > EDGE_LINES {
        EDGE_LINES
    } else {
        i32::from(dialogue.open_lines) - 1
    };
    for layer in LAYER_1..FIELD_LAYERS {
        let layer_u32 = layer as u32;
        lines_are(
            picture,
            view,
            lines,
            LINE_MAIN + layer_u32,
            i32::from(layer == LAYER_1),
        );
        lines_are(picture, view, lines, LINE_SUB + layer_u32, 0);
    }
    lines_are(picture, view, lines, LINE_SPRITES_MAIN, 0);
    lines_are(picture, view, lines, LINE_SPRITES_SUB, 0);
    let mut letters = picture.lines_tall(LINE_MAIN + LAYER_3 as u32);
    for line in lines.first + edge..lines.end - edge {
        letters.set(line, 1);
    }
}

fn show_shades(picture: &mut Picture, view: &View, lines: LineRange, dialogue: &Dialogue) {
    middle_of(picture, view, LINE_FIXED);
    middle_of(picture, view, LINE_SUBTRACT);
    let mut shades = Vec::new();
    for line in lines.first..lines.end {
        shades.push((line, field_dialogue_shade(dialogue, line - lines.first)));
    }
    {
        let mut grey = picture.lines_tall(LINE_FIXED);
        for (line, shade) in &shades {
            grey.set(
                *line,
                i32::from(field_tint_colour(Tint {
                    parts: 7,
                    strength: shade.strength,
                })),
            );
        }
    }
    {
        let mut subtract = picture.lines_tall(LINE_SUBTRACT);
        for (line, shade) in &shades {
            subtract.set(*line, i32::from(shade.subtract));
        }
    }
    lines_are(picture, view, lines, LINE_BLEND_LAYERS, i32::from(SHOW_1));
    lines_are(picture, view, lines, LINE_HALF, 0);
    lines_are(picture, view, lines, LINE_USE_FIXED, 1);
}

fn show_window(picture: &mut Picture, view: &View, dialogue: &Dialogue) {
    const FRAME_FROM_TOP: i32 = 8;
    const LETTERS_FROM_TOP: i32 = 14;
    const FRAME_FROM_BOTTOM: i32 = 131;
    const LETTERS_FROM_BOTTOM: i32 = 137;
    let lines = window_lines(dialogue);
    let at_foot = dialogue.place == DIALOGUE_BOTTOM;
    if lines.first == lines.end {
        return;
    }
    picture.middle(0, SCREEN_WIDTH as i32 - 1);
    show_rows(
        picture,
        view,
        lines,
        LAYER_1,
        if at_foot { FRAME_FROM_BOTTOM } else { FRAME_FROM_TOP },
    );
    show_rows(
        picture,
        view,
        lines,
        LAYER_3,
        if at_foot {
            LETTERS_FROM_BOTTOM
        } else {
            LETTERS_FROM_TOP
        },
    );
    show_layers(picture, view, lines, dialogue);
    show_shades(picture, view, lines, dialogue);
}

fn bend(
    picture: &mut Picture,
    view: &View,
    field_map: &FieldMap,
    video: &FieldVideo,
    field_screen: &FieldScreen,
    field_effect: &FieldEffect,
    layer: usize,
) {
    const FULL_TURN: f32 = std::f32::consts::TAU;
    const REACH: f32 = 6.0;
    const FRAMES_A_TURN: f32 = 64.0;
    const LINES_A_TURN: f32 = 16.0;
    const PARTS: f32 = 256.0;
    let _ = field_effect;
    // The original's shared wave table always used layer 3's place, even
    // when only layer 2 waved.
    let as_layer = LAYER_3;
    let turned = (f32::from(field_screen.wave_line) / FRAMES_A_TURN)
        - (field_layer_slide_y(video, field_map, as_layer) as f32 / LINES_A_TURN);
    let first = picture.first_line(view);
    let last = picture.last_line(view);
    let scroll_x = picture.layer[as_layer].scroll_x;
    let mut dots = Vec::new();
    let mut parts = Vec::new();
    let mut carry: u32 = 0;
    for line in first..=last {
        let across = REACH
            * (FULL_TURN * (turned + line as f32 / LINES_A_TURN)).sin();
        let whole = across.floor();
        // The original's 16-bit sum of the sine offset and the scroll
        // position carried over to the next line without being cleared.
        let offset = whole as i16 as u16;
        let sum = u32::from(scroll_x as u16) + u32::from(offset) + carry;
        carry = u32::from(sum > 0xFFFF);
        dots.push((line, (sum as u16 as i16) as i32));
        parts.push((
            line,
            ((across - whole) * PARTS).min(PARTS - 1.0) as i32,
        ));
    }
    {
        let mut lines = picture.lines_tall(LINE_SCROLL_X + layer as u32);
        for (line, value) in dots {
            lines.set(line, value);
        }
    }
    {
        let mut lines = picture.lines_tall(LINE_SCROLL_X_SUB + layer as u32);
        for (line, value) in parts {
            lines.set(line, value);
        }
    }
}

/// `FieldWavesStep`: moves the wave on while there are waves.
pub fn field_waves_step(field_screen: &mut FieldScreen) {
    if field_screen.waves[LAYER_2] || field_screen.waves[LAYER_3] {
        field_screen.wave_line = field_screen.wave_line.wrapping_add(1);
    }
}

/// `FieldLinesShow`: all that the place changes from line to line.
#[allow(clippy::too_many_arguments)]
pub fn field_lines_show(
    battle: bool,
    dialogue: &Dialogue,
    field_screen: &FieldScreen,
    field_effect: &FieldEffect,
    field_map: &FieldMap,
    video: &FieldVideo,
    picture: &mut Picture,
    view: &View,
) {
    for layer in LAYER_2..=LAYER_3 {
        if field_screen.waves[layer] {
            bend(picture, view, field_map, video, field_screen, field_effect, layer);
        }
    }
    if battle {
        return;
    }
    if picture.sub == 0 {
        picture.math_with_sub = false;
        picture.math_half = false;
    }
    show_window(picture, view, dialogue);
}

const _: () = {
    let _ = DIALOGUE_LINES;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::{Dialogue, FieldMap, FieldScreen, MapLayer, DIALOGUE_TOP};
    use crate::video::picture::{Picture, VideoResources};

    #[test]
    fn dialogue_line_fields_and_waves_are_set() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut picture = Picture::new();
        let view = View::default();
        let dialogue = Dialogue {
            place: DIALOGUE_TOP,
            open_lines: 10,
            ..Dialogue::default()
        };
        field_dialogue_lines_are(
            &mut picture,
            &view,
            &dialogue,
            LINE_HALF,
            1,
        );
        assert_eq!(picture.lines(LINE_HALF).get(48), Some(1));
        assert_eq!(picture.lines(LINE_HALF).get(30), Some(0));
        let map = FieldMap {
            layers: [MapLayer {
                columns: 64,
                rows: 64,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let mut screen = FieldScreen::default();
        screen.waves[LAYER_2] = true;
        field_waves_step(&mut screen);
        assert_eq!(screen.wave_line, 1);
        let layer1 = map.clone();
        picture.layer[LAYER_1].scroll_x = 100;
        picture.layer[LAYER_2].scroll_x = 100;
        let effect = FieldEffect::default();
        field_lines_show(
            false,
            &dialogue,
            &screen,
            &effect,
            &layer1,
            &video,
            &mut picture,
            &view,
        );
        assert_eq!(picture.middle_left, 0);
        assert_eq!(picture.middle_right, 255);
        assert_eq!(
            picture.lines(LINE_SCROLL_X + LAYER_2 as u32).get(0),
            Some(0)
        );
        assert_eq!(picture.lines(LINE_MAIN).get(40), Some(1));
        assert_eq!(picture.lines(LINE_MAIN + LAYER_3 as u32).get(47), Some(1));
        let mut waves = FieldScreen::default();
        waves.waves[LAYER_2] = true;
        picture.layer[LAYER_1].scroll_x = 100;
        video.slide_y = 0;
        field_lines_show(
            true,
            &dialogue,
            &waves,
            &effect,
            &layer1,
            &video,
            &mut picture,
            &view,
        );
        assert_eq!(picture.lines(LINE_SCROLL_X + LAYER_2 as u32).get(4), Some(6));
        // With layer 3's scroll at 100 the wave follows layer 3, and a
        // negative offset leaves its carry for the next line.
        picture.layer[LAYER_3].scroll_x = 100;
        field_lines_show(
            true,
            &dialogue,
            &waves,
            &effect,
            &layer1,
            &video,
            &mut picture,
            &view,
        );
        assert_eq!(picture.lines(LINE_SCROLL_X + LAYER_2 as u32).get(4), Some(106));
        let mut carry_screen = FieldScreen::default();
        carry_screen.waves[LAYER_2] = true;
        carry_screen.wave_line = 40;
        picture.layer[LAYER_3].scroll_x = 0;
        field_lines_show(
            true,
            &dialogue,
            &carry_screen,
            &effect,
            &layer1,
            &video,
            &mut picture,
            &view,
        );
        let line1_at_zero = picture
            .lines(LINE_SCROLL_X + LAYER_2 as u32)
            .get(1)
            .unwrap_or(0);
        picture.layer[LAYER_3].scroll_x = 100;
        field_lines_show(
            true,
            &dialogue,
            &carry_screen,
            &effect,
            &layer1,
            &video,
            &mut picture,
            &view,
        );
        // The negative offset on line 0 carries one extra dot into line 1
        // when the scroll is nonzero.
        let line1_at_100 = picture
            .lines(LINE_SCROLL_X + LAYER_2 as u32)
            .get(1)
            .unwrap_or(0);
        assert_eq!(line1_at_100 - line1_at_zero, 101);
    }
}
