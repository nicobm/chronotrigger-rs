//! `movie.c`: which movie shows, how far it is, and what ends it.

use crate::input::pads::{BUTTON_A, Buttons};
#[cfg(feature = "touch")]
use crate::input::touch_game::{TouchGame, TouchLayout, TouchSpot, spot_bit};
use crate::movie::{FADE_UPDATES, Movie, MovieShown, UPDATES_A_FRAME};
use crate::system::flow::{Flow, FlowChain};
use crate::system::frame::FrameWorkId;

/// The calls `MoviePlay` makes out of the movie module.
pub trait MovieHost {
    fn pad_held(&self) -> Buttons;
    fn japanese(&self) -> bool;
    fn story_title_scenes(&self) -> u8;
    fn picture_brightness(&self) -> u8;
    fn set_picture_brightness(&mut self, value: u8);
    fn picture_off(&self) -> bool;
    fn sound_stop_all(&mut self);
    fn sound_pause(&mut self, on: bool);
    fn movie_is_there(&self, movie: Movie) -> bool;
    fn take_frame_work(&mut self) -> Option<FrameWorkId>;
    fn restore_frame_work(&mut self, work: Option<FrameWorkId>);
}

/// `movie_shows`: whether a movie is showing.
#[must_use]
pub fn movie_shows(shown: &MovieShown) -> bool {
    shown.shows()
}

/// `movie_off`: the game starts again and the movie stops, with sound held
/// off unless another pause is holding it.
pub fn movie_off(shown: &mut MovieShown, host: &mut dyn MovieHost) {
    if shown.shows() {
        *shown = MovieShown::default();
        host.sound_pause(false);
    }
}

/// `movie_frame_due`: the number of the frame that shows, from 1; 0 when
/// none is due yet.
#[must_use]
pub fn movie_frame_due(shown: &MovieShown) -> u32 {
    shown.frame_due()
}

/// `MovieTouchGame`: a touch anywhere goes on, like SPOT_NEXT.
#[cfg(feature = "touch")]
#[must_use]
pub fn movie_touch_game() -> TouchGame {
    TouchGame {
        layout: TouchLayout::Talk,
        spots: spot_bit(TouchSpot::Next),
        ..TouchGame::default()
    }
}

#[derive(Clone, Debug, Default)]
struct MoviePlayKeep {
    held: Buttons,
    brightness: u8,
    shown: Movie,
    caller_work: Option<FrameWorkId>,
}

fn belongs_here(movie: Movie, title_scenes: u8) -> bool {
    movie == Movie::Opening || title_scenes == 0
}

fn ends_the_game(movie: Movie) -> bool {
    movie == Movie::Ending || movie == Movie::EndingLast
}

/// `MoviePlay`: a movie from its first frame to the end of its last.
///
/// The caller's frame work rests from beginning to end while its picture
/// stays; only the light changes, a step a frame, and is given back.
/// `chain` is the flow chain the movie runs in (normally the top frame's).
pub fn movie_play(
    shown: &mut MovieShown,
    chain: &mut FlowChain,
    host: &mut dyn MovieHost,
    movie: Movie,
) -> Flow {
    const START: u16 = 0;
    const DARKENS: u16 = 1;
    const SHOWING: u16 = 2;
    const LIGHTENS: u16 = 3;

    let (mut at, mut keep) = chain.enter::<MoviePlayKeep>();
    let held = host.pad_held();
    let pressed = held & !keep.held;
    keep.held = held;

    let flow = loop {
        match at {
            START => {
                keep.shown = movie.in_language(host.japanese());
                if !belongs_here(movie, host.story_title_scenes())
                    || !host.movie_is_there(keep.shown)
                {
                    break Flow::Done;
                }
                keep.caller_work = host.take_frame_work();
                keep.brightness = host.picture_brightness();
                at = DARKENS;
            }
            DARKENS => {
                if !host.picture_off() && host.picture_brightness() != 0 {
                    let brightness = host.picture_brightness() - 1;
                    host.set_picture_brightness(brightness);
                    break Flow::Waits;
                }
                if ends_the_game(movie) {
                    host.sound_stop_all();
                }
                host.sound_pause(true);
                *shown = MovieShown {
                    movie: keep.shown,
                    faded: 0,
                    at: 0,
                };
                at = SHOWING;
                break Flow::Waits;
            }
            SHOWING => {
                shown.at = shown.at.wrapping_add(1);
                if shown.faded != 0 || pressed & BUTTON_A != 0 {
                    shown.faded = shown.faded.wrapping_add(1);
                }
                let last = (u32::from(keep.shown.frames()) + 1).saturating_mul(UPDATES_A_FRAME);
                if shown.at < last && shown.faded <= FADE_UPDATES {
                    break Flow::Waits;
                }
                movie_off(shown, host);
                at = LIGHTENS;
            }
            LIGHTENS => {
                if !host.picture_off() && host.picture_brightness() < keep.brightness {
                    let brightness = host.picture_brightness() + 1;
                    host.set_picture_brightness(brightness);
                    break Flow::Waits;
                }
                host.set_picture_brightness(keep.brightness);
                let caller = keep.caller_work.take();
                host.restore_frame_work(caller);
                break Flow::Done;
            }
            _ => break Flow::Done,
        }
    };
    chain.leave(at, keep, flow)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHost {
        pad: Buttons,
        japanese: bool,
        title_scenes: u8,
        brightness: u8,
        off: bool,
        stop_all: usize,
        pauses: Vec<bool>,
        there: bool,
        frame_work: Option<FrameWorkId>,
    }

    impl Default for MockHost {
        fn default() -> Self {
            Self {
                pad: 0,
                japanese: false,
                title_scenes: 0,
                brightness: 9,
                off: false,
                stop_all: 0,
                pauses: Vec::new(),
                there: true,
                frame_work: Some(FrameWorkId::Field),
            }
        }
    }

    impl MovieHost for MockHost {
        fn pad_held(&self) -> Buttons {
            self.pad
        }
        fn japanese(&self) -> bool {
            self.japanese
        }
        fn story_title_scenes(&self) -> u8 {
            self.title_scenes
        }
        fn picture_brightness(&self) -> u8 {
            self.brightness
        }
        fn set_picture_brightness(&mut self, value: u8) {
            self.brightness = value;
        }
        fn picture_off(&self) -> bool {
            self.off
        }
        fn sound_stop_all(&mut self) {
            self.stop_all += 1;
        }
        fn sound_pause(&mut self, on: bool) {
            self.pauses.push(on);
        }
        fn movie_is_there(&self, _movie: Movie) -> bool {
            self.there
        }
        fn take_frame_work(&mut self) -> Option<FrameWorkId> {
            self.frame_work.take()
        }
        fn restore_frame_work(&mut self, work: Option<FrameWorkId>) {
            self.frame_work = work;
        }
    }

    #[cfg(feature = "touch")]
    #[test]
    fn touch_game_while_a_movie_shows_advances_on_a_tap() {
        let game = movie_touch_game();
        assert_eq!(game.layout, TouchLayout::Talk);
        assert_eq!(game.spots, spot_bit(TouchSpot::Next));
    }

    #[test]
    fn missing_movie_finishes_at_once_without_changing_anything() {
        let mut host = MockHost {
            there: false,
            ..MockHost::default()
        };
        let mut chain = FlowChain::new();
        let mut shown = MovieShown::default();
        let flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Robo);
        assert_eq!(flow, Flow::Done);
        assert!(!shown.shows());
        assert_eq!(host.brightness, 9);
        assert_eq!(host.frame_work, Some(FrameWorkId::Field));
        assert!(host.pauses.is_empty());
    }

    #[test]
    fn title_round_skips_story_movies_but_plays_the_opening() {
        let mut host = MockHost {
            title_scenes: 1,
            ..MockHost::default()
        };
        let mut chain = FlowChain::new();
        let mut shown = MovieShown::default();
        assert_eq!(
            movie_play(&mut shown, &mut chain, &mut host, Movie::Robo),
            Flow::Done
        );
        assert_eq!(
            movie_play(&mut shown, &mut chain, &mut host, Movie::Opening),
            Flow::Waits
        );
    }

    #[test]
    fn play_darkens_shows_whole_movie_lightens_and_restores_work() {
        let mut host = MockHost::default();
        let mut chain = FlowChain::new();
        let mut shown = MovieShown::default();
        let mut flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Robo);
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.brightness, 8);
        assert_eq!(host.frame_work, None);
        // Finish darkening (8 more brightness steps, the 9th reaches show).
        let mut steps = 0;
        while flow == Flow::Waits && !shown.shows() && steps < 20 {
            flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Robo);
            steps += 1;
        }
        assert!(shown.shows());
        assert_eq!(host.pauses.first(), Some(&true));
        let mut updates = 0;
        while flow == Flow::Waits && shown.shows() && updates < 2000 {
            flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Robo);
            updates += 1;
        }
        assert!(updates > 0);
        assert!(!shown.shows());
        assert_eq!(host.pauses.last(), Some(&false));
        let mut light = 0;
        while flow == Flow::Waits && light < 20 {
            flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Robo);
            light += 1;
        }
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.brightness, 9);
        assert_eq!(host.frame_work, Some(FrameWorkId::Field));
    }

    #[test]
    fn a_pressed_button_fades_the_movie_out_early() {
        let mut host = MockHost::default();
        let mut chain = FlowChain::new();
        let mut shown = MovieShown::default();
        let mut flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Opening);
        let mut updates = 0;
        while flow == Flow::Waits && updates < 100 && !shown.shows() {
            flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Opening);
            updates += 1;
        }
        assert!(shown.shows());
        host.pad = BUTTON_A;
        // The press starts the fade while showing; it runs out early.
        let mut after = 0;
        while flow == Flow::Waits && shown.shows() && after < 100 {
            flow = movie_play(&mut shown, &mut chain, &mut host, Movie::Opening);
            after += 1;
        }
        assert!(after <= FADE_UPDATES as usize + 2);
        assert!(!shown.shows());
    }
}
