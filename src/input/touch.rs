//! `native/ct/src/input/touch.c`: which controls the fingers hold, and where
//! the controls are (`touch.h`).

use crate::input::pads::{
    Buttons, BUTTON_A, BUTTON_B, BUTTON_DOWN, BUTTON_L, BUTTON_LEFT, BUTTON_R, BUTTON_RIGHT,
    BUTTON_SELECT, BUTTON_START, BUTTON_UP, BUTTON_X, BUTTON_Y,
};
use crate::input::touch_asked::TouchAskedState;
use crate::input::touch_game::{
    TouchDeed, TouchGame, TouchLayout, TouchSpot, TOUCH_SPOTS, TOUCH_TARGETS,
};
use crate::input::typing::TypingState;
use crate::platform::input::{DisplayInfo, Input};
use crate::platform::input::TOUCHES_MOST;
use crate::video::picture::{Picture, SCREEN_LINES, SCREEN_WIDTH};
use crate::video::view::View;

const EDGE: i32 = 6;
const GAP: i32 = 6;
const CAPTION_BELOW: i32 = 4;
const LARGE: i32 = 48;
const USUAL: i32 = 40;
const FLAT: i32 = 32;
const PAUSE: i32 = 24;
const ALL_WIDE: i32 = 2 * EDGE + TOUCH_STICK + USUAL + LARGE + 3 * GAP;
const ALL_HIGH: i32 = 2 * EDGE + 2 * (LARGE + CAPTION_BELOW) + USUAL + CAPTION_BELOW + 2 * GAP;
const DOT_MOST: f32 = 2.3;
const STICK_BEGINS: i32 = 9;
const STICK_ENDS: i32 = 6;
const STICK_REACH: i32 = (TOUCH_STICK - TOUCH_KNOB) / 2;
const MOMENT: u8 = 40;
const SHORTLY: u8 = 10;
const JUST: u8 = 4;
const DIAL_TURNS: u8 = 150;
const PASSES: u8 = 24;

pub const TOUCH_STICK: i32 = 88;
pub const TOUCH_KNOB: i32 = 40;
pub const TOUCH_PROMPT: i32 = 24;
pub const TOUCH_SHAPES: usize = TOUCH_SPOTS;

const NO_TARGET: i8 = -1;

/// `TouchPoint` (`touch.h`): the finger on the picture of a menu or battle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPoint {
    pub number: u8,
    pub held: bool,
    pub given_up: bool,
    pub column: i16,
    pub line: i16,
    pub moved: i16,
}

/// `TouchChoice` (`touch.h`): a finger on one of `TouchGame`'s targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchChoice {
    pub number: u8,
    pub on: i8,
    pub taken: i8,
}

impl Default for TouchChoice {
    fn default() -> Self {
        Self {
            number: 0,
            on: NO_TARGET,
            taken: NO_TARGET,
        }
    }
}

/// A place on the screen, in pixels from its upper left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPlace {
    pub x: i32,
    pub y: i32,
    pub wide: i32,
    pub high: i32,
}

/// A button's window and whether its word stands under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchShape {
    pub wide: u8,
    pub high: u8,
    pub captioned: bool,
}

/// `TouchStick`: the left thumb's stick and its ball.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchStick {
    pub there: bool,
    pub held: bool,
    pub ways: Buttons,
    pub x: f32,
    pub y: f32,
    pub knob_x: f32,
    pub knob_y: f32,
}

/// What `touch.c` reads of the display, view and picture each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct TouchEnv {
    pub display: DisplayInfo,
    pub view: View,
    pub rows_above: i32,
    pub lowered_first: i16,
    pub lowered_by: i16,
    pub japanese: bool,
}

impl TouchEnv {
    #[must_use]
    pub fn new(display: DisplayInfo, view: View, picture: &Picture, japanese: bool) -> Self {
        Self {
            display,
            view,
            rows_above: picture.rows_above(&view),
            lowered_first: picture.lowered_first,
            lowered_by: picture.lowered_by,
            japanese,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FingerOn {
    #[default]
    Nothing,
    Pause,
    Stick,
    Spot,
    Picture,
    Targets,
}

#[derive(Clone, Copy, Debug, Default)]
struct Finger {
    id: i32,
    on: FingerOn,
    spot: TouchSpot,
    age: u16,
    holds: Buttons,
}

impl Finger {
    fn spot_default() -> TouchSpot {
        TouchSpot::Hand
    }

    fn new(id: i32) -> Self {
        Self {
            id,
            on: FingerOn::Nothing,
            spot: Self::spot_default(),
            age: 0,
            holds: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Asked {
    spot: TouchSpot,
    left: u8,
}

impl Default for Asked {
    fn default() -> Self {
        Self {
            spot: TouchSpot::Hand,
            left: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Room {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    dot: i32,
}

#[derive(Clone, Copy, Debug)]
struct SpotWork {
    holds: Buttons,
    lasts: u8,
    stops: bool,
    as_long: bool,
}

impl SpotWork {
    const NONE: Self = Self {
        holds: 0,
        lasts: 0,
        stops: false,
        as_long: false,
    };
}

const fn make_spot_works() -> [SpotWork; TOUCH_SHAPES] {
    let mut works = [SpotWork::NONE; TOUCH_SHAPES];
    works[TouchSpot::Hand as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: SHORTLY,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Prompt as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: SHORTLY,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Menu as usize] = SpotWork {
        holds: BUTTON_X,
        lasts: MOMENT,
        stops: true,
        as_long: false,
    };
    works[TouchSpot::Party as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: MOMENT,
        stops: true,
        as_long: false,
    };
    works[TouchSpot::Time as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: MOMENT,
        stops: true,
        as_long: false,
    };
    works[TouchSpot::Map as usize] = SpotWork {
        holds: BUTTON_SELECT,
        lasts: MOMENT,
        stops: true,
        as_long: false,
    };
    works[TouchSpot::Dash as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Next as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Move as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: JUST,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::Stop as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Drink as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Dance1 as usize] = SpotWork {
        holds: BUTTON_X,
        lasts: SHORTLY,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::Dance2 as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: SHORTLY,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::Dance3 as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: SHORTLY,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::Dance4 as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: SHORTLY,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::Dance5 as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: SHORTLY,
        stops: false,
        as_long: false,
    };
    works[TouchSpot::LeftArm as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::RightArm as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Laugh as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Startle as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterA as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterB as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterL as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterR as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterX as usize] = SpotWork {
        holds: BUTTON_X,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LetterY as usize] = SpotWork {
        holds: BUTTON_Y,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Code as usize] = SpotWork {
        holds: BUTTON_L | BUTTON_R | BUTTON_A,
        lasts: SHORTLY,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Back as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Done as usize] = SpotWork {
        holds: BUTTON_START,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Erase as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Delete as usize] = SpotWork {
        holds: BUTTON_L | BUTTON_R,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Reset as usize] = SpotWork {
        holds: BUTTON_START,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Leave as usize] = SpotWork {
        holds: BUTTON_B | BUTTON_START,
        lasts: JUST,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Less as usize] = SpotWork {
        holds: BUTTON_LEFT,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::More as usize] = SpotWork {
        holds: BUTTON_RIGHT,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::LessTen as usize] = SpotWork {
        holds: BUTTON_DOWN,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::MoreTen as usize] = SpotWork {
        holds: BUTTON_UP,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::PageUp as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::PageDown as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Before as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::After as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Run as usize] = SpotWork {
        holds: BUTTON_L | BUTTON_R,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Boost as usize] = SpotWork {
        holds: BUTTON_B,
        lasts: SHORTLY,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::TurnLeft as usize] = SpotWork {
        holds: BUTTON_L,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::TurnRight as usize] = SpotWork {
        holds: BUTTON_R,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Nearer as usize] = SpotWork {
        holds: BUTTON_A,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works[TouchSpot::Farther as usize] = SpotWork {
        holds: BUTTON_X,
        lasts: 0,
        stops: false,
        as_long: true,
    };
    works
}

static SPOT_WORKS: [SpotWork; TOUCH_SHAPES] = make_spot_works();

/// What the button under the right thumb says it does.
#[must_use]
pub fn deed_word(deed: TouchDeed, japanese: bool) -> Option<&'static str> {
    let words = match deed {
        TouchDeed::None => return None,
        TouchDeed::Talk => ("Talk", "はなす"),
        TouchDeed::Look => ("Look", "しらべる"),
        TouchDeed::Open => ("Open", "あける"),
        TouchDeed::Save => ("Save", "セーブ"),
        TouchDeed::Enter => ("Enter", "はいる"),
        TouchDeed::BoardEpoch => ("Board", "のる"),
        TouchDeed::BoardDactyls => ("Fly", "とぶ"),
        TouchDeed::Land => ("Land", "おりる"),
        TouchDeed::Go => ("Go", "いく"),
    };
    Some(if japanese { words.1 } else { words.0 })
}

/// `touch_spot_word`: a button's word, or `None` when its picture is enough.
#[must_use]
pub fn touch_spot_word(spot: TouchSpot, japanese: bool, deed: TouchDeed) -> Option<&'static str> {
    if spot == TouchSpot::Hand {
        return deed_word(deed, japanese);
    }
    let words = match spot {
        TouchSpot::Menu => ("Menu", "メニュー"),
        TouchSpot::Party => ("Party", "なかま"),
        TouchSpot::Time => ("Time", "じだい"),
        TouchSpot::Map => ("Map", "ちず"),
        TouchSpot::Dash => ("Run", "はしる"),
        TouchSpot::Move => ("Move", "うごかす"),
        TouchSpot::Stop => ("Stop", "とまる"),
        TouchSpot::Drink => ("Drink", "のむ"),
        TouchSpot::Dance1 => ("1", "1"),
        TouchSpot::Dance2 => ("2", "2"),
        TouchSpot::Dance3 => ("3", "3"),
        TouchSpot::Dance4 => ("4", "4"),
        TouchSpot::Dance5 => ("5", "5"),
        TouchSpot::LeftArm => ("Left", "ひだりて"),
        TouchSpot::RightArm => ("Right", "みぎて"),
        TouchSpot::Laugh => ("Laugh", "わらう"),
        TouchSpot::Startle => ("Gasp", "おどろく"),
        TouchSpot::Code => ("Code", "あんごう"),
        TouchSpot::Leave => ("Close", "とじる"),
        TouchSpot::Delete => ("Delete", "けす"),
        TouchSpot::Reset => ("Reset", "もとにもどす"),
        TouchSpot::LessTen => ("-10", "-10"),
        TouchSpot::MoreTen => ("+10", "+10"),
        TouchSpot::Run => ("Run", "にげる"),
        TouchSpot::Boost => ("Boost", "ブースト"),
        _ => return None,
    };
    Some(if japanese { words.1 } else { words.0 })
}

#[must_use]
pub fn touch_word_letters(spot: TouchSpot, japanese: bool, deed: TouchDeed) -> usize {
    touch_spot_word(spot, japanese, deed)
        .map_or(0, |word| word.chars().count())
}

#[must_use]
pub fn touch_spot_shape(spot: TouchSpot) -> TouchShape {
    let letter = (spot as u8) >= (TouchSpot::LetterA as u8)
        && (spot as u8) <= (TouchSpot::LetterY as u8);
    if letter {
        return TouchShape {
            wide: USUAL as u8,
            high: USUAL as u8,
            captioned: false,
        };
    }
    match spot {
        TouchSpot::Hand
        | TouchSpot::Menu
        | TouchSpot::Stop
        | TouchSpot::Drink
        | TouchSpot::Boost => TouchShape {
            wide: LARGE as u8,
            high: LARGE as u8,
            captioned: true,
        },
        TouchSpot::Pause => TouchShape {
            wide: PAUSE as u8,
            high: PAUSE as u8,
            captioned: false,
        },
        TouchSpot::Prompt => TouchShape {
            wide: TOUCH_PROMPT as u8,
            high: TOUCH_PROMPT as u8,
            captioned: false,
        },
        TouchSpot::Next => TouchShape {
            wide: USUAL as u8,
            high: USUAL as u8,
            captioned: false,
        },
        TouchSpot::Back
        | TouchSpot::Done
        | TouchSpot::Erase
        | TouchSpot::Type
        | TouchSpot::Less
        | TouchSpot::More
        | TouchSpot::LessTen
        | TouchSpot::MoreTen
        | TouchSpot::PageUp
        | TouchSpot::PageDown
        | TouchSpot::Before
        | TouchSpot::After
        | TouchSpot::TurnLeft
        | TouchSpot::TurnRight
        | TouchSpot::Nearer
        | TouchSpot::Farther => TouchShape {
            wide: USUAL as u8,
            high: FLAT as u8,
            captioned: false,
        },
        TouchSpot::Leave | TouchSpot::Delete | TouchSpot::Reset => TouchShape {
            wide: USUAL as u8,
            high: FLAT as u8,
            captioned: true,
        },
        _ => TouchShape {
            wide: USUAL as u8,
            high: USUAL as u8,
            captioned: true,
        },
    }
}

#[must_use]
pub fn touch_spot_wide(spot: TouchSpot, japanese: bool, deed: TouchDeed) -> i32 {
    const LETTER: i32 = 8;
    const OUTLINE: i32 = 1;
    let shape = touch_spot_shape(spot);
    let word = if shape.captioned {
        touch_word_letters(spot, japanese, deed) as i32 * LETTER + 2 * OUTLINE
    } else {
        0
    };
    word.max(i32::from(shape.wide))
}

#[must_use]
pub fn touch_spot_high(spot: TouchSpot) -> i32 {
    let shape = touch_spot_shape(spot);
    i32::from(shape.high) + if shape.captioned { CAPTION_BELOW } else { 0 }
}

fn smaller(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}

fn find_room(env: &TouchEnv) -> Room {
    let window = env.display;
    let mut room = Room {
        left: window.safe_left,
        top: window.safe_top,
        right: window.width - window.safe_right,
        bottom: window.height - window.safe_bottom,
        dot: 0,
    };
    let wide = room.right - room.left;
    let high = room.bottom - room.top;
    let scale = if window.scale > 0.0 { window.scale } else { 1.0 };
    let most = (DOT_MOST * scale) as i32;
    let mut dot = smaller(
        smaller(wide / ALL_WIDE, high / ALL_HIGH),
        if most > 1 { most } else { 1 },
    );
    dot = smaller(dot, smaller(window.width, window.height) / SCREEN_LINES as i32);
    if dot < 0 {
        dot = 0;
    }
    room.dot = dot;
    room
}

fn word_beyond(room: &Room, spot: TouchSpot, env: &TouchEnv, deed: TouchDeed) -> i32 {
    (touch_spot_wide(spot, env.japanese, deed) - i32::from(touch_spot_shape(spot).wide)) / 2
        * room.dot
}

fn place_by_right(
    room: &Room,
    spot: TouchSpot,
    right: i32,
    bottom: i32,
    env: &TouchEnv,
    deed: TouchDeed,
) -> TouchPlace {
    let wide = touch_spot_wide(spot, env.japanese, deed) * room.dot;
    let high = touch_spot_high(spot) * room.dot;
    TouchPlace {
        x: right + word_beyond(room, spot, env, deed) - wide,
        y: bottom - high,
        wide,
        high,
    }
}

fn place_by_left(
    room: &Room,
    spot: TouchSpot,
    left: i32,
    bottom: i32,
    env: &TouchEnv,
    deed: TouchDeed,
) -> TouchPlace {
    let mut place = place_by_right(room, spot, 0, bottom, env, deed);
    place.x = left - word_beyond(room, spot, env, deed);
    place
}

fn place_over(
    room: &Room,
    spot: TouchSpot,
    places: &[TouchPlace; TOUCH_SPOTS],
    other: TouchSpot,
    env: &TouchEnv,
    deed: TouchDeed,
) -> TouchPlace {
    let other_place = places.get(other as usize).copied().unwrap_or_default();
    let right = other_place.x + other_place.wide - word_beyond(room, other, env, deed);
    place_by_right(
        room,
        spot,
        right,
        other_place.y - GAP * room.dot,
        env,
        deed,
    )
}

fn place_beside(
    room: &Room,
    spot: TouchSpot,
    places: &[TouchPlace; TOUCH_SPOTS],
    other: TouchSpot,
    env: &TouchEnv,
    deed: TouchDeed,
) -> TouchPlace {
    let other_place = places.get(other as usize).copied().unwrap_or_default();
    let left = other_place.x + word_beyond(room, other, env, deed);
    place_by_right(
        room,
        spot,
        left - GAP * room.dot,
        other_place.y + other_place.high,
        env,
        deed,
    )
}

fn column_at(env: &TouchEnv, column: i32) -> i32 {
    let width = env.display.width;
    if width <= 0 {
        return 0;
    }
    (column + i32::from(env.view.margin)) * width
        / (SCREEN_WIDTH as i32 + 2 * i32::from(env.view.margin))
}

fn line_at(env: &TouchEnv, line: i32) -> i32 {
    let denominator = SCREEN_LINES as i32 + 2 * i32::from(env.view.margin_rows);
    if denominator <= 0 {
        return 0;
    }
    env.view.top
        + (line + env.rows_above) * env.view.high / denominator
}

fn prompt_place(room: &Room, env: &TouchEnv, doing: &TouchGame) -> TouchPlace {
    let dot = room.dot;
    let side = TOUCH_PROMPT * dot;
    let x = column_at(env, i32::from(doing.prompt.x)) - side / 2;
    let y = line_at(env, i32::from(doing.prompt.y))
        - if doing.prompt.hangs { 0 } else { side };
    let left = room.left + EDGE * dot;
    let right = room.right - EDGE * dot - side;
    let top = room.top + EDGE * dot;
    let bottom = room.bottom - EDGE * dot - side;
    TouchPlace {
        x: if x < left { left } else { smaller(x, right) },
        y: if y < top { top } else { smaller(y, bottom) },
        wide: side,
        high: side,
    }
}

fn is_beside_windows(room: &Room, env: &TouchEnv) -> bool {
    column_at(env, 0) >= room.left + (EDGE + USUAL) * room.dot
}

fn foot(room: &Room, env: &TouchEnv, doing: &TouchGame) -> i32 {
    let bottom = room.bottom - EDGE * room.dot;
    let beside = is_beside_windows(room, env) && doing.layout != TouchLayout::Race;
    if doing.free_to <= doing.free_from || beside {
        return bottom;
    }
    smaller(bottom, line_at(env, i32::from(doing.free_to)) - EDGE / 2 * room.dot)
}

fn place_menu_spots(
    room: &Room,
    places: &mut [TouchPlace; TOUCH_SPOTS],
    env: &TouchEnv,
    doing: &TouchGame,
) {
    const STEPS: [(TouchSpot, bool, u8); 16] = [
        (TouchSpot::Back, true, 0),
        (TouchSpot::Erase, true, 0),
        (TouchSpot::Less, true, 1),
        (TouchSpot::Before, true, 1),
        (TouchSpot::Reset, true, 1),
        (TouchSpot::LessTen, true, 2),
        (TouchSpot::Done, false, 0),
        (TouchSpot::Delete, false, 0),
        (TouchSpot::Next, false, 0),
        (TouchSpot::More, false, 1),
        (TouchSpot::After, false, 1),
        (TouchSpot::Type, false, 1),
        (TouchSpot::PageDown, false, 1),
        (TouchSpot::MoreTen, false, 2),
        (TouchSpot::PageUp, false, 2),
        (TouchSpot::Leave, false, 3),
    ];
    let dot = room.dot;
    let left = room.left + EDGE * dot;
    let right = room.right - EDGE * dot;
    let bottom = foot(room, env, doing);
    let step = (FLAT + GAP) * dot;
    for &(spot, at_left, level) in &STEPS {
        let stands = bottom - i32::from(level) * step;
        let place = if at_left {
            place_by_left(room, spot, left, stands, env, doing.deed)
        } else {
            place_by_right(room, spot, right, stands, env, doing.deed)
        };
        if let Some(slot) = places.get_mut(spot as usize) {
            *slot = place;
        }
    }
}

fn place_battle_spots(
    room: &Room,
    places: &mut [TouchPlace; TOUCH_SPOTS],
    env: &TouchEnv,
    doing: &TouchGame,
) {
    let dot = room.dot;
    let left = room.left + EDGE * dot;
    let right = room.right - EDGE * dot;
    let bottom = foot(room, env, doing);
    places[TouchSpot::Back as usize] =
        place_by_left(room, TouchSpot::Back, left, bottom, env, doing.deed);
    places[TouchSpot::Run as usize] = place_by_left(
        room,
        TouchSpot::Run,
        left,
        places[TouchSpot::Back as usize].y - GAP * dot,
        env,
        doing.deed,
    );
    places[TouchSpot::Next as usize] =
        place_by_right(room, TouchSpot::Next, right, bottom, env, doing.deed);
    places[TouchSpot::Done as usize] =
        place_by_right(room, TouchSpot::Done, right, bottom, env, doing.deed);
    places[TouchSpot::PageDown as usize] = place_over(
        room,
        TouchSpot::PageDown,
        places,
        TouchSpot::Done,
        env,
        doing.deed,
    );
    places[TouchSpot::PageUp as usize] = place_over(
        room,
        TouchSpot::PageUp,
        places,
        TouchSpot::PageDown,
        env,
        doing.deed,
    );
    places[TouchSpot::Move as usize] = place_over(
        room,
        TouchSpot::Move,
        places,
        TouchSpot::Next,
        env,
        doing.deed,
    );
    if doing.spots & TouchSpot::PageDown.bit() != 0 {
        places[TouchSpot::Move as usize] = if is_beside_windows(room, env) {
            place_over(
                room,
                TouchSpot::Move,
                places,
                TouchSpot::PageUp,
                env,
                doing.deed,
            )
        } else {
            place_beside(
                room,
                TouchSpot::Move,
                places,
                TouchSpot::Done,
                env,
                doing.deed,
            )
        };
    }
}

fn place_race_spots(
    room: &Room,
    places: &mut [TouchPlace; TOUCH_SPOTS],
    env: &TouchEnv,
    doing: &TouchGame,
) {
    let right = room.right - EDGE * room.dot;
    let bottom = foot(room, env, doing);
    places[TouchSpot::Boost as usize] =
        place_by_right(room, TouchSpot::Boost, right, bottom, env, doing.deed);
    places[TouchSpot::TurnRight as usize] = place_over(
        room,
        TouchSpot::TurnRight,
        places,
        TouchSpot::Boost,
        env,
        doing.deed,
    );
    places[TouchSpot::TurnLeft as usize] = place_beside(
        room,
        TouchSpot::TurnLeft,
        places,
        TouchSpot::TurnRight,
        env,
        doing.deed,
    );
    places[TouchSpot::Nearer as usize] = place_over(
        room,
        TouchSpot::Nearer,
        places,
        TouchSpot::TurnRight,
        env,
        doing.deed,
    );
    places[TouchSpot::Farther as usize] = place_beside(
        room,
        TouchSpot::Farther,
        places,
        TouchSpot::Nearer,
        env,
        doing.deed,
    );
}

fn pause_place(room: &Room, env: &TouchEnv, doing: &TouchGame) -> TouchPlace {
    let edge = EDGE * room.dot;
    let side = PAUSE * room.dot;
    let mut top = room.top + edge;
    let from = line_at(env, i32::from(doing.free_from)) + edge;
    if doing.layout == TouchLayout::Battle && !is_beside_windows(room, env) && from > top {
        top = from;
    }
    TouchPlace {
        x: room.left + edge,
        y: top,
        wide: side,
        high: side,
    }
}

fn place_asked_spots(
    room: &Room,
    places: &mut [TouchPlace; TOUCH_SPOTS],
    env: &TouchEnv,
    doing: &TouchGame,
) {
    const ROW_MOST: i32 = 6;
    const EACH_WIDE: i32 = USUAL + GAP;
    const EACH_HIGH: i32 = USUAL + CAPTION_BELOW + GAP;
    const FEW: i32 = 4;
    const ALONE: [TouchSpot; 2] = [TouchSpot::Stop, TouchSpot::Drink];
    const SEVERAL: [TouchSpot; 16] = [
        TouchSpot::Dance1,
        TouchSpot::Dance2,
        TouchSpot::Dance3,
        TouchSpot::Dance4,
        TouchSpot::Dance5,
        TouchSpot::LeftArm,
        TouchSpot::RightArm,
        TouchSpot::Laugh,
        TouchSpot::Startle,
        TouchSpot::LetterA,
        TouchSpot::LetterB,
        TouchSpot::LetterL,
        TouchSpot::LetterR,
        TouchSpot::LetterX,
        TouchSpot::LetterY,
        TouchSpot::Code,
    ];
    let dot = room.dot;
    let right = room.right - EDGE * dot;
    let mut bottom = foot(room, env, doing);
    let mut count = 0i32;
    for &spot in &ALONE {
        places[spot as usize] = place_by_right(room, spot, right, bottom, env, doing.deed);
    }
    for &spot in &SEVERAL {
        if doing.spots & spot.bit() != 0 {
            count += 1;
        }
    }
    let across_unclamped = if doing.layout == TouchLayout::Walk {
        bottom = places[TouchSpot::Menu as usize].y - GAP * dot;
        ROW_MOST
    } else {
        if doing.spots & TouchSpot::Stop.bit() != 0 {
            bottom = places[TouchSpot::Stop as usize].y - GAP * dot;
        }
        if count > FEW { ROW_MOST / 2 } else { FEW / 2 }
    };
    let across = if count < across_unclamped {
        count
    } else {
        across_unclamped
    };
    if across > 0 {
        let mut n = 0i32;
        for &spot in &SEVERAL {
            if doing.spots & spot.bit() == 0 {
                continue;
            }
            let from_right = across - 1 - n % across;
            let rows_below = (count - 1) / across - n / across;
            places[spot as usize] = place_by_right(
                room,
                spot,
                right - from_right * EACH_WIDE * dot,
                bottom - rows_below * EACH_HIGH * dot,
                env,
                doing.deed,
            );
            n += 1;
        }
    }
}

fn place_spots(
    room: &Room,
    places: &mut [TouchPlace; TOUCH_SPOTS],
    env: &TouchEnv,
    doing: &TouchGame,
) {
    let dot = room.dot;
    let right = room.right - EDGE * dot;
    let bottom = room.bottom - EDGE * dot;
    let mut there = doing.spots | TouchSpot::Pause.bit();

    places[TouchSpot::Hand as usize] =
        place_by_right(room, TouchSpot::Hand, right, bottom, env, doing.deed);
    places[TouchSpot::Menu as usize] = place_over(
        room,
        TouchSpot::Menu,
        places,
        TouchSpot::Hand,
        env,
        doing.deed,
    );
    places[TouchSpot::Dash as usize] = place_beside(
        room,
        TouchSpot::Dash,
        places,
        TouchSpot::Hand,
        env,
        doing.deed,
    );
    places[TouchSpot::Party as usize] = place_beside(
        room,
        TouchSpot::Party,
        places,
        TouchSpot::Menu,
        env,
        doing.deed,
    );
    places[TouchSpot::Time as usize] = place_beside(
        room,
        TouchSpot::Time,
        places,
        TouchSpot::Menu,
        env,
        doing.deed,
    );
    places[TouchSpot::Map as usize] = place_by_right(
        room,
        TouchSpot::Map,
        right,
        room.top + (EDGE + touch_spot_high(TouchSpot::Map)) * dot,
        env,
        doing.deed,
    );
    places[TouchSpot::Pause as usize] = pause_place(room, env, doing);
    places[TouchSpot::Prompt as usize] = prompt_place(room, env, doing);
    place_race_spots(room, places, env, doing);
    if doing.layout == TouchLayout::Battle {
        place_menu_spots(room, places, env, doing);
        place_battle_spots(room, places, env, doing);
    } else {
        place_menu_spots(room, places, env, doing);
        places[TouchSpot::Next as usize] =
            place_by_right(room, TouchSpot::Next, right, foot(room, env, doing), env, doing.deed);
        places[TouchSpot::Move as usize] = if doing.layout == TouchLayout::Menu {
            place_by_left(
                room,
                TouchSpot::Move,
                room.left + EDGE * dot,
                places[TouchSpot::Back as usize].y - GAP * dot,
                env,
                doing.deed,
            )
        } else {
            place_over(
                room,
                TouchSpot::Move,
                places,
                TouchSpot::Next,
                env,
                doing.deed,
            )
        };
    }
    place_asked_spots(room, places, env, doing);
    if there & (TouchSpot::Stop.bit() | TouchSpot::Drink.bit()) != 0 {
        there &= !TouchSpot::Hand.bit();
    }
    for (spot, place) in places.iter_mut().enumerate() {
        if (there >> spot) & 1 == 0 {
            *place = TouchPlace::default();
        }
    }
}

fn has_stick(doing: &TouchGame) -> bool {
    matches!(doing.layout, TouchLayout::Walk | TouchLayout::Race)
}

fn stick_at_rest(room: &Room, env: &TouchEnv, doing: &TouchGame) -> TouchStick {
    let x = (room.left + (EDGE + TOUCH_STICK / 2) * room.dot) as f32;
    let y = (foot(room, env, doing) - TOUCH_STICK / 2 * room.dot) as f32;
    TouchStick {
        there: false,
        held: false,
        ways: 0,
        x,
        y,
        knob_x: x,
        knob_y: y,
    }
}

fn move_stick(stick: &mut TouchStick, room: &Room, x: f32, y: f32) {
    let reach = (STICK_REACH * room.dot) as f32;
    let across = x - stick.x;
    let down = y - stick.y;
    let far = across.hypot(down);
    if far > reach && far > 0.0 {
        stick.x += across * (far - reach) / far;
        stick.y += down * (far - reach) / far;
    }
    stick.knob_x = x;
    stick.knob_y = y;
}

fn stick_points(stick: &TouchStick, room: &Room, doing: &TouchGame) -> Buttons {
    const WAYS: [Buttons; 8] = [
        BUTTON_RIGHT,
        BUTTON_RIGHT | BUTTON_DOWN,
        BUTTON_DOWN,
        BUTTON_DOWN | BUTTON_LEFT,
        BUTTON_LEFT,
        BUTTON_LEFT | BUTTON_UP,
        BUTTON_UP,
        BUTTON_UP | BUTTON_RIGHT,
    ];
    let turn = 2.0 * std::f32::consts::PI;
    let kept = 0.14f32;
    let eight = doing.eight_ways || doing.layout == TouchLayout::Race;
    let count = if eight { 8u32 } else { 4u32 };
    let apart = if eight { 1usize } else { 2usize };
    let across = stick.knob_x - stick.x;
    let down = stick.knob_y - stick.y;
    let share = turn / count as f32;
    let threshold = if stick.ways == 0 { STICK_BEGINS } else { STICK_ENDS } * room.dot;
    if across.hypot(down) < threshold as f32 {
        return 0;
    }
    let angle = down.atan2(across);
    if stick.ways != 0 {
        for way in 0..count as usize {
            let target = way as f32 * share;
            let diff = angle - target;
            let away = diff - turn * (diff / turn).round();
            if WAYS[way * apart] == stick.ways && away.abs() < share / 2.0 + kept {
                return stick.ways;
            }
        }
    }
    let rounded = (angle / share).round() as i32;
    let nearest = (rounded + count as i32).rem_euclid(count as i32) as usize;
    WAYS[nearest * apart]
}

fn is_there(doing: &TouchGame, spot: TouchSpot) -> bool {
    doing.spots & spot.bit() != 0
}

fn spot_buttons(doing: &TouchGame, spot: TouchSpot) -> Buttons {
    if spot == TouchSpot::Done && doing.done_confirms {
        BUTTON_A
    } else {
        SPOT_WORKS[spot as usize].holds
    }
}

fn spot_holds(doing: &TouchGame, spot: TouchSpot) -> Buttons {
    let lasting = doing.layout == TouchLayout::Walk
        && (spot == TouchSpot::Hand || spot == TouchSpot::Prompt);
    if !SPOT_WORKS[spot as usize].as_long || (!is_there(doing, spot) && !lasting) {
        return 0;
    }
    spot_buttons(doing, spot)
}

fn find_dot(env: &TouchEnv, x: f32, y: f32) -> (i32, i32) {
    let width = env.display.width;
    let height = env.display.height;
    if width <= 0 || height <= 0 {
        return (0, 0);
    }
    let columns = (SCREEN_WIDTH as i32 + 2 * i32::from(env.view.margin)) as f32;
    let lines = (SCREEN_LINES as i32 + 2 * i32::from(env.view.margin_rows)) as f32;
    let column =
        (x / width as f32 * columns).floor() as i32 - i32::from(env.view.margin);
    let line = if env.view.high <= 0 {
        0
    } else {
        ((y - env.view.top as f32) / env.view.high as f32 * lines).floor() as i32
            - env.rows_above
    };
    (column, line)
}

/// The state and controls of the touch screen (`touch.c`'s static variables).
#[derive(Clone, Debug)]
pub struct TouchState {
    fingers: [Finger; TOUCHES_MOST],
    finger_count: usize,
    shows: bool,
    was_read: bool,
    tapped: bool,
    tap_x: f32,
    tap_y: f32,
    point: TouchPoint,
    point_finger: i32,
    point_new: bool,
    point_from: i32,
    choice: TouchChoice,
    choice_left: u8,
    doing: TouchGame,
    next_game: Option<TouchGame>,
    passing: u8,
    stick: TouchStick,
    dashes: bool,
    asked: Asked,
    asked_state: TouchAskedState,
    screen_wide: i32,
    screen_high: i32,
    env: TouchEnv,
    keyboard_switched: bool,
}

impl Default for TouchState {
    fn default() -> Self {
        Self {
            fingers: [Finger::default(); TOUCHES_MOST],
            finger_count: 0,
            shows: false,
            was_read: false,
            tapped: false,
            tap_x: 0.0,
            tap_y: 0.0,
            point: TouchPoint::default(),
            point_finger: 0,
            point_new: false,
            point_from: 0,
            choice: TouchChoice::default(),
            choice_left: 0,
            doing: TouchGame::default(),
            next_game: None,
            passing: 0,
            stick: TouchStick::default(),
            dashes: false,
            asked: Asked::default(),
            asked_state: TouchAskedState::default(),
            screen_wide: 0,
            screen_high: 0,
            env: TouchEnv::default(),
            keyboard_switched: false,
        }
    }
}

impl TouchState {
    /// Sets the display/view/picture values that the next read uses.
    pub fn set_environment(&mut self, env: TouchEnv) {
        self.env = env;
    }

    /// Sets what the game is doing, as `touch_game()` does each update.
    pub fn set_game(&mut self, game: TouchGame) {
        self.next_game = Some(game);
    }

    /// The script-asked state (`touch_asked.c`).
    #[must_use]
    pub fn asked(&self) -> &TouchAskedState {
        &self.asked_state
    }

    pub fn touch_script_asks(&mut self, place: u16, button: Buttons) {
        self.asked_state.script_asks(place, button);
    }

    #[must_use]
    pub fn doing(&self) -> &TouchGame {
        &self.doing
    }

    #[must_use]
    pub fn point(&self) -> TouchPoint {
        self.point
    }

    #[must_use]
    pub fn choice(&self) -> TouchChoice {
        self.choice
    }

    /// Returns and clears whether a tap asked for the system keyboard.
    pub fn take_keyboard_switch(&mut self) -> bool {
        std::mem::take(&mut self.keyboard_switched)
    }

    fn spot_places(&self) -> ([TouchPlace; TOUCH_SPOTS], TouchStick, i32) {
        let room = find_room(&self.env);
        let mut places = [TouchPlace::default(); TOUCH_SPOTS];
        if room.dot == 0 {
            return (
                places,
                touch_stick_default(),
                0,
            );
        }
        place_spots(&room, &mut places, &self.env, &self.doing);
        let mut shown = if self.stick.held {
            self.stick
        } else {
            stick_at_rest(&room, &self.env, &self.doing)
        };
        shown.there = has_stick(&self.doing);
        (places, shown, room.dot)
    }

    /// `touch_spot_places`: where the controls are now and the size of a dot.
    pub fn touch_spot_places(&self) -> ([TouchPlace; TOUCH_SPOTS], TouchStick, i32) {
        self.spot_places()
    }

    #[must_use]
    pub fn column_beside_stick(&self) -> i32 {
        const APART: i32 = 4;
        let room = find_room(&self.env);
        let right = room.left + (EDGE + TOUCH_STICK) * room.dot;
        let wide = self.env.display.width;
        if wide <= 0 {
            return 0;
        }
        right * (SCREEN_WIDTH as i32 + 2 * i32::from(self.env.view.margin)) / wide
            - i32::from(self.env.view.margin)
            + APART
    }

    fn touch_spot_held_at(&self, spot: TouchSpot) -> bool {
        if spot == TouchSpot::Prompt {
            return true;
        }
        if (self.asked.left != 0 && self.asked.spot == spot)
            || (spot == TouchSpot::Dash && self.dashes)
        {
            return true;
        }
        for finger in self.fingers.iter().take(self.finger_count) {
            let shows_it = finger.on == FingerOn::Spot
                || (finger.on == FingerOn::Picture && spot == TouchSpot::Next);
            if shows_it && finger.spot == spot {
                return true;
            }
        }
        false
    }

    /// `touch_spot_held`: whether a button is held or was just tapped.
    #[must_use]
    pub fn touch_spot_held(&self, spot: TouchSpot) -> bool {
        self.touch_spot_held_at(spot)
    }

    fn forget_asked(&mut self) {
        self.asked = Asked::default();
    }

    fn give_point_up(&mut self) {
        self.point.held = false;
        self.point.given_up = true;
        self.choice.on = NO_TARGET;
        self.choice.taken = NO_TARGET;
    }

    fn change_layout(&mut self, now: TouchGame) {
        self.doing = now;
        self.forget_asked();
        self.give_point_up();
        for finger in self.fingers.iter_mut().take(self.finger_count) {
            let runs = finger.on == FingerOn::Spot && finger.spot == TouchSpot::Dash;
            if finger.on != FingerOn::Stick && !runs {
                finger.on = FingerOn::Nothing;
            }
            finger.holds = 0;
        }
    }

    fn follow_game(&mut self) {
        let mut now = self
            .next_game
            .take()
            .unwrap_or_else(|| self.doing.clone());
        now.spots &= !TouchSpot::Prompt.bit();
        if now.deed == TouchDeed::None {
            now.spots &= !TouchSpot::Hand.bit();
        } else if now.prompt_shown {
            now.spots |= TouchSpot::Prompt.bit();
        }
        if now.layout == self.doing.layout {
            if now.target_count != self.doing.target_count {
                self.give_point_up();
            }
            self.doing = now;
            self.passing = 0;
        } else if now.may_pass && self.passing < PASSES {
            self.passing += 1;
            self.doing.spots &= !(TouchSpot::Prompt.bit() | TouchSpot::Next.bit());
            self.doing.target_count = 0;
        } else {
            self.change_layout(now);
            self.passing = 0;
        }
        if self.asked.left != 0 {
            self.asked.left -= 1;
        }
        if self.choice_left != 0 {
            self.choice_left -= 1;
            if self.choice_left == 0 {
                self.choice.taken = NO_TARGET;
            }
        }
    }

    fn ask(&mut self, spot: TouchSpot) {
        let lasts = SPOT_WORKS[spot as usize].lasts;
        if lasts != 0 {
            self.asked = Asked {
                spot,
                left: if self.doing.layout == TouchLayout::Dial {
                    DIAL_TURNS
                } else {
                    lasts
                },
            };
        }
    }

    fn asked_holds(&self) -> Buttons {
        const PRESS: u8 = 4;
        if self.asked.left == 0 {
            return 0;
        }
        let work = SPOT_WORKS[self.asked.spot as usize];
        if self.doing.new_presses_only
            && work.stops
            && !(MOMENT.wrapping_sub(self.asked.left) / PRESS).is_multiple_of(2)
        {
            return 0;
        }
        spot_buttons(&self.doing, self.asked.spot)
    }

    fn spot_at(&self, room: &Room, x: f32, y: f32) -> Option<TouchSpot> {
        let mut places = [TouchPlace::default(); TOUCH_SPOTS];
        place_spots(room, &mut places, &self.env, &self.doing);
        let beside = (GAP / 2 * room.dot) as f32;
        for (spot, place) in places.iter().enumerate() {
            if place.wide != 0
                && x >= place.x as f32 - beside
                && x < (place.x + place.wide) as f32 + beside
                && y >= place.y as f32 - beside
                && y < (place.y + place.high) as f32 + beside
            {
                return TouchSpot::from_index(spot);
            }
        }
        None
    }

    fn on_stick_side(room: &Room, x: f32, y: f32) -> bool {
        const SHARE: f32 = 0.45;
        x < room.left as f32 + SHARE * (room.right - room.left) as f32
            && y >= (room.top + (EDGE + PAUSE) * room.dot) as f32
    }

    fn touches_picture_itself(&self) -> bool {
        matches!(self.doing.layout, TouchLayout::Menu | TouchLayout::Battle)
    }

    fn script_asks(&self) -> bool {
        let all = (1u64 << (TouchSpot::Code as u8 + 1)) - (1u64 << TouchSpot::Stop as u8);
        self.doing.spots & all != 0
    }

    fn target_at(&self, x: f32, y: f32) -> i8 {
        const REACH: i32 = 6;
        let (column, line) = find_dot(&self.env, x, y);
        let mut best = 0i32;
        let mut found = NO_TARGET;
        for (n, target) in self
            .doing
            .targets
            .iter()
            .copied()
            .enumerate()
            .take(usize::from(self.doing.target_count).min(TOUCH_TARGETS))
        {
            let across = 2 * column + 1 - (2 * i32::from(target.x) + i32::from(target.wide));
            let down = 2 * line + 1 - (2 * i32::from(target.y) + i32::from(target.high));
            let far = across * across + down * down;
            let within = column >= i32::from(target.x) - REACH
                && column < i32::from(target.x) + i32::from(target.wide) + REACH
                && line >= i32::from(target.y) - REACH
                && line < i32::from(target.y) + i32::from(target.high) + REACH;
            if within && (found == NO_TARGET || far < best) {
                found = n as i8;
                best = far;
            }
        }
        found
    }

    fn came_down(&mut self, room: &Room, id: i32, x: f32, y: f32) -> Finger {
        let mut finger = Finger::new(id);
        if let Some(spot) = self.spot_at(room, x, y) {
            if spot == TouchSpot::Pause {
                finger.on = FingerOn::Pause;
            } else if !(spot == TouchSpot::Next && self.doing.layout == TouchLayout::Talk) {
                finger.on = FingerOn::Spot;
                finger.spot = spot;
                self.ask(spot);
                if spot == TouchSpot::Type {
                    self.keyboard_switched = true;
                }
            } else if self.touches_picture_itself() {
                finger.on = FingerOn::Picture;
                finger.spot = TouchSpot::Hand;
                self.point.number = self.point.number.wrapping_add(1);
                self.point.held = true;
                self.point_finger = id;
                self.point_new = true;
            } else if self.doing.target_count != 0 {
                finger.on = FingerOn::Targets;
            } else if has_stick(&self.doing) {
                if !self.stick.held && Self::on_stick_side(room, x, y) {
                    finger.on = FingerOn::Stick;
                    self.stick = TouchStick {
                        there: false,
                        held: true,
                        ways: 0,
                        x,
                        y,
                        knob_x: x,
                        knob_y: y,
                    };
                }
            } else if !self.script_asks() && self.doing.layout != TouchLayout::Dial {
                finger.on = FingerOn::Picture;
                finger.spot = if self.doing.layout == TouchLayout::Talk {
                    TouchSpot::Next
                } else {
                    TouchSpot::Hand
                };
                if self.doing.layout == TouchLayout::Talk {
                    self.ask(TouchSpot::Next);
                }
            }
        } else if self.touches_picture_itself() {
            finger.on = FingerOn::Picture;
            finger.spot = TouchSpot::Hand;
            self.point.number = self.point.number.wrapping_add(1);
            self.point.held = true;
            self.point_finger = id;
            self.point_new = true;
        } else if self.doing.target_count != 0 {
            finger.on = FingerOn::Targets;
        } else if has_stick(&self.doing) {
            if !self.stick.held && Self::on_stick_side(room, x, y) {
                finger.on = FingerOn::Stick;
                self.stick = TouchStick {
                    there: false,
                    held: true,
                    ways: 0,
                    x,
                    y,
                    knob_x: x,
                    knob_y: y,
                };
            }
        } else if !self.script_asks() && self.doing.layout != TouchLayout::Dial {
            finger.on = FingerOn::Picture;
            finger.spot = if self.doing.layout == TouchLayout::Talk {
                TouchSpot::Next
            } else {
                TouchSpot::Hand
            };
            if self.doing.layout == TouchLayout::Talk {
                self.ask(TouchSpot::Next);
            }
        }
        finger
    }

    fn finger_holds(&self, finger: &Finger) -> Buttons {
        match finger.on {
            FingerOn::Spot => spot_holds(&self.doing, finger.spot),
            FingerOn::Picture => {
                if self.touches_picture_itself() {
                    0
                } else if self.doing.layout == TouchLayout::Look {
                    BUTTON_B
                } else {
                    BUTTON_A
                }
            }
            FingerOn::Pause
            | FingerOn::Targets
            | FingerOn::Stick
            | FingerOn::Nothing => 0,
        }
    }

    fn was_lifted(&mut self, finger: &Finger) {
        const TAP: u16 = 15;
        const TAKEN_FOR: u8 = 30;
        if finger.on == FingerOn::Spot && finger.spot == TouchSpot::Dash && finger.age < TAP {
            self.dashes = !self.dashes;
        } else if finger.on == FingerOn::Targets && self.choice.on != NO_TARGET {
            self.choice.number = self.choice.number.wrapping_add(1);
            self.choice.taken = self.choice.on;
            self.choice_left = TAKEN_FOR;
        }
    }

    fn line_meant(&self, line: i32) -> i32 {
        const STILL_MEANT: i32 = 8;
        const NOWHERE: i32 = -0x1000;
        let first = i32::from(self.env.lowered_first);
        if self.env.lowered_by <= 0 || line < first {
            return line;
        }
        if line >= first + i32::from(self.env.lowered_by) {
            return line - i32::from(self.env.lowered_by);
        }
        if line < first + STILL_MEANT {
            first - 1
        } else {
            NOWHERE
        }
    }

    fn follow_point(&mut self, input: &Input) {
        if !self.point.held {
            return;
        }
        self.point.held = false;
        for touch in input.touches.iter().take(TOUCHES_MOST) {
            if touch.id == self.point_finger {
                let (column, line) = find_dot(&self.env, touch.x, touch.y);
                if self.point_new {
                    self.point_new = false;
                    self.point_from = line;
                }
                self.point.held = true;
                self.point.column = column as i16;
                self.point.line = self.line_meant(line) as i16;
                self.point.moved = (line - self.point_from) as i16;
            }
        }
    }

    fn follow_screen(&mut self) {
        let window = self.env.display;
        if window.width <= 0
            || window.height <= 0
            || (window.width == self.screen_wide && window.height == self.screen_high)
        {
            return;
        }
        if self.screen_wide != 0 {
            self.let_go();
        }
        self.screen_wide = window.width;
        self.screen_high = window.height;
    }

    fn follow_lifted(&mut self, input: &Input) {
        for index in 0..self.finger_count {
            let mut still = false;
            for touch in input.touches.iter().take(TOUCHES_MOST) {
                still = still || touch.id == self.fingers[index].id;
            }
            if !still {
                let finger = self.fingers[index];
                self.was_lifted(&finger);
            }
        }
        self.choice.on = NO_TARGET;
    }

    fn read_inner(&mut self, input: &Input) {
        let mut now = [Finger::default(); TOUCHES_MOST];
        let mut count = 0usize;
        let mut on_stick = false;
        let shown = self.shows;
        let room = find_room(&self.env);
        let there = room.dot != 0;

        self.tapped = false;
        self.asked_state.update();
        self.follow_screen();
        self.follow_game();
        self.follow_lifted(input);
        if !self.was_read {
            self.was_read = true;
            self.shows = self.env.display.full_screen_switch == 0;
        }
        for touch in input.touches.iter().take(TOUCHES_MOST) {
            let before = self
                .fingers
                .iter()
                .take(self.finger_count)
                .find(|finger| finger.id == touch.id)
                .copied();
            let x = touch.x;
            let y = touch.y;
            let mut finger = if let Some(mut finger) = before {
                finger.age = finger.age.saturating_add(1);
                finger
            } else {
                self.tapped = true;
                self.tap_x = x;
                self.tap_y = y;
                self.shows = true;
                let mut finger = Finger::new(touch.id);
                if there && shown {
                    finger = self.came_down(&room, finger.id, x, y);
                }
                finger
            };
            if finger.on == FingerOn::Stick {
                on_stick = true;
                move_stick(&mut self.stick, &room, x, y);
                self.stick.ways = stick_points(&self.stick, &room, &self.doing);
            } else if finger.on == FingerOn::Targets {
                self.choice.on = self.target_at(x, y);
            }
            finger.holds = if there {
                self.finger_holds(&finger)
            } else {
                0
            };
            if let Some(slot) = now.get_mut(count) {
                *slot = finger;
            }
            count += 1;
        }
        for (index, finger) in now.iter().take(count).enumerate() {
            if let Some(slot) = self.fingers.get_mut(index) {
                *slot = *finger;
            }
        }
        self.finger_count = count;
        self.follow_point(input);
        if !on_stick {
            self.stick = stick_at_rest(&room, &self.env, &self.doing);
        }
    }

    /// `touch_read`: once an update.
    pub fn read(&mut self, input: &Input) {
        self.read_inner(input);
    }

    /// `touch_read` with the typing state that `SPOT_TYPE` toggles.
    pub fn read_with_typing(&mut self, input: &Input, typing: &mut TypingState) {
        self.read_inner(input);
        if self.take_keyboard_switch() {
            typing.switch_keyboard();
        }
    }

    /// `touch_let_go`: every finger is lifted and the stick lets go.
    pub fn let_go(&mut self) {
        for finger in self.fingers.iter_mut().take(self.finger_count) {
            finger.on = FingerOn::Nothing;
            finger.holds = 0;
        }
        self.stick.held = false;
        self.stick.ways = 0;
        self.forget_asked();
        self.give_point_up();
    }

    /// `touch_held`: the pad buttons held by the touch controls now.
    #[must_use]
    pub fn held(&self) -> Buttons {
        let stops = self.asked.left != 0 && SPOT_WORKS[self.asked.spot as usize].stops;
        let mut holds = self.asked_holds();
        if has_stick(&self.doing) && !stops {
            holds |= self.stick.ways;
        }
        if self.dashes && is_there(&self.doing, TouchSpot::Dash) {
            holds |= BUTTON_B;
        }
        for finger in self.fingers.iter().take(self.finger_count) {
            holds |= finger.holds;
        }
        holds
    }

    /// `touch_holds_pause`: whether a finger is on the pause button.
    #[must_use]
    pub fn holds_pause(&self) -> bool {
        self.fingers
            .iter()
            .take(self.finger_count)
            .any(|finger| finger.on == FingerOn::Pause)
    }

    /// `touch_shows`: whether the controls are shown.
    #[must_use]
    pub fn shows(&self) -> bool {
        self.shows
    }

    /// `touch_put_away`: another device is used, so the controls go away.
    pub fn put_away(&mut self) {
        self.shows = false;
        self.dashes = false;
    }

    /// `touch_tapped`: whether a finger has just come down, and where.
    #[must_use]
    pub fn tapped(&self) -> Option<(f32, f32)> {
        if self.tapped {
            Some((self.tap_x, self.tap_y))
        } else {
            None
        }
    }

    /// `touch_doing`: what the controls go by now.
    #[must_use]
    pub fn doing_game(&self) -> &TouchGame {
        &self.doing
    }

    /// `touch_script_deed`: the confirm deed a script asks for.
    #[must_use]
    pub fn script_deed(&self) -> TouchDeed {
        self.asked_state.script_deed()
    }
}

const fn touch_stick_default() -> TouchStick {
    TouchStick {
        there: false,
        held: false,
        ways: 0,
        x: 0.0,
        y: 0.0,
        knob_x: 0.0,
        knob_y: 0.0,
    }
}

impl TouchSpot {
    fn from_index(index: usize) -> Option<Self> {
        let spot = match index {
            0 => Self::Hand,
            1 => Self::Prompt,
            2 => Self::Menu,
            3 => Self::Party,
            4 => Self::Time,
            5 => Self::Map,
            6 => Self::Dash,
            7 => Self::Pause,
            8 => Self::Next,
            9 => Self::Move,
            10 => Self::Stop,
            11 => Self::Drink,
            12 => Self::Dance1,
            13 => Self::Dance2,
            14 => Self::Dance3,
            15 => Self::Dance4,
            16 => Self::Dance5,
            17 => Self::LeftArm,
            18 => Self::RightArm,
            19 => Self::Laugh,
            20 => Self::Startle,
            21 => Self::LetterA,
            22 => Self::LetterB,
            23 => Self::LetterL,
            24 => Self::LetterR,
            25 => Self::LetterX,
            26 => Self::LetterY,
            27 => Self::Code,
            28 => Self::Back,
            29 => Self::Done,
            30 => Self::Erase,
            31 => Self::Type,
            32 => Self::Delete,
            33 => Self::Reset,
            34 => Self::Leave,
            35 => Self::Less,
            36 => Self::More,
            37 => Self::LessTen,
            38 => Self::MoreTen,
            39 => Self::PageUp,
            40 => Self::PageDown,
            41 => Self::Before,
            42 => Self::After,
            43 => Self::Run,
            44 => Self::Boost,
            45 => Self::TurnLeft,
            46 => Self::TurnRight,
            47 => Self::Nearer,
            48 => Self::Farther,
            _ => return None,
        };
        Some(spot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch_game::TouchSpot;
    use crate::platform::input::TouchPoint as InputTouch;

    fn env() -> TouchEnv {
        let d = DisplayInfo {
            width: 1024,
            height: 768,
            full_screen: true,
            full_screen_switch: 1,
            keyboard: true,
            scale: 1.0,
            ..DisplayInfo::default()
        };
        TouchEnv {
            display: d,
            view: View {
                top: 0,
                high: 768,
                ..View::default()
            },
            japanese: false,
            ..TouchEnv::default()
        }
    }

    #[test]
    fn shapes_and_words_follow_the_reference() {
        assert_eq!(
            touch_spot_shape(TouchSpot::LetterA),
            TouchShape {
                wide: USUAL as u8,
                high: USUAL as u8,
                captioned: false
            }
        );
        assert_eq!(touch_spot_shape(TouchSpot::Pause).wide, PAUSE as u8);
        assert!(touch_spot_shape(TouchSpot::Hand).captioned);
        assert_eq!(touch_spot_word(TouchSpot::Menu, false, TouchDeed::None), Some("Menu"));
        assert_eq!(touch_spot_word(TouchSpot::Menu, true, TouchDeed::None), Some("メニュー"));
        assert_eq!(touch_spot_word(TouchSpot::Hand, false, TouchDeed::Talk), Some("Talk"));
        assert_eq!(touch_spot_word(TouchSpot::Hand, false, TouchDeed::None), None);
        assert_eq!(touch_word_letters(TouchSpot::Menu, true, TouchDeed::None), 4);
        assert_eq!(touch_spot_high(TouchSpot::Hand), LARGE + CAPTION_BELOW);
        assert_eq!(touch_spot_wide(TouchSpot::Hand, false, TouchDeed::Talk), LARGE);
    }

    #[test]
    fn reading_a_touch_shows_controls_and_holds_buttons() {
        let mut touch = TouchState::default();
        touch.set_environment(env());
        touch.set_game(TouchGame {
            layout: TouchLayout::Walk,
            spots: TouchSpot::Hand.bit() | TouchSpot::Dash.bit(),
            deed: TouchDeed::Talk,
            ..TouchGame::default()
        });
        let first = Input {
            touches: vec![InputTouch {
                id: 1,
                x: 900.0,
                y: 650.0,
            }],
            ..Input::default()
        };
        touch.read(&first);
        assert!(touch.tapped().is_some());
        assert!(touch.shows());
        assert_eq!(touch.held(), 0);
        // The touch that brings the controls up is not on any of them yet.
        touch.read(&Input::default());
        let (places, stick, dot) = touch.touch_spot_places();
        assert!(dot > 0);
        let hand = places[TouchSpot::Hand as usize];
        assert!(hand.wide > 0);
        assert!(stick.there);
        // A new touch on the hand button holds confirm.
        let on_hand = Input {
            touches: vec![InputTouch {
                id: 2,
                x: (hand.x + hand.wide / 2) as f32,
                y: (hand.y + hand.high / 2) as f32,
            }],
            ..Input::default()
        };
        touch.read(&on_hand);
        assert_ne!(touch.held() & BUTTON_A, 0);
        // Lifting the finger lets the asked tap count for a moment.
        touch.read(&Input::default());
        assert_ne!(touch.held() & BUTTON_A, 0);
        for _ in 0..SHORTLY {
            touch.read(&Input::default());
        }
        assert_eq!(touch.held(), 0);
    }

    #[test]
    fn stick_directions_and_pause_hold_work() {
        let mut touch = TouchState::default();
        touch.set_environment(env());
        touch.set_game(TouchGame {
            layout: TouchLayout::Walk,
            spots: TouchSpot::Hand.bit(),
            deed: TouchDeed::Talk,
            eight_ways: true,
            ..TouchGame::default()
        });
        let (_, stick, _) = touch.touch_spot_places();
        let start = Input {
            touches: vec![InputTouch {
                id: 7,
                x: stick.x,
                y: stick.y,
            }],
            ..Input::default()
        };
        // Bring the controls up first, let go, then start on the stick.
        touch.read(&start);
        touch.read(&Input::default());
        touch.read(&start);
        // Move the held thumb to the right of the stick.
        let moved = Input {
            touches: vec![InputTouch {
                id: 7,
                x: stick.x + 40.0,
                y: stick.y,
            }],
            ..Input::default()
        };
        touch.read(&moved);
        assert_ne!(touch.held() & BUTTON_RIGHT, 0);
    }

    #[test]
    fn target_choice_is_taken_when_lifted() {
        let mut touch = TouchState::default();
        touch.set_environment(env());
        let mut game = TouchGame {
            layout: TouchLayout::Talk,
            target_count: 2,
            ..TouchGame::default()
        };
        game.targets[0] = crate::input::touch_game::TouchTarget {
            x: 16,
            y: 14,
            wide: 224,
            high: 16,
        };
        game.targets[1] = crate::input::touch_game::TouchTarget {
            x: 16,
            y: 30,
            wide: 224,
            high: 16,
        };
        touch.set_game(game);
        // First touch brings the controls up, second one starts on a target.
        let start = Input {
            touches: vec![InputTouch {
                id: 3,
                x: 256.0,
                y: 150.0,
            }],
            ..Input::default()
        };
        touch.read(&start);
        touch.read(&Input::default());
        touch.read(&start);
        assert_eq!(touch.choice().on, 1);
        touch.read(&Input::default());
        assert_eq!(touch.choice().taken, 1);
        assert_eq!(touch.choice().number, 1);
    }
}
