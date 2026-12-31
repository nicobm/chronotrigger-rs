//! `field_sides.py`: what stands beside the places that are narrower than a wide window.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::convert::bytes::read_u16s;
use crate::convert::cartridge::Cartridge;
use crate::convert::field_moving;
use crate::convert::field_places;
use crate::convert::field_side_bridge;
use crate::convert::field_side_earth;
use crate::convert::field_side_gate;
use crate::convert::field_side_growth;
use crate::convert::field_side_halls;
use crate::convert::field_side_huts;
use crate::convert::field_side_mist;
use crate::convert::field_side_moonlight;
use crate::convert::field_side_more;
use crate::convert::field_side_quilt::{Quilt, QuiltOpt, Source};
use crate::convert::field_side_rooms;
use crate::convert::field_side_scatter;
use crate::convert::field_side_sea;
use crate::convert::field_side_shapes;
use crate::convert::field_side_sky::NightSky;
use crate::convert::field_side_valley;
use crate::convert::field_side_water;
use crate::convert::last_battle_sides;
use crate::convert::pack::Pack;
use crate::convert::pymath::{clamp, pymod, pydiv};
use crate::convert::CResult;

pub const PLACES: usize = 512;
pub const NOTHING: u8 = 0xFF;
pub const COLUMNS: i32 = 52;
pub const SCREEN: i32 = 16;
pub const MAP_SIDE: i32 = 64;
pub const SET_TILES: i32 = 512;
pub const FIRST_TILE: i32 = 1024;
pub const DOTS: i32 = 16;
pub const TIME_GATES: [u16; 2] = [0x1A6, 0x1A7];
pub const WATER_FIRST: i32 = 81;

pub const COPIED: [(u16, i32, i32, i32, i32, i32, i32, &[i32]); 4] = [
    (0x0F4, 16, 48, 31, 63, 48, 16, &[0, 1]),
    (0x1B3, 29, 0, 31, 6, 7, 2, &[0]),
    (0x1B3, 12, 9, 12, 13, 9, 4, &[0]),
    (0x1B3, 5, 0, 20, 9, 0, 0, &[0]),
];

pub type Cell = (Option<i32>, i32, i32, i32, i32);

#[derive(Clone, Debug)]
pub struct Look {
    pub dots: Vec<Vec<i32>>,
    pub cells: Vec<Cell>,
}

impl Look {
    #[must_use]
    pub fn blank() -> Self {
        Self {
            dots: vec![vec![0; DOTS as usize]; DOTS as usize],
            cells: vec![(None, 0, 0, 0, 0); 4],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlaceRecord {
    pub v0: u8,
    pub set: u8,
    pub over: u8,
    pub colour: u8,
    pub layout: u16,
    pub extra: u16,
    pub left: u8,
    pub right: u8,
    pub top: u8,
    pub bottom: u8,
    pub whole: u8,
}

pub struct Maps {
    pub records: Vec<PlaceRecord>,
    pub layouts: Vec<Vec<i32>>,
    pub tiles: Vec<i32>,
    pub sets: (Vec<Vec<u8>>, Vec<Vec<u8>>),
    pub sheet_sets: Vec<u8>,
    pub sheets: (Vec<Vec<u8>>, Vec<Vec<u8>>),
    pub colours_of: Vec<u8>,
    pub moving: Vec<u8>,
    pub moving_sheets: Vec<Vec<u8>>,
    ground_sets: RefCell<HashMap<u16, Rc<(Vec<u8>, HashSet<i32>)>>>,
    pub sets_of: HashMap<u16, Vec<u8>>,
    pub seen_parts: HashMap<u16, Vec<(i32, i32, i32, i32)>>,
}

impl Maps {
    pub fn new(rom: &Cartridge) -> CResult<Self> {
        let mut pack = Pack::new();
        field_places::build(rom, &mut pack)?;
        let mut moving_pack = Pack::new();
        field_moving::build(rom, &mut moving_pack)?;

        let records_data = pack.data("place_records")?;
        let mut records = Vec::with_capacity(PLACES);
        for chunk in records_data.as_chunks::<14>().0 {
            records.push(PlaceRecord {
                v0: chunk[0],
                set: chunk[1],
                over: chunk[2],
                colour: chunk[3],
                layout: u16::from_le_bytes([chunk[4], chunk[5]]),
                extra: u16::from_le_bytes([chunk[6], chunk[7]]),
                left: chunk[8],
                right: chunk[9],
                top: chunk[10],
                bottom: chunk[11],
                whole: chunk[12],
            });
        }
        let layouts_data = pack.data("place_layouts")?;
        let mut layouts = Vec::new();
        for chunk in layouts_data.as_chunks::<36>().0 {
            let mut fields = Vec::with_capacity(21);
            for n in 0..4 {
                fields.push(i32::from_le_bytes([
                    chunk[n * 4],
                    chunk[n * 4 + 1],
                    chunk[n * 4 + 2],
                    chunk[n * 4 + 3],
                ]));
            }
            for n in 16..26 {
                fields.push(i32::from(chunk[n]));
            }
            for n in 26..30 {
                fields.push(i32::from(chunk[n] as i8));
            }
            for n in 30..33 {
                fields.push(i32::from(chunk[n]));
            }
            layouts.push(fields);
        }
        let tiles_words = read_u16s(pack.data("layout_tiles")?)?;
        let tiles: Vec<i32> = tiles_words.iter().map(|value| i32::from(*value)).collect();
        let mut maps = Self {
            records,
            layouts,
            tiles,
            sets: (
                pack.blocks_of("place_tile_sets")?,
                pack.blocks_of("place_over_sets")?,
            ),
            sheet_sets: pack.data("ground_sheet_sets")?.to_vec(),
            sheets: (
                pack.blocks_of("ground_sheets")?,
                pack.blocks_of("over_sheets")?,
            ),
            colours_of: pack.data("place_colours")?.to_vec(),
            moving: moving_pack.data("place_moving_tiles")?.to_vec(),
            moving_sheets: moving_pack.blocks_of("moving_tile_sheets")?,
            ground_sets: RefCell::new(HashMap::new()),
            sets_of: HashMap::new(),
            seen_parts: HashMap::new(),
        };
        maps.copy_pieces();
        for place in 0..maps.records.len() {
            let record = maps.records[place];
            if record.set != NOTHING {
                maps.sets_of.entry(record.layout).or_default().push(record.set);
                let limits = maps.limits(place);
                let entry = maps.seen_parts.entry(record.layout).or_default();
                let tuple = (limits.0, limits.1, limits.2, limits.3);
                if !entry.contains(&tuple) {
                    entry.push(tuple);
                }
            }
        }
        Ok(maps)
    }

    fn copy_pieces(&mut self) {
        let mut seen: Vec<u16> = Vec::new();
        for piece in &COPIED {
            if !seen.contains(&piece.0) {
                seen.push(piece.0);
            }
        }
        for place in seen {
            let index = usize::from(place);
            let record = self.records[index];
            let layout_index = usize::from(record.layout);
            let layout = self.layouts[layout_index].clone();
            let mut starts = Vec::with_capacity(3);
            for layer in 0..3 {
                let many = (layout[4 + layer * 2] * layout[5 + layer * 2]) as usize;
                starts.push(self.tiles.len() as i32);
                let start = layout[layer] as usize;
                let slice: Vec<i32> = self
                    .tiles
                    .get(start..start + many)
                    .unwrap_or(&[])
                    .to_vec();
                self.tiles.extend(slice);
            }
            let new_layout = self.layouts.len() as u16;
            let mut row = starts;
            row.extend_from_slice(&layout[3..]);
            self.layouts.push(row);
            self.records[index].layout = new_layout;
        }
        for &(place, first, top, last, foot, to_column, to_row, layers) in &COPIED {
            for &layer in layers {
                let layout = self.layout(place);
                let (columns, _rows) = self.size(layout, layer);
                let start = self.layouts[usize::from(layout)][layer as usize] as usize;
                for row in 0..=(foot - top) {
                    for column in 0..=(last - first) {
                        let from = start
                            + ((top + row) * columns + first + column) as usize;
                        let to = start
                            + ((to_row + row) * columns + to_column + column) as usize;
                        let value = self.tiles.get(from).copied().unwrap_or(0);
                        if let Some(slot) = self.tiles.get_mut(to) {
                            *slot = value;
                        }
                    }
                }
            }
        }
    }

    pub fn set_for(&self, layout: u16, own: u16) -> u16 {
        let sets = self.sets_of.get(&layout);
        match sets {
            Some(list) if list.contains(&(own as u8)) => own,
            Some(list) => list.first().map_or(own, |value| u16::from(*value)),
            None => own,
        }
    }

    pub fn together(&self, layout: u16, one: (i32, i32), other: (i32, i32)) -> bool {
        self.seen_parts.get(&layout).is_some_and(|parts| {
            parts.iter().any(|(left, right, top, bottom)| {
                *left <= one.0
                    && one.0 <= *right
                    && *top <= one.1
                    && one.1 <= *bottom
                    && *left <= other.0
                    && other.0 <= *right
                    && *top <= other.1
                    && other.1 <= *bottom
            })
        })
    }

    pub fn layout(&self, place: u16) -> u16 {
        self.records[usize::from(place)].layout
    }

    pub fn size(&self, layout: u16, layer: i32) -> (i32, i32) {
        let row = &self.layouts[usize::from(layout)];
        (row[4 + layer as usize * 2], row[5 + layer as usize * 2])
    }

    pub fn limits(&self, place: usize) -> (i32, i32, i32, i32) {
        let record = self.records[place];
        let (columns, rows) = self.size(record.layout, 0);
        let left = i32::from(record.left);
        let right = i32::from(record.right);
        let top = i32::from(record.top);
        let bottom = i32::from(record.bottom);
        if record.whole != 0 {
            return (0, columns - 1, 0, rows - 1);
        }
        (
            left,
            if left >= columns { right } else { right.min(columns - 1) },
            top,
            if top >= rows { bottom } else { bottom.min(rows - 1) },
        )
    }

    pub fn seen(&self, place: u16, layer: i32) -> bool {
        let layout = &self.layouts[usize::from(self.layout(place))];
        let record = self.records[usize::from(place)];
        if layer == 2 && (layout[10] == 0 || record.over == NOTHING) {
            return false;
        }
        ((layout[18] | layout[19]) >> layer) & 1 != 0
    }

    pub fn goes_along(&self, place: u16, layer: i32) -> bool {
        let layout = &self.layouts[usize::from(self.layout(place))];
        let own_2 = layout[11];
        let own_3 = layout[12];
        let half = layout[13];
        let x_2 = layout[14];
        let y_2 = layout[15];
        let x_3 = layout[16];
        let y_3 = layout[17];
        if layer == 1 && (own_2 != 0 || half != 0 || x_2 != 0 || y_2 != 0) {
            return false;
        }
        if layer == 2 && (own_3 != 0 || x_3 != 0 || y_3 != 0) {
            return false;
        }
        self.seen(place, layer)
    }

    pub fn tile(&self, layout: u16, layer: i32, column: i32, row: i32) -> i32 {
        let (columns, rows) = self.size(layout, layer);
        if columns == 0 || rows == 0 {
            return 0;
        }
        let at = self.layouts[usize::from(layout)][layer as usize]
            + pymod(row, rows) * columns
            + pymod(column, columns);
        self.tiles.get(at as usize).copied().unwrap_or(0)
    }

    pub fn colours(&self, place: u16) -> Vec<i32> {
        let number = self.records[usize::from(place)].colour;
        let mut colours = vec![0i32; 256];
        if number != NOTHING {
            let start = usize::from(number) * 210;
            if let Some(slice) = self.colours_of.get(start..start + 210)
                && let Ok(values) = read_u16s(slice)
            {
                for (n, colour) in values.iter().enumerate() {
                    let index = (n / 15 + 1) * 16 + n % 15 + 1;
                    if let Some(slot) = colours.get_mut(index) {
                        *slot = i32::from(*colour);
                    }
                }
            }
        }
        colours
    }

    pub fn ground(&self, number: u16) -> Rc<(Vec<u8>, HashSet<i32>)> {
        if let Some(found) = self.ground_sets.borrow().get(&number) {
            return Rc::clone(found);
        }
        let mut art = vec![0u8; 1024 * 64];
        let mut moves = HashSet::new();
        for n in 0..6usize {
            let Some(sheet) = self.sheet_sets.get(usize::from(number) * 8 + n).copied() else {
                continue;
            };
            if sheet != NOTHING {
                let limit = if n < 5 { 128 } else { 124 } * 64;
                if let Some(source) = self.sheets.0.get(usize::from(sheet)) {
                    let data = source.get(..limit.min(source.len())).unwrap_or(&[]);
                    let start = (256 + n * 128) * 64;
                    if let Some(dest) = art.get_mut(start..start + data.len()) {
                        dest.copy_from_slice(data);
                    }
                }
            }
        }
        for n in 0..12usize {
            let at = usize::from(number) * 12 * 34 + n * 34;
            let Some(bytes) = self.moving.get(at..at + 34) else {
                continue;
            };
            let Ok(words) = read_u16s(bytes) else {
                continue;
            };
            if words.is_empty() {
                continue;
            }
            let first = words[0];
            if first != 0xFFFF {
                let sheet = usize::from(*words.get(9).unwrap_or(&0));
                if let Some(source) = self.moving_sheets.get(usize::from(number)) {
                    let start = sheet * 64;
                    if let Some(data) = source.get(start..start + 256) {
                        let dest = usize::from(first) * 64;
                        if let Some(slot) = art.get_mut(dest..dest + data.len()) {
                            slot.copy_from_slice(data);
                        }
                    }
                }
                for tile in i32::from(first)..i32::from(first) + 4 {
                    moves.insert(tile);
                }
            }
        }
        let value = Rc::new((art, moves));
        self.ground_sets.borrow_mut().insert(number, Rc::clone(&value));
        value
    }
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

pub struct Side {
    pub maps: Rc<Maps>,
    pub place: u16,
    pub layers: Vec<i32>,
    pub first: i32,
    pub last: i32,
    pub top: i32,
    pub rows: i32,
    pub columns: i32,
    pub layout: u16,
    pub set: u16,
    pub over: u16,
    pub colours: Vec<i32>,
    pub cells: HashMap<(i32, i32), (i32, i32, i32)>,
    pub mended: HashMap<(i32, i32, i32), Rc<Look>>,
    looks: RefCell<HashMap<(i32, i32, u16, u16), Rc<Look>>>,
    pub id: usize,
}

impl Clone for Side {
    fn clone(&self) -> Self {
        Self {
            maps: Rc::clone(&self.maps),
            place: self.place,
            layers: self.layers.clone(),
            first: self.first,
            last: self.last,
            top: self.top,
            rows: self.rows,
            columns: self.columns,
            layout: self.layout,
            set: self.set,
            over: self.over,
            colours: self.colours.clone(),
            cells: self.cells.clone(),
            mended: self.mended.clone(),
            looks: RefCell::new(self.looks.borrow().clone()),
            id: self.id,
        }
    }
}

impl Side {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        maps: Rc<Maps>,
        place: u16,
        layers: Vec<i32>,
        first: i32,
        last: i32,
        top: i32,
        rows: i32,
        columns: i32,
    ) -> Self {
        let record = maps.records[usize::from(place)];
        let layout = record.layout;
        let colours = maps.colours(place);
        Self {
            maps,
            place,
            layers,
            first,
            last,
            top,
            rows,
            columns,
            layout,
            set: u16::from(record.set),
            over: u16::from(record.over),
            colours,
            cells: HashMap::new(),
            mended: HashMap::new(),
            looks: RefCell::new(HashMap::new()),
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn sent(self) -> Self {
        self
    }

    pub fn lay(&mut self, fill: Option<(i32, i32, i32)>, patches: &[[i32; 7]]) {
        if let Some(fill) = fill {
            for row in self.top..self.top + self.rows {
                let columns = self.beside();
                for column in columns {
                    self.cells.insert((column, row), fill);
                }
            }
        }
        for &[layout, from_x, from_y, column, row, wide, high] in patches {
            for y in 0..high {
                for x in 0..wide {
                    self.cells.insert(
                        (column + x, row + y),
                        (layout, from_x + x, from_y + y),
                    );
                }
            }
        }
    }

    pub fn without(&self, layer: i32) -> Side {
        if !self.layers.contains(&layer) {
            return self.clone();
        }
        let mut rest = self.clone();
        rest.layers = self
            .layers
            .iter()
            .copied()
            .filter(|other| *other != layer)
            .collect();
        rest.id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        rest
    }

    pub fn put_sky(&mut self, skies: &[Vec<Vec<i32>>]) {
        if skies.is_empty() {
            return;
        }
        let high = skies[0].len() as i32 / DOTS;
        let mut remove = Vec::new();
        for &(layer, column, row) in self.mended.keys() {
            if row == high
                || self
                    .source(column, row)
                    .is_some_and(|source| self.number(1, source) == field_side_bridge::SEA)
            {
                remove.push((layer, column, row));
            }
        }
        for key in remove {
            self.mended.remove(&key);
        }
        let ats = [self.first - self.columns, self.last + 1];
        for (dots, at) in skies.iter().zip(ats) {
            let rows = dots.len() as i32 / DOTS;
            for row in 0..rows {
                for column in 0..self.columns {
                    let look: Vec<Vec<i32>> = (0..DOTS as usize)
                        .map(|line| {
                            let source_line = (row * DOTS) as usize + line;
                            dots.get(source_line)
                                .map(|line_dots| {
                                    let start = (column * DOTS) as usize;
                                    line_dots
                                        .get(start..start + DOTS as usize)
                                        .map(<[i32]>::to_vec)
                                        .unwrap_or_else(|| vec![0; DOTS as usize])
                                })
                                .unwrap_or_else(|| vec![0; DOTS as usize])
                        })
                        .collect();
                    self.mended.insert(
                        (1, at + column, row),
                        Rc::new(Look {
                            dots: look,
                            cells: vec![(None, 0, 0, 0, 0); 4],
                        }),
                    );
                }
            }
        }
    }

    pub fn beside(&self) -> Vec<i32> {
        let mut out: Vec<i32> = (self.first - self.columns..self.first).collect();
        out.extend(self.last + 1..self.last + 1 + self.columns);
        out
    }

    pub fn source(&self, column: i32, row: i32) -> Option<(i32, i32, i32)> {
        if !(self.top <= row && row < self.top + self.rows) {
            return None;
        }
        if self.first <= column && column <= self.last {
            return Some((i32::from(self.layout), column, row));
        }
        self.cells
            .get(&(column, row))
            .map(|(layout, col, row)| (*layout, *col, *row))
    }

    pub fn number(&self, layer: i32, source: (i32, i32, i32)) -> i32 {
        self.maps
            .tile(source.0 as u16, layer, source.1, source.2)
    }

    pub fn set_of(&self, source: (i32, i32, i32)) -> u16 {
        self.maps.set_for(source.0 as u16, self.set)
    }

    pub fn has_too(&self, tiles: u16, tile: i32) -> bool {
        let ground = self.maps.ground(tiles);
        let own = self.maps.ground(self.set);
        let start = (tile * 64).max(0) as usize;
        ground.0.get(start..start + 64) == own.0.get(start..start + 64)
    }

    pub fn look(&self, layer: i32, column: i32, row: i32) -> Rc<Look> {
        if let Some(found) = self.mended.get(&(layer, column, row)) {
            return Rc::clone(found);
        }
        match self.source(column, row) {
            Some(source) => self.look_of(layer, source),
            None => Rc::new(Look::blank()),
        }
    }

    pub fn look_of(&self, layer: i32, source: (i32, i32, i32)) -> Rc<Look> {
        let number = self.number(layer, source);
        let tiles = self.set_of(source);
        let key = (layer, number, tiles, 0);
        if let Some(found) = self.looks.borrow().get(&key) {
            return Rc::clone(found);
        }
        let (art, sheet_cells, colours) = if layer < 2 {
            let (art, _) = &*self.maps.ground(tiles);
            let cells = self
                .maps
                .sets
                .0
                .get(usize::from(tiles))
                .cloned()
                .unwrap_or_default();
            (art.clone(), cells, 16)
        } else {
            let art = self
                .maps
                .sheets
                .1
                .get(usize::from(self.over))
                .cloned()
                .unwrap_or_default();
            let cells = self
                .maps
                .sets
                .1
                .get(usize::from(self.over))
                .cloned()
                .unwrap_or_default();
            (art, cells, 4)
        };
        let mut cells: Vec<Cell> = Vec::with_capacity(4);
        let base = number as usize * 4 * 6;
        for n in 0..4 {
            let at = base + n * 6;
            if let Some(chunk) = sheet_cells.get(at..at + 6) {
                let tile = i32::from(u16::from_le_bytes([chunk[0], chunk[1]]));
                cells.push((
                    Some(tile),
                    i32::from(chunk[2]),
                    i32::from(chunk[3]),
                    i32::from(chunk[4]),
                    i32::from(chunk[5]),
                ));
            } else {
                cells.push((None, 0, 0, 0, 0));
            }
        }
        let mut dots = vec![vec![0i32; DOTS as usize]; DOTS as usize];
        for (n, (tile, palette, _, across, down)) in cells.iter().enumerate() {
            let tile = tile.unwrap_or(0);
            for y in 0..8i32 {
                for x in 0..8i32 {
                    let pixel_y = if *down != 0 { 7 - y } else { y };
                    let pixel_x = if *across != 0 { 7 - x } else { x };
                    let at = (tile * 64 + pixel_y * 8 + pixel_x) as usize;
                    let dot = art.get(at).copied().unwrap_or(0);
                    let value = if dot != 0 {
                        palette * colours + i32::from(dot)
                    } else {
                        0
                    };
                    let row = (n / 2) as i32 * 8 + y;
                    let column = (n % 2) as i32 * 8 + x;
                    dots[row as usize][column as usize] = value;
                }
            }
        }
        if layer < 2 && tiles != self.set {
            cells = cells
                .into_iter()
                .map(|cell| {
                    let tile = cell.0.unwrap_or(0);
                    if self.has_too(tiles, tile) {
                        cell
                    } else {
                        (None, 0, cell.2, 0, 0)
                    }
                })
                .collect();
        }
        let look = Rc::new(Look { dots, cells });
        self.looks.borrow_mut().insert(key, Rc::clone(&look));
        look
    }

    #[allow(clippy::too_many_arguments)]
    pub fn put_end(
        &mut self,
        layer: i32,
        x: i32,
        y: i32,
        wide: i32,
        high: i32,
        to_x: i32,
        to_y: i32,
    ) {
        let mut dots: HashMap<(i32, i32), HashMap<(i32, i32), i32>> = HashMap::new();
        for down in 0..high {
            for across in 0..wide {
                let look = self.look(
                    layer,
                    pydiv(x + across, DOTS),
                    pydiv(y + down, DOTS),
                );
                let dot = look.dots[pymod(y + down, DOTS) as usize]
                    [pymod(x + across, DOTS) as usize];
                let key = (pydiv(to_x + across, DOTS), pydiv(to_y + down, DOTS));
                dots.entry(key)
                    .or_default()
                    .insert((pymod(to_x + across, DOTS), pymod(to_y + down, DOTS)), dot);
            }
        }
        for ((column, row), new) in dots {
            if self.first <= column && column <= self.last {
                continue;
            }
            let there = self.look(layer, column, row);
            let mut rows = vec![vec![0i32; DOTS as usize]; DOTS as usize];
            for line in 0..DOTS as usize {
                for n in 0..DOTS as usize {
                    let value = new
                        .get(&(n as i32, line as i32))
                        .copied()
                        .filter(|value| *value != 0)
                        .unwrap_or(there.dots[line][n]);
                    rows[line][n] = value;
                }
            }
            for quarter in 0..4 {
                let top = quarter / 2 * 8;
                let left = quarter % 2 * 8;
                let places: Vec<(i32, i32)> = (top..top + 8)
                    .flat_map(|line| (left..left + 8).map(move |n| (n, line)))
                    .collect();
                self.one_palette(&mut rows, &places, 16);
            }
            let cells = there
                .cells
                .iter()
                .map(|cell| (None, 0, cell.2, 0, 0))
                .collect();
            self.mended
                .insert((layer, column, row), Rc::new(Look { dots: rows, cells }));
        }
    }

    pub fn goes_round_wider(&self) -> bool {
        self.last - self.first + 1 + 2 * self.columns == MAP_SIDE
    }

    pub fn ground_layers(&self) -> Vec<i32> {
        self.layers
            .iter()
            .copied()
            .filter(|layer| *layer < 2)
            .collect()
    }

    pub fn seen_dot(&self, looks: &[Rc<Look>], x: i32, y: i32) -> i32 {
        let quarter = (y / 8 * 2 + x / 8) as usize;
        let first: Vec<(i32, i32)> = looks
            .iter()
            .map(|look| {
                let high = look
                    .cells
                    .get(quarter)
                    .map_or(0, |cell| cell.2);
                (high, look.dots[y as usize][x as usize])
            })
            .collect();
        let mut front = Vec::new();
        for (high, dot) in &first {
            if *high != 0 && *dot != 0 {
                front.push(*dot);
            }
        }
        for (high, dot) in &first {
            if *high == 0 && *dot != 0 {
                front.push(*dot);
            }
        }
        if let Some(first_dot) = front.first() {
            self.colours
                .get(*first_dot as usize)
                .copied()
                .unwrap_or(self.colours.first().copied().unwrap_or(0))
        } else {
            self.colours.first().copied().unwrap_or(0)
        }
    }

    pub fn edge(&self, looks: &[Rc<Look>], side: &str) -> Vec<i32> {
        let places: Vec<(i32, i32)> = match side {
            "left" => (0..DOTS).map(|n| (0, n)).collect(),
            "right" => (0..DOTS).map(|n| (DOTS - 1, n)).collect(),
            "top" => (0..DOTS).map(|n| (n, 0)).collect(),
            _ => (0..DOTS).map(|n| (n, DOTS - 1)).collect(),
        };
        places
            .into_iter()
            .map(|(x, y)| self.seen_dot(looks, x, y))
            .collect()
    }

    pub fn next_to(
        &self,
        source: (i32, i32, i32),
        across: i32,
        down: i32,
    ) -> Option<(i32, i32, i32)> {
        let (layout, column, row) = source;
        let (columns, rows) = self.maps.size(layout as u16, self.layers[0]);
        let next_column = column + across;
        let next_row = row + down;
        if !(0 <= next_column && next_column < columns && 0 <= next_row && next_row < rows) {
            return None;
        }
        if self.layers.contains(&0)
            && !self.maps.together(
                layout as u16,
                (column, row),
                (next_column, next_row),
            )
        {
            return None;
        }
        Some((layout, next_column, next_row))
    }

    pub fn does_not_fit(&self, here: (i32, i32), there: (i32, i32), down: bool) -> bool {
        let one = self.source(here.0, here.1);
        let other = self.source(there.0, there.1);
        let (Some(one), Some(other)) = (one, other) else {
            return false;
        };
        let across = if down { 0 } else { 1 };
        let down_i = if down { 1 } else { 0 };
        if self.next_to(one, across, down_i) == Some(other) {
            return false;
        }
        let layers = self.ground_layers();
        let (far, near) = if down {
            ("foot", "top")
        } else {
            ("right", "left")
        };
        let looks_here: Vec<Rc<Look>> = layers
            .iter()
            .map(|layer| self.look(*layer, here.0, here.1))
            .collect();
        let looks_there: Vec<Rc<Look>> = layers
            .iter()
            .map(|layer| self.look(*layer, there.0, there.1))
            .collect();
        let edge = self.edge(&looks_here, far);
        let edge_there = self.edge(&looks_there, near);
        let apart = differ(&edge, &edge_there);
        let mut usual = Vec::new();
        if let Some(after) = self.next_to(one, across, down_i) {
            let looks: Vec<Rc<Look>> = layers
                .iter()
                .map(|layer| self.look_of(*layer, after))
                .collect();
            usual.push(differ(&edge, &self.edge(&looks, near)));
        }
        if let Some(before) = self.next_to(other, -across, -down_i) {
            let looks: Vec<Rc<Look>> = layers
                .iter()
                .map(|layer| self.look_of(*layer, before))
                .collect();
            usual.push(differ(&self.edge(&looks, far), &edge_there));
        }
        let usual_max = usual.iter().copied().max().unwrap_or(0);
        apart > usual_max * 5 / 4 + 4 * i64::from(DOTS)
    }

    pub fn mend(&mut self) {
        let columns: Vec<i32> = (self.first - self.columns..self.last + 1 + self.columns).collect();
        let rows: Vec<i32> = (self.top..self.top + self.rows).collect();
        for down in [false, true] {
            let (lines, along, len): (Vec<i32>, Vec<i32>, usize) = if down {
                (rows.clone(), columns.clone(), rows.len())
            } else {
                (columns.clone(), rows.clone(), columns.len())
            };
            let _ = len;
            if lines.is_empty() {
                continue;
            }
            for index in 0..lines.len() - 1 {
                let line = lines[index];
                let mut run: Vec<((i32, i32), (i32, i32))> = Vec::new();
                for place in along.iter().map(|p| Some(*p)).chain(std::iter::once(None)) {
                    let (here, there) = match place {
                        Some(place) => {
                            if down {
                                ((place, line), (place, line + 1))
                            } else {
                                ((line, place), (line + 1, place))
                            }
                        }
                        None => ((-1, -1), (-1, -1)),
                    };
                    if place.is_some() && self.does_not_fit(here, there, down) {
                        run.push((here, there));
                        continue;
                    }
                    if !run.is_empty() {
                        self.cut(&run, down);
                    }
                    run.clear();
                }
            }
        }
    }

    pub fn cut(&mut self, run: &[((i32, i32), (i32, i32))], down: bool) {
        let layers = self.ground_layers();
        let across = if down { 0 } else { 1 };
        let down_i = if down { 1 } else { 0 };
        let mut strips: Vec<Vec<((i32, i32), Vec<Rc<Look>>, Vec<Rc<Look>>)>> = Vec::new();
        for &(here, there) in run {
            let after = self
                .source(here.0, here.1)
                .and_then(|source| self.next_to(source, across, down_i));
            let before = self
                .source(there.0, there.1)
                .and_then(|source| self.next_to(source, -across, -down_i));
            let mut tiles: Vec<((i32, i32), Vec<Rc<Look>>, Vec<Rc<Look>>)> = Vec::new();
            for (place, other, first) in [(here, before, true), (there, after, false)] {
                if (self.first <= place.0 && place.0 <= self.last) || other.is_none() {
                    continue;
                }
                let other = match other {
                    Some(other) => other,
                    None => continue,
                };
                let own: Vec<Rc<Look>> = layers
                    .iter()
                    .map(|layer| self.look(*layer, place.0, place.1))
                    .collect();
                let taken: Vec<Rc<Look>> = layers
                    .iter()
                    .map(|layer| self.look_of(*layer, other))
                    .collect();
                if first {
                    tiles.push((place, own, taken));
                } else {
                    tiles.push((place, taken, own));
                }
            }
            strips.push(tiles);
        }
        let mut apart: Vec<Vec<Option<i32>>> = Vec::new();
        for tiles in &strips {
            for n in 0..DOTS {
                let mut line: Vec<Option<i32>> = vec![None; (2 * DOTS) as usize];
                for (place, one, other) in tiles {
                    let at: usize = if run.iter().any(|pair| pair.0 == *place) {
                        0
                    } else {
                        DOTS as usize
                    };
                    for deep in 0..DOTS {
                        let (x, y) = if down { (n, deep) } else { (deep, n) };
                        let value = colours_apart(
                            self.seen_dot(one, x, y),
                            self.seen_dot(other, x, y),
                        );
                        line[at + deep as usize] = Some(value as i32);
                    }
                }
                apart.push(line);
            }
        }
        let cuts = least_line(&apart);
        for (number, tiles) in strips.iter().enumerate() {
            for (place, one, other) in tiles {
                let at = if *place == run[number].0 { 0 } else { DOTS };
                let mut taken = vec![vec![false; DOTS as usize]; DOTS as usize];
                for y in 0..DOTS {
                    for x in 0..DOTS {
                        let index = number * DOTS as usize
                            + (if down { x } else { y }) as usize;
                        let cut = cuts.get(index).copied().unwrap_or(0);
                        let offset = at + if down { y } else { x };
                        taken[y as usize][x as usize] = cut > offset;
                    }
                }
                for (layer, first, second) in layers
                    .iter()
                    .zip(one.iter())
                    .zip(other.iter())
                    .map(|((layer, first), second)| (layer, first, second))
                {
                    let look = self.joined(first, second, &taken);
                    self.mended
                        .insert((*layer, place.0, place.1), Rc::new(look));
                }
            }
        }
    }

    pub fn joined(&self, one: &Look, other: &Look, taken: &[Vec<bool>]) -> Look {
        let ground = self.maps.ground(self.set);
        let moves = &ground.1;
        let mut dots = vec![vec![0i32; DOTS as usize]; DOTS as usize];
        let mut cells = Vec::with_capacity(4);
        for quarter in 0..4i32 {
            let top = quarter / 2 * 8;
            let left = quarter % 2 * 8;
            let places: Vec<(i32, i32)> = (top..top + 8)
                .flat_map(|y| (left..left + 8).map(move |x| (x, y)))
                .collect();
            let many: i32 = places
                .iter()
                .map(|(x, y)| i32::from(taken[*y as usize][*x as usize]))
                .sum();
            let pair = (
                one.cells[quarter as usize],
                other.cells[quarter as usize],
            );
            let whole = many == 0
                || many == 64
                || [pair.0, pair.1].iter().any(|cell| {
                    cell.0.is_some_and(|tile| moves.contains(&tile))
                });
            let more = if many >= 32 { one } else { other };
            cells.push(if whole {
                more.cells[quarter as usize]
            } else {
                (None, 0, more.cells[quarter as usize].2, 0, 0)
            });
            for (x, y) in &places {
                let look = if whole {
                    more
                } else if taken[*y as usize][*x as usize] {
                    one
                } else {
                    other
                };
                dots[*y as usize][*x as usize] = look.dots[*y as usize][*x as usize];
            }
            if !whole {
                self.one_palette(&mut dots, &places, 16);
            }
        }
        Look { dots, cells }
    }

    pub fn one_palette(&self, dots: &mut [Vec<i32>], places: &[(i32, i32)], colours: i32) {
        let mut many: HashMap<i32, i32> = HashMap::new();
        for (x, y) in places {
            let dot = dots[*y as usize][*x as usize];
            if dot != 0 {
                let palette = dot / colours;
                *many.entry(palette).or_insert(0) += 1;
            }
        }
        if many.len() < 2 {
            return;
        }
        let mut keys: Vec<i32> = many.keys().copied().collect();
        keys.sort_unstable();
        let mut palette = keys[0];
        let mut best = many[&palette];
        for key in &keys[1..] {
            let count = many[key];
            if count > best {
                best = count;
                palette = *key;
            }
        }
        for (x, y) in places {
            let dot = dots[*y as usize][*x as usize];
            if dot != 0 && dot / colours != palette {
                let mut chosen = palette * colours + 1;
                let mut best_apart = i64::MAX;
                for n in palette * colours + 1..palette * colours + colours {
                    let value = self
                        .colours
                        .get(n as usize)
                        .copied()
                        .unwrap_or(0);
                    let target = self
                        .colours
                        .get(dot as usize)
                        .copied()
                        .unwrap_or(0);
                    let apart = colours_apart(value, target);
                    if apart < best_apart {
                        best_apart = apart;
                        chosen = n;
                    }
                }
                dots[*y as usize][*x as usize] = chosen;
            }
        }
    }
}

#[must_use]
pub fn colours_apart(one: i32, other: i32) -> i64 {
    if one == other {
        return 0;
    }
    let mut total = 0i64;
    for part in [0i32, 5, 10] {
        total += i64::from(((one >> part) & 31) - ((other >> part) & 31)).abs();
    }
    total
}

#[must_use]
pub fn differ(edge: &[i32], other: &[i32]) -> i64 {
    let mut all_dots = 0i64;
    for n in 0..DOTS as usize {
        let start = n.saturating_sub(1);
        let end = (n + 2).min(other.len());
        let mut least = i64::MAX;
        for at in start..end {
            let colour = other[at];
            let value = colours_apart(edge[n], colour);
            if value < least {
                least = value;
            }
        }
        if least != i64::MAX {
            all_dots += least;
        }
    }
    all_dots
}

pub fn least_line(apart: &[Vec<Option<i32>>]) -> Vec<i32> {
    let never: i64 = 1 << 30;
    let wide = apart.first().map_or(0, Vec::len);
    let mut before: Vec<i64> = vec![0; wide + 1];
    let mut froms: Vec<Vec<usize>> = Vec::new();
    for line in apart {
        let mut costs = Vec::with_capacity(wide + 1);
        let mut came = Vec::with_capacity(wide + 1);
        for cut in 0..=wide {
            let mut best = cut;
            let mut best_value = before[cut];
            if cut >= 1 {
                let candidate = cut - 1;
                if before[candidate] < best_value {
                    best_value = before[candidate];
                    best = candidate;
                }
            }
            if cut < wide && before[cut + 1] < best_value {
                best_value = before[cut + 1];
                best = cut + 1;
            }
            let mut sum = 0i64;
            let mut count = 0i64;
            for n in [cut.wrapping_sub(1), cut] {
                if n < wide && let Some(Some(cost)) = line.get(n) {
                    sum += i64::from(*cost);
                    count += 1;
                }
            }
            let cost = if count > 0 {
                sum * 2 / count
            } else {
                never
            };
            costs.push((best_value + cost).min(never));
            came.push(best);
        }
        froms.push(came);
        before = costs;
    }
    let mut cut = 0usize;
    let mut best_value = i64::MAX;
    for (index, value) in before.iter().enumerate() {
        if *value < best_value {
            best_value = *value;
            cut = index;
        }
    }
    let mut cuts = Vec::with_capacity(froms.len());
    for came in froms.iter().rev() {
        cuts.push(cut as i32);
        cut = came.get(cut).copied().unwrap_or(0);
    }
    cuts.reverse();
    cuts
}

#[derive(Clone, Copy)]
pub enum LastSpec {
    One(i32),
    Two(i32, i32),
}

impl LastSpec {
    fn int(self) -> i32 {
        match self {
            Self::One(value) => value,
            Self::Two(first, _) => first,
        }
    }
}

#[derive(Clone, Copy)]
pub enum RowsSpec {
    One(i32),
    Two(i32, i32),
}

pub type PaintFn =
    Box<dyn Fn(&Side, &[Vec<i32>]) -> Vec<Vec<Vec<i32>>>>;

pub struct PaintedSpec {
    pub places: Vec<u16>,
    pub layer: i32,
    pub first: Option<i32>,
    pub last: LastSpec,
    pub rows: RowsSpec,
    pub paint: PaintFn,
}

fn parse_ints(text: &str) -> Vec<i32> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '-' || chars[i].is_ascii_digit() {
            let start = i;
            if chars[i] == '-' {
                i += 1;
            }
            let digits = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i > digits {
                let value: String = chars[start..i].iter().collect();
                if let Ok(number) = value.parse::<i32>() {
                    out.push(number);
                }
            } else {
                i = start + 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn patches_of(patches: &str) -> Vec<[i32; 7]> {
    let numbers = parse_ints(patches);
    numbers
        .as_chunks::<7>().0.iter()
        .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6]])
        .collect()
}

fn rim(side: &Side) -> Vec<(i32, i32, i32)> {
    let mut out = Vec::new();
    for column in [side.first, side.last] {
        for row in side.top..side.top + side.rows {
            out.push((i32::from(side.layout), column, row));
        }
    }
    out
}

fn one_colour(side: &Side, source: (i32, i32, i32)) -> Option<i32> {
    let looks: Vec<Rc<Look>> = side
        .ground_layers()
        .iter()
        .map(|layer| side.look_of(*layer, source))
        .collect();
    let mut colours = BTreeSet::new();
    for x in 0..DOTS {
        for y in 0..DOTS {
            colours.insert(side.seen_dot(&looks, x, y));
        }
    }
    if colours.len() == 1 {
        colours.into_iter().next()
    } else {
        None
    }
}

fn of_one_colour(maps: &Rc<Maps>, place: usize) -> Option<Side> {
    let (left, right, top, bottom) = maps.limits(place);
    if TIME_GATES.contains(&(place as u16))
        || maps.records[place].set == NOTHING
        || bottom < top
    {
        return None;
    }
    if !(SCREEN <= right - left + 1 && right - left + 1 < COLUMNS - 2) {
        return None;
    }
    let layers: Vec<i32> = (0..3)
        .filter(|layer| maps.goes_along(place as u16, *layer))
        .collect();
    let side = Side::new(
        Rc::clone(maps),
        place as u16,
        layers,
        left,
        right,
        top,
        bottom - top + 1,
        (COLUMNS - (right - left + 1) + 1) / 2,
    );
    let sources = rim(&side);
    let mut colours: BTreeSet<Option<i32>> = BTreeSet::new();
    for source in &sources {
        colours.insert(one_colour(&side, *source));
    }
    let mut overs: BTreeSet<i32> = BTreeSet::new();
    if side.layers.contains(&2) {
        for source in &sources {
            overs.insert(side.number(2, *source));
        }
    } else {
        overs.insert(0);
    }
    let others = [1, 2].iter().any(|layer| {
        maps.seen(place as u16, *layer) && !maps.goes_along(place as u16, *layer)
    });
    if colours.len() != 1
        || colours.contains(&None)
        || overs.len() != 1
        || (colours.len() == 1 && colours.contains(&Some(0)) && !others)
    {
        return None;
    }
    let fill = sources.first().copied()?;
    let side = {
        let mut side = side;
        side.lay(Some(fill), &[]);
        side
    };
    Some(side)
}

struct LineSpec {
    places: Vec<u16>,
    layers: String,
    first: i32,
    last: i32,
    top: i32,
    rows: i32,
    columns: i32,
    fill: Option<(i32, i32, i32)>,
    patches: String,
}

fn as_laid(place: u16) -> bool {
    field_side_sea::AS_LAID.contains(&place)
        || field_side_more::AS_LAID.contains(&place)
        || field_side_huts::RIMS_PLACES.contains(&place)
        || field_side_rooms::AS_LAID.contains(&place)
}

fn composed(maps: &Rc<Maps>) -> HashMap<u16, Vec<Side>> {
    let mut coasts: HashSet<u16> = HashSet::new();
    for side in field_side_sea::SIDES.iter() {
        for place in side.places {
            coasts.insert(*place);
        }
    }
    for side in field_side_more::sides() {
        for place in side.places {
            coasts.insert(*place);
        }
    }
    for side in field_side_rooms::sides() {
        for place in side.places {
            coasts.insert(*place);
        }
    }
    let mut lines: Vec<LineSpec> = Vec::new();
    for line in crate::convert::field_side_patches::SIDES {
        if !line.places.is_empty() && coasts.contains(&line.places[0]) {
            continue;
        }
        lines.push(LineSpec {
            places: line.places.to_vec(),
            layers: line.layers.to_owned(),
            first: line.first,
            last: line.last,
            top: line.top,
            rows: line.rows,
            columns: line.columns,
            fill: line.fill,
            patches: line.patches.to_owned(),
        });
    }
    for side in field_side_sea::SIDES.iter() {
        lines.push(LineSpec {
            places: side.places.to_vec(),
            layers: side.layers.to_owned(),
            first: side.first,
            last: side.last,
            top: side.top,
            rows: side.rows,
            columns: side.columns,
            fill: side.fill,
            patches: side.patches.to_owned(),
        });
    }
    for side in field_side_more::sides() {
        lines.push(LineSpec {
            places: side.places.to_vec(),
            layers: side.layers.to_owned(),
            first: side.first,
            last: side.last,
            top: side.top,
            rows: side.rows,
            columns: side.columns,
            fill: side.fill,
            patches: side.patches,
        });
    }
    for side in field_side_huts::SIDES.iter() {
        lines.push(LineSpec {
            places: side.places.to_vec(),
            layers: side.layers.to_owned(),
            first: side.first,
            last: side.last,
            top: side.top,
            rows: side.rows,
            columns: side.columns,
            fill: side.fill,
            patches: side.patches.to_owned(),
        });
    }
    for side in field_side_rooms::sides() {
        lines.push(LineSpec {
            places: side.places.to_vec(),
            layers: side.layers.to_owned(),
            first: side.first,
            last: side.last,
            top: side.top,
            rows: side.rows,
            columns: side.columns,
            fill: side.fill,
            patches: side.patches,
        });
    }
    let mut built: Vec<Side> = Vec::with_capacity(lines.len());
    for line in &lines {
        let place = line.places[0];
        let layers: Vec<i32> = line
            .layers
            .chars()
            .filter_map(|c| c.to_digit(10))
            .map(|digit| digit as i32 - 1)
            .collect();
        let mut side = Side::new(
            Rc::clone(maps),
            place,
            layers,
            line.first,
            line.last,
            line.top,
            line.rows,
            line.columns,
        );
        side.lay(line.fill, &patches_of(&line.patches));
        if !side.ground_layers().is_empty() && !as_laid(place) {
            side.mend();
        }
        if field_side_huts::RIMS_PLACES.contains(&place) {
            field_side_huts::lay(&mut side);
        }
        for &(of, layer, grow) in field_side_growth::GROWN {
            if of.contains(&place) && side.layers.contains(&layer) {
                grow(&mut side);
            }
        }
        for &(of, finish) in field_side_more::FINISHED {
            if of.contains(&place) && side.layers.contains(&0) {
                finish(&mut side);
            }
        }
        for sky in field_side_sea::SKIES.iter() {
            if sky.places.contains(&place) {
                let (_, whole) = whole_layer(
                    maps,
                    field_side_bridge::PATTERN.0 as u16,
                    field_side_bridge::PATTERN.1,
                );
                let capes =
                    field_side_bridge::cape(&whole, sky.sides, sky.high * DOTS);
                side.put_sky(&capes);
            }
        }
        field_side_rooms::put(&mut side, place);
        for end in crate::convert::field_side_patches::ENDS {
            if end.places.contains(&place) && side.layers.contains(&(end.layer - 1)) {
                for &(x, y, wide, high, to_x, to_y) in end.rects {
                    side.put_end(end.layer - 1, x, y, wide, high, to_x, to_y);
                }
            }
        }
        built.push(side.sent());
    }
    let mut sides: HashMap<u16, Vec<Side>> = HashMap::new();
    for (line, side) in lines.iter().zip(built) {
        for place in &line.places {
            sides.entry(*place).or_default().push(side.clone());
        }
    }
    sides
}

fn in_front(own: &HashMap<(i32, i32), Rc<Look>>, row: i32) -> i32 {
    let mut all_rows: Vec<i32> = own.keys().map(|(_, row)| *row).collect();
    all_rows.sort_unstable();
    all_rows.dedup();
    for rows in [vec![row], all_rows] {
        let mut marks: Vec<i32> = Vec::new();
        for ((_, at), look) in own {
            if !rows.contains(at) {
                continue;
            }
            for y in [0i32, 8] {
                for x in [0i32, 8] {
                    let any = (y..y + 8).any(|line| {
                        (x..x + 8).any(|column| {
                            look.dots[line as usize][column as usize] != 0
                        })
                    });
                    if any {
                        marks.push(
                            look.cells[(y / 8 * 2 + x / 8) as usize].2,
                        );
                    }
                }
            }
        }
        if !marks.is_empty() {
            let unique: BTreeSet<i32> = marks.iter().copied().collect();
            let mut best = 0;
            let mut best_count = 0usize;
            for key in unique {
                let count = marks.iter().filter(|value| **value == key).count();
                if count > best_count {
                    best_count = count;
                    best = key;
                }
            }
            return best;
        }
    }
    0
}

fn ints(rows: Vec<Vec<Option<i32>>>) -> Vec<Vec<i32>> {
    rows.into_iter()
        .map(|row| row.into_iter().map(|value| value.unwrap_or(0)).collect())
        .collect()
}

fn painted(maps: &Rc<Maps>, spec: &PaintedSpec) -> Side {
    let mut columns = (COLUMNS - SCREEN) / 2;
    let (first, last) = match spec.first {
        None => {
            let (first, last) = match spec.last {
                LastSpec::Two(a, b) => (a, b),
                LastSpec::One(last) => (0, last),
            };
            columns = (MAP_SIDE - (last - first + 1)) / 2;
            (first, last)
        }
        Some(first) => (first, spec.last.int()),
    };
    let (top, rows) = match spec.rows {
        RowsSpec::Two(top, rows) => (top, rows),
        RowsSpec::One(rows) => (0, rows),
    };
    let mut side = Side::new(
        Rc::clone(maps),
        spec.places[0],
        vec![spec.layer],
        first,
        last,
        top,
        rows,
        columns,
    );
    let mut own: HashMap<(i32, i32), Rc<Look>> = HashMap::new();
    for row in 0..rows {
        for column in first..=last {
            own.insert(
                (column, row),
                side.look(spec.layer, column, top + row),
            );
        }
    }
    let mut picture: Vec<Vec<i32>> = Vec::with_capacity((rows * DOTS) as usize);
    for y in 0..rows * DOTS {
        let mut line = Vec::new();
        for column in first..=last {
            if let Some(look) = own.get(&(column, y / DOTS)) {
                line.extend_from_slice(&look.dots[(y % DOTS) as usize]);
            }
        }
        picture.push(line);
    }
    let colours = if spec.layer == 2 { 4 } else { 16 };
    let painted_sides = (spec.paint)(&side, &picture);
    let ats = [first - columns, last + 1];
    for (dots, at) in painted_sides.into_iter().zip(ats) {
        for row in 0..rows {
            let high = in_front(&own, row);
            for column in 0..columns {
                let mut look = vec![vec![0i32; DOTS as usize]; DOTS as usize];
                for line in 0..DOTS as usize {
                    let source_line = (row * DOTS) as usize + line;
                    if let Some(dots_line) = dots.get(source_line) {
                        let start = (column * DOTS) as usize;
                        if let Some(slice) = dots_line.get(start..start + DOTS as usize) {
                            look[line].copy_from_slice(slice);
                        }
                    }
                }
                for quarter in 0..4i32 {
                    let top_q = quarter / 2 * 8;
                    let left_q = quarter % 2 * 8;
                    let places: Vec<(i32, i32)> = (top_q..top_q + 8)
                        .flat_map(|y| (left_q..left_q + 8).map(move |x| (x, y)))
                        .collect();
                    side.one_palette(&mut look, &places, colours);
                }
                side.mended.insert(
                    (spec.layer, at + column, side.top + row),
                    Rc::new(Look {
                        dots: look,
                        cells: vec![(None, 0, high, 0, 0); 4],
                    }),
                );
            }
        }
    }
    side
}

fn quilted(
    sources: &[(u16, i32, i32, i32, i32, i32, i32)],
    layings: i64,
    first_seed: i64,
    opt: QuiltOpt,
) -> PaintFn {
    let sources = sources.to_vec();
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let colours = &side.colours;
        let apart = |one: i32, other: i32| -> i64 {
            colours_apart(
                colours.get(one as usize).copied().unwrap_or(0),
                colours.get(other as usize).copied().unwrap_or(0),
            )
        };
        let others: Vec<Source> = sources
            .iter()
            .map(|&(place, layer, x, end_x, y, end_y, at)| {
                let (_, whole) = whole_layer(&side.maps, place, layer);
                let rows: Vec<Vec<i32>> = whole
                    .get(y as usize..end_y as usize)
                    .unwrap_or(&[])
                    .to_vec();
                Source {
                    rows,
                    first: x,
                    end: end_x,
                    lower: -at,
                }
            })
            .collect();
        let wide = side.columns * DOTS;
        let there = picture.first().map_or(0, Vec::len) as i32;
        let line_fn: fn(&[Vec<Option<i32>>]) -> Vec<i32> = least_line;
        let mut best: Option<(f64, Vec<Vec<i32>>, Vec<Vec<i32>>)> = None;
        for chance in first_seed..first_seed + layings {
            let mut settings = opt;
            settings.chance = chance;
            let mut quilt = Quilt::new(
                picture,
                &apart,
                &line_fn,
                others.clone(),
                settings,
            );
            let laid = if side.goes_round_wider() {
                let rows = quilt.lay(there, 2 * wide, true, true);
                let cost = quilt.cost;
                let left: Vec<Vec<i32>> = ints(
                    rows.iter()
                        .map(|row| row.get(wide as usize..).unwrap_or(&[]).to_vec())
                        .collect(),
                );
                let right: Vec<Vec<i32>> = ints(
                    rows.iter()
                        .map(|row| row.get(..wide as usize).unwrap_or(&[]).to_vec())
                        .collect(),
                );
                (cost, left, right)
            } else {
                let rows1 = quilt.lay(there, wide, true, false);
                let rows2 = quilt.lay(-wide, wide, false, true);
                (quilt.cost, ints(rows2), ints(rows1))
            };
            if best.as_ref().is_none_or(|(cost, _, _)| laid.0 < *cost) {
                best = Some(laid);
            }
        }
        match best {
            Some((_, a, b)) => vec![a, b],
            None => vec![vec![], vec![]],
        }
    })
}

fn valley_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let colours = &side.colours;
        let apart = |one: i32, other: i32| -> i64 {
            colours_apart(
                colours.get(one as usize).copied().unwrap_or(0),
                colours.get(other as usize).copied().unwrap_or(0),
            )
        };
        let (_, clean) = whole_layer(&side.maps, 0x1CB, 1);
        let used: Vec<Vec<i32>> = clean
            .into_iter()
            .take(picture.len())
            .collect();
        let line_fn: fn(&[Vec<Option<i32>>]) -> Vec<i32> = least_line;
        vec![
            field_side_valley::beside(
                &used,
                true,
                side.columns * DOTS,
                &apart,
                line_fn,
            ),
            field_side_valley::beside(
                &used,
                false,
                side.columns * DOTS,
                &apart,
                line_fn,
            ),
        ]
    })
}

fn earth_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let colours = &side.colours;
        let apart = |one: i32, other: i32| -> i64 {
            colours_apart(
                colours.get(one as usize).copied().unwrap_or(0),
                colours.get(other as usize).copied().unwrap_or(0),
            )
        };
        let line_fn: fn(&[Vec<Option<i32>>]) -> Vec<i32> = least_line;
        vec![
            field_side_earth::beside(
                picture,
                true,
                side.columns * DOTS,
                &apart,
                &line_fn,
            ),
            field_side_earth::beside(
                picture,
                false,
                side.columns * DOTS,
                &apart,
                &line_fn,
            ),
        ]
    })
}

fn scattered_clustered() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let bright = |dot: i32| -> i64 {
            let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
            i64::from(colour & 31)
                + i64::from((colour >> 5) & 31)
                + i64::from((colour >> 10) & 31)
        };
        let wide = side.columns * DOTS;
        let rows = field_side_scatter::clustered(
            picture,
            2 * wide,
            bright,
            16,
            9,
            1,
        );
        let left: Vec<Vec<i32>> = rows
            .iter()
            .map(|row| row.get(wide as usize..).unwrap_or(&[]).to_vec())
            .collect();
        let right: Vec<Vec<i32>> = rows
            .iter()
            .map(|row| row.get(..wide as usize).unwrap_or(&[]).to_vec())
            .collect();
        vec![left, right]
    })
}

fn scattered_paint(
    apart: i32,
    room: i32,
    joined: f64,
    small: usize,
    chance_seed: i64,
) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let bright = |dot: i32| -> i64 {
            let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
            i64::from(colour & 31)
                + i64::from((colour >> 5) & 31)
                + i64::from((colour >> 10) & 31)
        };
        let wide = side.columns * DOTS;
        let rows = field_side_scatter::scattered(
            picture,
            2 * wide,
            bright,
            apart,
            room,
            joined,
            small,
            chance_seed,
        );
        let left: Vec<Vec<i32>> = rows
            .iter()
            .map(|row| row.get(wide as usize..).unwrap_or(&[]).to_vec())
            .collect();
        let right: Vec<Vec<i32>> = rows
            .iter()
            .map(|row| row.get(..wide as usize).unwrap_or(&[]).to_vec())
            .collect();
        vec![left, right]
    })
}

fn water_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let waves: Vec<Vec<i32>> = picture
            .iter()
            .map(|row| row.iter().map(|dot| *dot - WATER_FIRST).collect())
            .collect();
        [true, false]
            .into_iter()
            .map(|on_left| {
                field_side_water::beside(&waves, on_left, side.columns * DOTS)
                    .into_iter()
                    .map(|row| row.into_iter().map(|wave| wave + WATER_FIRST).collect())
                    .collect()
            })
            .collect()
    })
}

fn night_sky_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let mut sky = NightSky::new(
            picture,
            &side.colours,
            least_line,
            colours_apart,
        );
        vec![
            sky.beside(true, side.columns * DOTS, 3),
            sky.beside(false, side.columns * DOTS, 34),
        ]
    })
}

pub fn whole_layer(maps: &Rc<Maps>, place: u16, layer: i32) -> (Side, Vec<Vec<i32>>) {
    let side = Side::new(Rc::clone(maps), place, vec![layer], 0, 0, 0, 1, 0);
    let (columns, rows) = maps.size(side.layout, layer);
    let mut out = Vec::with_capacity((rows * DOTS) as usize);
    for y in 0..rows * DOTS {
        let mut line = Vec::new();
        for column in 0..columns {
            let look = side.look_of(
                layer,
                (i32::from(side.layout), column, y / DOTS),
            );
            line.extend_from_slice(&look.dots[(y % DOTS) as usize]);
        }
        out.push(line);
    }
    (side, out)
}

fn bridge_paint() -> PaintFn {
    Box::new(move |side: &Side, _picture: &[Vec<i32>]| {
        let (_, whole) = whole_layer(&side.maps, side.place, side.layers[0]);
        let (first, second) = field_side_bridge::bridge(&whole);
        vec![first, second]
    })
}

fn bridge_broken_paint() -> PaintFn {
    Box::new(move |side: &Side, _picture: &[Vec<i32>]| {
        let Some(shore) = field_side_sea::SIDES
            .iter()
            .find(|line| line.places.contains(&side.place))
        else {
            return vec![vec![], vec![]];
        };
        let mut laid = Side::new(
            Rc::clone(&side.maps),
            side.place,
            vec![0, 1],
            shore.first,
            shore.last,
            shore.top,
            shore.rows,
            shore.columns,
        );
        laid.lay(shore.fill, &patches_of(shore.patches));
        let mut rows: Vec<Vec<i32>> = Vec::new();
        for y in 0..16 * DOTS {
            let mut line = Vec::new();
            for column in field_side_bridge::SHORE.0..field_side_bridge::SHORE.1 {
                let look = laid.look(1, column, y / DOTS);
                line.extend_from_slice(&look.dots[(y % DOTS) as usize]);
            }
            rows.push(line);
        }
        let (_, whole) = whole_layer(&side.maps, side.place, side.layers[0]);
        let at = field_side_bridge::PLAIN * DOTS;
        let sea: Vec<Vec<i32>> = whole
            .iter()
            .skip((4 * DOTS) as usize)
            .take(DOTS as usize)
            .map(|row| {
                row.get(at as usize..(at + DOTS) as usize)
                    .unwrap_or(&[])
                    .to_vec()
            })
            .collect();
        field_side_bridge::broken(&whole, &sea, &rows)
    })
}

fn mist_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        vec![
            field_side_mist::beside(picture, true, side.columns * DOTS),
            field_side_mist::beside(picture, false, side.columns * DOTS),
        ]
    })
}

fn both_tips() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let wide = side.columns * DOTS;
        vec![
            field_side_shapes::tips(picture, true, wide, 0, 3.0, 10),
            field_side_shapes::tips(picture, false, wide, 0, 3.0, 10),
        ]
    })
}

fn both_earth_rim(last: i32) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let wide = side.columns * DOTS;
        vec![
            field_side_shapes::earth_rim(picture, true, wide, last, 128),
            field_side_shapes::earth_rim(picture, false, wide, last, 128),
        ]
    })
}

fn both_tower_shade(
    top: i32,
    storey: i32,
    dark: i32,
    rims: (i32, i32),
) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let wide = side.columns * DOTS;
        vec![
            field_side_shapes::tower_shade(
                picture, true, wide, top, storey, dark, rims,
            ),
            field_side_shapes::tower_shade(
                picture, false, wide, top, storey, dark, rims,
            ),
        ]
    })
}

fn rays_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let bright = |dot: i32| -> i64 {
            let colour = side.colours.get(dot as usize).copied().unwrap_or(0);
            i64::from(colour & 31)
                + i64::from((colour >> 5) & 31)
                + i64::from((colour >> 10) & 31)
        };
        let wide = side.columns * DOTS;
        vec![
            field_side_shapes::rays(picture, true, wide, (128, 126), bright),
            field_side_shapes::rays(picture, false, wide, (128, 126), bright),
        ]
    })
}

fn last_battle_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let dots: Vec<u8> = picture
            .iter()
            .flatten()
            .map(|dot| clamp(*dot, 0, 255) as u8)
            .collect();
        last_battle_sides::burst(&dots, side.columns * DOTS)
    })
}

fn omen_deck_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let of_moon = [65, 79];
        let of_haze = 58;
        let haze_from = 48usize;
        let mut rows = Vec::new();
        for on_left in [true, false] {
            let wide = side.columns * DOTS;
            let deck = field_side_shapes::tips(picture, on_left, wide, 84, 1.4, 10);
            let rim = field_side_shapes::earth_rim(picture, on_left, wide, 84, 128);
            let mut out = Vec::new();
            for (y, (deck_row, rim_row)) in deck.iter().zip(rim.iter()).enumerate() {
                let mut line = Vec::with_capacity(wide as usize);
                for (one, other) in deck_row.iter().zip(rim_row.iter()) {
                    let combined = if *one != 0 { *one } else { *other };
                    line.push(if y >= haze_from && of_moon.contains(&combined) {
                        of_haze
                    } else {
                        combined
                    });
                }
                out.push(line);
            }
            rows.push(out);
        }
        rows
    })
}

fn moonlit_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        vec![
            field_side_moonlight::beside(picture, true, side.columns * DOTS),
            field_side_moonlight::beside(picture, false, side.columns * DOTS),
        ]
    })
}

fn dead_trees_paint() -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        vec![
            field_side_gate::trees(picture, true, side.columns * DOTS),
            field_side_gate::trees(picture, false, side.columns * DOTS),
        ]
    })
}

fn tower_sky_paint(from_x: i32, down: i32) -> PaintFn {
    Box::new(move |side: &Side, picture: &[Vec<i32>]| {
        let lowest = 64i32;
        let (of, whole) = whole_layer(&side.maps, 0x01C, 1);
        let (_, low_whole) = whole_layer(&side.maps, 0x0B6, 1);
        let above: Vec<Vec<i32>> = low_whole
            .get((lowest - down).max(0) as usize..lowest as usize)
            .unwrap_or(&[])
            .to_vec();
        let mut like: HashMap<i32, i32> = HashMap::new();
        for dot in 64..128i32 {
            let target = of
                .colours
                .get(dot as usize)
                .copied()
                .unwrap_or(0);
            let mut best = 17i32;
            let mut best_apart = i64::MAX;
            for n in 17..32i32 {
                let colour = side
                    .colours
                    .get(n as usize)
                    .copied()
                    .unwrap_or(0);
                let apart = colours_apart(colour, target);
                if apart < best_apart {
                    best_apart = apart;
                    best = n;
                }
            }
            like.insert(dot, best);
        }
        let wide = side.columns * DOTS;
        let mut sky = NightSky::new(
            &whole,
            &side.colours,
            least_line,
            colours_apart,
        );
        let more = sky.beside(false, wide, 34);
        let mut rows: Vec<Vec<i32>> = Vec::new();
        for y in 0..picture.len() {
            let row = (y as i32 - down).max(0) as usize;
            let mapped = |line: &[i32]| -> Vec<i32> {
                line.iter()
                    .map(|dot| like.get(dot).copied().unwrap_or(*dot))
                    .collect()
            };
            let own: Vec<i32> = if (y as i32) < down {
                above.get(y).cloned().unwrap_or_default()
            } else {
                whole.get(row).map(|line| mapped(line)).unwrap_or_default()
            };
            let beside = more.get(row).map(|line| mapped(line)).unwrap_or_default();
            let line = if from_x != 0 {
                let mut combined = own
                    .get(from_x.max(0) as usize..)
                    .unwrap_or(&[])
                    .to_vec();
                combined.extend(beside);
                combined.truncate(wide.max(0) as usize);
                combined
            } else {
                beside
            };
            rows.push(line);
        }
        let left: Vec<Vec<i32>> = picture
            .iter()
            .map(|line| {
                let dot = line.first().copied().unwrap_or(0);
                vec![dot; wide.max(0) as usize]
            })
            .collect();
        vec![left, rows]
    })
}

fn quilted_default(opt: QuiltOpt) -> PaintFn {
    quilted(&[], 1, 1, opt)
}

#[allow(clippy::vec_init_then_push)]
pub fn painted_entries() -> Vec<PaintedSpec> {
    let make = |places: Vec<u16>,
                layer: i32,
                first: Option<i32>,
                last: LastSpec,
                rows: RowsSpec,
                paint: PaintFn| {
        PaintedSpec {
            places,
            layer,
            first,
            last,
            rows,
            paint,
        }
    };
    let clouds = || {
        quilted_default(QuiltOpt {
            piece: (48, 48),
            cut: 16,
            ..QuiltOpt::default()
        })
    };
    let high_clouds = || {
        quilted(
            &[],
            1,
            4,
            QuiltOpt {
                piece: (48, 48),
                cut: 16,
                ..QuiltOpt::default()
            },
        )
    };
    let lava_from = [
        (0x12A, 1, 580, 1024, 304, 640, 0),
        (0x12A, 1, 800, 960, 0, 300, 0),
        (0x12A, 1, 0, 100, 0, 300, 0),
        (0x1CA, 1, 0, 80, 0, 512, 0),
        (0x1CA, 1, 176, 256, 0, 512, 0),
    ];
    let make_lava = || {
        quilted(
            &lava_from,
            1,
            1,
            QuiltOpt {
                piece: (48, 48),
                cut: 16,
                moved: Some(60),
                goes_round: false,
                again: 6000,
                tries: 200,
                level: 112,
                ..QuiltOpt::default()
            },
        )
    };
    let make_lava_below = || {
        quilted(
            &lava_from[3..],
            1,
            1,
            QuiltOpt {
                piece: (48, 48),
                cut: 16,
                moved: Some(60),
                goes_round: false,
                again: 4000,
                tries: 200,
                level: 96,
                ..QuiltOpt::default()
            },
        )
    };
    let mut out = Vec::new();
    out.push(make(
        vec![
            0x0D1, 0x0D2, 0x0D3, 0x0E2, 0x0F1, 0x0F2, 0x0D6, 0x0D7, 0x0D8, 0x0DA,
            0x0DC, 0x158, 0x0D9, 0x0DD,
        ],
        2,
        None,
        LastSpec::One(31),
        RowsSpec::One(16),
        quilted(
            &[],
            1,
            1,
            QuiltOpt {
                piece: (112, 64),
                cut: 20,
                again: 1000,
                tries: 300,
                ..QuiltOpt::default()
            },
        ),
    ));
    out.push(make(
        vec![0x0B0, 0x1BE, 0x1BF],
        2,
        None,
        LastSpec::One(31),
        RowsSpec::One(16),
        scattered_paint(2, 8, 0.35, 40, 7),
    ));
    out.push(make(
        vec![0x0AD],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        quilted(
            &[],
            1,
            1,
            QuiltOpt {
                piece: (96, 96),
                cut: 30,
                ..QuiltOpt::default()
            },
        ),
    ));
    out.push(make(
        vec![0x020, 0x059, 0x087, 0x15D],
        1,
        None,
        LastSpec::One(field_side_bridge::KEPT - 1),
        RowsSpec::One(7),
        bridge_paint(),
    ));
    out.push(make(
        vec![0x085],
        1,
        None,
        LastSpec::Two(field_side_bridge::BROKEN.0, field_side_bridge::BROKEN.1),
        RowsSpec::One(16),
        bridge_broken_paint(),
    ));
    out.extend(field_side_halls::painted());
    for places in [
        vec![0x008, 0x055],
        vec![0x00A],
        vec![0x014],
        vec![0x024],
        vec![0x071],
        vec![0x0D0, 0x0E3],
        vec![0x110],
        vec![0x133, 0x15F],
        vec![0x1D2],
    ] {
        out.push(make(
            places,
            2,
            None,
            LastSpec::One(15),
            RowsSpec::One(16),
            scattered_clustered(),
        ));
    }
    out.push(make(
        vec![0x106, 0x107],
        2,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        quilted_default(QuiltOpt::default()),
    ));
    out.push(make(
        vec![0x1E1],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        quilted_default(QuiltOpt::default()),
    ));
    out.push(make(
        vec![0x1E1],
        2,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        quilted(
            &[],
            6,
            1,
            QuiltOpt {
                piece: (80, 56),
                cut: 24,
                again: 500,
                tries: 600,
                ..QuiltOpt::default()
            },
        ),
    ));
    out.push(make(
        vec![0x16E],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        clouds(),
    ));
    out.push(make(
        vec![0x1C1],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(32),
        clouds(),
    ));
    out.push(make(
        vec![0x0A5],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(18),
        moonlit_paint(),
    ));
    out.push(make(
        vec![0x0A5],
        2,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(39),
        dead_trees_paint(),
    ));
    out.push(make(
        vec![0x0B0, 0x1BE],
        1,
        Some(0),
        LastSpec::One(31),
        RowsSpec::One(18),
        moonlit_paint(),
    ));
    out.push(make(
        vec![0x105],
        1,
        Some(48),
        LastSpec::One(63),
        RowsSpec::Two(19, 21),
        make_lava(),
    ));
    out.push(make(
        vec![0x12D, 0x1CA],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(32),
        make_lava_below(),
    ));
    for places in [
        vec![0x1B0],
        vec![0x179],
    ] {
        out.push(make(
            places,
            1,
            None,
            LastSpec::One(15),
            RowsSpec::One(16),
            clouds(),
        ));
    }
    out.push(make(
        vec![0x16A],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        high_clouds(),
    ));
    out.push(make(
        vec![0x16B, 0x16C, 0x16D],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        high_clouds(),
    ));
    for places in [
        vec![0x15A],
        vec![0x15B],
        vec![0x15C, 0x15E, 0x1C8],
        vec![0x15D],
        vec![0x1C9],
        vec![0x1CB],
    ] {
        out.push(make(
            places,
            2,
            None,
            LastSpec::One(15),
            RowsSpec::One(16),
            both_tips(),
        ));
    }
    out.push(make(
        vec![0x18D],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        valley_paint(),
    ));
    out.push(make(
        vec![0x1CB],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        valley_paint(),
    ));
    out.push(make(
        vec![0x06B],
        0,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        omen_deck_paint(),
    ));
    out.push(make(
        vec![0x06B],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        earth_paint(),
    ));
    out.push(make(
        vec![0x06B],
        2,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        both_earth_rim(84),
    ));
    out.push(make(
        vec![0x1D8],
        1,
        None,
        LastSpec::One(15),
        RowsSpec::One(16),
        quilted_default(QuiltOpt::default()),
    ));
    out.push(make(
        vec![0x106, 0x107],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        mist_paint(),
    ));
    out.push(make(
        vec![0x1D3, 0x1A7],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        water_paint(),
    ));
    out.push(make(
        vec![0x1A6],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        water_paint(),
    ));
    out.push(make(
        vec![0x01C, 0x05A, 0x15B],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        night_sky_paint(),
    ));
    out.push(make(
        vec![0x01C, 0x05A, 0x15B],
        0,
        None,
        LastSpec::Two(0, 47),
        RowsSpec::One(64),
        both_tower_shade(16, 256, 111, (101, 100)),
    ));
    out.push(make(
        vec![0x1DF],
        0,
        Some(0),
        LastSpec::One(15),
        RowsSpec::Two(1, 14),
        last_battle_paint(),
    ));
    out.push(make(
        vec![0x04B],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        tower_sky_paint(112, 32),
    ));
    out.push(make(
        vec![0x0B6],
        1,
        Some(0),
        LastSpec::One(15),
        RowsSpec::One(16),
        tower_sky_paint(0, 64),
    ));
    out
}

const GOES: [u16; 4] = [0x0AD, 0x1A7, 0x1D3, 0x1DB];

fn all_sides(maps: &Rc<Maps>) -> HashMap<u16, Vec<Side>> {
    let mut sides = composed(maps);
    let specs = painted_entries();
    let mut of_layer_1: HashSet<u16> = HashSet::new();
    for spec in &specs {
        if spec.layer == 0 {
            for place in &spec.places {
                of_layer_1.insert(*place);
            }
        }
    }
    for place in 0..PLACES {
        let p = place as u16;
        let has = sides
            .get(&p)
            .and_then(|list| list.first())
            .is_some_and(|side| side.layers.contains(&0));
        let side = if of_layer_1.contains(&p) || has {
            None
        } else {
            of_one_colour(maps, place)
        };
        if let Some(side) = side {
            sides.entry(p).or_default().insert(0, side);
        }
    }
    let made: Vec<Side> = specs.iter().map(|spec| painted(maps, spec)).collect();
    for (spec, side) in specs.iter().zip(made) {
        let mut refs = Vec::new();
        for place in &spec.places {
            let existing = sides.get(place).cloned().unwrap_or_default();
            let others: Vec<Side> = existing
                .into_iter()
                .filter(|other| other.layers != vec![spec.layer])
                .map(|other| {
                    if other.top == side.top {
                        other.without(spec.layer)
                    } else {
                        other
                    }
                })
                .collect();
            refs.push((*place, others));
        }
        for (place, mut others) in refs {
            let entry = if spec.layer == 0 {
                let mut list = vec![side.clone()];
                list.append(&mut others);
                list
            } else {
                let mut list = others;
                list.push(side.clone());
                list
            };
            sides.insert(place, entry);
        }
    }
    sides
}

struct Written {
    tiles: Vec<u16>,
    tiles_at: HashMap<Vec<u16>, usize>,
    sets: Vec<Vec<u8>>,
    looks: Vec<Vec<u8>>,
    art: Vec<Vec<u8>>,
    over_art: Vec<Vec<u8>>,
    numbers: HashMap<Vec<usize>, usize>,
}

impl Written {
    fn new() -> Self {
        Self {
            tiles: Vec::new(),
            tiles_at: HashMap::new(),
            sets: Vec::new(),
            looks: Vec::new(),
            art: Vec::new(),
            over_art: Vec::new(),
            numbers: HashMap::new(),
        }
    }

    fn number_of(&mut self, sides: &[Side]) -> usize {
        let key: Vec<usize> = sides.iter().map(|side| side.id).collect();
        if let Some(number) = self.numbers.get(&key) {
            return *number;
        }
        let number = self.sets.len();
        self.numbers.insert(key, number);
        self.add(sides);
        number
    }

    fn map_tile(
        look: &Look,
        art: &mut HashMap<Vec<u8>, usize>,
        art_order: &mut Vec<Vec<u8>>,
        colours: i32,
    ) -> Vec<u8> {
        let mut cells = Vec::with_capacity(24);
        for (quarter, cell) in look.cells.iter().enumerate() {
            let (tile_opt, mut palette, high, across, down) = *cell;
            let tile = match tile_opt {
                Some(tile) => tile,
                None => {
                    let top = quarter as i32 / 2 * 8;
                    let left = quarter as i32 % 2 * 8;
                    let mut dots = Vec::with_capacity(64);
                    for y in top..top + 8 {
                        for x in left..left + 8 {
                            dots.push(look.dots[y as usize][x as usize]);
                        }
                    }
                    let max = dots.iter().copied().max().unwrap_or(0);
                    palette = max / colours;
                    let key: Vec<u8> = dots
                        .iter()
                        .map(|dot| (dot % colours) as u8)
                        .collect();
                    let index = match art.get(&key) {
                        Some(index) => *index,
                        None => {
                            let index = art_order.len();
                            art.insert(key.clone(), index);
                            art_order.push(key);
                            index
                        }
                    };
                    FIRST_TILE + index as i32
                }
            };
            let tile = u16::try_from(tile).unwrap_or(0);
            cells.extend_from_slice(&tile.to_le_bytes());
            cells.push(palette as u8);
            cells.push(high as u8);
            cells.push(across as u8);
            cells.push(down as u8);
        }
        cells
    }

    fn add(&mut self, sides: &[Side]) {
        let mut records: Vec<u8> = Vec::new();
        let mut looks_order: Vec<Vec<u8>> = Vec::new();
        let mut looks_index: HashMap<Vec<u8>, usize> = HashMap::new();
        let mut art_maps: [HashMap<Vec<u8>, usize>; 2] = [HashMap::new(), HashMap::new()];
        let mut art_orders: [Vec<Vec<u8>>; 2] = [Vec::new(), Vec::new()];
        for side in sides {
            for &layer in &side.layers {
                let mut numbers: Vec<u16> = Vec::new();
                for row in side.top..side.top + side.rows {
                    for column in side.beside() {
                        let source = side.source(column, row);
                        let mut mended = side.mended.get(&(layer, column, row)).cloned();
                        if mended.is_none()
                            && layer < 2
                            && source
                                .map(|src| side.set_of(src) != side.set)
                                .unwrap_or(false)
                        {
                            mended = Some(side.look(layer, column, row));
                        }
                        match mended {
                            None => {
                                let number = source
                                    .map(|src| side.number(layer, src))
                                    .unwrap_or(0);
                                numbers.push(number as u16);
                            }
                            Some(look) => {
                                let art_slot = usize::from(layer == 2);
                                let cells = Self::map_tile(
                                    &look,
                                    &mut art_maps[art_slot],
                                    &mut art_orders[art_slot],
                                    if layer == 2 { 4 } else { 16 },
                                );
                                let index = match looks_index.get(&cells) {
                                    Some(index) => *index,
                                    None => {
                                        let index = looks_order.len();
                                        looks_index.insert(cells.clone(), index);
                                        looks_order.push(cells);
                                        index
                                    }
                                };
                                numbers.push((SET_TILES + index as i32) as u16);
                            }
                        }
                    }
                }
                let block = numbers.clone();
                let offset = match self.tiles_at.get(&block) {
                    Some(offset) => *offset,
                    None => {
                        let offset = self.tiles.len();
                        self.tiles_at.insert(block, offset);
                        self.tiles.extend_from_slice(&numbers);
                        offset
                    }
                };
                records.push(layer as u8);
                records.push(side.first as u8);
                records.push(side.last as u8);
                records.push(side.columns as u8);
                records.push(side.top as u8);
                records.push(side.rows as u8);
                records.extend_from_slice(
                    &(u16::from(layer == 0 && GOES.contains(&side.place))).to_le_bytes(),
                );
                records.extend_from_slice(&(offset as u32).to_le_bytes());
            }
        }
        self.sets.push(records);
        self.looks.push(looks_order.into_iter().flatten().collect());
        self.art.push(art_orders[0].iter().flatten().copied().collect());
        self.over_art
            .push(art_orders[1].iter().flatten().copied().collect());
    }
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    if rom.version() != crate::convert::cartridge::Version::Us {
        return Ok(());
    }
    pack.share(&[
        "side_set_of_place",
        "side_sets",
        "side_sets.starts",
        "side_tiles",
        "side_looks",
        "side_looks.starts",
        "side_art",
        "side_art.starts",
        "side_over_art",
        "side_over_art.starts",
        "place_rooms",
        "place_rooms.starts",
    ]);
    let maps = Rc::new(Maps::new(rom)?);
    let mut written = Written::new();
    let without = field_side_rooms::without_sides();
    let all = all_sides(&maps);
    let sides: HashMap<u16, Vec<Side>> = all
        .into_iter()
        .filter(|(place, _)| !without.contains(place))
        .collect();
    pack.blocks("place_rooms", &field_side_rooms::records(PLACES)?)?;
    let mut set_of_place = Vec::with_capacity(PLACES);
    for place in 0..PLACES {
        let p = place as u16;
        set_of_place.push(
            match sides.get(&p) {
                Some(list) => written.number_of(list) as u16,
                None => 0xFFFF,
            },
        );
    }
    pack.numbers_u16("side_set_of_place", &set_of_place)?;
    pack.blocks("side_sets", &written.sets)?;
    pack.numbers_u16("side_tiles", &written.tiles)?;
    pack.blocks("side_looks", &written.looks)?;
    pack.blocks("side_art", &written.art)?;
    pack.blocks("side_over_art", &written.over_art)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_least_line_work_on_synthetic_costs() {
        assert_eq!(colours_apart(0, 0), 0);
        assert_eq!(colours_apart(31, 0), 31);
        assert_eq!(colours_apart(0x7FFF, 0), 93);
        let apart = vec![
            vec![Some(0), Some(5), Some(0)],
            vec![Some(4), Some(0), Some(4)],
        ];
        let cuts = least_line(&apart);
        assert_eq!(cuts.len(), 2);
        assert_eq!(cuts, vec![0, 1]);
        let patches = patches_of("1,2,3,-4,5,6,7; 8,9,10,11,12,13,14");
        assert_eq!(
            patches,
            vec![[1, 2, 3, -4, 5, 6, 7], [8, 9, 10, 11, 12, 13, 14]]
        );
    }
}
