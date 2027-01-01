//! `movie_net.c`: the frame drawn anew at four times its size by the small net.
//!
//! This is the CPU path of the reference: the seven layers run as two band
//! jobs on worker threads while the game continues, and `end` waits for and
//! rejoins them while the weights table turns with the scene. The wide
//! temporal GPU net (`CT_MOVIE_GPU`, its compute shader and binary models) is
//! not part of the pure-Rust CPU presentation target.

#![allow(clippy::needless_range_loop)]

use std::thread::{self, JoinHandle};

use crate::movie::net_weights::{
    NET_ADDED, NET_LAYERS, NET_SCENES, NET_STEPS, NET_SUMS, NET_WEIGHTS, NET_WEIGHTS_DATA,
};
use crate::movie::smooth::{movie_between, movie_enlarge_row, movie_join_row};
use crate::movie::{
    COLOUR_HEIGHT, COLOUR_WIDTH, MOVIE_NET_HEIGHT, MOVIE_NET_WIDTH, MOVIE_WIDTH, Movie,
    MovieParts, NET_TIMES, PICTURE_HEIGHT,
};

pub const FIRST_INPUTS: usize = 4;
pub const NUMBERS: usize = 16;
pub const LAST_NUMBERS: usize = 24;
pub const ADDING_LAYER: usize = 5;
pub const LAST_LAYER: usize = 6;
const DOTS_AT_ONCE: usize = 4;
const LAST_DOTS_AT_ONCE: usize = 2;
const BANDS: usize = 2;
const BAND: usize = PICTURE_HEIGHT / BANDS;
const BEYOND: usize = 8;
const LINE: usize = MOVIE_WIDTH + 2;
const LINES: usize = BAND + 2 * BEYOND + 2;
const TURNING: u32 = 10;
const MADE_ROWS: usize = BAND + 2 * BEYOND;
const RED_ROWS: usize = 2 * (BAND + 2 * BEYOND);
const RED_WIDTH: usize = 2 * MOVIE_WIDTH;

struct BandScratch {
    input: Vec<f32>,
    first: Vec<f32>,
    even: Vec<f32>,
    odd: Vec<f32>,
    made: Vec<f32>,
    red: Vec<f32>,
    blue: Vec<f32>,
}

impl BandScratch {
    fn new() -> Self {
        Self {
            input: vec![0.0; LINES * LINE * FIRST_INPUTS],
            first: vec![0.0; LINES * LINE * NUMBERS],
            even: vec![0.0; LINES * LINE * NUMBERS],
            odd: vec![0.0; LINES * LINE * NUMBERS],
            made: vec![0.0; MADE_ROWS * MOVIE_WIDTH * LAST_NUMBERS],
            red: vec![0.0; RED_ROWS * RED_WIDTH],
            blue: vec![0.0; RED_ROWS * RED_WIDTH],
        }
    }
}

struct BandJob {
    band: BandScratch,
    texels: Vec<u32>,
}

/// The small net's tables, scratch buffers and output frame.
pub struct MovieNet {
    weights: Vec<f32>,
    added: Vec<f32>,
    texels: Vec<u32>,
    bands: Option<[BandScratch; BANDS]>,
    jobs: Option<[JoinHandle<BandJob>; BANDS]>,
    done: bool,
    failed: bool,
}

impl Default for MovieNet {
    fn default() -> Self {
        Self::new()
    }
}

impl MovieNet {
    #[must_use]
    pub fn new() -> Self {
        Self {
            weights: vec![0.0; NET_WEIGHTS],
            added: vec![0.0; NET_SUMS],
            texels: vec![0; MOVIE_NET_HEIGHT * MOVIE_NET_WIDTH],
            bands: Some([BandScratch::new(), BandScratch::new()]),
            jobs: None,
            done: true,
            failed: false,
        }
    }

    /// `movie_net_select`: the CPU net is selected at width 0; the wide GPU
    /// models are not available in this build.
    pub fn select(&mut self, width: u32) -> bool {
        let _ = self.end();
        self.jobs = None;
        self.done = width == 0;
        self.failed = width != 0;
        self.done
    }

    /// Whether the last frame is ready (`movie_net_is_done`).
    #[must_use]
    pub fn is_done(&self) -> bool {
        if let Some(jobs) = &self.jobs {
            jobs.iter().all(JoinHandle::is_finished)
        } else {
            self.done
        }
    }

    /// `movie_net_begin`: chooses the scene's table and starts both band jobs.
    pub fn begin(&mut self, parts: &MovieParts, movie: Movie, number: u32) {
        let _ = self.end();
        self.choose_table(movie, number);
        let [band0, band1] = self.bands.take().unwrap_or_else(|| {
            [BandScratch::new(), BandScratch::new()]
        });
        let weights = self.weights.clone();
        let added = self.added.clone();
        let parts0 = parts.clone();
        let parts1 = parts.clone();
        let weights0 = weights.clone();
        let weights1 = weights;
        let added0 = added.clone();
        let added1 = added;
        let spawn_band = |band_number: usize,
                          mut band: BandScratch,
                          parts: MovieParts,
                          weights: Vec<f32>,
                          added: Vec<f32>| {
            thread::Builder::new()
                .name(format!("ct-movie-band-{band_number}"))
                .spawn(move || {
                    let texels =
                        compute_band(&parts, band_number, &weights, &added, &mut band);
                    BandJob { band, texels }
                })
        };
        let first = spawn_band(0, band0, parts0, weights0, added0);
        let second = spawn_band(1, band1, parts1, weights1, added1);
        match (first, second) {
            (Ok(first), Ok(second)) => {
                self.jobs = Some([first, second]);
                self.done = false;
                self.failed = false;
            }
            (first, second) => {
                if let Ok(first) = first {
                    let _ = first.join();
                }
                if let Ok(second) = second {
                    let _ = second.join();
                }
                self.jobs = None;
                self.bands = Some([BandScratch::new(), BandScratch::new()]);
                self.done = true;
                self.failed = true;
            }
        }
    }

    /// `movie_net_end`: waits for both band jobs and hands back the frame.
    pub fn end(&mut self) -> Option<&[u32]> {
        if let Some([first, second]) = self.jobs.take() {
            let first = first.join();
            let second = second.join();
            self.done = true;
            match (first, second) {
                (Ok(a), Ok(b)) => {
                    let rows = NET_TIMES * BAND * MOVIE_NET_WIDTH;
                    let both = rows * BANDS;
                    if self.texels.len() != both {
                        self.texels = vec![0; both];
                    }
                    if let (Some(target), Some(source)) = (
                        self.texels.get_mut(..rows),
                        a.texels.get(..rows),
                    ) {
                        target.copy_from_slice(source);
                    }
                    if let (Some(target), Some(source)) = (
                        self.texels.get_mut(rows..both),
                        b.texels.get(..rows),
                    ) {
                        target.copy_from_slice(source);
                    }
                    self.bands = Some([a.band, b.band]);
                    self.failed = false;
                }
                _ => {
                    self.bands = Some([BandScratch::new(), BandScratch::new()]);
                    self.failed = true;
                }
            }
        }
        if self.failed { None } else { Some(&self.texels) }
    }

    #[must_use]
    pub fn texels(&self) -> &[u32] {
        &self.texels
    }

    fn mix_table(&mut self, table: usize, part: f32) {
        let weights = &mut self.weights;
        let added = &mut self.added;
        let step = &NET_STEPS[table];
        let source = &NET_WEIGHTS_DATA[table];
        let mut at = 0usize;
        for layer in 0..NET_LAYERS {
            let inputs = if layer == 0 { FIRST_INPUTS } else { NUMBERS };
            let numbers = if layer == LAST_LAYER { LAST_NUMBERS } else { NUMBERS };
            let base = layer * NUMBERS;
            for _ in 0..9 * inputs {
                for number in 0..numbers {
                    if let Some(slot) = weights.get_mut(at) {
                        *slot += part * step[base + number] * f32::from(source[at]);
                    }
                    at += 1;
                }
            }
        }
        for n in 0..NET_SUMS {
            added[n] += part * NET_ADDED[table][n];
        }
    }

    fn choose_table(&mut self, movie: Movie, number: u32) {
        let scenes = NET_SCENES.len();
        let movie_number = movie as u8;
        let mut now = 0usize;
        let mut part = 1.0f32;
        while now + 1 < scenes {
            let next = NET_SCENES[now + 1];
            if next.movie < movie_number
                || (next.movie == movie_number && u32::from(next.from) <= number)
            {
                now += 1;
            } else {
                break;
            }
        }
        self.weights.fill(0.0);
        self.added.fill(0.0);
        let current = NET_SCENES[now];
        if now + 1 < scenes {
            let next = NET_SCENES[now + 1];
            if next.movie == movie_number
                && next.turns
                && number <= u32::from(next.from)
                && u32::from(next.from) - number <= TURNING / 2
            {
                part = 0.5 + (u32::from(next.from) - number) as f32 / TURNING as f32;
                self.mix_table(usize::from(next.table), 1.0 - part);
            } else if current.turns
                && number >= u32::from(current.from)
                && number - u32::from(current.from) < TURNING / 2
                && now > 0
            {
                part = 0.5 + (number - u32::from(current.from)) as f32 / TURNING as f32;
                let previous = NET_SCENES[now - 1];
                self.mix_table(usize::from(previous.table), 1.0 - part);
            }
        } else if current.turns
            && number >= u32::from(current.from)
            && number - u32::from(current.from) < TURNING / 2
            && now > 0
        {
            part = 0.5 + (number - u32::from(current.from)) as f32 / TURNING as f32;
            let previous = NET_SCENES[now - 1];
            self.mix_table(usize::from(previous.table), 1.0 - part);
        }
        self.mix_table(usize::from(current.table), part);
    }


}

fn compute_band(
    parts: &MovieParts,
    number: usize,
    weights: &[f32],
    added: &[f32],
    band: &mut BandScratch,
) -> Vec<u32> {
    let from = number * BAND;
    let top = if number == 0 { 0 } else { from - BEYOND };
    let rows = if number + 1 == BANDS {
        PICTURE_HEIGHT
    } else {
        from + BAND + BEYOND
    } - top;
    put_in(parts, band, top, rows);
    let zero_from = (rows + 1) * LINE * FIRST_INPUTS;
    for slot in band
        .input
        .iter_mut()
        .skip(zero_from)
        .take(LINE * FIRST_INPUTS)
    {
        *slot = 0.0;
    }
    run_layers(band, rows, weights, added);
    make_colour(band, parts, top, rows);
    let first_row = NET_TIMES * from;
    let row_count = NET_TIMES * BAND;
    let mut out = vec![0u32; row_count * MOVIE_NET_WIDTH];
    for row in first_row..first_row + row_count {
        let local = row - first_row;
        let start = local * MOVIE_NET_WIDTH;
        let end = start + MOVIE_NET_WIDTH;
        make_row(band, row, top, &mut out[start..end]);
    }
    out
}

fn dot_index(row: usize, numbers: usize) -> usize {
    ((row + 1) * LINE + 1) * numbers
}

#[allow(clippy::too_many_arguments)]
fn sum_row(
    from: &[f32],
    from_base: usize,
    inputs: usize,
    weights: &[f32],
    weight_start: usize,
    add: &[f32],
    to: &mut [f32],
    to_base: usize,
    numbers: usize,
    dots: usize,
    width: usize,
) {
    let mut x = 0usize;
    while x < width {
        let mut sums = [[0.0f32; LAST_NUMBERS]; DOTS_AT_ONCE];
        for dot in 0..dots {
            for n in 0..numbers {
                sums[dot][n] = add.get(n).copied().unwrap_or(0.0);
            }
        }
        let mut weight = weight_start;
        for near in 0..9usize {
            let dy = near / 3;
            let dx = near % 3;
            for i in 0..inputs {
                let base = from_base as isize
                    + ((dy as isize - 1) * LINE as isize + x as isize + dx as isize - 1)
                        * inputs as isize;
                for dot in 0..dots {
                    let value = from
                        .get((base + (dot * inputs + i) as isize) as usize)
                        .copied()
                        .unwrap_or(0.0);
                    for n in 0..numbers {
                        let weight_value = weights.get(weight + n).copied().unwrap_or(0.0);
                        sums[dot][n] += weight_value * value;
                    }
                }
                weight += numbers;
            }
        }
        for dot in 0..dots {
            let target = to_base + (x + dot) * numbers;
            for n in 0..numbers {
                if let Some(slot) = to.get_mut(target + n) {
                    *slot = sums[dot][n];
                }
            }
        }
        x += dots;
    }
}

fn first_row(input: &[f32], first: &mut [f32], row: usize, weights: &[f32], added: &[f32]) {
    sum_row(
        input,
        dot_index(row, FIRST_INPUTS),
        FIRST_INPUTS,
        weights,
        0,
        &added[..NUMBERS],
        first,
        dot_index(row, NUMBERS),
        NUMBERS,
        DOTS_AT_ONCE,
        MOVIE_WIDTH,
    );
}

fn inner_row(
    from: &[f32],
    row: usize,
    layer: usize,
    weights: &[f32],
    added: &[f32],
    to: &mut [f32],
) {
    const BEFORE: usize = 9 * FIRST_INPUTS * NUMBERS;
    const EACH: usize = 9 * NUMBERS * NUMBERS;
    let weight_start = BEFORE + (layer - 1) * EACH;
    let add = &added[layer * NUMBERS..(layer + 1) * NUMBERS];
    sum_row(
        from,
        dot_index(row, NUMBERS),
        NUMBERS,
        weights,
        weight_start,
        add,
        to,
        dot_index(row, NUMBERS),
        NUMBERS,
        DOTS_AT_ONCE,
        MOVIE_WIDTH,
    );
}

fn last_row(from: &[f32], row: usize, weights: &[f32], added: &[f32], made_row: &mut [f32]) {
    let weight_start = NET_WEIGHTS - 9 * NUMBERS * LAST_NUMBERS;
    let add = &added[LAST_LAYER * NUMBERS..LAST_LAYER * NUMBERS + LAST_NUMBERS];
    sum_row(
        from,
        dot_index(row, NUMBERS),
        NUMBERS,
        weights,
        weight_start,
        add,
        made_row,
        0,
        LAST_NUMBERS,
        LAST_DOTS_AT_ONCE,
        MOVIE_WIDTH,
    );
}

fn inner_layer(
    from: &[f32],
    first: &[f32],
    to: &mut [f32],
    layer: usize,
    rows: usize,
    weights: &[f32],
    added: &[f32],
) {
    for row in 0..rows {
        inner_row(from, row, layer, weights, added, to);
        let base = dot_index(row, NUMBERS);
        for n in 0..MOVIE_WIDTH * NUMBERS {
            let index = base + n;
            if let Some(slot) = to.get_mut(index) {
                let value = *slot;
                *slot = if layer == ADDING_LAYER {
                    value + first[base + n]
                } else if value > 0.0 {
                    value
                } else {
                    0.0
                };
            }
        }
    }
}

fn run_layers(band: &mut BandScratch, rows: usize, weights: &[f32], added: &[f32]) {
    for layer in [&mut band.first, &mut band.even, &mut band.odd] {
        let start = (rows + 1) * LINE * NUMBERS;
        for slot in layer.iter_mut().skip(start).take(LINE * NUMBERS) {
            *slot = 0.0;
        }
    }
    for row in 0..rows {
        first_row(&band.input, &mut band.first, row, weights, added);
    }
    inner_layer(
        &band.first,
        &band.first,
        &mut band.odd,
        1,
        rows,
        weights,
        added,
    );
    inner_layer(
        &band.odd,
        &band.first,
        &mut band.even,
        2,
        rows,
        weights,
        added,
    );
    inner_layer(
        &band.even,
        &band.first,
        &mut band.odd,
        3,
        rows,
        weights,
        added,
    );
    inner_layer(
        &band.odd,
        &band.first,
        &mut band.even,
        4,
        rows,
        weights,
        added,
    );
    inner_layer(
        &band.even,
        &band.first,
        &mut band.odd,
        5,
        rows,
        weights,
        added,
    );
    for row in 0..rows {
        let start = row * MOVIE_WIDTH * LAST_NUMBERS;
        let end = start + MOVIE_WIDTH * LAST_NUMBERS;
        last_row(
            &band.odd,
            row,
            weights,
            added,
            &mut band.made[start..end],
        );
    }
}

fn put_in(parts: &MovieParts, band: &mut BandScratch, top: usize, rows: usize) {
    let mut red = vec![0.0f32; MOVIE_WIDTH];
    let mut blue = vec![0.0f32; MOVIE_WIDTH];
    for row in 0..rows {
        let (part, first, second) =
            movie_between((top + row) as u32, 2, COLOUR_HEIGHT as u32);
        let first = first as usize;
        let second = second as usize;
        let red_first = &parts.red[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH];
        let red_second = &parts.red[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH];
        movie_enlarge_row(red_first, red_second, part, COLOUR_WIDTH, 2, &mut red);
        let blue_first = &parts.blue[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH];
        let blue_second = &parts.blue[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH];
        movie_enlarge_row(blue_first, blue_second, part, COLOUR_WIDTH, 2, &mut blue);
        let base = dot_index(row, FIRST_INPUTS);
        let picture_row = top + row;
        for x in 0..MOVIE_WIDTH {
            let at = picture_row * MOVIE_WIDTH + x;
            let target = base + x * FIRST_INPUTS;
            if let Some(slot) = band.input.get_mut(target) {
                *slot = parts.rough[at] / 255.0;
            }
            if let Some(slot) = band.input.get_mut(target + 1) {
                *slot = parts.bright[at] / 255.0;
            }
            if let Some(slot) = band.input.get_mut(target + 2) {
                *slot = blue[x] / 255.0;
            }
            if let Some(slot) = band.input.get_mut(target + 3) {
                *slot = red[x] / 255.0;
            }
        }
    }
}

fn make_colour(band: &mut BandScratch, source: &MovieParts, top: usize, rows: usize) {
    let BandScratch { made, red, blue, .. } = band;
    let mut red_row = vec![0.0f32; RED_WIDTH];
    let mut blue_row = vec![0.0f32; RED_WIDTH];
    for row in 0..2 * rows {
        let (part, first, second) =
            movie_between((2 * top + row) as u32, NET_TIMES as u32, COLOUR_HEIGHT as u32);
        let first = first as usize;
        let second = second as usize;
        movie_enlarge_row(
            &source.red[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH],
            &source.red[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH],
            part,
            COLOUR_WIDTH,
            NET_TIMES,
            &mut red_row,
        );
        movie_enlarge_row(
            &source.blue[first * COLOUR_WIDTH..(first + 1) * COLOUR_WIDTH],
            &source.blue[second * COLOUR_WIDTH..(second + 1) * COLOUR_WIDTH],
            part,
            COLOUR_WIDTH,
            NET_TIMES,
            &mut blue_row,
        );
        let red_start = row * RED_WIDTH;
        let blue_start = row * RED_WIDTH;
        for slot in red.iter_mut().skip(red_start).take(RED_WIDTH) {
            *slot = 0.0;
        }
        for slot in blue.iter_mut().skip(blue_start).take(RED_WIDTH) {
            *slot = 0.0;
        }
        for slot in red.iter_mut().skip(red_start).take(RED_WIDTH) {
            *slot = 0.0;
        }
        for (x, value) in red_row.iter().enumerate() {
            if let Some(slot) = red.get_mut(red_start + x) {
                *slot += *value;
            }
        }
        for (x, value) in blue_row.iter().enumerate() {
            if let Some(slot) = blue.get_mut(blue_start + x) {
                *slot += *value;
            }
        }
        let made_base = (row / 2) * MOVIE_WIDTH * LAST_NUMBERS + 16 + (row % 2) * 4;
        for x in 0..MOVIE_WIDTH {
            for half in 0..2 {
                let made_index = made_base + x * LAST_NUMBERS + 2 * half;
                if let Some(&value) = made.get(made_index)
                    && let Some(slot) = blue.get_mut(blue_start + 2 * x + half)
                {
                    *slot += 255.0 * value;
                }
                if let Some(&value) = made.get(made_index + 1)
                    && let Some(slot) = red.get_mut(red_start + 2 * x + half)
                {
                    *slot += 255.0 * value;
                }
            }
        }
    }
}

fn make_row(band: &BandScratch, row: usize, top: usize, out: &mut [u32]) {
    let made_row = row / NET_TIMES - top;
    let made_offset = (row % NET_TIMES) * NET_TIMES;
    let made_base = made_row * MOVIE_WIDTH * LAST_NUMBERS + made_offset;
    let mut bright = vec![0.0f32; MOVIE_NET_WIDTH];
    for x in 0..MOVIE_WIDTH {
        for n in 0..NET_TIMES {
            bright[x * NET_TIMES + n] =
                255.0 * band.made[made_base + x * LAST_NUMBERS + n];
        }
    }
    let (part, first, second) = movie_between(
        row as u32,
        2,
        (MOVIE_NET_HEIGHT / 2) as u32,
    );
    let first = (first as usize).saturating_sub(2 * top);
    let second = (second as usize).saturating_sub(2 * top);
    let mut red = vec![0.0f32; MOVIE_NET_WIDTH];
    let mut blue = vec![0.0f32; MOVIE_NET_WIDTH];
    movie_enlarge_row(
        &band.red[first * RED_WIDTH..(first + 1) * RED_WIDTH],
        &band.red[second * RED_WIDTH..(second + 1) * RED_WIDTH],
        part,
        RED_WIDTH,
        2,
        &mut red,
    );
    movie_enlarge_row(
        &band.blue[first * RED_WIDTH..(first + 1) * RED_WIDTH],
        &band.blue[second * RED_WIDTH..(second + 1) * RED_WIDTH],
        part,
        RED_WIDTH,
        2,
        &mut blue,
    );
    movie_join_row(&bright, &red, &blue, MOVIE_NET_WIDTH, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_jobs_run_asynchronously_and_rejoin_at_end() {
        let mut net = MovieNet::new();
        let parts = MovieParts::new();
        net.begin(&parts, Movie::Opening, 0);
        let texels = net.end().expect("band jobs complete");
        assert_eq!(texels.len(), MOVIE_NET_HEIGHT * MOVIE_NET_WIDTH);
        assert!(net.is_done());
        // A second frame reuses the returned scratch records.
        net.begin(&parts, Movie::Opening, 1);
        let again = net.end().expect("second frame");
        assert_eq!(again.len(), MOVIE_NET_HEIGHT * MOVIE_NET_WIDTH);
        assert!(net.is_done());
    }

    #[test]
    fn net_select_and_sum_row_convolution_work() {
        let mut net = MovieNet::new();
        assert!(net.select(0));
        assert!(!net.select(96));
        assert!(net.select(0));
        assert!(net.is_done());

        let width = 4usize;
        let inputs = 1usize;
        let numbers = 2usize;
        let mut from = vec![0.0f32; LINES * LINE * inputs];
        let center = dot_index(0, inputs);
        for near in 0..9 {
            let dy = near / 3;
            let dx = near % 3;
            let at = (center as isize
                + ((dy as isize - 1) * LINE as isize + dx as isize - 1) * inputs as isize)
                as usize;
            from[at] = (near + 1) as f32;
        }
        let weights: Vec<f32> = (0..18).map(|n| n as f32 * 0.5).collect();
        let add = [0.25f32, -0.5f32];
        let mut to = vec![0.0f32; width * numbers];
        sum_row(
            &from,
            center,
            inputs,
            &weights,
            0,
            &add,
            &mut to,
            0,
            numbers,
            1,
            width,
        );
        let mut expected0 = 0.25f32;
        let mut expected1 = -0.5f32;
        for near in 0..9 {
            expected0 += weights[near * numbers] * (near + 1) as f32;
            expected1 += weights[near * numbers + 1] * (near + 1) as f32;
        }
        assert!((to[0] - expected0).abs() < 1e-5);
        assert!((to[1] - expected1).abs() < 1e-5);
    }
}
