//! `native/ct/src/input/touch_draw.c`: the touch controls drawn over the
//! picture, each a window in the player's design with one of the game's
//! pictures in dots as large as the screen's pixels.

use crate::data::tables::CHARACTERS;
use crate::input::touch::{touch_spot_high, touch_spot_wide, TouchState, TouchStick, TOUCH_KNOB, TOUCH_STICK};
use crate::input::touch_game::TOUCH_SPOTS;
use crate::input::touch_art::{
    touch_art_beat, touch_art_knob, touch_art_round, touch_art_spot, touch_art_stick,
    TouchArtContext, TouchLook, TOUCH_ART_X, TOUCH_ART_Y,
};
use crate::input::touch_game::{TouchDeed, TouchSpot};
use crate::pause::art::ArtScreen;
use crate::system::game::Game;

const FIRST_OVERLAY: usize = 2;
const SEEN_THROUGH: f32 = 0.85;
const DRAWN_STICK: usize = 0;
const DRAWN_KNOB: usize = 1;
const DRAWN_SPOTS: usize = 2;
pub const DRAWN: usize = DRAWN_SPOTS + TOUCH_SPOTS;
const OVERLAYS: usize = 64;

/// One drawn control: its pixel image, where it lies, and how solid it is.
#[derive(Clone, Debug, Default)]
pub struct TouchControl {
    pub pixels: Vec<u32>,
    pub wide: i32,
    pub high: i32,
    pub look: TouchLook,
    pub left: f32,
    pub top: f32,
    pub alpha: f32,
}

/// The overlay state of `touch_draw.c`'s static variables.
#[derive(Clone, Debug)]
pub struct TouchDrawState {
    controls: [TouchControl; DRAWN],
    shown: usize,
    clock_now: u32,
    active: Vec<usize>,
}

impl Default for TouchDrawState {
    fn default() -> Self {
        Self {
            controls: std::array::from_fn(|_| TouchControl::default()),
            shown: 0,
            clock_now: 0,
            active: Vec::new(),
        }
    }
}

impl TouchDrawState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn control(&self, which: usize) -> Option<&TouchControl> {
        self.controls.get(which)
    }

    #[must_use]
    pub fn shown(&self) -> usize {
        self.shown
    }

    #[must_use]
    pub fn active(&self) -> &[usize] {
        &self.active
    }

    fn find_size(which: usize, look: &TouchLook) -> (i32, i32) {
        if which >= DRAWN_SPOTS {
            let Some(spot) = spot_of(which - DRAWN_SPOTS) else {
                return (0, 0);
            };
            (
                touch_spot_wide(spot, look.japanese, look.deed),
                touch_spot_high(spot),
            )
        } else {
            let side = if which == DRAWN_STICK {
                TOUCH_STICK
            } else {
                TOUCH_KNOB
            };
            (side, side)
        }
    }

    fn enlarge(
        &mut self,
        screen: &ArtScreen,
        which: usize,
        dots_wide: i32,
        dots_high: i32,
        look: &TouchLook,
        ctx: &TouchArtContext<'_>,
    ) -> bool {
        let Some(control) = self.controls.get_mut(which) else {
            return false;
        };
        let dot = look.dot;
        if dot <= 0 {
            return false;
        }
        let wide = dots_wide * dot;
        let high = dots_high * dot;
        if wide > control.wide || high > control.high {
            control.wide = wide.max(control.wide);
            control.high = high.max(control.high);
        }
        let total = control.wide.max(0) as usize * control.high.max(0) as usize;
        let mut pixels = vec![0u32; total];
        for y in 0..high {
            for x in 0..wide {
                let sx = TOUCH_ART_X + x / dot;
                let sy = TOUCH_ART_Y + y / dot;
                let pixel = screen.at(sx, sy);
                let index = y as usize * control.wide as usize + x as usize;
                if let Some(slot) = pixels.get_mut(index) {
                    *slot = pixel;
                }
            }
        }
        let row = control.wide as usize;
        if which == DRAWN_STICK {
            touch_art_round(&mut pixels, row, ctx, look);
        } else if which == DRAWN_KNOB {
            touch_art_knob(&mut pixels, row, ctx, look);
        }
        control.pixels = pixels;
        true
    }

    fn look_at_spot(spot: TouchSpot, look: &mut TouchLook, touch: &TouchState, clock: u32) {
        let now = touch.doing();
        look.held = touch.touch_spot_held(spot) && spot != TouchSpot::Prompt;
        look.beat = touch_art_beat(spot, look.held, clock);
        match spot {
            TouchSpot::Hand => {
                look.deed = now.deed;
                look.dactyls = now.deed == TouchDeed::Land
                    && now.spots & TouchSpot::Time.bit() == 0;
                look.member = now.leader % CHARACTERS as u8;
            }
            TouchSpot::Prompt => {
                look.deed = now.deed;
                look.hangs = now.prompt.hangs;
            }
            TouchSpot::Menu
            | TouchSpot::Dash
            | TouchSpot::Run
            | TouchSpot::Stop
            | TouchSpot::Dance1
            | TouchSpot::Dance2
            | TouchSpot::Dance3
            | TouchSpot::Dance4
            | TouchSpot::Dance5
            | TouchSpot::LeftArm
            | TouchSpot::RightArm
            | TouchSpot::Laugh
            | TouchSpot::Startle => {
                look.member = now.leader % CHARACTERS as u8;
            }
            TouchSpot::Map => {
                look.era = now.era;
            }
            _ => {}
        }
    }

    fn look_at(
        which: usize,
        stick: &TouchStick,
        dot: i32,
        touch: &TouchState,
        game: &Game,
        japanese: bool,
        clock: u32,
    ) -> TouchLook {
        let mut look = TouchLook {
            dot,
            japanese,
            design: game.settings.window_design,
            ..TouchLook::default()
        };
        if which == DRAWN_STICK {
            look.ways = if stick.held { stick.ways } else { 0 };
        } else if which == DRAWN_KNOB {
            look.held = stick.held;
        } else if let Some(spot) = which.checked_sub(DRAWN_SPOTS).and_then(spot_of) {
            Self::look_at_spot(spot, &mut look, touch, clock);
        }
        look
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_control(
        &mut self,
        which: usize,
        stick: &TouchStick,
        dot: i32,
        touch: &TouchState,
        ctx: &TouchArtContext<'_>,
        game: &Game,
        japanese: bool,
        screen: &mut ArtScreen,
    ) -> bool {
        let look = Self::look_at(which, stick, dot, touch, game, japanese, self.clock_now);
        let Some(control) = self.controls.get(which) else {
            return false;
        };
        if control.look == look {
            return true;
        }
        screen.clear();
        if which == DRAWN_STICK {
            touch_art_stick(screen, ctx, &look);
        } else if which != DRAWN_KNOB
            && let Some(spot) = spot_of(which - DRAWN_SPOTS)
        {
            touch_art_spot(screen, ctx, spot, &look);
        }
        let (wide, high) = Self::find_size(which, &look);
        if !self.enlarge(screen, which, wide, high, &look, ctx) {
            return false;
        }
        if let Some(control) = self.controls.get_mut(which) {
            control.look = look;
        }
        true
    }

    fn find_place(
        &mut self,
        which: usize,
        places: &[crate::input::touch::TouchPlace; TOUCH_SPOTS],
        stick: &TouchStick,
        dot: i32,
    ) -> bool {
        let Some(control) = self.controls.get_mut(which) else {
            return false;
        };
        if which >= DRAWN_SPOTS {
            let Some(place) = places.get(which - DRAWN_SPOTS) else {
                return false;
            };
            if place.wide == 0 {
                return false;
            }
            control.left = place.x as f32;
            control.top = place.y as f32;
            return true;
        }
        if !stick.there {
            return false;
        }
        if which == DRAWN_STICK {
            control.left = ((stick.x as i32) - TOUCH_STICK * dot / 2) as f32;
            control.top = ((stick.y as i32) - TOUCH_STICK * dot / 2) as f32;
        } else {
            control.left = ((stick.knob_x as i32) - TOUCH_KNOB * dot / 2) as f32;
            control.top = ((stick.knob_y as i32) - TOUCH_KNOB * dot / 2) as f32;
        }
        true
    }

    fn full_alpha(which: usize, stick: &TouchStick, touch: &TouchState) -> f32 {
        if which >= DRAWN_SPOTS {
            if spot_of(which - DRAWN_SPOTS).is_some_and(|spot| touch.touch_spot_held(spot)) {
                1.0
            } else {
                SEEN_THROUGH
            }
        } else if which == DRAWN_KNOB && stick.held {
            1.0
        } else {
            SEEN_THROUGH
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn show_all(
        &mut self,
        places: &[crate::input::touch::TouchPlace; TOUCH_SPOTS],
        stick: &TouchStick,
        dot: i32,
        touch: &TouchState,
        ctx: &TouchArtContext<'_>,
        game: &Game,
        japanese: bool,
    ) {
        const STEP: f32 = 1.0 / 8.0;
        let mut screen = ArtScreen::new();
        self.active.clear();
        for which in 0..DRAWN {
            let placed = self.find_place(which, places, stick, dot);
            let drawn = placed
                && self.draw_control(which, stick, dot, touch, ctx, game, japanese, &mut screen);
            if drawn {
                let alpha = Self::full_alpha(which, stick, touch);
                if let Some(control) = self.controls.get_mut(which) {
                    control.alpha = alpha;
                }
            } else if let Some(control) = self.controls.get_mut(which) {
                control.alpha = if control.alpha > STEP && control.look.dot == dot {
                    control.alpha - STEP
                } else {
                    0.0
                };
            }
            if self.controls.get(which).is_some_and(|control| control.alpha > 0.0)
                && FIRST_OVERLAY + self.active.len() < OVERLAYS
            {
                self.active.push(which);
            }
        }
        self.shown = self.active.len();
    }

    fn hide_all(&mut self) {
        for control in &mut self.controls {
            control.alpha = 0.0;
        }
    }

    /// `touch_draw`: draws (or fades out) the controls for this update.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        show: bool,
        touch: &TouchState,
        ctx: &TouchArtContext<'_>,
        game: &Game,
        japanese: bool,
    ) {
        self.clock_now = self.clock_now.wrapping_add(1);
        self.active.clear();
        self.shown = 0;
        if !show {
            self.hide_all();
            return;
        }
        let (places, stick, dot) = touch.touch_spot_places();
        if dot != 0 {
            self.show_all(&places, &stick, dot, touch, ctx, game, japanese);
        } else {
            self.hide_all();
        }
    }
}

fn spot_of(index: usize) -> Option<TouchSpot> {
    match index {
        0 => Some(TouchSpot::Hand),
        1 => Some(TouchSpot::Prompt),
        2 => Some(TouchSpot::Menu),
        3 => Some(TouchSpot::Party),
        4 => Some(TouchSpot::Time),
        5 => Some(TouchSpot::Map),
        6 => Some(TouchSpot::Dash),
        7 => Some(TouchSpot::Pause),
        8 => Some(TouchSpot::Next),
        9 => Some(TouchSpot::Move),
        10 => Some(TouchSpot::Stop),
        11 => Some(TouchSpot::Drink),
        12 => Some(TouchSpot::Dance1),
        13 => Some(TouchSpot::Dance2),
        14 => Some(TouchSpot::Dance3),
        15 => Some(TouchSpot::Dance4),
        16 => Some(TouchSpot::Dance5),
        17 => Some(TouchSpot::LeftArm),
        18 => Some(TouchSpot::RightArm),
        19 => Some(TouchSpot::Laugh),
        20 => Some(TouchSpot::Startle),
        21 => Some(TouchSpot::LetterA),
        22 => Some(TouchSpot::LetterB),
        23 => Some(TouchSpot::LetterL),
        24 => Some(TouchSpot::LetterR),
        25 => Some(TouchSpot::LetterX),
        26 => Some(TouchSpot::LetterY),
        27 => Some(TouchSpot::Code),
        28 => Some(TouchSpot::Back),
        29 => Some(TouchSpot::Done),
        30 => Some(TouchSpot::Erase),
        31 => Some(TouchSpot::Type),
        32 => Some(TouchSpot::Delete),
        33 => Some(TouchSpot::Reset),
        34 => Some(TouchSpot::Leave),
        35 => Some(TouchSpot::Less),
        36 => Some(TouchSpot::More),
        37 => Some(TouchSpot::LessTen),
        38 => Some(TouchSpot::MoreTen),
        39 => Some(TouchSpot::PageUp),
        40 => Some(TouchSpot::PageDown),
        41 => Some(TouchSpot::Before),
        42 => Some(TouchSpot::After),
        43 => Some(TouchSpot::Run),
        44 => Some(TouchSpot::Boost),
        45 => Some(TouchSpot::TurnLeft),
        46 => Some(TouchSpot::TurnRight),
        47 => Some(TouchSpot::Nearer),
        48 => Some(TouchSpot::Farther),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch_game::{TouchGame, TouchLayout, TouchSpot as T};
    use crate::platform::input::{DisplayInfo, Input};
    use crate::platform::input::TouchPoint as InputTouch;
    use crate::input::touch::TouchEnv;
    use crate::video::view::View;

    fn env() -> TouchEnv {
        TouchEnv {
            display: DisplayInfo {
                width: 1024,
                height: 768,
                full_screen: true,
                full_screen_switch: 1,
                keyboard: true,
                scale: 1.0,
                ..DisplayInfo::default()
            },
            view: View {
                top: 0,
                high: 768,
                ..View::default()
            },
            ..TouchEnv::default()
        }
    }

    #[test]
    fn controls_are_placed_drawn_and_faded_out() {
        let tables = crate::data::tables::GameTables::default();
        let ctx = TouchArtContext::new(&tables);
        let game = Game::default();
        let mut touch = TouchState::default();
        touch.set_environment(env());
        touch.set_game(TouchGame {
            layout: TouchLayout::Walk,
            spots: T::Hand.bit() | T::Dash.bit(),
            deed: TouchDeed::Talk,
            ..TouchGame::default()
        });
        // First touch only brings the controls up.
        touch.read(&Input {
            touches: vec![InputTouch {
                id: 1,
                x: 900.0,
                y: 650.0,
            }],
            ..Input::default()
        });
        let mut draw = TouchDrawState::new();
        draw.draw(true, &touch, &ctx, &game, false);
        assert!(!draw.active().is_empty());
        assert!(draw.control(DRAWN_SPOTS + T::Hand as usize).is_some_and(|c| c.alpha > 0.0));
        assert!(draw.control(DRAWN_STICK).is_some_and(|c| c.alpha > 0.0));
        // Hiding fades everything out at once.
        draw.draw(false, &touch, &ctx, &game, false);
        assert!(draw.active().is_empty());
        assert!(draw.controls.iter().all(|control| control.alpha == 0.0));
    }
}
