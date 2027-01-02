//! `native/ct/src/input/touch_art.c`: the pictures of the touch controls
//! (`touch_art.h`). They are the game's own art, drawn in its dots.

use crate::data::tables::menus::{PAUSE_WINDOW_COLOURS, PAUSE_WINDOW_DESIGNS, PauseColour};
use crate::data::tables::text::{
    ERA_MAPS, ERA_MAP_HIGH, ERA_MAP_WIDE, LOCK_LETTER, MEMBER_DANCES, MEMBER_LEFT_ARM,
    MEMBER_RUNS, MEMBER_STANDS, PICTURE_CHEST, PICTURE_DACTYL_FLIES, PICTURE_DACTYL_STANDS,
    PICTURE_EPOCH_FLIES, PICTURE_EPOCH_STANDS, PICTURE_EXCHANGE, PICTURE_FACES, PICTURE_HAND,
    PICTURE_PENCIL, PICTURE_POINTER, PICTURE_SAVE_LIGHT,
};
use crate::data::tables::game::GameTables;
use crate::input::pads::{Buttons, BUTTON_DOWN, BUTTON_LEFT, BUTTON_RIGHT};
use crate::input::touch::{
    touch_spot_shape, touch_spot_wide, touch_spot_word, touch_word_letters, TOUCH_KNOB,
    TOUCH_PROMPT, TOUCH_STICK,
};
use crate::input::touch_game::{TouchDeed, TouchSpot};
use crate::input::touch_signs::{touch_sign, SignTurned, TouchSign};
use crate::pause::art::{art_dot, art_pause, art_text, art_window, ArtBox, ArtScreen};
use crate::pause::PauseData;
use crate::video::picture::{SCREEN_WIDTH, SCREEN_LINES};

const TILE: i32 = 8;
const PEN_WHITE: u8 = 1;
const PEN_GREY: u8 = 2;
const PEN_DARK: u8 = 3;
pub const TOUCH_ART_X: i32 = 64;
pub const TOUCH_ART_Y: i32 = 64;
const CAPTION_OVER: i32 = 5;
const RIM: f32 = 5.0;

/// All that a control's picture depends on; compared byte for byte.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchLook {
    pub dot: i32,
    pub deed: TouchDeed,
    pub ways: Buttons,
    pub design: u8,
    pub beat: u8,
    pub member: u8,
    pub era: u8,
    pub japanese: bool,
    pub held: bool,
    pub hangs: bool,
    pub dactyls: bool,
}

/// The tables a picture is drawn from.
pub struct TouchArtContext<'a> {
    pub game: &'a GameTables<'a>,
    pub pause: PauseData<'a>,
}

impl<'a> TouchArtContext<'a> {
    #[must_use]
    pub fn new(game: &'a GameTables<'a>) -> Self {
        Self {
            game,
            pause: PauseData::from_game_tables(game),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtWay {
    Up = 0,
    Right = 1,
    Down = 2,
    Left = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Light {
    red: f32,
    green: f32,
    blue: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Design {
    lightest: Light,
    ground: Light,
    darkest: Light,
}

fn pen(ctx: &TouchArtContext<'_>, colour: u8) -> u16 {
    ctx.game
        .shell_picture(PICTURE_HAND as usize)
        .and_then(|picture| picture.colours.get(usize::from(colour)).copied())
        .unwrap_or(0)
}

fn set_dot(screen: &mut ArtScreen, x: i32, y: i32, pixel: u32) {
    if y >= 0
        && y < SCREEN_LINES as i32
        && x >= 0
        && x < SCREEN_WIDTH as i32
        && let Some(slot) = screen.dots.get_mut(y as usize * SCREEN_WIDTH + x as usize)
    {
        *slot = pixel;
    }
}

fn put_standing(screen: &mut ArtScreen, x: i32, y: i32, picture: &crate::data::tables::text::ShellPicture<'_>) {
    let wide = i32::from(picture.wide);
    let high = i32::from(picture.high);
    for row in 0..high {
        for column in 0..wide {
            let dot = picture
                .dot(column as usize, row as usize)
                .unwrap_or(0);
            if dot != 0 {
                let colour = picture.colours.get(usize::from(dot)).copied().unwrap_or(0);
                art_dot(
                    screen,
                    x + i32::from(picture.left) + column,
                    y + i32::from(picture.top) + row,
                    colour,
                );
            }
        }
    }
}

fn put_middle(screen: &mut ArtScreen, x: i32, y: i32, picture: &crate::data::tables::text::ShellPicture<'_>) {
    put_standing(
        screen,
        x - i32::from(picture.left) - i32::from(picture.wide) / 2,
        y - i32::from(picture.top) - i32::from(picture.high) / 2,
        picture,
    );
}

fn put_turned(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    picture: &crate::data::tables::text::ShellPicture<'_>,
    quarters: u32,
    lit: bool,
) {
    let wide = i32::from(picture.wide);
    let high = i32::from(picture.high);
    let quarters = (quarters % 4) as usize;
    let across = if quarters.is_multiple_of(2) { wide } else { high };
    let down = if quarters.is_multiple_of(2) { high } else { wide };
    for row in 0..high {
        for column in 0..wide {
            let dot = picture.dot(column as usize, row as usize).unwrap_or(0);
            if dot == 0 {
                continue;
            }
            let to_x = [column, high - 1 - row, wide - 1 - column, row];
            let to_y = [row, column, high - 1 - row, wide - 1 - column];
            let colour = if dot == PEN_WHITE && !lit {
                picture.colours.get(usize::from(PEN_GREY)).copied().unwrap_or(0)
            } else {
                picture.colours.get(usize::from(dot)).copied().unwrap_or(0)
            };
            art_dot(
                screen,
                x - across / 2 + to_x[quarters],
                y - down / 2 + to_y[quarters],
                colour,
            );
        }
    }
}

fn put_pointer(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    way: ArtWay,
    lit: bool,
) {
    if let Some(picture) = ctx.game.shell_picture(PICTURE_POINTER as usize) {
        put_turned(screen, x, y, &picture, way as u32, lit);
    }
}

fn put_hand(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    way: ArtWay,
) {
    if let Some(picture) = ctx.game.shell_picture(PICTURE_HAND as usize) {
        put_turned(screen, x, y, &picture, (way as u32 + 3) % 4, true);
    }
}

fn put_runner(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, x: i32, y: i32, look: &TouchLook) {
    const RUNS: u8 = 4;
    const LINES: i32 = 3;
    const LINE_LONG: i32 = 8;
    const APART: i32 = 9;
    const ABOVE: i32 = 27;
    const BEHIND: i32 = 17;
    const STARTS: [u8; 3] = [2, 0, 3];
    for line in 0..LINES {
        let from = x - BEHIND + i32::from((STARTS[line as usize] + look.beat) % RUNS);
        for i in 0..LINE_LONG {
            art_dot(
                screen,
                from + i,
                y - ABOVE + line * APART,
                pen(ctx, if i < 2 { PEN_GREY } else { PEN_WHITE }),
            );
            art_dot(
                screen,
                from + i,
                y - ABOVE + line * APART + 1,
                pen(ctx, PEN_DARK),
            );
        }
    }
    if let Some(picture) = ctx.game.member_picture(
        look.member,
        MEMBER_RUNS + (look.beat + 1) % RUNS,
    ) {
        put_standing(screen, x, y, &picture);
    }
}

fn put_face(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    side: i32,
    member: u8,
) {
    let Some(face) = ctx
        .game
        .shell_picture((PICTURE_FACES + u32::from(member)) as usize)
    else {
        return;
    };
    let wide = i32::from(face.wide);
    let high = i32::from(face.high);
    let left = (wide - side) / 2;
    let top = (high - side) / 2;
    for row in 0..side {
        for column in 0..side {
            let (sx, sy) = (left + column, top + row);
            if sx < 0 || sy < 0 || sx >= wide || sy >= high {
                continue;
            }
            let Some(dot) = face.dot(sx as usize, sy as usize) else {
                continue;
            };
            let colour = face.colours.get(usize::from(dot)).copied().unwrap_or(0);
            art_dot(screen, x + column, y + row, colour);
        }
    }
}

fn put_era(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, x: i32, y: i32, era: u8) {
    let Some(map) = ctx
        .game
        .era_map_pictures
        .get(usize::from(era) % ERA_MAPS)
    else {
        return;
    };
    for (row, line) in map.colours.iter().enumerate().take(ERA_MAP_HIGH) {
        for (column, &colour) in line.iter().enumerate().take(ERA_MAP_WIDE) {
            art_dot(
                screen,
                x - ERA_MAP_WIDE as i32 / 2 + column as i32,
                y - ERA_MAP_HIGH as i32 / 2 + row as i32,
                colour,
            );
        }
    }
}

fn put_lock_letter(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    spot: TouchSpot,
) {
    let index = spot as u8 - TouchSpot::LetterA as u8;
    let Some(letter) = ctx.game.lock_letters.get(usize::from(index)) else {
        return;
    };
    let colours = [0, pen(ctx, PEN_DARK), pen(ctx, PEN_GREY), pen(ctx, PEN_WHITE)];
    for (row, line) in letter.dots.iter().enumerate().take(LOCK_LETTER) {
        for (column, &value) in line.iter().enumerate().take(LOCK_LETTER) {
            let dot = usize::from(value % 4);
            if dot != 0 {
                art_dot(
                    screen,
                    x - LOCK_LETTER as i32 / 2 + column as i32,
                    y - LOCK_LETTER as i32 / 2 + row as i32,
                    colours[dot],
                );
            }
        }
    }
}

// ---- windows and words ----

fn lighten(screen: &mut ArtScreen, wide: i32, high: i32) {
    for y in TOUCH_ART_Y..TOUCH_ART_Y + high {
        for x in TOUCH_ART_X..TOUCH_ART_X + wide {
            if y < 0 || y >= SCREEN_LINES as i32 || x < 0 || x >= SCREEN_WIDTH as i32 {
                continue;
            }
            let index = y as usize * SCREEN_WIDTH + x as usize;
            let Some(dot) = screen.dots.get(index).copied() else {
                continue;
            };
            let mut made = dot & 0xFF00_0000;
            for part in [0u32, 8, 16] {
                let light = (dot >> part) & 0xFF;
                made |= (light + (0xFF - light) / 4) << part;
            }
            if let Some(slot) = screen.dots.get_mut(index) {
                *slot = made;
            }
        }
    }
}

fn draw_caption(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    word: &str,
) {
    const MARKS: i32 = 8;
    const HIGH: i32 = 9;
    let mut letters = ArtScreen::new();
    art_text(&mut letters, x, y, word, PauseColour::White, &ctx.pause);
    for down in y - MARKS..y + HIGH {
        for across in x - 1..SCREEN_WIDTH as i32 - 1 {
            let mut beside = false;
            for i in 0..9 {
                let nx = across + i % 3 - 1;
                let ny = down + i / 3 - 1;
                if letters.at(nx, ny) != 0 {
                    beside = true;
                }
            }
            let pixel = letters.at(across, down);
            if pixel != 0 {
                set_dot(screen, across, down, pixel);
            } else if beside {
                art_dot(screen, across, down, pen(ctx, PEN_DARK));
            }
        }
    }
}

// ---- what is on each ----

fn member_picture_draw(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    member: u8,
    picture: u8,
) {
    if let Some(art) = ctx.game.member_picture(member, picture) {
        put_standing(screen, x, y, &art);
    }
}

fn shell_picture_draw(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    x: i32,
    y: i32,
    number: u32,
    middle: bool,
) {
    if let Some(art) = ctx.game.shell_picture(number as usize) {
        if middle {
            put_middle(screen, x, y, &art);
        } else {
            put_standing(screen, x, y, &art);
        }
    }
}

fn draw_deed(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, x: i32, y: i32, look: &TouchLook) {
    const FEET: i32 = 19;
    let nods = i32::from(look.beat % 2);
    match look.deed {
        TouchDeed::Talk => {
            member_picture_draw(screen, ctx, x - 8, y + FEET, look.member, MEMBER_STANDS);
            touch_sign(
                screen,
                x + 9,
                y - 9 - nods,
                TouchSign::Talk,
                SignTurned::AsItIs,
                &hand_colours(ctx),
            );
        }
        TouchDeed::Open => {
            shell_picture_draw(screen, ctx, x, y + 8, PICTURE_CHEST, true);
            put_hand(screen, ctx, x, y - 9 + nods, ArtWay::Down);
        }
        TouchDeed::Save => {
            shell_picture_draw(screen, ctx, x, y + 5, PICTURE_PENCIL, true);
            shell_picture_draw(
                screen,
                ctx,
                x + 6,
                y - 8,
                PICTURE_SAVE_LIGHT + u32::from(look.beat),
                true,
            );
        }
        TouchDeed::Enter => {
            member_picture_draw(screen, ctx, x - 9, y + FEET, look.member, MEMBER_STANDS);
            touch_sign(
                screen,
                x + 9,
                y + 4,
                TouchSign::Door,
                SignTurned::AsItIs,
                &hand_colours(ctx),
            );
        }
        TouchDeed::BoardEpoch => {
            shell_picture_draw(screen, ctx, x, y + 5, PICTURE_EPOCH_STANDS, true);
            put_pointer(screen, ctx, x, y - 12 + nods, ArtWay::Down, true);
        }
        TouchDeed::BoardDactyls => {
            shell_picture_draw(screen, ctx, x, y + 5, PICTURE_DACTYL_STANDS, true);
            put_pointer(screen, ctx, x, y - 12 + nods, ArtWay::Down, true);
        }
        TouchDeed::Land => {
            let number = if look.dactyls {
                PICTURE_DACTYL_FLIES + u32::from(look.beat)
            } else {
                PICTURE_EPOCH_FLIES + u32::from(look.beat % 2)
            };
            shell_picture_draw(screen, ctx, x, y - 5, number, true);
            put_pointer(screen, ctx, x, y + 11 + nods, ArtWay::Down, true);
        }
        TouchDeed::Go => {
            touch_sign(
                screen,
                x,
                y - 1,
                TouchSign::Clock,
                SignTurned::AsItIs,
                &hand_colours(ctx),
            );
        }
        TouchDeed::Look | TouchDeed::None => {
            member_picture_draw(screen, ctx, x - 8, y + FEET, look.member, MEMBER_STANDS);
            put_hand(screen, ctx, x + 9, y - 1, ArtWay::Right);
        }
    }
}

fn hand_colours(ctx: &TouchArtContext<'_>) -> [u16; 16] {
    ctx.game
        .shell_picture(PICTURE_HAND as usize)
        .map(|picture| picture.colours)
        .unwrap_or([0; 16])
}

fn draw_play(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, spot: TouchSpot, x: i32, feet: i32, look: &TouchLook) {
    let mut picture = MEMBER_STANDS;
    let spot_number = spot as u8;
    if spot_number >= TouchSpot::Dance1 as u8 && spot_number <= TouchSpot::Dance4 as u8 {
        picture = MEMBER_DANCES
            + 2 * (spot_number - TouchSpot::Dance1 as u8)
            + (look.beat % 2);
    } else if spot == TouchSpot::Dance5 {
        picture = MEMBER_LEFT_ARM + (look.beat % 2);
    } else if spot_number >= TouchSpot::LeftArm as u8 && spot_number <= TouchSpot::Startle as u8 {
        picture = MEMBER_LEFT_ARM + (spot_number - TouchSpot::LeftArm as u8);
    }
    member_picture_draw(screen, ctx, x, feet, look.member, picture);
}

fn draw_inside(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, spot: TouchSpot, x: i32, y: i32, look: &TouchLook) {
    const FACE: i32 = 36;
    const FEET: i32 = 17;
    const FEET_LARGE: i32 = 19;
    const BESIDE: i32 = 6;
    const SIGNS: [(TouchSpot, TouchSign, SignTurned); 15] = [
        (TouchSpot::Back, TouchSign::Back, SignTurned::AsItIs),
        (TouchSpot::Done, TouchSign::Done, SignTurned::AsItIs),
        (TouchSpot::Erase, TouchSign::Erase, SignTurned::AsItIs),
        (TouchSpot::Type, TouchSign::Keyboard, SignTurned::AsItIs),
        (TouchSpot::Delete, TouchSign::Bin, SignTurned::AsItIs),
        (TouchSpot::Leave, TouchSign::Close, SignTurned::AsItIs),
        (TouchSpot::Reset, TouchSign::Reset, SignTurned::AsItIs),
        (TouchSpot::Less, TouchSign::Less, SignTurned::AsItIs),
        (TouchSpot::More, TouchSign::More, SignTurned::AsItIs),
        (TouchSpot::Time, TouchSign::Clock, SignTurned::AsItIs),
        (TouchSpot::Drink, TouchSign::Cup, SignTurned::AsItIs),
        (TouchSpot::TurnLeft, TouchSign::Turn, SignTurned::AsItIs),
        (TouchSpot::TurnRight, TouchSign::Turn, SignTurned::Mirrored),
        (TouchSpot::Nearer, TouchSign::Nearer, SignTurned::AsItIs),
        (TouchSpot::Farther, TouchSign::Farther, SignTurned::AsItIs),
    ];
    for &(which, sign, turned) in &SIGNS {
        if which == spot {
            let offset = i32::from(touch_spot_shape(spot).captioned);
            touch_sign(screen, x, y - offset, sign, turned, &hand_colours(ctx));
            return;
        }
    }
    match spot {
        TouchSpot::Hand => draw_deed(screen, ctx, x, y, look),
        TouchSpot::Menu => put_face(screen, ctx, x - FACE / 2, y - FACE / 2, FACE, look.member),
        TouchSpot::Party => shell_picture_draw(screen, ctx, x, y - 1, PICTURE_EXCHANGE, true),
        TouchSpot::Map => put_era(screen, ctx, x, y - 1, look.era),
        TouchSpot::Dash | TouchSpot::Run => put_runner(screen, ctx, x + 3, y + FEET, look),
        TouchSpot::Pause => art_pause(screen, x - TILE / 2, y - TILE / 2, &ctx.pause),
        TouchSpot::Next => {
            let shift = if look.beat == 3 { 1 } else { i32::from(look.beat) };
            put_pointer(screen, ctx, x, y - 1 + shift, ArtWay::Down, true);
        }
        TouchSpot::Move => {
            put_pointer(screen, ctx, x, y - 10, ArtWay::Up, true);
            put_pointer(screen, ctx, x, y + 5, ArtWay::Down, true);
        }
        TouchSpot::Stop => draw_play(screen, ctx, spot, x, y + FEET_LARGE, look),
        TouchSpot::Code => {
            put_lock_letter(screen, ctx, x - BESIDE - 1, y - 7, TouchSpot::LetterL);
            put_lock_letter(screen, ctx, x + BESIDE + 1, y - 7, TouchSpot::LetterR);
            put_lock_letter(screen, ctx, x, y + 6, TouchSpot::LetterA);
        }
        TouchSpot::PageUp | TouchSpot::PageDown => {
            let way = if spot == TouchSpot::PageUp {
                ArtWay::Up
            } else {
                ArtWay::Down
            };
            put_pointer(screen, ctx, x, y - BESIDE + 1, way, true);
            put_pointer(screen, ctx, x, y + BESIDE - 1, way, true);
        }
        TouchSpot::Before => put_pointer(screen, ctx, x, y, ArtWay::Left, true),
        TouchSpot::After => put_pointer(screen, ctx, x, y, ArtWay::Right, true),
        TouchSpot::Boost => {
            let shift = i32::from(look.beat % 2);
            put_pointer(screen, ctx, x - BESIDE - 1 + shift, y - 1, ArtWay::Right, true);
            put_pointer(screen, ctx, x + BESIDE + 1 + shift, y - 1, ArtWay::Right, true);
        }
        _ => {
            let number = spot as u8;
            if number >= TouchSpot::LetterA as u8 && number <= TouchSpot::LetterY as u8 {
                put_lock_letter(screen, ctx, x, y, spot);
            } else if let Some(word) = touch_spot_word(spot, look.japanese, look.deed)
                && !touch_spot_shape(spot).captioned
            {
                let width = touch_word_letters(spot, look.japanese, look.deed) as i32 * TILE;
                art_text(
                    screen,
                    x - width / 2,
                    y - TILE / 2,
                    word,
                    PauseColour::White,
                    &ctx.pause,
                );
            } else {
                draw_play(screen, ctx, spot, x, y + FEET, look);
            }
        }
    }
}

fn draw_prompt(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, look: &TouchLook) {
    let x = TOUCH_ART_X + TOUCH_PROMPT / 2;
    let y = TOUCH_ART_Y + TOUCH_PROMPT / 2 + i32::from(look.beat % 2);
    match look.deed {
        TouchDeed::Talk => touch_sign(
            screen,
            x,
            y,
            TouchSign::Talk,
            if look.hangs {
                SignTurned::UpsideDown
            } else {
                SignTurned::AsItIs
            },
            &hand_colours(ctx),
        ),
        TouchDeed::Save => shell_picture_draw(screen, ctx, x, y, PICTURE_PENCIL, true),
        TouchDeed::Enter => touch_sign(screen, x, y, TouchSign::Door, SignTurned::AsItIs, &hand_colours(ctx)),
        TouchDeed::Go => touch_sign(screen, x, y, TouchSign::Clock, SignTurned::AsItIs, &hand_colours(ctx)),
        TouchDeed::Land => put_pointer(screen, ctx, x, y, ArtWay::Down, true),
        _ => put_hand(
            screen,
            ctx,
            x,
            y,
            if look.hangs { ArtWay::Up } else { ArtWay::Down },
        ),
    }
}

fn draw_button(
    screen: &mut ArtScreen,
    ctx: &TouchArtContext<'_>,
    spot: TouchSpot,
    x: i32,
    shape: crate::input::touch::TouchShape,
    look: &TouchLook,
) {
    const FRAME: i32 = 3;
    let box_ = ArtBox {
        x: x as i16,
        y: TOUCH_ART_Y as i16,
        columns: shape.wide / TILE as u8,
        rows: shape.high / TILE as u8,
    };
    art_window(screen, &box_, u32::from(look.design), &ctx.pause);
    if look.held {
        let wide = touch_spot_wide(spot, look.japanese, look.deed);
        lighten(screen, wide, i32::from(shape.high));
    }
    let mut inside = ArtScreen::new();
    draw_inside(
        &mut inside,
        ctx,
        spot,
        x + i32::from(shape.wide) / 2,
        TOUCH_ART_Y + i32::from(shape.high) / 2 + i32::from(look.held),
        look,
    );
    for row in TOUCH_ART_Y + FRAME..TOUCH_ART_Y + i32::from(shape.high) - FRAME {
        for column in x + FRAME..x + i32::from(shape.wide) - FRAME {
            let pixel = inside.at(column, row);
            if pixel != 0 {
                set_dot(screen, column, row, pixel);
            }
        }
    }
}

/// `touch_art_spot`: draws one control on an empty screen at `(64, 64)`.
pub fn touch_art_spot(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, spot: TouchSpot, look: &TouchLook) {
    let shape = touch_spot_shape(spot);
    let letters = touch_word_letters(spot, look.japanese, look.deed) as i32 * TILE;
    if spot == TouchSpot::Prompt {
        draw_prompt(screen, ctx, look);
        return;
    }
    let wide = touch_spot_wide(spot, look.japanese, look.deed);
    draw_button(
        screen,
        ctx,
        spot,
        TOUCH_ART_X + (wide - i32::from(shape.wide)) / 2,
        shape,
        look,
    );
    if shape.captioned
        && let Some(word) = touch_spot_word(spot, look.japanese, look.deed)
    {
        draw_caption(
            screen,
            ctx,
            TOUCH_ART_X + (wide - letters) / 2,
            TOUCH_ART_Y + i32::from(shape.high) - CAPTION_OVER,
            word,
        );
    }
}

/// `touch_art_stick`: the ground of a window and its four arrows.
pub fn touch_art_stick(screen: &mut ArtScreen, ctx: &TouchArtContext<'_>, look: &TouchLook) {
    const FROM_EDGE: i32 = 13;
    const MIDDLE: i32 = TOUCH_STICK / 2;
    const FAR: i32 = TOUCH_STICK - FROM_EDGE;
    let box_ = ArtBox {
        x: (TOUCH_ART_X - TILE) as i16,
        y: (TOUCH_ART_Y - TILE) as i16,
        columns: (TOUCH_STICK / TILE + 2) as u8,
        rows: (TOUCH_STICK / TILE + 2) as u8,
    };
    let mut window = ArtScreen::new();
    art_window(&mut window, &box_, u32::from(look.design), &ctx.pause);
    for row in TOUCH_ART_Y..TOUCH_ART_Y + TOUCH_STICK {
        for column in TOUCH_ART_X..TOUCH_ART_X + TOUCH_STICK {
            let pixel = window.at(column, row);
            set_dot(screen, column, row, pixel);
        }
    }
    put_pointer(
        screen,
        ctx,
        TOUCH_ART_X + MIDDLE,
        TOUCH_ART_Y + FROM_EDGE,
        ArtWay::Up,
        look.ways & crate::input::pads::BUTTON_UP != 0,
    );
    put_pointer(
        screen,
        ctx,
        TOUCH_ART_X + MIDDLE,
        TOUCH_ART_Y + FAR,
        ArtWay::Down,
        look.ways & BUTTON_DOWN != 0,
    );
    put_pointer(
        screen,
        ctx,
        TOUCH_ART_X + FROM_EDGE,
        TOUCH_ART_Y + MIDDLE,
        ArtWay::Left,
        look.ways & BUTTON_LEFT != 0,
    );
    put_pointer(
        screen,
        ctx,
        TOUCH_ART_X + FAR,
        TOUCH_ART_Y + MIDDLE,
        ArtWay::Right,
        look.ways & BUTTON_RIGHT != 0,
    );
}

fn light_of(colour: u16) -> Light {
    Light {
        red: f32::from(colour & 31) / 31.0,
        green: f32::from((colour >> 5) & 31) / 31.0,
        blue: f32::from((colour >> 10) & 31) / 31.0,
    }
}

fn between(from: Light, to: Light, way: f32) -> Light {
    let way = way.clamp(0.0, 1.0);
    Light {
        red: from.red + (to.red - from.red) * way,
        green: from.green + (to.green - from.green) * way,
        blue: from.blue + (to.blue - from.blue) * way,
    }
}

fn pixel_of(light: Light, cover: f32) -> u32 {
    let byte = |value: f32| -> u32 { (value.clamp(0.0, 1.0) * 255.0).round() as u32 };
    (byte(cover) << 24)
        | (byte(light.red) << 16)
        | (byte(light.green) << 8)
        | byte(light.blue)
}

fn find_design(ctx: &TouchArtContext<'_>, look: &TouchLook) -> Design {
    let zero = [0u16; PAUSE_WINDOW_COLOURS];
    let colours = ctx
        .pause
        .window_colours
        .get(usize::from(look.design) % PAUSE_WINDOW_DESIGNS)
        .copied()
        .unwrap_or(zero);
    let mut lightest = 1usize;
    let mut darkest = 1usize;
    let ground = 5usize.min(PAUSE_WINDOW_COLOURS - 1);
    let mut most = -1.0f32;
    let mut least = 4.0f32;
    for (n, &colour) in colours.iter().enumerate().skip(1) {
        let light = light_of(colour);
        let sum = light.red + light.green + light.blue;
        if sum > most {
            lightest = n;
        }
        most = most.max(sum);
        if sum < least {
            darkest = n;
        }
        least = least.min(sum);
    }
    Design {
        lightest: light_of(colours[lightest]),
        ground: light_of(colours[ground]),
        darkest: light_of(colours[darkest]),
    }
}

fn rim_at(design: &Design, inside: f32, turned: f32) -> Option<Light> {
    const LINE: f32 = 1.2;
    let ridge = (inside - LINE) / (RIM - 2.0 * LINE);
    if inside >= RIM {
        return None;
    }
    let mut light = design.darkest;
    if ridge > 0.0 && ridge < 1.0 {
        let lit = 0.55
            + 0.45
                * turned
                * if ridge < 0.5 { 1.0 } else { -1.0 };
        light = between(design.darkest, design.lightest, 0.25 + 0.75 * lit);
    }
    Some(light)
}

fn cover_at(inside: f32, dot: i32) -> f32 {
    (inside * dot as f32 + 0.5).clamp(0.0, 1.0)
}

/// `touch_art_round`: the stick's ground made round on the screen's pixels.
pub fn touch_art_round(pixels: &mut [u32], row: usize, ctx: &TouchArtContext<'_>, look: &TouchLook) {
    if look.dot <= 0 || row == 0 {
        return;
    }
    let design = find_design(ctx, look);
    let half = TOUCH_STICK as f32 / 2.0;
    let side = (TOUCH_STICK * look.dot).max(0);
    for y in 0..side {
        for x in 0..side {
            let index = y as usize * row + x as usize;
            if index >= pixels.len() {
                continue;
            }
            let across = (x as f32 + 0.5) / look.dot as f32 - half;
            let down = (y as f32 + 0.5) / look.dot as f32 - half;
            let far = across.hypot(down);
            let inside = half - far;
            let cover = cover_at(inside, look.dot);
            if cover <= 0.0 {
                pixels[index] = 0;
            } else if let Some(light) = rim_at(
                &design,
                inside,
                -(across + down) / (far * std::f32::consts::SQRT_2),
            ) {
                pixels[index] = pixel_of(light, cover);
            } else {
                pixels[index] = 0;
            }
        }
    }
}

/// `touch_art_knob`: the ball of the stick, lit from the upper left.
pub fn touch_art_knob(pixels: &mut [u32], row: usize, ctx: &TouchArtContext<'_>, look: &TouchLook) {
    if look.dot <= 0 || row == 0 {
        return;
    }
    let design = find_design(ctx, look);
    let white = Light {
        red: 1.0,
        green: 1.0,
        blue: 1.0,
    };
    let black = Light::default();
    let half = TOUCH_KNOB as f32 / 2.0;
    let aside = 0.3 * half;
    let side = (TOUCH_KNOB * look.dot).max(0);
    for y in 0..side {
        for x in 0..side {
            let index = y as usize * row + x as usize;
            if index >= pixels.len() {
                continue;
            }
            let across = (x as f32 + 0.5) / look.dot as f32 - half;
            let down = (y as f32 + 0.5) / look.dot as f32 - half;
            let far = across.hypot(down);
            let inside = half - far;
            let cover = cover_at(inside, look.dot);
            let from_light = (across + aside).hypot(down + aside) / half;
            if cover <= 0.0 {
                pixels[index] = 0;
                continue;
            }
            let light = if let Some(light) = rim_at(
                &design,
                inside,
                -(across + down) / (far * std::f32::consts::SQRT_2),
            ) {
                light
            } else {
                let lit = between(
                    design.ground,
                    white,
                    0.75 - 0.8 * from_light + if look.held { 0.15 } else { 0.0 },
                );
                between(lit, black, 0.5 * (from_light - 0.95))
            };
            pixels[index] = pixel_of(light, cover);
        }
    }
}

/// `touch_art_beat`: which picture of a moving control shows at this clock.
#[must_use]
pub fn touch_art_beat(spot: TouchSpot, held: bool, clock: u32) -> u8 {
    match spot {
        TouchSpot::Hand | TouchSpot::Next => (clock / 8 % 4) as u8,
        TouchSpot::Prompt => (clock / 16 % 2) as u8,
        TouchSpot::Dash | TouchSpot::Run => {
            if held {
                (clock / 5 % 4) as u8
            } else {
                0
            }
        }
        TouchSpot::Boost => {
            if held {
                (clock / 4 % 2) as u8
            } else {
                0
            }
        }
        TouchSpot::Dance1
        | TouchSpot::Dance2
        | TouchSpot::Dance3
        | TouchSpot::Dance4
        | TouchSpot::Dance5 => u8::from(held),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch::{deed_word, touch_spot_high};

    #[test]
    fn beats_follow_the_reference_clocks() {
        assert_eq!(touch_art_beat(TouchSpot::Hand, false, 0), 0);
        assert_eq!(touch_art_beat(TouchSpot::Hand, false, 8), 1);
        assert_eq!(touch_art_beat(TouchSpot::Prompt, false, 16), 1);
        assert_eq!(touch_art_beat(TouchSpot::Dash, false, 5), 0);
        assert_eq!(touch_art_beat(TouchSpot::Dash, true, 5), 1);
        assert_eq!(touch_art_beat(TouchSpot::Boost, true, 4), 1);
        assert_eq!(touch_art_beat(TouchSpot::Dance1, true, 0), 1);
        assert_eq!(touch_art_beat(TouchSpot::Menu, true, 100), 0);
    }

    #[test]
    fn round_and_knob_paint_pixels() {
        let tables = GameTables::default();
        let ctx = TouchArtContext::new(&tables);
        let look = TouchLook {
            dot: 1,
            ..TouchLook::default()
        };
        let mut round = vec![0u32; (TOUCH_STICK as usize) * (TOUCH_STICK as usize)];
        touch_art_round(
            &mut round,
            TOUCH_STICK as usize,
            &ctx,
            &look,
        );
        assert!(round.iter().any(|&pixel| pixel != 0));
        let mut knob = vec![0u32; (TOUCH_KNOB as usize) * (TOUCH_KNOB as usize)];
        touch_art_knob(
            &mut knob,
            TOUCH_KNOB as usize,
            &ctx,
            &look,
        );
        assert!(knob.iter().any(|&pixel| pixel != 0));
    }

    #[test]
    fn spot_and_stick_drawing_do_not_panic_with_empty_tables() {
        let tables = GameTables::default();
        let ctx = TouchArtContext::new(&tables);
        let look = TouchLook {
            dot: 1,
            deed: TouchDeed::Talk,
            member: 0,
            ..TouchLook::default()
        };
        for spot in [
            TouchSpot::Hand,
            TouchSpot::Prompt,
            TouchSpot::Menu,
            TouchSpot::Dash,
            TouchSpot::Code,
            TouchSpot::Pause,
            TouchSpot::Boost,
        ] {
            let mut screen = ArtScreen::new();
            touch_art_spot(&mut screen, &ctx, spot, &look);
        }
        let mut screen = ArtScreen::new();
        touch_art_stick(&mut screen, &ctx, &look);
        assert_eq!(touch_spot_high(TouchSpot::Prompt), TOUCH_PROMPT);
        let _ = deed_word(TouchDeed::Talk, false);
    }
}
