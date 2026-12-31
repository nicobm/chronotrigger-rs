//! `native/ct/src/movie`: the PlayStation movies and their quality.
//!
//! The pause screen needs the cinematic quality setting and its cycle; the
//! movie decoder itself is ported separately as the movie subsystem grows.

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
}
