//! `movie_draw.c`: the movie's frame in the window, as large as it fits.
//!
//! The frame selection, net pacing, grain placement and software presentation
//! follow the CPU path of the reference; the GPU `movie` EASU shader is
//! evaluated on the CPU over the destination pixels, with the sheet and grain
//! kept in plain texel buffers.

#![allow(clippy::needless_range_loop)]

use std::time::Instant;

use crate::movie::frame::{movie_frame_coarse, movie_frame_unpack};
use crate::movie::grain::{GRAIN_TILE, movie_grain};
use crate::movie::net::MovieNet;
use crate::movie::smooth::{movie_join, movie_smooth};
use crate::movie::sound::MovieSound;
use crate::movie::stream::MovieStream;
use crate::movie::wide::StreamWideSource;
use crate::movie::{
    COLOUR_HEIGHT, FADE_UPDATES, MOVIE_HEIGHT, MOVIE_NET_HEIGHT, MOVIE_NET_WIDTH, MOVIE_WIDTH,
    Movie, MovieParts, MovieQuality, MovieShown, PICTURE_HEIGHT, PICTURE_TOP,
};
use crate::platform::window::Framebuffer;

const TWICE_WIDTH: i32 = 2 * MOVIE_WIDTH as i32;
const SLOW_MOST: i32 = 10;
const QUICK_ENOUGH: i32 = 3;
const REST_FRAMES: i32 = 15;
const REST_FRAMES_MOST: i32 = 240;
const SLOW_WAIT_MS: f64 = 9.0;
const QUICK_UPDATES: u32 = 3;
const SHARPER: usize = 0;
const GRAIN: usize = 1;
const GRAIN_STEP: usize = 2;
const GRAIN_PLACES: usize = 3;
const COVERS: usize = 7;
const SHARPER_DEFAULT: f32 = 0.8;
const GRAIN_DEFAULT: f32 = 0.0058;
const GRAIN_ACROSS: f32 = 2600.0;
const FILM_PICTURES: u32 = 24;
const UPDATES_A_SECOND: u32 = 60;
const SHEET_WIDTH: usize = MOVIE_NET_WIDTH;
const SHEET_HEIGHT: usize = MOVIE_NET_HEIGHT + GRAIN_TILE;

#[derive(Clone, Debug)]
struct Frame {
    number: u32,
    movie: Movie,
    is_large: bool,
    parts: MovieParts,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            number: 0,
            movie: Movie::None,
            is_large: false,
            parts: MovieParts::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pace {
    rests: bool,
    is_tried: bool,
    slow: i32,
    quick: i32,
    rest: i32,
    frames_to_trial: i32,
    tried_at: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            rests: false,
            is_tried: false,
            slow: 0,
            quick: 0,
            rest: REST_FRAMES,
            frames_to_trial: 0,
            tried_at: 0,
        }
    }
}

/// Persistent state of `movie_draw.c`.
pub struct MovieDrawer {
    small: Vec<u32>,
    large: Vec<u32>,
    next: Frame,
    sent_movie: Movie,
    sent_number: u32,
    sent_large: bool,
    previous_quality: MovieQuality,
    pace: Pace,
    film: Vec<u32>,
    sheet: Vec<u32>,
}

impl Default for MovieDrawer {
    fn default() -> Self {
        Self::new()
    }
}

impl MovieDrawer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            small: vec![0; MOVIE_WIDTH * PICTURE_HEIGHT],
            large: vec![0; MOVIE_NET_WIDTH * MOVIE_NET_HEIGHT],
            next: Frame::default(),
            sent_movie: Movie::None,
            sent_number: 0,
            sent_large: false,
            previous_quality: MovieQuality::Cpu,
            pace: Pace::default(),
            film: vec![0; GRAIN_TILE * GRAIN_TILE],
            sheet: vec![0; SHEET_WIDTH * SHEET_HEIGHT],
        }
    }

    /// `movie_follow`: at the end of each real update the sound goes on.
    pub fn movie_follow(
        &mut self,
        stream: &mut MovieStream,
        sound: &mut MovieSound,
        shown: MovieShown,
    ) {
        if !shown.shows() {
            sound.off();
            return;
        }
        stream.to(shown.movie, shown.at, sound);
        sound.at(shown.at, shown.faded != 0);
    }

    fn pace_waited(&mut self, ms: f64) {
        if ms > SLOW_WAIT_MS {
            self.pace.slow += 1;
        } else if self.pace.slow > 0 {
            self.pace.slow -= 1;
        }
        if self.pace.slow >= SLOW_MOST {
            let rest = self.pace.rest;
            self.pace = Pace {
                rests: true,
                rest,
                frames_to_trial: rest,
                ..Pace::default()
            };
        }
    }

    fn pace_try(&mut self, net: &mut MovieNet, shown: MovieShown, stream: &MovieStream) {
        if !self.pace.is_tried && self.pace.frames_to_trial > 0 {
            self.pace.frames_to_trial -= 1;
            if self.pace.frames_to_trial <= 0 {
                net.end();
                let parts = self.next.parts.clone();
                let movie = self.next.movie;
                let number = self.next.number;
                net.begin_with_source(
                    &parts,
                    movie,
                    number,
                    Some(&StreamWideSource { stream }),
                );
                self.pace.is_tried = true;
                self.pace.tried_at = shown.at;
            }
        } else if !self.pace.is_tried && self.pace.frames_to_trial <= 0 {
            net.end();
            let parts = self.next.parts.clone();
            let movie = self.next.movie;
            let number = self.next.number;
            net.begin_with_source(
                &parts,
                movie,
                number,
                Some(&StreamWideSource { stream }),
            );
            self.pace.is_tried = true;
            self.pace.tried_at = shown.at;
        }
    }

    fn pace_judge(&mut self, shown: MovieShown, done: bool) {
        if !self.pace.is_tried
            || shown.at.saturating_sub(self.pace.tried_at) < QUICK_UPDATES
        {
            return;
        }
        self.pace.is_tried = false;
        if !done {
            self.pace.quick = 0;
            self.pace.rest = (2 * self.pace.rest).min(REST_FRAMES_MOST);
            self.pace.frames_to_trial = self.pace.rest;
        } else {
            self.pace.quick += 1;
            if self.pace.quick == QUICK_ENOUGH {
                self.pace = Pace::default();
            }
        }
    }

    fn start_frame(
        &mut self,
        stream: &MovieStream,
        net: &mut MovieNet,
        number: u32,
        movie: Movie,
        with_net: bool,
    ) -> bool {
        let Some(data) = stream.frame(number).map(<[u8]>::to_vec) else {
            return false;
        };
        if self.next.is_large {
            net.end();
        }
        let mut pixels = vec![0u32; MOVIE_WIDTH * MOVIE_HEIGHT];
        movie_frame_unpack(&data, &mut pixels);
        let coarse = movie_frame_coarse(&data);
        movie_smooth(
            &pixels[PICTURE_TOP * MOVIE_WIDTH..],
            coarse,
            &mut self.next.parts,
        );
        if with_net {
            net.begin_with_source(
                &self.next.parts,
                movie,
                number,
                Some(&StreamWideSource { stream }),
            );
        }
        self.next.number = number;
        self.next.movie = movie;
        self.next.is_large = with_net;
        true
    }

    fn send_frame(&mut self, net: &mut MovieNet) -> f64 {
        if !self.next.is_large {
            movie_join(&self.next.parts, &mut self.small);
            return 0.0;
        }
        let before = Instant::now();
        let made = net.end().map(<[u32]>::to_vec);
        let waited = before.elapsed().as_secs_f64() * 1000.0;
        if let Some(made) = made
            && made.len() >= MOVIE_NET_WIDTH * MOVIE_NET_HEIGHT
        {
            self.large.copy_from_slice(&made[..MOVIE_NET_WIDTH * MOVIE_NET_HEIGHT]);
        } else {
            self.next.is_large = false;
            movie_join(&self.next.parts, &mut self.small);
        }
        waited
    }

    fn image_now(
        &mut self,
        stream: &mut MovieStream,
        sound: &mut MovieSound,
        net: &mut MovieNet,
        shown: MovieShown,
        quality: MovieQuality,
        with_net_in: bool,
    ) -> bool {
        let number = shown.frame_due();
        if self.previous_quality != quality {
            net.end();
            self.next.number = 0;
            self.sent_number = 0;
            self.next.is_large = false;
            self.sent_large = false;
            self.previous_quality = quality;
        }
        let mut with_net = with_net_in;
        if quality == MovieQuality::Cpu {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            with_net = with_net && cores > 1;
            let done = net.is_done();
            self.pace_judge(shown, done);
        }
        stream.to(shown.movie, shown.at, sound);
        if shown.movie != self.sent_movie || number < self.sent_number {
            self.small.fill(0);
            self.sent_movie = shown.movie;
            self.sent_number = 0;
            self.sent_large = false;
        }
        if quality == MovieQuality::Original && number != self.sent_number {
            if let Some(data) = stream.frame(number).map(<[u8]>::to_vec) {
                let mut pixels = vec![0u32; MOVIE_WIDTH * MOVIE_HEIGHT];
                movie_frame_unpack(&data, &mut pixels);
                self.small
                    .copy_from_slice(&pixels[PICTURE_TOP * MOVIE_WIDTH..]);
                self.sent_number = number;
            }
        } else if number != self.sent_number {
            let is_ready = self.next.number == number && self.next.movie == shown.movie;
            if is_ready
                || self.start_frame(stream, net, number, shown.movie, with_net && !self.pace.rests)
            {
                let waited = self.send_frame(net);
                self.sent_number = number;
                self.sent_large = self.next.is_large;
                if self.pace.rests && with_net {
                    self.pace_try(net, shown, stream);
                } else if quality == MovieQuality::Cpu && is_ready && self.next.is_large {
                    self.pace_waited(waited);
                }
            }
        }
        if with_net
            && !self.pace.rests
            && (self.next.number != number.wrapping_add(1)
                || self.next.movie != shown.movie)
            && number < u32::from(shown.movie.frames())
        {
            self.start_frame(stream, net, number + 1, shown.movie, true);
        }
        self.sent_large
    }

    fn build_sheet(&mut self) {
        if self.film[0] == 0 && self.film.iter().all(|&texel| texel == 0) {
            movie_grain(&mut self.film);
        }
        let mut sheet = std::mem::take(&mut self.sheet);
        sheet.fill(0);
        if self.sent_large {
            sheet[..MOVIE_NET_WIDTH * MOVIE_NET_HEIGHT]
                .copy_from_slice(&self.large[..MOVIE_NET_WIDTH * MOVIE_NET_HEIGHT]);
        } else {
            // `sheet_of` draws the small picture into the net-sized sheet with
            // the movie shader and default (zero) inputs: an EASU enlargement,
            // not a nearest-neighbour one.
            let inputs = [0.0f32; 8];
            for y in 0..MOVIE_NET_HEIGHT {
                let uv_y = (y as f32 + 0.5) * PICTURE_HEIGHT as f32
                    / MOVIE_NET_HEIGHT as f32;
                for x in 0..MOVIE_NET_WIDTH {
                    let uv_x = (x as f32 + 0.5) * MOVIE_WIDTH as f32
                        / MOVIE_NET_WIDTH as f32;
                    let colour = shade_pixel(
                        uv_x,
                        uv_y,
                        x as f32,
                        y as f32,
                        &inputs,
                        self,
                        false,
                        false,
                        MOVIE_WIDTH,
                        PICTURE_HEIGHT,
                    );
                    let r = (colour[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    let g = (colour[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    let b = (colour[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    sheet[y * SHEET_WIDTH + x] = (r << 16) | (g << 8) | b;
                }
            }
        }
        for y in 0..GRAIN_TILE {
            let source = &self.film[y * GRAIN_TILE..(y + 1) * GRAIN_TILE];
            let target = &mut sheet[(MOVIE_NET_HEIGHT + y) * SHEET_WIDTH..];
            let count = GRAIN_TILE.min(SHEET_WIDTH);
            target[..count].copy_from_slice(&source[..count]);
        }
        self.sheet = sheet;
    }

    /// `movie_draw`: renders the movie frame into the framebuffer.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        stream: &mut MovieStream,
        sound: &mut MovieSound,
        net: &mut MovieNet,
        shown: MovieShown,
        quality: MovieQuality,
        window_width: i32,
        window_height: i32,
        framebuffer: &mut Framebuffer,
    ) {
        let mut width = MOVIE_WIDTH as i32;
        let mut height = PICTURE_HEIGHT as i32;
        if window_width > 0 && window_height > 0 {
            width = window_width;
            height = window_height;
        }
        let mut wide = width;
        let mut high = width * PICTURE_HEIGHT as i32 / MOVIE_WIDTH as i32;
        if high > height {
            wide = height * MOVIE_WIDTH as i32 / PICTURE_HEIGHT as i32;
            high = height;
        }
        let x0 = (width - wide) / 2;
        let y0 = (height - high) / 2;
        let enhance = quality.as_i32() > 0
            || (quality == MovieQuality::Cpu && wide > TWICE_WIDTH);
        let is_large = self.image_now(
            stream,
            sound,
            net,
            shown,
            quality,
            enhance,
        );
        let mut inputs = [0.0f32; 8];
        let mut sheet = false;
        if enhance && quality.as_i32() > 0 {
            inputs[SHARPER] = 0.32;
            inputs[GRAIN] = 0.0;
            inputs[COVERS] =
                (if is_large { MOVIE_NET_WIDTH } else { MOVIE_WIDTH }) as f32 / wide as f32;
        } else if enhance {
            self.build_sheet();
            sheet = true;
            inputs[SHARPER] = SHARPER_DEFAULT;
            inputs[GRAIN] = GRAIN_DEFAULT;
            inputs[COVERS] = 0.0;
            inputs[GRAIN_STEP] =
                if (wide as f32) > GRAIN_ACROSS { GRAIN_ACROSS / wide as f32 } else { 1.0 };
            let places = grain_places(shown.at);
            inputs[GRAIN_PLACES..GRAIN_PLACES + 4].copy_from_slice(&places);
        }
        let edges = quality == MovieQuality::Cpu && wide > MOVIE_WIDTH as i32;
        let (pic_w, pic_h) = if sheet {
            (SHEET_WIDTH, SHEET_HEIGHT)
        } else if is_large {
            (MOVIE_NET_WIDTH, MOVIE_NET_HEIGHT)
        } else {
            (MOVIE_WIDTH, PICTURE_HEIGHT)
        };
        framebuffer.resize(width.max(0) as u32, height.max(0) as u32);
        framebuffer.pixels.fill(0);
        let fade = if shown.faded != 0 {
            (u32::from(shown.faded) * 255 / u32::from(FADE_UPDATES)).min(255) as f32 / 255.0
        } else {
            0.0
        };
        let x_start = x0.max(0);
        let y_start = y0.max(0);
        let x_end = (x0 + wide).min(width);
        let y_end = (y0 + high).min(height);
        for dy in y_start..y_end {
            let fy = (dy - y0) as f32 / high.max(1) as f32 + 0.5 / high.max(1) as f32;
            for dx in x_start..x_end {
                let fx = (dx - x0) as f32 / wide.max(1) as f32 + 0.5 / wide.max(1) as f32;
                let color = if enhance || edges {
                    let uv_x = fx * pic_w as f32;
                    let uv_y = fy * pic_h as f32;
                    shade_pixel(
                        uv_x,
                        uv_y,
                        dx as f32,
                        dy as f32,
                        &inputs,
                        self,
                        sheet,
                        is_large,
                        pic_w,
                        pic_h,
                    )
                } else {
                    let sx = (fx * pic_w as f32) as usize;
                    let sy = (fy * pic_h as f32) as usize;
                    let texel = if sheet {
                        self.sheet
                            .get(sy.min(pic_h - 1) * pic_w + sx.min(pic_w - 1))
                            .copied()
                            .unwrap_or(0)
                    } else {
                        self.small
                            .get(sy.min(pic_h - 1) * pic_w + sx.min(pic_w - 1))
                            .copied()
                            .unwrap_or(0)
                    };
                    [
                        ((texel >> 16) & 0xFF) as f32 / 255.0,
                        ((texel >> 8) & 0xFF) as f32 / 255.0,
                        (texel & 0xFF) as f32 / 255.0,
                    ]
                };
                let darkened = color.map(|channel| channel * (1.0 - fade));
                let at = ((dy as usize) * width.max(0) as usize + dx as usize) * 4;
                if let Some(pixel) = framebuffer.pixels.get_mut(at..at + 4) {
                    pixel[0] = (darkened[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    pixel[1] = (darkened[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    pixel[2] = (darkened[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    pixel[3] = 255;
                }
            }
        }
    }
}

/// `grain_places`: where the film grain is taken from for this picture.
#[must_use]
pub fn grain_places(at: u32) -> [f32; 4] {
    let number = at * FILM_PICTURES / UPDATES_A_SECOND;
    let mut places = [0.0f32; 4];
    for (n, place) in places.iter_mut().enumerate() {
        let mut value = (number.wrapping_mul(4).wrapping_add(n as u32 + 1))
            .wrapping_mul(2_654_435_761);
        value = (value ^ (value >> 15)).wrapping_mul(2_246_822_519);
        *place = (((value ^ (value >> 13)) >> 8) as f32) / 16_777_216.0 * GRAIN_TILE as f32;
    }
    places
}

#[allow(clippy::too_many_arguments)]
fn texel_color(
    state: &MovieDrawer,
    sheet: bool,
    is_large: bool,
    x: i32,
    y: i32,
    pic_w: usize,
    pic_h: usize,
) -> [f32; 3] {
    let max_x = if sheet {
        MOVIE_NET_WIDTH
    } else {
        pic_w.max(1)
    };
    let max_y = if sheet {
        MOVIE_NET_HEIGHT
    } else {
        pic_h.max(1)
    };
    let cx = x.clamp(0, max_x as i32 - 1) as usize;
    let cy = y.clamp(0, max_y as i32 - 1) as usize;
    let texel = if sheet {
        state.sheet.get(cy * SHEET_WIDTH + cx).copied().unwrap_or(0)
    } else if is_large {
        state
            .large
            .get(cy * MOVIE_NET_WIDTH + cx)
            .copied()
            .unwrap_or(0)
    } else {
        state
            .small
            .get(cy * MOVIE_WIDTH + cx)
            .copied()
            .unwrap_or(0)
    };
    [
        ((texel >> 16) & 0xFF) as f32 / 255.0,
        ((texel >> 8) & 0xFF) as f32 / 255.0,
        (texel & 0xFF) as f32 / 255.0,
    ]
}

fn grain_texel(state: &MovieDrawer, x: i32, y: i32) -> [f32; 3] {
    let tx = (x & (GRAIN_TILE as i32 - 1)) as usize;
    let ty = (y & (GRAIN_TILE as i32 - 1)) as usize;
    let texel = state.film[ty * GRAIN_TILE + tx];
    [
        ((texel >> 16) & 0xFF) as f32 / 255.0 - 128.0 / 255.0,
        ((texel >> 8) & 0xFF) as f32 / 255.0 - 128.0 / 255.0,
        (texel & 0xFF) as f32 / 255.0 - 128.0 / 255.0,
    ]
}

fn grain_at(state: &MovieDrawer, place: [f32; 2]) -> [f32; 3] {
    let floor = [place[0].floor(), place[1].floor()];
    let p = [place[0] - floor[0], place[1] - floor[1]];
    let at = [floor[0] as i32, floor[1] as i32];
    let tl = grain_texel(state, at[0], at[1]);
    let tr = grain_texel(state, at[0] + 1, at[1]);
    let bl = grain_texel(state, at[0], at[1] + 1);
    let br = grain_texel(state, at[0] + 1, at[1] + 1);
    let mut out = [0.0f32; 3];
    for n in 0..3 {
        let top = tl[n] + (tr[n] - tl[n]) * p[0];
        let bottom = bl[n] + (br[n] - bl[n]) * p[0];
        out[n] = top + (bottom - top) * p[1];
    }
    out
}

fn film_grain(state: &MovieDrawer, place: [f32; 2], first: [f32; 2], second: [f32; 2]) -> [f32; 3] {
    let turned = [
        0.799 * place[0] - 0.602 * place[1],
        0.602 * place[0] + 0.799 * place[1],
    ];
    let near = grain_at(state, [place[0] + first[0], place[1] + first[1]]);
    let far = grain_at(
        state,
        [0.55 * turned[0] + second[0], 0.55 * turned[1] + second[1]],
    );
    let mut grain = [0.0f32; 3];
    for n in 0..3 {
        grain[n] = (0.86 * near[n] + 0.5 * far[n]) * 255.0 / 40.0;
    }
    let average = grain[0] * 0.45 + grain[1] * 0.65 + grain[2] * 0.25;
    [
        average + (grain[0] - average) * 0.4,
        average + (grain[1] - average) * 0.4,
        average + (grain[2] - average) * 0.4,
    ]
}

fn brightness(c: [f32; 3]) -> f32 {
    c[1] + 0.5 * (c[0] + c[2])
}

#[allow(clippy::too_many_arguments)]
fn look(
    way: &mut [f32; 2],
    edge: &mut f32,
    weight: f32,
    above: f32,
    left: f32,
    here: f32,
    right: f32,
    below: f32,
) {
    let across = [right - left, below - above];
    let most = [
        (right - here).abs().max((here - left).abs()).max(1.0 / 65536.0),
        (below - here).abs().max((here - above).abs()).max(1.0 / 65536.0),
    ];
    let even = [
        (across[0].abs() / most[0]).clamp(0.0, 1.0),
        (across[1].abs() / most[1]).clamp(0.0, 1.0),
    ];
    way[0] += across[0] * weight;
    way[1] += across[1] * weight;
    *edge += (even[0] * even[0] + even[1] * even[1]) * weight;
}

fn mix_in(
    sum: &mut [f32; 3],
    weights: &mut f32,
    colour: [f32; 3],
    from: [f32; 2],
    way: [f32; 2],
    stretch: [f32; 2],
    lobe: f32,
) {
    let at = [
        (from[0] * way[0] + from[1] * way[1]) * stretch[0],
        (from[0] * -way[1] + from[1] * way[0]) * stretch[1],
    ];
    let d = (at[0] * at[0] + at[1] * at[1]).min(1.0 / lobe);
    let base = 0.4 * d - 1.0;
    let window = lobe * d - 1.0;
    let weight = (1.5625 * base * base - 0.5625) * window * window;
    for n in 0..3 {
        sum[n] += colour[n] * weight;
    }
    *weights += weight;
}

fn cover(from: f32, wide: f32) -> f32 {
    let at = std::f32::consts::PI * from / wide;
    if from.abs() >= wide {
        0.0
    } else if at.abs() < 0.001 {
        1.0
    } else {
        (at.sin() / at) * (0.54 + 0.46 * at.cos())
    }
}

#[allow(clippy::too_many_arguments)]
fn shade_pixel(
    uv_x: f32,
    uv_y: f32,
    pixel_x: f32,
    pixel_y: f32,
    inputs: &[f32; 8],
    state: &MovieDrawer,
    sheet: bool,
    is_large: bool,
    pic_w: usize,
    pic_h: usize,
) -> [f32; 3] {
    if inputs[COVERS] > 1.0 {
        let wide = inputs[COVERS].min(4.0);
        let place = [uv_x - 0.5, uv_y - 0.5];
        let first = [
            (place[0] - wide).ceil() as i32,
            (place[1] - wide).ceil() as i32,
        ];
        let last = [
            (place[0] + wide).floor() as i32,
            (place[1] + wide).floor() as i32,
        ];
        let mut sum = [0.0f32; 3];
        let mut total = 0.0f32;
        for y in first[1]..=last[1] {
            for x in first[0]..=last[0] {
                let weight = cover(x as f32 - place[0], wide)
                    * cover(y as f32 - place[1], wide);
                let colour = texel_color(state, sheet, is_large, x, y, pic_w, pic_h);
                for n in 0..3 {
                    sum[n] += weight * colour[n];
                }
                total += weight;
            }
        }
        if total != 0.0 {
            for n in 0..3 {
                sum[n] = (sum[n] / total).clamp(0.0, 1.0);
            }
        }
        return sum;
    }
    let mut place_x = uv_x;
    let mut place_y = uv_y;
    if inputs[GRAIN] > 0.0 {
        // `PICTURE.y` in movie.shade is the net-height picture area of the
        // sheet (712 rows), not the small picture's 178 rows.
        place_y *= MOVIE_NET_HEIGHT as f32
            / (MOVIE_NET_HEIGHT as f32 + GRAIN_TILE as f32);
    }
    place_x -= 0.5;
    place_y -= 0.5;
    let p = [place_x - place_x.floor(), place_y - place_y.floor()];
    let o = [place_x.floor() as i32, place_y.floor() as i32];
    let sample = |dx: i32, dy: i32| {
        texel_color(state, sheet, is_large, o[0] + dx, o[1] + dy, pic_w, pic_h)
    };
    let b = sample(0, -1);
    let c = sample(1, -1);
    let e = sample(-1, 0);
    let f = sample(0, 0);
    let g = sample(1, 0);
    let h = sample(2, 0);
    let i = sample(-1, 1);
    let j = sample(0, 1);
    let k = sample(1, 1);
    let l = sample(2, 1);
    let n = sample(0, 2);
    let q = sample(1, 2);
    let bf = brightness(f);
    let bg = brightness(g);
    let bj = brightness(j);
    let bk = brightness(k);
    let mut way = [0.0f32; 2];
    let mut edge = 0.0f32;
    look(&mut way, &mut edge, (1.0 - p[0]) * (1.0 - p[1]), brightness(b), brightness(e), bf, bg, bj);
    look(&mut way, &mut edge, p[0] * (1.0 - p[1]), brightness(c), bf, bg, brightness(h), bk);
    look(&mut way, &mut edge, (1.0 - p[0]) * p[1], bf, brightness(i), bj, bk, brightness(n));
    look(&mut way, &mut edge, p[0] * p[1], bg, bj, bk, brightness(l), brightness(q));
    let size = way[0] * way[0] + way[1] * way[1];
    if size < 1.0 / 32768.0 {
        way = [1.0, 0.0];
    } else {
        let root = size.sqrt();
        way = [way[0] / root, way[1] / root];
    }
    edge = 0.25 * edge * edge;
    let stretch = [
        1.0 + (1.0 / way[0].abs().max(way[1].abs()) - 1.0) * edge,
        1.0 - 0.5 * edge,
    ];
    let lobe = 0.5 - 0.29 * edge;
    let mut sum = [0.0f32; 3];
    let mut weights = 0.0f32;
    let taps = [
        (b, [0.0, -1.0]),
        (c, [1.0, -1.0]),
        (e, [-1.0, 0.0]),
        (f, [0.0, 0.0]),
        (g, [1.0, 0.0]),
        (h, [2.0, 0.0]),
        (i, [-1.0, 1.0]),
        (j, [0.0, 1.0]),
        (k, [1.0, 1.0]),
        (l, [2.0, 1.0]),
        (n, [0.0, 2.0]),
        (q, [1.0, 2.0]),
    ];
    for (colour, at) in taps {
        let from = [at[0] - p[0], at[1] - p[1]];
        mix_in(&mut sum, &mut weights, colour, from, way, stretch, lobe);
    }
    if weights != 0.0 {
        for channel in &mut sum {
            *channel /= weights;
        }
    }
    if inputs[SHARPER] > 0.0 {
        let even = [0usize, 1, 2].map(|ch| {
            0.25 * (f[ch] + g[ch] + j[ch] + k[ch]) * 0.5
                + 0.0625
                    * (b[ch] + c[ch] + e[ch] + h[ch] + i[ch] + l[ch] + n[ch] + q[ch])
        });
        for channel in 0..3 {
            sum[channel] += inputs[SHARPER] * (sum[channel] - even[channel]);
        }
    }
    for channel in 0..3 {
        sum[channel] = sum[channel].clamp(
            f[channel].min(g[channel]).min(j[channel]).min(k[channel]),
            f[channel].max(g[channel]).max(j[channel]).max(k[channel]),
        );
    }
    if inputs[GRAIN] > 0.0 {
        let tone: [f32; 3] = [0usize, 1, 2].map(|channel| {
            0.5 * brightness(sum) + sum[channel] * 0.5
        });
        let grain = film_grain(
            state,
            [pixel_x * inputs[GRAIN_STEP], pixel_y * inputs[GRAIN_STEP]],
            [inputs[GRAIN_PLACES], inputs[GRAIN_PLACES + 1]],
            [inputs[GRAIN_PLACES + 2], inputs[GRAIN_PLACES + 3]],
        );
        for channel in 0..3 {
            let strength = (4.0f32 * tone[channel] * (1.0 - tone[channel])).max(0.0).powf(0.75);
            sum[channel] -= inputs[GRAIN] * strength * grain[channel];
        }
    }
    sum.map(|channel| channel.clamp(0.0, 1.0))
}

const _: () = {
    let _ = (COLOUR_HEIGHT, GRAIN_TILE, MOVIE_HEIGHT, SHEET_HEIGHT, SHEET_WIDTH);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_places_are_deterministic_and_spread_in_the_tile() {
        let a = grain_places(0);
        let b = grain_places(0);
        assert_eq!(a, b);
        assert!(a.iter().all(|&place| (0.0..512.0).contains(&place)));
        let c = grain_places(4);
        assert_ne!(a, c);
    }

    #[test]
    fn look_uses_the_absolute_edge_direction_like_the_shader() {
        let mut way = [0.0f32; 2];
        let mut edge = 0.0f32;
        look(
            &mut way,
            &mut edge,
            1.0,
            10.0,
            10.0,
            0.0,
            0.0,
            0.0,
        );
        assert_eq!(way, [-10.0, -10.0]);
        assert!((edge - 2.0).abs() < 1e-6);
    }

    #[test]
    fn grain_at_interpolates_between_wrapped_film_texels() {
        let mut drawer = MovieDrawer::new();
        drawer.film.fill(0);
        drawer.film[0] = 0x00FF_0000;
        drawer.film[1] = 0;
        let mid = grain_at(&drawer, [0.5, 0.0]);
        let expected = 0.5 - 128.0 / 255.0;
        assert!((mid[0] - expected).abs() < 1e-5);
        assert!((mid[1] + 128.0 / 255.0).abs() < 1e-5);
        // Wrapping across the tile border still interpolates.
        let wrap = grain_at(&drawer, [GRAIN_TILE as f32 - 0.5, 0.0]);
        let wrapped_expected = 0.5 - 128.0 / 255.0;
        assert!((wrap[0] - wrapped_expected).abs() < 1e-5);
    }

    #[test]
    fn sheet_enlarges_the_small_picture_with_the_movie_shader() {
        let mut drawer = MovieDrawer::new();
        drawer.film.fill(1);
        for y in 0..PICTURE_HEIGHT {
            for x in 0..MOVIE_WIDTH {
                drawer.small[y * MOVIE_WIDTH + x] =
                    if x < MOVIE_WIDTH / 2 { 0x00FF_FFFF } else { 0 };
            }
        }
        drawer.sent_large = false;
        drawer.build_sheet();
        let inputs = [0.0f32; 8];
        let sheet_x = 640usize;
        let sheet_y = 356usize;
        let uv_x = (sheet_x as f32 + 0.5) * MOVIE_WIDTH as f32
            / MOVIE_NET_WIDTH as f32;
        let uv_y = (sheet_y as f32 + 0.5) * PICTURE_HEIGHT as f32
            / MOVIE_NET_HEIGHT as f32;
        let expected = shade_pixel(
            uv_x,
            uv_y,
            sheet_x as f32,
            sheet_y as f32,
            &inputs,
            &drawer,
            false,
            false,
            MOVIE_WIDTH,
            PICTURE_HEIGHT,
        );
        let r = (expected[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let g = (expected[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        let b = (expected[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        assert_eq!(
            drawer.sheet[sheet_y * SHEET_WIDTH + sheet_x],
            (r << 16) | (g << 8) | b
        );
        assert_ne!(
            drawer.sheet[sheet_y * SHEET_WIDTH + sheet_x],
            drawer.small[(sheet_y * PICTURE_HEIGHT / MOVIE_NET_HEIGHT) * MOVIE_WIDTH
                + sheet_x * MOVIE_WIDTH / MOVIE_NET_WIDTH]
        );
        assert_eq!(
            drawer.sheet[MOVIE_NET_HEIGHT * SHEET_WIDTH],
            drawer.film[0]
        );
    }

    #[test]
    fn sheet_sampling_uses_the_picture_area_and_shader_grain_scale() {
        let mut drawer = MovieDrawer::new();
        drawer.small.fill(0);
        drawer.large.fill(0);
        drawer.sheet.fill(0);
        drawer.film.fill(0);
        // Last picture row is white; film rows below are red.
        let last_picture_row = MOVIE_NET_HEIGHT - 1;
        for x in 0..SHEET_WIDTH {
            drawer.sheet[last_picture_row * SHEET_WIDTH + x] = 0x00FF_FFFF;
            drawer.sheet[MOVIE_NET_HEIGHT * SHEET_WIDTH + x] = 0x00FF_0000;
        }
        let white = texel_color(
            &drawer,
            true,
            false,
            MOVIE_NET_WIDTH as i32,
            MOVIE_NET_HEIGHT as i32,
            SHEET_WIDTH,
            SHEET_HEIGHT,
        );
        assert_eq!(white, [1.0, 1.0, 1.0]);

        let mut inputs = [0.0f32; 8];
        inputs[GRAIN] = GRAIN_DEFAULT;
        inputs[GRAIN_STEP] = 1.0;
        // Near the bottom of the sheet uv (sheet texel y close to 1224) the
        // shader maps to picture row ~712, not to the film rows.
        let uv_y = MOVIE_NET_HEIGHT as f32 + GRAIN_TILE as f32 - 0.25;
        let colour = shade_pixel(
            0.5,
            uv_y,
            0.0,
            0.0,
            &inputs,
            &drawer,
            true,
            false,
            SHEET_WIDTH,
            SHEET_HEIGHT,
        );
        assert!(colour[0] > 0.8 && colour[1] > 0.8 && colour[2] > 0.8);
    }

    #[test]
    fn empty_movie_draws_black_at_movie_size_or_window_size() {
        let mut drawer = MovieDrawer::new();
        let mut stream = MovieStream::new();
        let mut sound = MovieSound::new();
        let mut net = MovieNet::new();
        let mut framebuffer = Framebuffer::default();
        drawer.draw(
            &mut stream,
            &mut sound,
            &mut net,
            MovieShown::default(),
            MovieQuality::Cpu,
            0,
            0,
            &mut framebuffer,
        );
        assert_eq!(framebuffer.width, MOVIE_WIDTH as u32);
        assert_eq!(framebuffer.height, PICTURE_HEIGHT as u32);
        assert!(framebuffer
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..3] == [0, 0, 0]));

        drawer.draw(
            &mut stream,
            &mut sound,
            &mut net,
            MovieShown::default(),
            MovieQuality::Original,
            640,
            360,
            &mut framebuffer,
        );
        assert_eq!(framebuffer.width, 640);
        assert_eq!(framebuffer.height, 360);
        assert!(framebuffer
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..3] == [0, 0, 0]));
    }
}
