//! `native/ct/src/video/scenery.c`: new scenery beside a picture that ends at
//! the original's screen.
//!
//! A wide window shows more of a place than was drawn. The picture over
//! again, or as in a mirror, is seen through at once. So the rest is composed
//! as an artist would: pieces of the picture's own art, from here and there
//! in it, turned or not, each laid over the last with an overlap. In the
//! overlap the two are cut along the line where they differ least, so that
//! no straight edge is left.
//!
//! Which pieces are laid where is in tables, those of each picture with its
//! own part of the game.
//!
//! Places at a side are counted outward: `out` 0 is the first column past the
//! edge. A piece's source goes the same way, from its column nearest the
//! picture's middle: rightward at the right side and leftward at the left
//! one, or the other way round when the piece is `turned`.
//!
//! The C file's static globals are owned by [`SceneryState`]. Nothing in it
//! is part of the game's state: it is made anew from the tables whenever it
//! is asked for, and the state remains plain owned data that can be cloned.

use crate::video::picture::{Cell, Tile};

/// A dot: its colour's number in its palette, and 16 times the palette.
pub const SCENERY_WIDTH_MOST: usize = 256;
pub const SCENERY_ART_WIDTH_MOST: usize = 256;
pub const SCENERY_HEIGHT_MOST: usize = 768;

const TILE: usize = 8;
const JOIN: usize = 12;
const MIRRORED: i32 = 10;
const NOTHING: u8 = 0xFF;
const CANVAS_COLUMNS: usize = JOIN + SCENERY_WIDTH_MOST;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneryArt {
    /// Row by row.
    pub dots: Vec<u8>,
    pub width: i32,
    pub height: i32,
    /// By a dot's value.
    pub colours: [u16; 256],
}

impl Default for SceneryArt {
    fn default() -> Self {
        Self {
            dots: Vec::new(),
            width: 0,
            height: 0,
            colours: [0; 256],
        }
    }
}

impl SceneryArt {
    /// An empty art of `width` by `height` dots, filled with `NOTHING` and
    /// using `colours` by a dot's value.
    #[must_use]
    pub fn new(width: i32, height: i32, colours: &[u16; 256]) -> Self {
        let width = width.clamp(0, SCENERY_ART_WIDTH_MOST as i32);
        let height = height.clamp(0, SCENERY_HEIGHT_MOST as i32);
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            dots: vec![NOTHING; len],
            width,
            height,
            colours: *colours,
        }
    }

    /// The dot at `(x, y)`, or `NOTHING` outside the art.
    #[must_use]
    pub fn dot(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return NOTHING;
        }
        let width = self.width as usize;
        let index = (y as usize).saturating_mul(width).saturating_add(x as usize);
        self.dots.get(index).copied().unwrap_or(NOTHING)
    }

    /// `scenery_art_cell`: puts a cell's tile into the art at `row` and
    /// `column`, with the cell's palette and flips.
    pub fn put_cell(&mut self, row: i32, column: i32, cell: Cell, tile: &Tile) {
        if self.width <= 0 || self.height <= 0 || row < 0 || column < 0 {
            return;
        }
        let Some(x0) = column.checked_mul(TILE as i32) else {
            return;
        };
        let Some(y0) = row.checked_mul(TILE as i32) else {
            return;
        };
        let width = self.width as usize;
        for y in 0..TILE {
            let dest_y = if cell.vflip != 0 { TILE - 1 - y } else { y };
            let art_y = y0.saturating_add(y as i32);
            if art_y < 0 || art_y >= self.height {
                continue;
            }
            for x in 0..TILE {
                let dest_x = if cell.hflip != 0 { TILE - 1 - x } else { x };
                let art_x = x0.saturating_add(x as i32);
                if art_x < 0 || art_x >= self.width {
                    continue;
                }
                let dot = tile.dots[dest_y][dest_x];
                let value = cell.palette.wrapping_mul(16).wrapping_add(dot);
                let index = (art_y as usize).saturating_mul(width).saturating_add(art_x as usize);
                if let Some(slot) = self.dots.get_mut(index) {
                    *slot = value;
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PieceKind {
    /// Cut into what is there where the two differ least.
    #[default]
    Joined = 0,
    /// The same on its far side and below too: a thing that stands alone.
    Set = 1,
    /// With straight edges: the shadow of a wall.
    Placed = 2,
    /// As it is, but for the dots that are like its first one: a cloud in
    /// the sky.
    Over = 3,
}

impl PieceKind {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Set,
            2 => Self::Placed,
            3 => Self::Over,
            _ => Self::Joined,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneryPiece {
    pub kind: PieceKind,
    pub turned: bool,
    pub upside_down: bool,
    /// Where its nearest column and its first row are.
    pub out: i16,
    pub top: i16,
    pub wide: i16,
    pub high: i16,
    /// The same two in the art.
    pub from_x: i16,
    pub from_y: i16,
}

impl SceneryPiece {
    #[must_use]
    pub const fn new(
        kind: PieceKind,
        out: i16,
        top: i16,
        wide: i16,
        high: i16,
        from_x: i16,
        from_y: i16,
    ) -> Self {
        Self {
            kind,
            turned: false,
            upside_down: false,
            out,
            top,
            wide,
            high,
            from_x,
            from_y,
        }
    }

    #[must_use]
    pub const fn flipped(mut self, turned: bool, upside_down: bool) -> Self {
        self.turned = turned;
        self.upside_down = upside_down;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScenerySide {
    #[default]
    Left,
    Right,
}

/// The art of the next side to be composed, put together from cells: of one
/// palette each, with the colours by a dot's value. There is one, for
/// whoever is composing.
///
/// The C file's statics are here instead: the composed canvas, the art of
/// the side being composed and the room art put together from cells.
#[derive(Clone, Debug)]
pub struct SceneryState {
    canvas: Vec<u8>,
    canvas_art: SceneryArt,
    canvas_side: ScenerySide,
    canvas_width: i32,
    canvas_height: i32,
    room_art: SceneryArt,
}

impl Default for SceneryState {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneryState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            canvas: vec![NOTHING; SCENERY_HEIGHT_MOST * CANVAS_COLUMNS],
            canvas_art: SceneryArt::default(),
            canvas_side: ScenerySide::Left,
            canvas_width: 0,
            canvas_height: 0,
            room_art: SceneryArt::default(),
        }
    }

    /// The room art most recently started with [`Self::scenery_art`].
    #[must_use]
    pub fn room_art(&self) -> &SceneryArt {
        &self.room_art
    }

    /// The art of the side most recently composed.
    #[must_use]
    pub fn art(&self) -> &SceneryArt {
        &self.canvas_art
    }

    /// The side most recently composed.
    #[must_use]
    pub fn side(&self) -> ScenerySide {
        self.canvas_side
    }

    /// The composed width in dots.
    #[must_use]
    pub fn width(&self) -> i32 {
        self.canvas_width
    }

    /// The composed height in dots.
    #[must_use]
    pub fn height(&self) -> i32 {
        self.canvas_height
    }

    /// A dot of the composed canvas, `out` counted outward from the edge.
    #[must_use]
    pub fn canvas_dot(&self, out: i32, y: i32) -> u8 {
        if out < -(JOIN as i32)
            || out >= self.canvas_width
            || y < 0
            || y >= self.canvas_height
        {
            return NOTHING;
        }
        let x = (JOIN as i32) + out;
        if x < 0 || x >= CANVAS_COLUMNS as i32 {
            return NOTHING;
        }
        let index = (y as usize)
            .saturating_mul(CANVAS_COLUMNS)
            .saturating_add(x as usize);
        self.canvas.get(index).copied().unwrap_or(NOTHING)
    }

    fn set_canvas(&mut self, out: i32, y: i32, dot: u8) {
        if y < 0 || y >= self.canvas_height {
            return;
        }
        let x = (JOIN as i32) + out;
        if x < 0 || x >= CANVAS_COLUMNS as i32 {
            return;
        }
        let index = (y as usize)
            .saturating_mul(CANVAS_COLUMNS)
            .saturating_add(x as usize);
        if let Some(slot) = self.canvas.get_mut(index) {
            *slot = dot;
        }
    }

    /// `scenery_art`: starts the room art of `columns` by `rows` cells of
    /// the picture, with `colours` by a dot's value, filled with `NOTHING`.
    pub fn scenery_art(
        &mut self,
        columns: i32,
        rows: i32,
        colours: &[u16; 256],
    ) -> &mut SceneryArt {
        let width = columns
            .saturating_mul(TILE as i32)
            .clamp(0, SCENERY_ART_WIDTH_MOST as i32);
        let height = rows
            .saturating_mul(TILE as i32)
            .clamp(0, SCENERY_HEIGHT_MOST as i32);
        self.room_art.width = width;
        self.room_art.height = height;
        self.room_art.colours = *colours;
        let len = (width as usize).saturating_mul(height as usize);
        self.room_art.dots.clear();
        self.room_art.dots.resize(len, NOTHING);
        &mut self.room_art
    }

    /// `scenery_art_cell`: puts a cell's tile into the room art.
    pub fn scenery_art_cell(&mut self, row: i32, column: i32, cell: Cell, tile: &Tile) {
        self.room_art.put_cell(row, column, cell, tile);
    }

    fn colour_of(&self, dot: u8) -> u16 {
        if dot.is_multiple_of(16) {
            self.canvas_art.colours[0]
        } else {
            let index = usize::from(dot);
            self.canvas_art.colours.get(index).copied().unwrap_or(0)
        }
    }

    fn dots_apart(&self, a: u8, b: u8) -> i32 {
        if a == b {
            return 0;
        }
        let one = self.colour_of(a);
        let other = self.colour_of(b);
        let mut apart = 0i32;
        for part in [0u32, 5, 10] {
            let by = i32::from((one >> part) & 31) - i32::from((other >> part) & 31);
            apart += by * by;
        }
        apart
    }

    fn edge_dot(&self, out: i32, y: i32) -> u8 {
        let into = if out < 0 { -1 - out } else { out };
        let x = match self.canvas_side {
            ScenerySide::Left => into,
            ScenerySide::Right => self.canvas_art.width - 1 - into,
        };
        self.canvas_art.dot(x, y)
    }

    fn piece_dot(&self, piece: &SceneryPiece, across: i32, down: i32) -> u8 {
        let leftward = (self.canvas_side == ScenerySide::Left) != piece.turned;
        let x = if leftward {
            i32::from(piece.from_x) - across
        } else {
            i32::from(piece.from_x) + across
        };
        let y = if piece.upside_down {
            i32::from(piece.from_y) + i32::from(piece.high) - 1 - down
        } else {
            i32::from(piece.from_y) + down
        };
        self.canvas_art.dot(x, y)
    }

    /// How much a piece differs from what is there. The picture itself is
    /// not cut into: its last column only tells how well a cut right at the
    /// edge would do. Nor is a cut where nothing is there yet. Past the edge
    /// the picture is only mirrored, so the less of that stays, the better.
    fn joint_apart(&self, piece: &SceneryPiece, across: i32, down: i32) -> i32 {
        const NEVER: i32 = 1 << 18;
        const FOLDED: i32 = 2;
        let out = i32::from(piece.out) + across;
        let y = i32::from(piece.top) + down;
        let own = if across < i32::from(piece.wide) && down < i32::from(piece.high) {
            self.piece_dot(piece, across, down)
        } else {
            NOTHING
        };

        if out < -1 {
            return NEVER;
        }
        if out >= self.canvas_width || y < 0 || y >= self.canvas_height {
            return 0;
        }
        let there = self.canvas_dot(out, y);
        if own == NOTHING {
            return 0;
        }
        if there == NOTHING {
            return NEVER;
        }
        self.dots_apart(there, own)
            + if piece.out < 0 && out > 0 {
                out * FOLDED
            } else {
                0
            }
    }

    fn cut_side(&self, piece: &SceneryPiece, upright: bool, from_the_far_end: bool, cut: &mut [u8]) {
        let many_dim = if upright { piece.high } else { piece.wide };
        let other_dim = if upright { piece.wide } else { piece.high };
        let many_i = i32::from(many_dim);
        if many_i <= 0 {
            return;
        }
        let many = many_i as usize;
        if cut.len() < many {
            return;
        }
        let last = i32::from(other_dim) - 1;
        let mut apart = vec![[0i32; JOIN]; many];
        for (n, row) in apart.iter_mut().enumerate() {
            for (deep, slot) in row.iter_mut().enumerate() {
                let into = if from_the_far_end {
                    last - deep as i32
                } else {
                    deep as i32
                };
                *slot = if upright {
                    self.joint_apart(piece, into, n as i32)
                } else {
                    self.joint_apart(piece, n as i32, into)
                };
            }
        }
        find_cut(many, &apart, cut);
    }

    fn lay_joined(&mut self, piece: &SceneryPiece) {
        let high = i32::from(piece.high);
        let wide = i32::from(piece.wide);
        if high <= 0 || wide <= 0 {
            return;
        }
        let high_count = high as usize;
        let wide_count = wide as usize;
        let mut inner = vec![0u8; high_count];
        let mut upper = vec![0u8; wide_count];
        let mut outer = vec![0u8; high_count];
        let mut lower = vec![0u8; wide_count];

        self.cut_side(piece, true, false, &mut inner);
        self.cut_side(piece, false, false, &mut upper);
        if piece.kind == PieceKind::Set {
            self.cut_side(piece, true, true, &mut outer);
            self.cut_side(piece, false, true, &mut lower);
        }

        for down in 0..high {
            let y = i32::from(piece.top) + down;
            for across in 0..wide {
                let out = i32::from(piece.out) + across;
                if out < 0 || out >= self.canvas_width || y < 0 || y >= self.canvas_height {
                    continue;
                }
                let there = self.canvas_dot(out, y);
                let own = self.piece_dot(piece, across, down);
                let inner_cut = i32::from(inner[down as usize]);
                let upper_cut = i32::from(upper[across as usize]);
                let outer_cut = i32::from(outer[down as usize]);
                let lower_cut = i32::from(lower[across as usize]);
                if own != NOTHING
                    && (there == NOTHING
                        || piece.kind == PieceKind::Placed
                        || (across >= inner_cut
                            && down >= upper_cut
                            && across < wide - outer_cut
                            && down < high - lower_cut))
                {
                    self.set_canvas(out, y, own);
                }
            }
        }
    }

    fn lay_over(&mut self, piece: &SceneryPiece) {
        let plain = self.colour_of(self.piece_dot(piece, 0, 0));
        let high = i32::from(piece.high);
        let wide = i32::from(piece.wide);
        for down in 0..high {
            for across in 0..wide {
                let out = i32::from(piece.out) + across;
                let y = i32::from(piece.top) + down;
                let own = self.piece_dot(piece, across, down);
                if out >= 0
                    && out < self.canvas_width
                    && y >= 0
                    && y < self.canvas_height
                    && own != NOTHING
                    && self.colour_of(own) != plain
                {
                    self.set_canvas(out, y, own);
                }
            }
        }
    }

    /// `scenery_compose`: composes `columns` cells of a side, from the edge
    /// outward, in so many rows: more than the art has where the picture
    /// goes on below it.
    pub fn scenery_compose(
        &mut self,
        art: &SceneryArt,
        side: ScenerySide,
        pieces: &[SceneryPiece],
        columns: i32,
        rows: i32,
    ) {
        self.canvas_art = art.clone();
        self.canvas_side = side;
        self.canvas_width = columns
            .saturating_mul(TILE as i32)
            .clamp(0, SCENERY_WIDTH_MOST as i32);
        self.canvas_height = rows
            .saturating_mul(TILE as i32)
            .clamp(0, SCENERY_HEIGHT_MOST as i32);
        let width = self.canvas_width;
        let height = self.canvas_height;
        for y in 0..height {
            for out in -(JOIN as i32)..width {
                let dot = if out < MIRRORED {
                    self.edge_dot(out, y)
                } else {
                    NOTHING
                };
                self.set_canvas(out, y, dot);
            }
        }
        self.scenery_compose_more(pieces, 0);
    }

    /// The same, taking the art just put together with [`Self::scenery_art`]
    /// and [`Self::scenery_art_cell`].
    pub fn scenery_compose_room(
        &mut self,
        side: ScenerySide,
        pieces: &[SceneryPiece],
        columns: i32,
        rows: i32,
    ) {
        let art = self.room_art.clone();
        self.scenery_compose(&art, side, pieces, columns, rows);
    }

    /// `scenery_compose_more`: lays more pieces over it, so many rows
    /// further down than their table says.
    pub fn scenery_compose_more(&mut self, pieces: &[SceneryPiece], down: i32) {
        for original in pieces {
            let mut piece = *original;
            piece.top = i32::from(piece.top).wrapping_add(down) as i16;
            piece.from_y = i32::from(piece.from_y).wrapping_add(down) as i16;
            match piece.kind {
                PieceKind::Joined | PieceKind::Set | PieceKind::Placed => self.lay_joined(&piece),
                PieceKind::Over => self.lay_over(&piece),
            }
        }
    }

    /// A dot in a palette that is not its own: the colour there that comes
    /// nearest.
    fn dot_in(&self, dot: u8, palette: u8) -> u8 {
        let mut best = 1u8;

        if dot == NOTHING || dot.is_multiple_of(16) {
            return 0;
        }
        if dot / 16 == palette {
            return dot % 16;
        }
        for n in 2..16u8 {
            let candidate = palette.wrapping_mul(16).wrapping_add(n);
            let current = palette.wrapping_mul(16).wrapping_add(best);
            if self.dots_apart(dot, candidate) < self.dots_apart(dot, current) {
                best = n;
            }
        }
        best
    }

    /// `scenery_tile`: a cell of what was composed last, as it is seen on
    /// the screen, and its palette.
    pub fn scenery_tile(&self, row: i32, past: i32, tile: &mut Tile) -> u8 {
        let mut many = [0u32; 16];
        let x_base = past.saturating_mul(TILE as i32);
        let y_base = row.saturating_mul(TILE as i32);
        for n in 0..TILE * TILE {
            let across = (n % TILE) as i32;
            let down = (n / TILE) as i32;
            let dot = self.canvas_dot(x_base.saturating_add(across), y_base.saturating_add(down));
            if dot != NOTHING
                && !dot.is_multiple_of(16)
                && let Some(slot) = many.get_mut(usize::from(dot / 16))
            {
                *slot += 1;
            }
        }
        let mut palette = 0u32;
        for n in 1..16 {
            if many[n] > many[palette as usize] {
                palette = n as u32;
            }
        }
        let palette = palette as u8;
        for n in 0..TILE * TILE {
            let across = n % TILE;
            let down = n / TILE;
            let on_screen = match self.canvas_side {
                ScenerySide::Left => TILE - 1 - across,
                ScenerySide::Right => across,
            };
            let dot = self.canvas_dot(
                x_base.saturating_add(across as i32),
                y_base.saturating_add(down as i32),
            );
            let mapped = self.dot_in(dot, palette);
            if let Some(row_slots) = tile.dots.get_mut(down)
                && let Some(slot) = row_slots.get_mut(on_screen)
            {
                *slot = mapped;
            }
        }
        palette
    }
}

/// The line along which a piece is cut into what is there: `many` places
/// long, up to `JOIN` dots deep. `cut[n]` is the first dot that is the
/// piece's own. The least sum of what the two differ by on both sides of the
/// cut is found from one end to the other.
fn find_cut(many: usize, apart: &[[i32; JOIN]], cut: &mut [u8]) {
    if many == 0 || many > apart.len() || cut.len() < many {
        return;
    }
    let mut sum = vec![[0i32; JOIN]; many];
    let mut best = 0usize;

    for n in 0..many {
        for deep in 0..JOIN {
            let mut before = 0i32;
            if n > 0 {
                before = sum[n - 1][deep];
                if deep > 0 && sum[n - 1][deep - 1] < before {
                    before = sum[n - 1][deep - 1];
                }
                if deep < JOIN - 1 && sum[n - 1][deep + 1] < before {
                    before = sum[n - 1][deep + 1];
                }
            }
            sum[n][deep] = before
                + apart[n][deep]
                + if deep > 0 { apart[n][deep - 1] } else { 0 };
        }
    }
    for deep in 1..JOIN {
        if sum[many - 1][deep] < sum[many - 1][best] {
            best = deep;
        }
    }
    for n in (0..many).rev() {
        cut[n] = best as u8;
        let mut next = best;
        if n > 0 {
            let first = best as isize - 1;
            let last = best as isize + 1;
            for deep in first..=last {
                if deep >= 0 && deep < JOIN as isize {
                    let deep = deep as usize;
                    if sum[n - 1][deep] < sum[n - 1][next] {
                        next = deep;
                    }
                }
            }
        }
        best = next;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::needless_range_loop)]

    use super::*;

    fn colours_identity() -> [u16; 256] {
        let mut colours = [0u16; 256];
        for (n, colour) in colours.iter_mut().enumerate() {
            *colour = (n as u16) & 0x7FFF;
        }
        colours
    }

    fn piece(
        kind: PieceKind,
        out: i16,
        top: i16,
        wide: i16,
        high: i16,
        from_x: i16,
        from_y: i16,
    ) -> SceneryPiece {
        SceneryPiece::new(kind, out, top, wide, high, from_x, from_y)
    }

    #[test]
    fn scenery_art_cell_applies_cell_palette_and_flips() {
        let colours = colours_identity();
        let mut state = SceneryState::new();
        let mut tile = Tile::default();
        for y in 0..8 {
            for x in 0..8 {
                tile.dots[y][x] = (1 + ((y * 8 + x) % 15)) as u8;
            }
        }
        let cell = Cell {
            tile: 0,
            palette: 3,
            priority: 0,
            hflip: 1,
            vflip: 1,
        };

        state.scenery_art(2, 2, &colours);
        state.scenery_art_cell(1, 1, cell, &tile);
        let art = state.room_art();
        assert_eq!((art.width, art.height), (16, 16));
        assert_eq!(art.dots[0], NOTHING);
        for y in 0..8 {
            for x in 0..8 {
                let index = (8 + y) * 16 + 8 + x;
                assert_eq!(art.dots[index], 3 * 16 + tile.dots[7 - y][7 - x]);
            }
        }

        let unflipped = Cell {
            tile: 0,
            palette: 1,
            priority: 0,
            hflip: 0,
            vflip: 0,
        };
        state.scenery_art(1, 1, &colours);
        state.scenery_art_cell(0, 0, unflipped, &tile);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(
                    state.room_art().dots[y * 8 + x],
                    16 + tile.dots[y][x]
                );
            }
        }
    }

    #[test]
    fn dots_apart_measures_rgb_5bit_distance_with_shared_zero_colour() {
        let mut colours = [0u16; 256];
        colours[0] = 5 | (5 << 5) | (5 << 10);
        colours[1] = 8 | (5 << 5) | (5 << 10);
        colours[40] = 1 | (2 << 5) | (3 << 10);
        colours[41] = 4 | (6 << 5) | (8 << 10);
        let mut state = SceneryState::new();
        state.canvas_art.colours = colours;

        // (3, 4, 5) apart in 5-bit RGB: 9 + 16 + 25.
        assert_eq!(state.dots_apart(40, 41), 50);
        assert_eq!(state.dots_apart(41, 40), 50);
        assert_eq!(state.dots_apart(40, 40), 0);
        // Both palette 0 and palette 1's colour 0 use colours[0].
        assert_eq!(state.dots_apart(16, 1), 9);
        assert_eq!(state.dots_apart(16, 0), 0);
    }

    #[test]
    fn sides_mirror_edge_and_tile_horizontally() {
        let colours = colours_identity();
        let mut art = SceneryArt::new(16, 8, &colours);
        for y in 0..8 {
            for x in 0..16 {
                art.dots[y * 16 + x] = (1 + (x % 15)) as u8;
            }
        }
        let mut state = SceneryState::new();

        state.scenery_compose(&art, ScenerySide::Left, &[], 2, 1);
        let mut tile = Tile::default();
        assert_eq!(state.scenery_tile(0, 0, &mut tile), 0);
        for s in 0..8 {
            let expected = (1 + ((7 - s) % 15)) as u8;
            for y in 0..8 {
                assert_eq!(tile.dots[y][s], expected);
            }
        }
        assert_eq!(state.scenery_tile(0, 1, &mut tile), 0);
        let left_second = [0, 0, 0, 0, 0, 0, 10, 9];
        for y in 0..8 {
            assert_eq!(tile.dots[y], left_second);
        }

        state.scenery_compose(&art, ScenerySide::Right, &[], 2, 1);
        assert_eq!(state.scenery_tile(0, 0, &mut tile), 0);
        for s in 0..8 {
            let expected = (1 + ((15 - s) % 15)) as u8;
            for y in 0..8 {
                assert_eq!(tile.dots[y][s], expected);
            }
        }
        assert_eq!(state.scenery_tile(0, 1, &mut tile), 0);
        let right_second = [8, 7, 0, 0, 0, 0, 0, 0];
        for y in 0..8 {
            assert_eq!(tile.dots[y], right_second);
        }
    }

    #[test]
    fn joined_piece_cuts_along_matching_seam() {
        let colours = colours_identity();
        let mut art = SceneryArt::new(16, 32, &colours);
        for y in 0..16 {
            for x in 0..16 {
                art.dots[y * 16 + x] = (1 + ((x + 2 * y) % 15)) as u8;
            }
        }
        for down in 0..16 {
            for across in 0..16 {
                let existing = (1 + ((across + 2 * down) % 15)) as u8;
                let mut own = if existing == 15 { 1 } else { existing + 1 };
                if down == 0 && across < 10 {
                    own = existing;
                }
                if down < 8 {
                    if across == 0 || across == 1 {
                        own = existing;
                    }
                } else if across == 1 || across == 2 {
                    own = existing;
                }
                art.dots[(down + 16) * 16 + (15 - across)] = own;
            }
        }

        let existing_at = |x: usize, y: usize| -> u8 { (1 + ((x + 2 * y) % 15)) as u8 };
        let piece_at = |x: usize, y: usize| -> u8 {
            let existing = existing_at(x, y);
            let mut own = if existing == 15 { 1 } else { existing + 1 };
            if y == 0 && x < 10 {
                own = existing;
            }
            if y < 8 {
                if x == 0 || x == 1 {
                    own = existing;
                }
            } else if x == 1 || x == 2 {
                own = existing;
            }
            own
        };

        let joined = piece(PieceKind::Joined, 0, 0, 16, 16, 15, 16);
        let mut state = SceneryState::new();
        state.scenery_compose(&art, ScenerySide::Left, &[joined], 2, 2);
        assert_eq!(state.width(), 16);
        assert_eq!(state.height(), 16);
        for y in 0..16 {
            for x in 0..16 {
                let existing = existing_at(x, y);
                let own = piece_at(x, y);
                let expected = if x < 10 {
                    if y < 8 {
                        if x >= 1 { own } else { existing }
                    } else if x >= 2 {
                        own
                    } else {
                        existing
                    }
                } else {
                    own
                };
                assert_eq!(state.canvas_dot(x as i32, y as i32), expected);
            }
        }
        // The cut lies on matching columns: the pixel on either side of the
        // seam is the same in both the picture and the piece.
        for y in 0..8 {
            assert_eq!(piece_at(0, y), existing_at(0, y));
            assert_eq!(piece_at(1, y), existing_at(1, y));
            assert_eq!(state.canvas_dot(0, y as i32), existing_at(0, y));
            assert_eq!(state.canvas_dot(1, y as i32), existing_at(1, y));
        }
        for y in 8..16 {
            assert_eq!(piece_at(1, y), existing_at(1, y));
            assert_eq!(piece_at(2, y), existing_at(2, y));
            assert_eq!(state.canvas_dot(1, y as i32), existing_at(1, y));
            assert_eq!(state.canvas_dot(2, y as i32), existing_at(2, y));
        }
    }

    #[test]
    fn placed_overwrites_and_over_keeps_plain_colour() {
        let mut colours = [0u16; 256];
        colours[1] = 0x001F;
        colours[2] = 0x001F;
        colours[3] = 0x03E0;
        colours[4] = 0x7C00;

        let mut art = SceneryArt::new(8, 16, &colours);
        for y in 0..8 {
            for x in 0..8 {
                art.dots[y * 8 + x] = 4;
            }
        }
        for y in 0..8 {
            for x in 0..8 {
                let dot = if y == 0 && x == 0 {
                    1
                } else if (x + y) % 3 == 0 {
                    3
                } else if (x + y) % 3 == 1 {
                    2
                } else {
                    NOTHING
                };
                art.dots[(y + 8) * 8 + x] = dot;
            }
        }

        let background = piece(PieceKind::Placed, 0, 0, 8, 8, 0, 0);
        let over = piece(PieceKind::Over, 0, 0, 8, 8, 0, 8);
        let mut state = SceneryState::new();
        state.scenery_compose(&art, ScenerySide::Right, &[background, over], 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let dot = if y == 0 && x == 0 {
                    1
                } else if (x + y) % 3 == 0 {
                    3
                } else if (x + y) % 3 == 1 {
                    2
                } else {
                    NOTHING
                };
                let expected = if dot == 3 { 3 } else { 4 };
                assert_eq!(state.canvas_dot(x, y), expected);
            }
        }

        let placed = piece(PieceKind::Placed, 0, 0, 8, 8, 0, 8);
        let mut placed_state = SceneryState::new();
        placed_state.scenery_compose(&art, ScenerySide::Right, &[placed], 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let dot = if y == 0 && x == 0 {
                    1
                } else if (x + y) % 3 == 0 {
                    3
                } else if (x + y) % 3 == 1 {
                    2
                } else {
                    NOTHING
                };
                let expected = if dot == NOTHING { 4 } else { dot };
                // PLACED lays its own non-NOTHING dots over the edge art.
                assert_eq!(placed_state.canvas_dot(x, y), expected);
            }
        }
    }

    #[test]
    fn set_cuts_both_far_sides_unlike_joined() {
        let colours = colours_identity();
        let mut art = SceneryArt::new(16, 32, &colours);
        for y in 0..16 {
            for x in 0..16 {
                art.dots[y * 16 + (15 - x)] = (1 + ((x + 2 * y) % 15)) as u8;
            }
        }
        for y in 0..16 {
            for x in 0..16 {
                let existing = (1 + ((x + 2 * y) % 15)) as u8;
                let mut own = if existing == 15 { 1 } else { existing + 1 };
                if x == 0 || y == 0 || (x == 13 || x == 14) || (y == 13 || y == 14) {
                    own = existing;
                }
                art.dots[(y + 16) * 16 + (15 - x)] = own;
            }
        }
        let existing_at = |x: usize, y: usize| -> u8 { (1 + ((x + 2 * y) % 15)) as u8 };
        let piece_at = |x: usize, y: usize| -> u8 {
            let existing = existing_at(x, y);
            if x == 0 || y == 0 || (x == 13 || x == 14) || (y == 13 || y == 14) {
                existing
            } else if existing == 15 {
                1
            } else {
                existing + 1
            }
        };

        let fill = piece(PieceKind::Placed, 0, 0, 16, 16, 15, 0);
        let joined_piece = piece(PieceKind::Joined, 0, 0, 16, 16, 15, 16);
        let mut joined_state = SceneryState::new();
        joined_state.scenery_compose(
            &art,
            ScenerySide::Left,
            &[fill, joined_piece],
            2,
            2,
        );

        let set_piece = piece(PieceKind::Set, 0, 0, 16, 16, 15, 16);
        let mut set_state = SceneryState::new();
        set_state.scenery_compose(&art, ScenerySide::Left, &[fill, set_piece], 2, 2);

        // Interior: both lay the piece over the existing picture.
        assert_eq!(joined_state.canvas_dot(12, 12), piece_at(12, 12));
        assert_eq!(set_state.canvas_dot(12, 12), piece_at(12, 12));
        assert_ne!(piece_at(12, 12), existing_at(12, 12));

        // Far right and far below: JOINED writes the piece; SET leaves the
        // existing picture where its far cut falls.
        assert_eq!(joined_state.canvas_dot(15, 12), piece_at(15, 12));
        assert_eq!(set_state.canvas_dot(15, 12), existing_at(15, 12));
        assert_eq!(joined_state.canvas_dot(12, 15), piece_at(12, 15));
        assert_eq!(set_state.canvas_dot(12, 15), existing_at(12, 15));
        assert_ne!(piece_at(15, 12), existing_at(15, 12));
        assert_ne!(piece_at(12, 15), existing_at(12, 15));

        // The far-cut boundary columns/rows match, so no edge shows.
        assert_eq!(set_state.canvas_dot(13, 12), piece_at(13, 12));
        assert_eq!(set_state.canvas_dot(13, 12), existing_at(13, 12));
        assert_eq!(set_state.canvas_dot(12, 13), piece_at(12, 13));
        assert_eq!(set_state.canvas_dot(12, 13), existing_at(12, 13));
    }

    #[test]
    fn turned_and_upside_down_map_piece_source() {
        let colours = colours_identity();
        let mut art = SceneryArt::new(16, 16, &colours);
        for y in 0..16 {
            for x in 0..16 {
                art.dots[y * 16 + x] = (1 + ((y * 16 + x) % 254)) as u8;
            }
        }
        for side in [ScenerySide::Left, ScenerySide::Right] {
            for turned in [false, true] {
                for upside_down in [false, true] {
                    let leftward = (side == ScenerySide::Left) != turned;
                    let from_x = if leftward { 15 } else { 0 };
                    let tested = piece(PieceKind::Placed, 0, 0, 16, 16, from_x, 0)
                        .flipped(turned, upside_down);
                    let mut state = SceneryState::new();
                    state.scenery_compose(&art, side, &[tested], 2, 2);
                    for down in 0..16 {
                        for across in 0..16 {
                            let x = if leftward { 15 - across } else { across };
                            let y = if upside_down { 15 - down } else { down };
                            let expected = art.dots[y * 16 + x];
                            assert_eq!(
                                state.canvas_dot(across as i32, down as i32),
                                expected,
                                "side={side:?} turned={turned} upside_down={upside_down} at {across},{down}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tile_picks_palette_and_nearest_colour() {
        let mut colours = [0u16; 256];
        let rgb = |r: u16, g: u16, b: u16| r | (g << 5) | (b << 10);
        colours[5] = rgb(5, 5, 5);
        colours[34] = rgb(10, 10, 10);
        for colour in &mut colours[17..=31] {
            *colour = rgb(31, 31, 31);
        }
        colours[17] = rgb(0, 0, 0);
        colours[18] = rgb(31, 31, 31);
        colours[19] = rgb(9, 10, 11);
        colours[20] = rgb(6, 5, 5);

        let mut pattern = [0u8; 64];
        for slot in &mut pattern[0..10] {
            *slot = 17;
        }
        for slot in &mut pattern[10..18] {
            *slot = 34;
        }
        for slot in &mut pattern[18..23] {
            *slot = 5;
        }
        for slot in &mut pattern[23..26] {
            *slot = 16;
        }
        for slot in &mut pattern[26..28] {
            *slot = NOTHING;
        }

        let mut art = SceneryArt::new(8, 8, &colours);
        art.dots.copy_from_slice(&pattern);
        let placed = piece(PieceKind::Placed, 0, 0, 8, 8, 0, 0);
        let mut state = SceneryState::new();
        state.scenery_compose(&art, ScenerySide::Right, &[placed], 1, 1);
        let mut tile = Tile::default();
        assert_eq!(state.scenery_tile(0, 0, &mut tile), 1);
        for y in 0..8 {
            for x in 0..8 {
                let expected = match pattern[y * 8 + x] {
                    17 => 1,
                    34 => 3,
                    5 => 4,
                    _ => 0,
                };
                assert_eq!(tile.dots[y][x], expected, "at {x},{y}");
            }
        }
    }

    #[test]
    fn tile_palette_ties_keep_the_lower_palette() {
        let mut colours = [0u16; 256];
        colours[34] = 0x001F;
        colours[18] = 0x001F;
        let mut art = SceneryArt::new(8, 8, &colours);
        for (index, slot) in art.dots.iter_mut().enumerate() {
            *slot = if index % 2 == 0 { 18 } else { 34 };
        }
        let placed = piece(PieceKind::Placed, 0, 0, 8, 8, 0, 0);
        let mut state = SceneryState::new();
        state.scenery_compose(&art, ScenerySide::Right, &[placed], 1, 1);
        let mut tile = Tile::default();
        assert_eq!(state.scenery_tile(0, 0, &mut tile), 1);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(tile.dots[y][x], 2);
            }
        }
    }

    #[test]
    fn compose_more_shifts_top_and_from_y() {
        let colours = colours_identity();
        let mut art = SceneryArt::new(8, 16, &colours);
        for y in 0..16 {
            for x in 0..8 {
                art.dots[y * 8 + x] = (1 + ((x + y) % 15)) as u8;
            }
        }
        let placed = piece(PieceKind::Placed, 0, 0, 8, 8, 0, 0);
        let mut state = SceneryState::new();
        state.scenery_compose(&art, ScenerySide::Right, &[], 1, 2);
        state.scenery_compose_more(&[placed], 8);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(
                    state.canvas_dot(x as i32, (y + 8) as i32),
                    art.dots[(y + 8) * 8 + x]
                );
                assert_eq!(
                    state.canvas_dot(x as i32, y as i32),
                    art.dots[y * 8 + (7 - x)]
                );
            }
        }
    }
}
