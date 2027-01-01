//! `event_movies.c`: the movies that belong in a place and the command they
//! come before.

use crate::field::{ScreenFade};
use crate::movie::Movie;

pub const WAY_NONE: u8 = 0;
pub const WAY_PLACE: u8 = 1;
pub const WAY_SCENE: u8 = 2;
pub const WAY_SCENE_AT_ONCE: u8 = 3;
pub const WAY_MOVIE: u8 = 4;
pub const WAY_POWER_ON: u8 = 5;

/// `FieldLeaves`: the way out of a frame asked for by a script.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldLeaves {
    pub way: u8,
    pub number: u8,
}

impl FieldLeaves {
    pub fn leave(&mut self, way: u8, number: u8) {
        self.way = way;
        self.number = number;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlaceMovie {
    place: u16,
    at: u16,
    movie: Movie,
    in_the_dark: bool,
}

const PLACE_MOVIES: [PlaceMovie; 11] = [
    PlaceMovie { place: 0x1B1, at: 0x005F, movie: Movie::Opening, in_the_dark: false },
    PlaceMovie { place: 0x0E2, at: 0x0C67, movie: Movie::Robo, in_the_dark: false },
    PlaceMovie { place: 0x111, at: 0x0527, movie: Movie::Reptites, in_the_dark: false },
    PlaceMovie { place: 0x0A3, at: 0x0437, movie: Movie::Masamune, in_the_dark: false },
    PlaceMovie { place: 0x0AC, at: 0x04E8, movie: Movie::Magus, in_the_dark: false },
    PlaceMovie { place: 0x127, at: 0x02D7, movie: Movie::Dactyls, in_the_dark: true },
    PlaceMovie { place: 0x0F3, at: 0x078C, movie: Movie::Epoch, in_the_dark: false },
    PlaceMovie { place: 0x1A3, at: 0x1115, movie: Movie::OceanPalace, in_the_dark: false },
    PlaceMovie { place: 0x1A4, at: 0x1115, movie: Movie::OceanPalace, in_the_dark: false },
    PlaceMovie { place: 0x1A5, at: 0x1115, movie: Movie::OceanPalace, in_the_dark: false },
    PlaceMovie { place: 0x1A7, at: 0x1115, movie: Movie::OceanPalace, in_the_dark: false },
];

/// `EventMoviesForget`'s flag: the place's movie has been shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldMoviesState {
    pub movie_was_there: bool,
}

/// `EventMovieBefore`: says whether a movie comes before the command at
/// `at`, and asks to leave for it.
pub fn event_movie_before(
    state: &mut FieldMoviesState,
    leaves: &mut FieldLeaves,
    place: u16,
    at: u16,
    brightness_fade: &ScreenFade,
) -> bool {
    for of in &PLACE_MOVIES {
        if of.at != at || of.place != place || state.movie_was_there {
            continue;
        }
        if of.in_the_dark && brightness_fade.goes_on {
            return true;
        }
        state.movie_was_there = true;
        leaves.leave(WAY_MOVIE, of.movie.as_u8());
        return true;
    }
    false
}

/// `EventMoviesForget`: a place is entered.
pub fn event_movies_forget(state: &mut FieldMoviesState) {
    state.movie_was_there = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_movie_matches_once_and_waits_for_fade() {
        let mut state = FieldMoviesState::default();
        let mut leaves = FieldLeaves::default();
        let fade = ScreenFade::default();
        assert!(!event_movie_before(&mut state, &mut leaves, 0, 0x005F, &fade));
        assert!(event_movie_before(&mut state, &mut leaves, 0x1B1, 0x005F, &fade));
        assert_eq!(leaves.way, WAY_MOVIE);
        assert_eq!(leaves.number, Movie::Opening.as_u8());
        assert!(!event_movie_before(&mut state, &mut leaves, 0x1B1, 0x005F, &fade));
        event_movies_forget(&mut state);
        let mut leaves = FieldLeaves::default();
        let dark = ScreenFade { goes_on: true, ..ScreenFade::default() };
        assert!(event_movie_before(&mut state, &mut leaves, 0x127, 0x02D7, &dark));
        assert_eq!(leaves.way, WAY_NONE);
        assert!(!state.movie_was_there);
    }
}
