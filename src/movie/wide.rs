//! The wide temporal net of `movie_net.c` (`CT_MOVIE_GPU`): a frame is
//! enlarged from five frames laid over the middle one and the picture drawn
//! last, then settled with the previous drawing while it stands still.
//!
//! The GPU model itself is reached through [`MovieWideHost`], keeping the
//! pure-Rust orchestration testable without a graphics device. Frame history
//! is loaded through [`MovieWideSource`].

#![allow(clippy::needless_range_loop)]

use crate::movie::frame::{movie_frame_coarse, movie_frame_unpack};
use crate::movie::motion::{desks, movie_lay_over, movie_motion, MotionDesk, MovieDot, MovieWay};
use crate::movie::net::{FIRST_INPUTS, LAST_LAYER, LAST_NUMBERS};
use crate::movie::smooth::{movie_between, movie_enlarge_row, movie_smooth};
use crate::movie::stream::MovieStream;
use crate::movie::{
    COLOUR_HEIGHT, COLOUR_WIDTH, MOVIE_CELL, MOVIE_DESKS, MOVIE_DOT_PARTS, MOVIE_HEIGHT,
    MOVIE_NET_HEIGHT, MOVIE_NET_WIDTH, MOVIE_NOWHERE, MOVIE_WIDTH, Movie, MovieParts,
    NET_TIMES, PICTURE_HEIGHT, PICTURE_TOP,
};

pub const AROUND: usize = 2;
pub const WINDOW: usize = 2 * AROUND + 1;
pub const NEIGHBOURS: usize = 2 * AROUND;
pub const MOVIE_WIDE_LAYERS: usize = 7;
pub const WIDE_INPUTS: usize = 48;
pub const WIDE_OUTPUTS: usize = 24;
const CELLS: usize =
    MOVIE_WIDTH / MOVIE_CELL as usize * PICTURE_HEIGHT.div_ceil(MOVIE_CELL as usize);
const FRAMES_IN: usize = WINDOW * MOVIE_DOT_PARTS;
const NEIGHBOURS_OFFSET: [i32; NEIGHBOURS] = [-1, 1, -2, 2];
const MOST_FRAMES: f32 = 16.0;
const KINDS: usize = 3;
const SURE_MOST: f32 = 20.0;
const FRAMES_APART: f32 = 4.0;
const SLIPPED: f32 = 6.0;
const DRIFT: i16 = 4;
const DRIFTING: i32 = 3;
const DOTS: usize = PICTURE_HEIGHT * MOVIE_WIDTH;
const COLOUR_NET_DOTS: usize = (MOVIE_NET_HEIGHT / 2) * (MOVIE_NET_WIDTH / 2);

/// The GPU or CPU runner of the wide temporal network. `run` reads `input`
/// (`PICTURE_HEIGHT * MOVIE_WIDTH * WIDE_INPUTS` floats in `NHWC`-per-dot
/// order) and returns `output` (`... * WIDE_OUTPUTS` floats), or `None` when
/// the model fails.
pub trait MovieWideHost {
    fn width(&self) -> u32;
    fn run(&mut self, input: &mut [f32]) -> Option<Vec<f32>>;
}

/// The packed movie frames that the temporal window reads.
pub trait MovieWideSource {
    fn frame(&self, movie: Movie, number: u32) -> Option<MovieParts>;
}

/// Reads the current movie stream through the normal unpack/smooth path.
pub struct StreamWideSource<'a> {
    pub stream: &'a MovieStream,
}

impl MovieWideSource for StreamWideSource<'_> {
    fn frame(&self, _movie: Movie, number: u32) -> Option<MovieParts> {
        let data = self.stream.frame(number)?;
        if data.len() < 8 {
            return None;
        }
        let mut pixels = vec![0u32; MOVIE_WIDTH * MOVIE_HEIGHT];
        movie_frame_unpack(data, &mut pixels);
        let mut parts = MovieParts::new();
        movie_smooth(
            &pixels[PICTURE_TOP * MOVIE_WIDTH..],
            movie_frame_coarse(data),
            &mut parts,
        );
        Some(parts)
    }
}

#[derive(Clone, Default)]
struct Seen {
    loaded: bool,
    movie: Movie,
    number: u32,
    parts: MovieParts,
    dots: Vec<MovieDot>,
}

fn within(at: i32, most: i32) -> i32 {
    if at < 0 {
        0
    } else if at > most {
        most
    } else {
        at
    }
}

fn parts_to_dots(parts: &MovieParts) -> Vec<MovieDot> {
    let mut dots = vec![MovieDot::default(); DOTS];
    let mut red = vec![0.0f32; MOVIE_WIDTH];
    let mut blue = vec![0.0f32; MOVIE_WIDTH];
    for y in 0..PICTURE_HEIGHT {
        let (part, first, second) = movie_between(y as u32, 2, COLOUR_HEIGHT as u32);
        let first = first as usize;
        let second = second as usize;
        let red_first = parts
            .red
            .get(first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH)
            .unwrap_or(&[]);
        let red_second = parts
            .red
            .get(second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH)
            .unwrap_or(&[]);
        movie_enlarge_row(red_first, red_second, part, COLOUR_WIDTH, 2, &mut red);
        let blue_first = parts
            .blue
            .get(first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH)
            .unwrap_or(&[]);
        let blue_second = parts
            .blue
            .get(second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH)
            .unwrap_or(&[]);
        movie_enlarge_row(blue_first, blue_second, part, COLOUR_WIDTH, 2, &mut blue);
        for x in 0..MOVIE_WIDTH {
            let at = y * MOVIE_WIDTH + x;
            dots[at].part = [
                parts.rough.get(at).copied().unwrap_or(0.0) / 255.0,
                parts.bright.get(at).copied().unwrap_or(0.0) / 255.0,
                blue.get(x).copied().unwrap_or(0.0) / 255.0,
                red.get(x).copied().unwrap_or(0.0) / 255.0,
            ];
        }
    }
    dots
}

fn mean_round(plane: &mut [f32], near: i32) {
    let side = 2 * near + 1;
    let share = 1.0f32 / (side * side) as f32;
    let mut rows = vec![0.0f32; DOTS];
    for y in 0..PICTURE_HEIGHT {
        let mut sum_row = vec![0.0f32; MOVIE_WIDTH];
        for from in (y as i32 - near)..=(y as i32 + near) {
            let row = within(from, PICTURE_HEIGHT as i32 - 1) as usize * MOVIE_WIDTH;
            for x in 0..MOVIE_WIDTH {
                sum_row[x] += plane[row + x];
            }
        }
        let target = y * MOVIE_WIDTH;
        rows[target..target + MOVIE_WIDTH].copy_from_slice(&sum_row);
    }
    for y in 0..PICTURE_HEIGHT {
        for x in 0..MOVIE_WIDTH {
            plane[y * MOVIE_WIDTH + x] = 0.0;
            let mut sum = 0.0f32;
            for from in -near..=near {
                let at_x = within(x as i32 + from, MOVIE_WIDTH as i32 - 1) as usize;
                sum += share * rows[y * MOVIE_WIDTH + at_x];
            }
            plane[y * MOVIE_WIDTH + x] = sum;
        }
    }
}

fn find_tears(ways: &[MovieWay], torn: &mut [bool]) {
    let across = MOVIE_WIDTH / MOVIE_CELL as usize;
    let down = CELLS / across;
    for row in 0..down {
        for column in 0..across {
            let way = ways[row * across + column];
            let mut drifting = 0i32;
            let mut apart = false;
            for n in 0..9i32 {
                let r = within(row as i32 + n / 3 - 1, down as i32 - 1) as usize;
                let c = within(column as i32 + n % 3 - 1, across as i32 - 1) as usize;
                let other = ways[r * across + c];
                apart |= other.x != way.x || other.y != way.y;
                let moved = other.x != 0 || other.y != 0;
                let near = other.x >= -DRIFT
                    && other.x <= DRIFT
                    && other.y >= -DRIFT
                    && other.y <= DRIFT;
                drifting += i32::from(moved && near);
            }
            torn[row * across + column] = apart && (way.x != 0 || way.y != 0 || drifting >= DRIFTING);
        }
    }
}

fn find_whole(ways: &[MovieWay], whole: &mut [f32]) {
    let mut torn = vec![false; CELLS];
    find_tears(ways, &mut torn);
    for dot in 0..DOTS {
        let x = dot % MOVIE_WIDTH;
        let y = dot / MOVIE_WIDTH;
        let cell = y / MOVIE_CELL as usize * (MOVIE_WIDTH / MOVIE_CELL as usize)
            + x / MOVIE_CELL as usize;
        whole[dot] = if torn[cell] { 0.0 } else { 1.0 };
    }
    let mut round = whole.to_vec();
    mean_round(&mut round, 2);
    for dot in 0..DOTS {
        whole[dot] *= if round[dot] > 0.5 {
            2.0 * round[dot] - 1.0
        } else {
            0.0
        };
    }
}

/// The wide temporal net's persistent history and the carried-over drawing.
pub(crate) struct WideNet {
    seen: [Seen; WINDOW],
    middle: Option<usize>,
    around: [Option<usize>; NEIGHBOURS],
    ways: Vec<MovieWay>,
    desks: [MotionDesk; MOVIE_DESKS],
    pub(crate) input: Vec<f32>,
    pub(crate) drawn_bright: Vec<f32>,
    pub(crate) drawn_colour: Vec<f32>,
    pub(crate) drawn_frames: Vec<f32>,
    pub(crate) settled: Vec<f32>,
    pub(crate) stays: Vec<f32>,
    pub(crate) last_colour: Vec<f32>,
    likeness: Vec<f32>,
    goes_on: bool,
    failed: bool,
    drawn_movie: Movie,
    drawn_number: u32,
}

impl WideNet {
    pub(crate) fn new() -> Self {
        Self {
            seen: std::array::from_fn(|_| Seen::default()),
            middle: None,
            around: [None; NEIGHBOURS],
            ways: vec![MovieWay::default(); CELLS],
            desks: desks(),
            input: vec![0.0; DOTS * WIDE_INPUTS],
            drawn_bright: vec![0.0; MOVIE_NET_HEIGHT * MOVIE_NET_WIDTH],
            drawn_colour: vec![0.0; COLOUR_NET_DOTS * 2],
            drawn_frames: vec![0.0; COLOUR_NET_DOTS],
            settled: vec![0.0; DOTS * LAST_NUMBERS],
            stays: vec![0.0; DOTS * 4],
            last_colour: vec![0.0; DOTS * 8],
            likeness: vec![0.0; DOTS],
            goes_on: false,
            failed: false,
            drawn_movie: Movie::None,
            drawn_number: 0,
        }
    }

    fn seen_frame(
        &mut self,
        source: &dyn MovieWideSource,
        movie: Movie,
        number: u32,
    ) -> Option<usize> {
        let slot = number as usize % WINDOW;
        if self.seen[slot].loaded
            && self.seen[slot].movie == movie
            && self.seen[slot].number == number
        {
            return Some(slot);
        }
        let parts = source.frame(movie, number)?;
        let dots = parts_to_dots(&parts);
        self.seen[slot] = Seen {
            loaded: true,
            movie,
            number,
            parts,
            dots,
        };
        Some(slot)
    }

    /// `movie_window_frame`: the smoothed parts of a frame already in the
    /// temporal window, if present.
    #[must_use]
    pub(crate) fn window_frame(&self, movie: Movie, number: u32) -> Option<&MovieParts> {
        self.seen
            .iter()
            .find(|seen| seen.loaded && seen.movie == movie && seen.number == number)
            .map(|seen| &seen.parts)
    }

    fn look_around(
        &mut self,
        source: &dyn MovieWideSource,
        movie: Movie,
        number: u32,
    ) -> bool {
        let Some(middle) = self.seen_frame(source, movie, number) else {
            return false;
        };
        self.middle = Some(middle);
        for n in 0..NEIGHBOURS {
            let there = number as i32 + NEIGHBOURS_OFFSET[n];
            self.around[n] = if there < 1 {
                None
            } else {
                self.seen_frame(source, movie, there as u32)
            };
        }
        self.goes_on =
            !self.failed && self.around[0].is_some() && self.drawn_movie == movie && self.drawn_number + 1 == number;
        self.drawn_movie = movie;
        self.drawn_number = number;
        true
    }

    pub(crate) fn middle_dots(&self) -> Option<&[MovieDot]> {
        self.middle.map(|index| self.seen[index].dots.as_slice())
    }

    fn even_colour(&self, middle: &[MovieDot], x: usize, y: usize, part: usize) -> f32 {
        const WEIGHTS: [f32; 3] = [0.125, 0.75, 0.125];
        let mut sum = 0.0f32;
        for j in 0..3 {
            let row = within(y as i32 + j as i32 - 1, PICTURE_HEIGHT as i32 - 1) as usize * MOVIE_WIDTH;
            for i in 0..3 {
                let column = within(x as i32 + i as i32 - 1, MOVIE_WIDTH as i32 - 1) as usize;
                if let Some(dot) = middle.get(row + column) {
                    sum += WEIGHTS[j] * WEIGHTS[i] * dot.part[part];
                }
            }
        }
        sum
    }

    fn find_likeness(&mut self, middle: &[MovieDot], output: &[f32]) {
        let mut frames = [
            vec![0.0f32; DOTS],
            vec![0.0f32; DOTS],
            vec![0.0f32; DOTS],
        ];
        let mut slip = [
            vec![0.0f32; DOTS],
            vec![0.0f32; DOTS],
            vec![0.0f32; DOTS],
        ];
        for dot in 0..DOTS {
            let now_at = dot * WIDE_INPUTS + 1;
            let before_at = now_at + MOVIE_DOT_PARTS;
            let last_at = dot * WIDE_INPUTS + FRAMES_IN;
            let made_at = dot * LAST_NUMBERS;
            let mut bright = 0.0f32;
            let mut colour = [0.0f32; 2];
            for n in 0..NET_TIMES * NET_TIMES {
                bright += self.input.get(last_at + n).copied().unwrap_or(0.0)
                    - output.get(made_at + n).copied().unwrap_or(0.0);
            }
            for n in 0..8 {
                colour[n % 2] += self.input.get(last_at + 16 + n).copied().unwrap_or(0.0)
                    - output.get(made_at + 16 + n).copied().unwrap_or(0.0);
            }
            slip[0][dot] = bright / (NET_TIMES * NET_TIMES) as f32;
            for n in 0..2 {
                slip[1 + n][dot] = 0.25 * colour[n]
                    - self.even_colour(middle, dot % MOVIE_WIDTH, dot / MOVIE_WIDTH, 2 + n);
            }
            for kind in 0..KINDS {
                frames[kind][dot] = self.input.get(before_at + kind).copied().unwrap_or(0.0)
                    - self.input.get(now_at + kind).copied().unwrap_or(0.0);
            }
        }
        for kind in 0..KINDS {
            mean_round(&mut frames[kind], 2);
            mean_round(&mut slip[kind], 1);
        }
        let mut likeness = vec![0.0f32; DOTS];
        for dot in 0..DOTS {
            let mut between = 0.0f32;
            let mut from_drawn = 0.0f32;
            for kind in 0..KINDS {
                between += frames[kind][dot].abs();
                from_drawn += slip[kind][dot].abs();
            }
            between *= 255.0 / FRAMES_APART;
            from_drawn *= 255.0 / SLIPPED;
            let apart = between.max(from_drawn);
            likeness[dot] = SURE_MOST * if apart > 2.0 { -1.0 } else { 1.0 - apart };
        }
        self.likeness = likeness;
    }

    fn settle(&mut self, output: &[f32]) {
        let Some(middle) = self.middle_dots().map(<[MovieDot]>::to_vec) else {
            return;
        };
        self.find_likeness(&middle, output);
        let mut settled = vec![0.0f32; DOTS * LAST_NUMBERS];
        let mut stays = vec![0.0f32; DOTS * 4];
        let mut drawn_frames = self.drawn_frames.clone();
        let mut last_colour = vec![0.0f32; DOTS * 8];
        for dot in 0..DOTS {
            let made = &output[dot * LAST_NUMBERS..(dot + 1) * LAST_NUMBERS];
            let last = &self.input[dot * WIDE_INPUTS + FRAMES_IN
                ..dot * WIDE_INPUTS + FRAMES_IN + LAST_NUMBERS + 4];
            let x = dot % MOVIE_WIDTH;
            let y = dot / MOVIE_WIDTH;
            for n in 0..4 {
                let sure = self.likeness[dot];
                let holds = 0.5 + 0.5 * sure / (1.0 + if sure < 0.0 { -sure } else { sure });
                let frames = holds * MOST_FRAMES * last.get(LAST_NUMBERS + n).copied().unwrap_or(0.0);
                stays[dot * 4 + n] = frames / (frames + 1.0);
                let at = (2 * y + n / 2) * (MOVIE_NET_WIDTH / 2) + (2 * x + n % 2);
                if let Some(slot) = drawn_frames.get_mut(at) {
                    *slot = (frames + 1.0).min(MOST_FRAMES);
                }
            }
            for n in 0..NET_TIMES * NET_TIMES {
                let quarter = n / 8 * 2 + n % 4 / 2;
                let stay = stays[dot * 4 + quarter];
                let made_value = made.get(n).copied().unwrap_or(0.0);
                let last_value = last.get(n).copied().unwrap_or(0.0);
                settled[dot * LAST_NUMBERS + n] = made_value + stay * (last_value - made_value);
            }
            for n in 0..8 {
                settled[dot * LAST_NUMBERS + 16 + n] = made.get(16 + n).copied().unwrap_or(0.0);
                last_colour[dot * 8 + n] = last.get(16 + n).copied().unwrap_or(0.0);
            }
        }
        self.settled = settled;
        self.stays = stays;
        self.drawn_frames = drawn_frames;
        self.last_colour = last_colour;
    }

    fn carry_on(&mut self, middle: &[MovieDot]) {
        let mut whole = vec![0.0f32; DOTS];
        if self.goes_on {
            find_whole(&self.ways, &mut whole);
        }
        for y in 0..PICTURE_HEIGHT {
            for x in 0..MOVIE_WIDTH {
                let index = y * MOVIE_WIDTH + x;
                let dot = middle.get(index).copied().unwrap_or_default();
                let way = self
                    .ways
                    .get((y / MOVIE_CELL as usize) * (MOVIE_WIDTH / MOVIE_CELL as usize)
                        + x / MOVIE_CELL as usize)
                    .copied()
                    .unwrap_or_default();
                let mut at = index * WIDE_INPUTS + FRAMES_IN;
                if !self.goes_on || way.x == MOVIE_NOWHERE {
                    for _ in 0..NET_TIMES * NET_TIMES {
                        self.input[at] = dot.part[1];
                        at += 1;
                    }
                    for _ in 0..4 {
                        self.input[at] = dot.part[2];
                        at += 1;
                        self.input[at] = dot.part[3];
                        at += 1;
                    }
                    for _ in 0..4 {
                        self.input[at] = 0.0;
                        at += 1;
                    }
                    continue;
                }
                let way_x = i32::from(way.x);
                let way_y = i32::from(way.y);
                for j in 0..NET_TIMES {
                    let row = within(
                        NET_TIMES as i32 * y as i32 + j as i32 + way_y,
                        MOVIE_NET_HEIGHT as i32 - 1,
                    ) as usize;
                    for i in 0..NET_TIMES {
                        let column = within(
                            NET_TIMES as i32 * x as i32 + i as i32 + way_x,
                            MOVIE_NET_WIDTH as i32 - 1,
                        ) as usize;
                        self.input[at] = self.drawn_bright.get(row * MOVIE_NET_WIDTH + column).copied().unwrap_or(0.0);
                        at += 1;
                    }
                }
                for j in 0..2 {
                    let row = within(
                        2 * y as i32 + j + ((way_y + 1) >> 1),
                        (MOVIE_NET_HEIGHT / 2) as i32 - 1,
                    ) as usize;
                    for i in 0..2 {
                        let column = within(
                            2 * x as i32 + i + ((way_x + 1) >> 1),
                            (MOVIE_NET_WIDTH / 2) as i32 - 1,
                        ) as usize;
                        let base = (row * (MOVIE_NET_WIDTH / 2) + column) * 2;
                        self.input[at] = self.drawn_colour.get(base).copied().unwrap_or(0.0);
                        at += 1;
                        self.input[at] = self.drawn_colour.get(base + 1).copied().unwrap_or(0.0);
                        at += 1;
                    }
                }
                for j in 0..2 {
                    let row = within(
                        2 * y as i32 + j + ((way_y + 1) >> 1),
                        (MOVIE_NET_HEIGHT / 2) as i32 - 1,
                    ) as usize;
                    for i in 0..2 {
                        let column = within(
                            2 * x as i32 + i + ((way_x + 1) >> 1),
                            (MOVIE_NET_WIDTH / 2) as i32 - 1,
                        ) as usize;
                        self.input[at] = whole[index] / MOST_FRAMES
                            * self
                                .drawn_frames
                                .get(row * (MOVIE_NET_WIDTH / 2) + column)
                                .copied()
                                .unwrap_or(0.0);
                        at += 1;
                    }
                }
            }
        }
    }

    fn lay_neighbour(&mut self, n: usize, _middle: &[MovieDot]) {
        let Some(middle_index) = self.middle else {
            return;
        };
        let middle_parts = self.seen[middle_index].parts.clone();
        let middle_dots = self.seen[middle_index].dots.clone();
        let offset = (n + 1) * MOVIE_DOT_PARTS;
        if let Some(around_index) = self.around[n] {
            let other_parts = self.seen[around_index].parts.clone();
            let other_dots = self.seen[around_index].dots.clone();
            let mut found = vec![MovieWay::default(); CELLS];
            movie_motion(
                &mut self.desks[n],
                &middle_parts.bright,
                &other_parts.bright,
                MOVIE_WIDTH as i32,
                PICTURE_HEIGHT as i32,
                &mut found,
            );
            if n == 0 {
                self.ways = found.clone();
            }
            if let Some(target) = self.input.get_mut(offset..) {
                movie_lay_over(
                    &middle_dots,
                    &other_dots,
                    &found,
                    MOVIE_WIDTH as i32,
                    PICTURE_HEIGHT as i32,
                    target,
                    WIDE_INPUTS,
                );
            }
        } else {
            for (index, dot) in middle_dots.iter().enumerate() {
                let at = index * WIDE_INPUTS + offset;
                if let Some(target) = self.input.get_mut(at..at + MOVIE_DOT_PARTS) {
                    target.copy_from_slice(&dot.part);
                }
            }
        }
    }

    pub(crate) fn begin(
        &mut self,
        movie: Movie,
        number: u32,
        source: &dyn MovieWideSource,
        host: &mut dyn MovieWideHost,
    ) -> bool {
        if host.width() != 96 && host.width() != 160 {
            self.failed = true;
            return false;
        }
        // `failed = !look_around(...)` in the reference: `look_around`
        // still sees the previous frame's failure when deciding `goes_on`,
        // and a frame that finds its temporal window clears it.
        let found = self.look_around(source, movie, number);
        self.failed = !found;
        if !found {
            return false;
        }
        let Some(middle) = self.middle_dots().map(<[MovieDot]>::to_vec) else {
            self.failed = true;
            return false;
        };
        for n in 0..NEIGHBOURS {
            self.lay_neighbour(n, &middle);
        }
        for (index, dot) in middle.iter().enumerate() {
            let at = index * WIDE_INPUTS;
            if let Some(target) = self.input.get_mut(at..at + MOVIE_DOT_PARTS) {
                target.copy_from_slice(&dot.part);
            }
        }
        self.carry_on(&middle);
        let Some(output) = host.run(&mut self.input) else {
            self.failed = true;
            return false;
        };
        if output.len() < DOTS * WIDE_OUTPUTS {
            self.failed = true;
            return false;
        }
        self.settle(&output);
        true
    }
}

const _: () = {
    let _ = (FIRST_INPUTS, LAST_LAYER, COLOUR_HEIGHT, COLOUR_WIDTH, KINDS, WINDOW, FRAMES_IN);
};

#[cfg(test)]
mod tests {
    use super::*;

    struct Source;
    impl MovieWideSource for Source {
        fn frame(&self, _movie: Movie, _number: u32) -> Option<MovieParts> {
            Some(MovieParts::new())
        }
    }

    struct Host {
        width: u32,
    }
    impl MovieWideHost for Host {
        fn width(&self) -> u32 {
            self.width
        }
        fn run(&mut self, input: &mut [f32]) -> Option<Vec<f32>> {
            assert_eq!(input.len(), DOTS * WIDE_INPUTS);
            Some(vec![0.0; DOTS * WIDE_OUTPUTS])
        }
    }

    #[test]
    fn temporal_helpers_match_the_reference_rules() {
        let mut plane = vec![0.0f32; DOTS];
        plane[PICTURE_HEIGHT / 2 * MOVIE_WIDTH + MOVIE_WIDTH / 2] = 1.0;
        mean_round(&mut plane, 1);
        assert!(plane[PICTURE_HEIGHT / 2 * MOVIE_WIDTH + MOVIE_WIDTH / 2] > 0.1);
        let ways = vec![MovieWay::default(); CELLS];
        let mut whole = vec![1.0f32; DOTS];
        find_whole(&ways, &mut whole);
        assert!(whole.iter().all(|value| (*value - 1.0).abs() < 1e-6));

        let mut wide = WideNet::new();
        let mut bad = Host { width: 80 };
        assert!(!wide.begin(Movie::Opening, 1, &Source, &mut bad));
        let mut host = Host { width: 96 };
        assert!(wide.begin(Movie::Opening, 1, &Source, &mut host));
        assert!(wide.window_frame(Movie::Opening, 1).is_some());
    }

    struct NoFrames;
    impl MovieWideSource for NoFrames {
        fn frame(&self, _movie: Movie, _number: u32) -> Option<MovieParts> {
            None
        }
    }

    #[test]
    fn wide_frame_missing_fails_cleanly() {
        let mut wide = WideNet::new();
        let mut host = Host { width: 96 };
        assert!(!wide.begin(Movie::Opening, 1, &NoFrames, &mut host));
        assert!(wide.failed);
        let mut bad = Host { width: 80 };
        assert!(!wide.begin(Movie::Opening, 1, &Source, &mut bad));
        let mut good = Host { width: 96 };
        assert!(wide.begin(Movie::Opening, 1, &Source, &mut good));
        assert!(!wide.failed);
    }

    fn numbered_parts(number: u32) -> MovieParts {
        let mut parts = MovieParts::new();
        let value = number as f32;
        parts.rough.fill(10.0 + value);
        parts.bright.fill(20.0 + value);
        parts.blue.fill(30.0 + value);
        parts.red.fill(40.0 + value);
        parts
    }

    struct Numbered {
        asked: std::cell::RefCell<Vec<u32>>,
    }

    impl MovieWideSource for Numbered {
        fn frame(&self, _movie: Movie, number: u32) -> Option<MovieParts> {
            self.asked.borrow_mut().push(number);
            Some(numbered_parts(number))
        }
    }

    struct Recording {
        width: u32,
        input: Vec<f32>,
        fail: bool,
    }

    impl MovieWideHost for Recording {
        fn width(&self) -> u32 {
            self.width
        }

        fn run(&mut self, input: &mut [f32]) -> Option<Vec<f32>> {
            assert_eq!(input.len(), DOTS * WIDE_INPUTS);
            if self.fail {
                self.fail = false;
                return None;
            }
            self.input.copy_from_slice(input);
            Some(vec![0.125; DOTS * WIDE_OUTPUTS])
        }
    }

    #[test]
    fn wide_input_layout_follows_temporal_window_and_carry() {
        let source = Numbered {
            asked: std::cell::RefCell::new(Vec::new()),
        };
        let mut host = Recording {
            width: 96,
            input: vec![0.0; DOTS * WIDE_INPUTS],
            fail: false,
        };
        let mut wide = WideNet::new();
        assert!(wide.begin(Movie::Opening, 2, &source, &mut host));
        let mut asked = source.asked.borrow().clone();
        asked.sort_unstable();
        assert_eq!(asked, vec![1, 2, 3, 4]);
        let dot = &host.input[..WIDE_INPUTS];
        // Current frame, then neighbours -1, +1, -2 (missing -> current), +2.
        assert!((dot[0] - 12.0 / 255.0).abs() < 1e-6);
        assert!((dot[1] - 22.0 / 255.0).abs() < 1e-6);
        assert!((dot[2] - 32.0 / 255.0).abs() < 1e-6);
        assert!((dot[3] - 42.0 / 255.0).abs() < 1e-6);
        assert!((dot[4] - 11.0 / 255.0).abs() < 1e-6);
        assert!((dot[8] - 13.0 / 255.0).abs() < 1e-6);
        assert!((dot[12] - 12.0 / 255.0).abs() < 1e-6);
        assert!((dot[16] - 14.0 / 255.0).abs() < 1e-6);
        // With no carried drawing yet the current frame stands for it, and
        // the frame count starts at zero.
        for value in dot[20..36].iter() {
            assert!((*value - 22.0 / 255.0).abs() < 1e-6);
        }
        for pair in dot[36..44].as_chunks::<2>().0 {
            assert!((pair[0] - 32.0 / 255.0).abs() < 1e-6);
            assert!((pair[1] - 42.0 / 255.0).abs() < 1e-6);
        }
        assert!(dot[44..48].iter().all(|value| *value == 0.0));
        assert!(wide.window_frame(Movie::Opening, 2).is_some());
    }

    #[test]
    fn failure_clears_on_the_next_complete_wide_frame() {
        let source = Numbered {
            asked: std::cell::RefCell::new(Vec::new()),
        };
        let mut host = Recording {
            width: 96,
            input: vec![0.0; DOTS * WIDE_INPUTS],
            fail: true,
        };
        let mut wide = WideNet::new();
        assert!(!wide.begin(Movie::Opening, 1, &source, &mut host));
        assert!(wide.failed);
        // `goes_on` saw the old failure, the next frame clears it again.
        assert!(wide.begin(Movie::Opening, 2, &source, &mut host));
        assert!(!wide.failed);
        assert!(!wide.goes_on);
        assert!(wide.begin(Movie::Opening, 3, &source, &mut host));
        assert!(!wide.failed);
        assert!(wide.goes_on);
    }
}
