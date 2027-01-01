//! `native/ct/src/movie`: the PlayStation movies, their picture and sound.
//!
//! The decoder's numeric core is ported here: frame unpacking (`movie_frame.c`),
//! smoothing (`movie_smooth.c`), motion/overlay (`movie_motion.c`) and film
//! grain (`movie_grain.c`). The stream, draw and net pieces are added as the
//! movie subsystem grows.

pub mod draw;
pub mod frame;
pub mod grain;
pub mod motion;
pub mod net;
pub mod net_weights;
pub mod play;
pub mod quality;
pub mod smooth;
pub mod sound;
pub mod stream;
pub mod wide;

pub use frame::{movie_frame_coarse, movie_frame_unpack};
pub use grain::movie_grain;
pub use motion::{movie_lay_over, movie_motion, MotionDesk, MovieDot, MovieWay};
pub use play::{MovieHost, movie_frame_due, movie_off, movie_play, movie_shows};
#[cfg(feature = "touch")]
pub use play::movie_touch_game;
pub use smooth::{movie_between, movie_enlarge_row, movie_join, movie_join_row, movie_smooth};
pub use sound::MovieSound;
pub use stream::MovieStream;

/// `Movie` values from `movie/movie.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Movie {
    #[default]
    None = 0,
    Opening = 1,
    Robo = 2,
    Reptites = 3,
    Masamune = 4,
    Magus = 5,
    Dactyls = 6,
    Epoch = 7,
    OceanPalace = 8,
    Ending = 9,
    EndingLast = 10,
    EndingWritten = 11,
    EndingLastWritten = 12,
}

pub const MOVIES: usize = 13;

impl Movie {
    pub const ALL: [Self; MOVIES] = [
        Self::None,
        Self::Opening,
        Self::Robo,
        Self::Reptites,
        Self::Masamune,
        Self::Magus,
        Self::Dactyls,
        Self::Epoch,
        Self::OceanPalace,
        Self::Ending,
        Self::EndingLast,
        Self::EndingWritten,
        Self::EndingLastWritten,
    ];

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Opening),
            2 => Some(Self::Robo),
            3 => Some(Self::Reptites),
            4 => Some(Self::Masamune),
            5 => Some(Self::Magus),
            6 => Some(Self::Dactyls),
            7 => Some(Self::Epoch),
            8 => Some(Self::OceanPalace),
            9 => Some(Self::Ending),
            10 => Some(Self::EndingLast),
            11 => Some(Self::EndingWritten),
            12 => Some(Self::EndingLastWritten),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// How many frames the movie has.
    #[must_use]
    pub const fn frames(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Opening => 2345,
            Self::Robo => 335,
            Self::Reptites => 545,
            Self::Masamune => 965,
            Self::Magus => 695,
            Self::Dactyls => 530,
            Self::Epoch => 350,
            Self::OceanPalace => 785,
            Self::Ending => 2390,
            Self::EndingLast => 470,
            Self::EndingWritten => 2390,
            Self::EndingLastWritten => 470,
        }
    }

    /// The file beside `game.dat` (`tools/convert/movies.py`).
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Opening => "opening.str",
            Self::Robo => "robo.str",
            Self::Reptites => "reptites.str",
            Self::Masamune => "masamune.str",
            Self::Magus => "magus.str",
            Self::Dactyls => "dactyls.str",
            Self::Epoch => "epoch.str",
            Self::OceanPalace => "ocean_palace.str",
            Self::Ending => "ending.str",
            Self::EndingLast => "ending_last.str",
            Self::EndingWritten => "ending_written.str",
            Self::EndingLastWritten => "ending_last_written.str",
        }
    }

    /// The ending movies with their writing in Japanese (`in_this_language`).
    #[must_use]
    pub const fn in_language(self, japanese: bool) -> Self {
        match self {
            Self::Ending if japanese => Self::EndingWritten,
            Self::EndingLast if japanese => Self::EndingLastWritten,
            other => other,
        }
    }

    #[must_use]
    pub const fn ends_the_game(self) -> bool {
        matches!(self, Self::Ending | Self::EndingLast)
    }
}

pub const MOVIE_WIDTH: usize = 320;
pub const MOVIE_HEIGHT: usize = 240;
/// Of a frame's rows these have the picture; the others are black.
pub const PICTURE_TOP: usize = 30;
pub const PICTURE_HEIGHT: usize = 178;
pub const UPDATES_A_FRAME: u32 = 4;
pub const SECTORS_A_FRAME: u32 = 10;
pub const FADE_UPDATES: u8 = 30;
pub const COLOUR_WIDTH: usize = MOVIE_WIDTH / 2;
pub const COLOUR_HEIGHT: usize = PICTURE_HEIGHT / 2;
pub const NET_TIMES: usize = 4;
pub const MOVIE_NET_WIDTH: usize = NET_TIMES * MOVIE_WIDTH;
pub const MOVIE_NET_HEIGHT: usize = NET_TIMES * PICTURE_HEIGHT;

/// `MovieParts`: the roughness, brightness and two-by-two colour of a frame.
#[derive(Clone, Debug, Default)]
pub struct MovieParts {
    pub rough: Vec<f32>,
    pub bright: Vec<f32>,
    pub red: Vec<f32>,
    pub blue: Vec<f32>,
}

impl MovieParts {
    #[must_use]
    pub fn new() -> Self {
        Self {
            rough: vec![0.0; PICTURE_HEIGHT * MOVIE_WIDTH],
            bright: vec![0.0; PICTURE_HEIGHT * MOVIE_WIDTH],
            red: vec![0.0; COLOUR_HEIGHT * COLOUR_WIDTH],
            blue: vec![0.0; COLOUR_HEIGHT * COLOUR_WIDTH],
        }
    }
}

pub const MOVIE_DOT_PARTS: usize = 4;
pub const MOVIE_CELL: i32 = 4;
pub const MOVIE_NOWHERE: i16 = 32767;
pub const MOVIE_DESKS: usize = 4;

/// `MovieShown`: which movie shows and how far it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovieShown {
    pub movie: Movie,
    pub faded: u8,
    pub at: u32,
}

impl MovieShown {
    #[must_use]
    pub fn shows(&self) -> bool {
        self.movie != Movie::None
    }

    /// `movie_frame_due`: the number of the frame that shows, from 1;
    /// 0 while none is due yet.
    #[must_use]
    pub fn frame_due(&self) -> u32 {
        let due = self.at / UPDATES_A_FRAME;
        due.min(u32::from(self.movie.frames()))
    }

    pub fn off(&mut self) -> bool {
        if self.shows() {
            *self = Self::default();
            true
        } else {
            false
        }
    }
}

/// `MovieQuality` values from `movie/movie.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum MovieQuality {
    /// No net: the frame as it is (`MOVIE_CPU`).
    Cpu = -1,
    /// The frame as it is on the original PlayStation (`MOVIE_ORIGINAL`).
    #[default]
    Original = 0,
    /// Four-times net at the medium width (`MOVIE_MEDIUM`).
    Medium = 96,
    /// Four-times net at the high width (`MOVIE_HIGH`).
    High = 160,
}

impl MovieQuality {
    #[must_use]
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::Cpu),
            0 => Some(Self::Original),
            96 => Some(Self::Medium),
            160 => Some(Self::High),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// `movie_quality_cycle`: original, medium, high, and round again.
    /// A quality without a net starts from the original frame.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Original => Self::Medium,
            Self::Medium => Self::High,
            Self::Cpu | Self::High => Self::Original,
        }
    }

    #[must_use]
    pub const fn is_cpu(self) -> bool {
        matches!(self, Self::Cpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_values_and_cycle_match_movie_h() {
        assert_eq!(MovieQuality::Cpu.as_i32(), -1);
        assert_eq!(MovieQuality::High.as_i32(), 160);
        assert_eq!(MovieQuality::from_i32(96), Some(MovieQuality::Medium));
        assert_eq!(MovieQuality::from_i32(7), None);
        assert_eq!(MovieQuality::Original.next(), MovieQuality::Medium);
        assert_eq!(MovieQuality::Medium.next(), MovieQuality::High);
        assert_eq!(MovieQuality::High.next(), MovieQuality::Original);
        assert_eq!(MovieQuality::Cpu.next(), MovieQuality::Original);
    }

    #[test]
    fn movies_have_their_frame_counts_and_ending_languages() {
        assert_eq!(Movie::Opening.frames(), 2345);
        assert_eq!(Movie::Ending.frames(), 2390);
        assert_eq!(Movie::EndingLastWritten.frames(), 470);
        assert_eq!(Movie::Ending.in_language(false), Movie::Ending);
        assert_eq!(Movie::Ending.in_language(true), Movie::EndingWritten);
        assert_eq!(Movie::EndingLast.in_language(true), Movie::EndingLastWritten);
        assert_eq!(Movie::from_u8(5), Some(Movie::Magus));
        let mut shown = MovieShown {
            movie: Movie::Robo,
            faded: 0,
            at: 4 * 3,
        };
        assert!(shown.shows());
        assert_eq!(shown.frame_due(), 3);
        assert!(shown.off());
        assert!(!shown.shows());
    }
}
