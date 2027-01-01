//! `movie_quality.c`: choosing the cinematic quality tier by timing the net.

use crate::movie::{Movie, MovieParts, MovieQuality, UPDATES_A_FRAME};

const FIRST: u32 = 60;
const LAST: u32 = FIRST + 6;
const READ_TO: u32 = FIRST + 2;
const PREFERENCE: &str = "cinematic.sav";
const SLOW_MS: f64 = 50.0;

/// The timing and device calls the quality choice makes.
pub trait MovieQualityHost {
    fn movie_is_there(&self, movie: Movie) -> bool;
    fn stream_to(&mut self, movie: Movie, at: u32);
    fn stream_close(&mut self);
    fn stream_frame_size(&mut self, number: u32) -> Option<usize>;
    fn window_frame(&mut self, movie: Movie, number: u32) -> Option<MovieParts>;
    fn net_select(&mut self, width: u32) -> bool;
    fn net_begin(&mut self, parts: &MovieParts, movie: Movie, number: u32);
    fn net_end(&mut self) -> bool;
    fn is_done(&self) -> bool;
    fn seconds(&self) -> f64;
    fn save_read(&mut self, name: &str, data: &mut [u8]) -> i32;
    fn save_write(&mut self, name: &str, data: &[u8]) -> i32;
}

/// The cinematic quality chosen for the movie net.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovieQualityState {
    quality: MovieQuality,
}

impl Default for MovieQualityState {
    fn default() -> Self {
        Self {
            quality: MovieQuality::Cpu,
        }
    }
}

fn from_saved(saved: u8) -> Option<MovieQuality> {
    match saved {
        0 => Some(MovieQuality::Original),
        96 => Some(MovieQuality::Medium),
        160 => Some(MovieQuality::High),
        _ => None,
    }
}

fn remember(host: &mut dyn MovieQualityHost, quality: MovieQuality) {
    let width = [quality.as_i32() as u8];
    let _ = host.save_write(PREFERENCE, &width);
}

fn fits(host: &mut dyn MovieQualityHost, width: MovieQuality) -> bool {
    let mut missed = false;
    if !host.net_select(width.as_i32() as u32) {
        return false;
    }
    for number in FIRST..=LAST {
        let start = host.seconds();
        let Some(parts) = host.window_frame(Movie::Opening, number) else {
            return false;
        };
        host.net_begin(&parts, Movie::Opening, number);
        if !host.net_end() {
            return false;
        }
        let ms = 1000.0 * (host.seconds() - start);
        eprintln!("Cinematic {} frame {number}: {ms:.2} ms", width.as_i32());
        if number > FIRST && ms > SLOW_MS {
            if missed {
                return false;
            }
            missed = true;
        }
    }
    true
}

impl MovieQualityState {
    /// `movie_quality_start`: chooses the tier once at startup.
    pub fn movie_quality_start(&mut self, host: &mut dyn MovieQualityHost) {
        if !host.movie_is_there(Movie::Opening) {
            return;
        }
        let mut saved = [0u8; 1];
        let read = host.save_read(PREFERENCE, &mut saved);
        if read == 1
            && let Some(chosen) = from_saved(saved[0])
        {
            self.quality = if host.net_select(chosen.as_i32() as u32) {
                chosen
            } else {
                MovieQuality::Original
            };
            return;
        }
        host.stream_to(Movie::Opening, READ_TO * UPDATES_A_FRAME);
        for number in FIRST..=LAST {
            let size = host.stream_frame_size(number).unwrap_or(0);
            if size < 8 {
                host.stream_close();
                return;
            }
        }
        self.quality = if fits(host, MovieQuality::High) {
            MovieQuality::High
        } else if fits(host, MovieQuality::Medium) {
            MovieQuality::Medium
        } else {
            MovieQuality::Original
        };
        if self.quality == MovieQuality::Original {
            host.net_select(0);
        }
        host.stream_close();
        remember(host, self.quality);
    }

    /// `movie_quality_cycle`: original, medium, high, and round again.
    pub fn movie_quality_cycle(&mut self, host: &mut dyn MovieQualityHost) {
        let next = match self.quality {
            MovieQuality::Original => MovieQuality::Medium,
            MovieQuality::Medium => MovieQuality::High,
            MovieQuality::High | MovieQuality::Cpu => MovieQuality::Original,
        };
        if host.net_select(next.as_i32() as u32) {
            self.quality = next;
            remember(host, next);
        } else {
            self.quality = MovieQuality::Original;
        }
    }

    /// `movie_quality`.
    #[must_use]
    pub const fn movie_quality(&self) -> MovieQuality {
        self.quality
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        saved: Option<u8>,
        selected: u32,
        limit: u32,
        available: bool,
        present: bool,
        frames: usize,
        hiccup: u32,
        now: f64,
        streamed_to: Option<(Movie, u32)>,
        closed: usize,
        frame_size: usize,
    }

    impl Default for Host {
        fn default() -> Self {
            Self {
                saved: None,
                selected: 0,
                limit: 160,
                available: true,
                present: true,
                frames: 0,
                hiccup: 0,
                now: 0.0,
                streamed_to: None,
                closed: 0,
                frame_size: 8,
            }
        }
    }

    impl MovieQualityHost for Host {
        fn movie_is_there(&self, _movie: Movie) -> bool {
            self.present
        }
        fn stream_to(&mut self, movie: Movie, at: u32) {
            self.streamed_to = Some((movie, at));
        }
        fn stream_close(&mut self) {
            self.closed += 1;
        }
        fn stream_frame_size(&mut self, _number: u32) -> Option<usize> {
            Some(self.frame_size)
        }
        fn window_frame(&mut self, _movie: Movie, _number: u32) -> Option<MovieParts> {
            Some(MovieParts::new())
        }
        fn net_select(&mut self, width: u32) -> bool {
            self.selected = width;
            width == 0 || self.available
        }
        fn net_begin(&mut self, _parts: &MovieParts, _movie: Movie, number: u32) {
            self.frames += 1;
            let slow = number == 60
                || number == self.hiccup
                || (number >= 65 && self.selected > self.limit);
            self.now += if slow { 0.060 } else { 0.020 };
        }
        fn net_end(&mut self) -> bool {
            true
        }
        fn is_done(&self) -> bool {
            true
        }
        fn seconds(&self) -> f64 {
            self.now
        }
        fn save_read(&mut self, _name: &str, data: &mut [u8]) -> i32 {
            let Some(saved) = self.saved else {
                return -1;
            };
            data[0] = saved;
            1
        }
        fn save_write(&mut self, _name: &str, data: &[u8]) -> i32 {
            self.saved = data.first().copied();
            1
        }
    }

    #[test]
    fn quality_tiers_follow_timing_and_preference() {
        let mut state = MovieQualityState::default();
        assert_eq!(state.movie_quality(), MovieQuality::Cpu);
        let mut host = Host {
            present: false,
            ..Host::default()
        };
        state.movie_quality_start(&mut host);
        assert!(host.saved.is_none());
        assert_eq!(state.movie_quality(), MovieQuality::Cpu);

        host.present = true;
        for limit in [MovieQuality::High, MovieQuality::Medium, MovieQuality::Original] {
            host.saved = None;
            host.limit = limit.as_i32() as u32;
            state.movie_quality_start(&mut host);
            assert_eq!(state.movie_quality(), limit);
            assert_eq!(host.saved, Some(limit.as_i32() as u8));
            assert_eq!(host.selected, limit.as_i32() as u32);
        }

        host.saved = None;
        host.limit = MovieQuality::High.as_i32() as u32;
        host.hiccup = 62;
        state.movie_quality_start(&mut host);
        assert_eq!(state.movie_quality(), MovieQuality::High);
        host.hiccup = 0;

        host.saved = Some(0);
        host.frames = 0;
        host.limit = MovieQuality::High.as_i32() as u32;
        state.movie_quality_start(&mut host);
        assert_eq!(host.frames, 0);
        assert_eq!(state.movie_quality(), MovieQuality::Original);
        state.movie_quality_cycle(&mut host);
        assert_eq!(host.saved, Some(96));
        state.movie_quality_cycle(&mut host);
        assert_eq!(host.saved, Some(160));

        host.available = false;
        state.movie_quality_start(&mut host);
        assert_eq!(state.movie_quality(), MovieQuality::Original);
        assert_eq!(host.saved, Some(160));
        host.available = true;
        host.frames = 0;
        state.movie_quality_start(&mut host);
        assert_eq!(host.frames, 0);
        assert_eq!(state.movie_quality(), MovieQuality::High);
        state.movie_quality_cycle(&mut host);
        assert_eq!(host.saved, Some(0));
    }

    #[test]
    fn missing_stream_frame_aborts_without_saving() {
        let mut state = MovieQualityState::default();
        let mut host = Host {
            frame_size: 4,
            ..Host::default()
        };
        state.movie_quality_start(&mut host);
        assert_eq!(state.movie_quality(), MovieQuality::Cpu);
        assert_eq!(host.closed, 1);
        assert!(host.saved.is_none());
        assert_eq!(host.streamed_to, Some((Movie::Opening, 62 * UPDATES_A_FRAME)));
    }
}
