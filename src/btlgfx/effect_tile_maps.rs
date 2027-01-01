//! `effect_tile_maps.c`: the pictures of a screen effect on layer 3, and its
//! colours. An effect's pictures are spread over the layer's map around the
//! place where the layer stands, with repeated or mirrored edges.

use crate::btlgfx::art::{
    BattleArt, EFFECT_MAP_CELLS, EFFECT_PICTURE_ROWS, EFFECT_ROUND_ROWS,
};
use crate::btlgfx::screen::EffectState;
use crate::data::cursor::parse_records;
use crate::data::format::BlockSet;
use crate::data::tables::battle_gfx::{
    EFFECT_NONE, EFFECT_PICTURE_SIDE, EffectPicture, EffectRecord,
};
use crate::video::lines::Cell;
use crate::video::picture::{SCREEN_LINES, SCREEN_WIDTH, VideoResources};

const EMPTY_TILE: u16 = 0xEE;
const QUARTER: usize = EFFECT_PICTURE_SIDE;
const CELL_DOTS: usize = 16;
const QUARTER_DOTS: usize = QUARTER * CELL_DOTS;
const MAP_COLUMNS: usize = EFFECT_MAP_CELLS as usize / 2;
const MAP_ROWS: usize = EFFECT_PICTURE_ROWS as usize / 2;
const QUARTERS: usize = 4;
const SIDE_LEFT: usize = 0;
const SIDE_RIGHT: usize = 1;
const SIDE_HEAD: usize = 2;
const SIDE_FOOT: usize = 3;
const SIDES: usize = 4;
const AS_IT_IS: u8 = 0;
const WITH_NOTHING: u8 = 1;
const REPEATED: u8 = 2;
const MIRRORED: u8 = 3;
const REACHES_UP: u8 = 1;
const REACHES_DOWN: u8 = 2;
const REACHES_ALL: u8 = 4;
const MAP_NONE: u8 = 0xFF;

/// `BattleGfxLoadEffectColours`: loads the effect's colours, two sets of
/// three: 25 to 27 and 29 to 31.
pub fn battle_gfx_load_effect_colours(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    colour_sets: &[u8; 2],
    effect_colours: &[[u16; 3]],
) {
    const PALETTE: usize = 4;
    const COLOURS: usize = 3;
    const EFFECT_COLOURS_FIRST: usize = 24;
    for (n, &set) in colour_sets.iter().enumerate() {
        if set == EFFECT_NONE {
            continue;
        }
        let Some(colours) = effect_colours.get(usize::from(set)) else {
            continue;
        };
        for colour in 0..COLOURS {
            let number = EFFECT_COLOURS_FIRST + n * PALETTE + 1 + colour;
            if let Some(&value) = colours.get(colour) {
                screen_colours[number] = value;
                shown_colours[number] = value;
            }
        }
    }
}

/// The current spread of the effect's picture over the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpreadState {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub foot: i32,
    pub effect: u16,
    pub maps: [u8; QUARTERS],
    pub sides: u8,
    pub is_spread: bool,
    pub round_is_spread: bool,
}

impl Default for SpreadState {
    fn default() -> Self {
        Self {
            left: 0,
            right: 0,
            top: 0,
            foot: 0,
            effect: 0,
            maps: [0; QUARTERS],
            sides: 0,
            is_spread: false,
            round_is_spread: false,
        }
    }
}

/// The state and tables that laying out and running effect maps needs.
pub struct EffectTileMapsContext<'a> {
    pub resources: &'a mut VideoResources,
    pub art: BattleArt,
    pub effect: &'a mut EffectState,
    pub effect_records: &'a [EffectRecord],
    pub effect_maps: &'a BlockSet<'a>,
    pub effect_side_maps: &'a BlockSet<'a>,
    pub spread: &'a mut SpreadState,
    pub margin: i32,
}

fn parse_picture(block: &[u8], index: usize) -> Option<EffectPicture> {
    const CELLS: usize = QUARTER * QUARTER;
    let size = CELLS * Cell::SIZE;
    let start = index.checked_mul(size)?;
    let end = start.checked_add(size)?;
    let cells = parse_records::<Cell>(block.get(start..end)?).ok()?;
    if cells.len() != CELLS {
        return None;
    }
    let mut picture = [[Cell::default(); QUARTER]; QUARTER];
    for (n, cell) in cells.into_iter().enumerate() {
        picture[n / QUARTER][n % QUARTER] = cell;
    }
    Some(picture)
}

fn effect_picture(context: &EffectTileMapsContext<'_>, effect: usize, map: usize) -> Option<EffectPicture> {
    let block = context.effect_maps.get(effect)?;
    parse_picture(block, map)
}

fn effect_sides(context: &EffectTileMapsContext<'_>, effect: usize) -> usize {
    let count = usize::from(context.effect_records.get(effect).map_or(0, |record| record.maps));
    if count == 0 {
        return 0;
    }
    let Some(block) = context.effect_side_maps.get(effect) else {
        return 0;
    };
    let size = QUARTER * QUARTER * Cell::SIZE;
    block.len() / (size * count)
}

fn effect_side_picture(
    context: &EffectTileMapsContext<'_>,
    effect: usize,
    n: usize,
    side: usize,
) -> Option<EffectPicture> {
    let sides = effect_sides(context, effect);
    if sides == 0 {
        return None;
    }
    let index = n.checked_mul(sides)?.checked_add(side)?;
    let block = context.effect_side_maps.get(effect)?;
    parse_picture(block, index)
}

/// `BattleGfxClearEffectMaps`: leaves all four quarters empty.
pub fn battle_gfx_clear_effect_maps(context: &mut EffectTileMapsContext<'_>) {
    context.effect.shown_map = [MAP_NONE; QUARTERS];
    context.resources.map_fill(
        context.art.effect_layer_map,
        0,
        0,
        EFFECT_MAP_CELLS as u32,
        EFFECT_PICTURE_ROWS,
        Cell {
            tile: EMPTY_TILE,
            ..Cell::default()
        },
    );
    context.spread.is_spread = false;
}

/// `BattleGfxShowEffectMap`: puts a picture into its quarter.
pub fn battle_gfx_show_effect_map(context: &mut EffectTileMapsContext<'_>) {
    let maps = context
        .effect_records
        .get(usize::from(context.effect.number))
        .map_or(0, |record| record.maps);
    let there = u16::from(context.effect.map) < maps;
    let quarter = usize::from(context.effect.map_quarter) % QUARTERS;
    if let Some(slot) = context.effect.shown_map.get_mut(quarter) {
        *slot = if there { context.effect.map } else { MAP_NONE };
    }
    context.effect.map_quarter = 0;
    context.effect.map_waits = false;
}

const REACHES: [u8; 0x84] = {
    let mut reaches = [0u8; 0x84];
    reaches[0x00] = REACHES_ALL;
    reaches[0x02] = REACHES_ALL;
    reaches[0x06] = REACHES_UP;
    reaches[0x17] = REACHES_UP | REACHES_DOWN;
    reaches[0x1C] = REACHES_ALL;
    reaches[0x1D] = REACHES_UP;
    reaches[0x22] = REACHES_ALL;
    reaches[0x23] = REACHES_ALL;
    reaches[0x2B] = REACHES_ALL;
    reaches[0x31] = REACHES_UP | REACHES_DOWN;
    reaches[0x35] = REACHES_UP;
    reaches[0x36] = REACHES_UP;
    reaches[0x3A] = REACHES_ALL;
    reaches[0x3C] = REACHES_UP;
    reaches[0x3E] = REACHES_ALL;
    reaches[0x3F] = REACHES_ALL;
    reaches[0x45] = REACHES_UP;
    reaches[0x48] = REACHES_ALL;
    reaches[0x5B] = REACHES_UP;
    reaches[0x5F] = REACHES_UP;
    reaches[0x61] = REACHES_UP | REACHES_DOWN;
    reaches[0x63] = REACHES_UP;
    reaches[0x66] = REACHES_ALL;
    reaches[0x67] = REACHES_DOWN;
    reaches[0x6A] = REACHES_ALL;
    reaches[0x70] = REACHES_ALL;
    reaches[0x73] = REACHES_UP;
    reaches[0x77] = REACHES_ALL;
    reaches[0x83] = REACHES_UP;
    reaches
};

fn reach_of(effect: usize) -> u8 {
    REACHES.get(effect).copied().unwrap_or(0)
}

#[derive(Clone, Copy, Debug)]
struct Look {
    picture: Option<EffectPicture>,
    map: u8,
    rows: usize,
    touches: [bool; SIDES],
    field: bool,
    goes_on: [bool; SIDES],
    only_mirrored: bool,
    edges: [[bool; QUARTER_DOTS]; SIDES],
}

impl Default for Look {
    fn default() -> Self {
        Self {
            picture: None,
            map: 0,
            rows: QUARTER,
            touches: [false; SIDES],
            field: false,
            goes_on: [false; SIDES],
            only_mirrored: false,
            edges: [[false; QUARTER_DOTS]; SIDES],
        }
    }
}

fn row_is_empty(shown: &EffectPicture, row: usize) -> bool {
    shown
        .get(row)
        .is_some_and(|line| line.iter().take(QUARTER).all(|cell| cell.tile == EMPTY_TILE))
}

fn tile_of(cell: Cell, right: usize, lower: usize) -> u16 {
    let across = if cell.hflip != 0 { 1 - right } else { right } as u16;
    let down = if cell.vflip != 0 { 1 - lower } else { lower } as u16;
    cell.tile.wrapping_add(across).wrapping_add(16u16.wrapping_mul(down))
}

fn has_dot(
    context: &EffectTileMapsContext<'_>,
    shown: &EffectPicture,
    x: usize,
    y: usize,
) -> bool {
    let cell = shown
        .get(y / CELL_DOTS)
        .and_then(|line| line.get(x / CELL_DOTS))
        .copied()
        .unwrap_or_default();
    let column = x % 8;
    let row = y % 8;
    let tile_number = tile_of(cell, (x / 8) % 2, (y / 8) % 2);
    let Some(tile) = context
        .resources
        .tile(context.art.effect_layer_tiles, u32::from(tile_number))
    else {
        return false;
    };
    let row_at = if cell.vflip != 0 { 7 - row } else { row };
    let col_at = if cell.hflip != 0 { 7 - column } else { column };
    tile.dots[row_at][col_at] != 0
}

fn look_at_edge(
    context: &EffectTileMapsContext<'_>,
    look: &mut Look,
    side: usize,
    length: usize,
    last: usize,
) {
    for n in 0..length {
        let dot = if side == SIDE_LEFT || side == SIDE_RIGHT {
            look.picture
                .as_ref()
                .is_some_and(|pic| has_dot(context, pic, last, n))
        } else {
            look.picture
                .as_ref()
                .is_some_and(|pic| has_dot(context, pic, n, last))
        };
        if let Some(row) = look.edges.get_mut(side).and_then(|edge| edge.get_mut(n)) {
            *row = dot;
        }
        look.touches[side] |= dot;
    }
}

fn look_at(
    context: &EffectTileMapsContext<'_>,
    map: u8,
) -> Look {
    const ROWS_TO_FOOT: usize = 15;
    const ROWS_OF_RING: usize = 14;
    let effect = usize::from(context.effect.number);
    let reach = reach_of(effect);
    let all = reach & REACHES_ALL != 0;
    let mut rows = QUARTER;
    let mut look = Look {
        map,
        rows: QUARTER,
        ..Look::default()
    };
    if map == MAP_NONE {
        return look;
    }
    look.picture = effect_picture(context, effect, usize::from(map));
    let Some(picture) = look.picture.as_ref() else {
        return look;
    };
    while !all && rows > 0 && row_is_empty(picture, rows - 1) {
        rows -= 1;
    }
    look_at_edge(context, &mut look, SIDE_LEFT, QUARTER_DOTS, 0);
    look_at_edge(context, &mut look, SIDE_RIGHT, QUARTER_DOTS, QUARTER_DOTS - 1);
    if rows != ROWS_OF_RING {
        look_at_edge(context, &mut look, SIDE_HEAD, QUARTER_DOTS, 0);
    }
    if rows >= ROWS_TO_FOOT {
        look.rows = rows;
        look_at_edge(
            context,
            &mut look,
            SIDE_FOOT,
            QUARTER_DOTS,
            rows * CELL_DOTS - 1,
        );
    }
    look.field = all
        || (look.touches[SIDE_LEFT]
            && look.touches[SIDE_RIGHT]
            && (look.touches[SIDE_HEAD] || look.touches[SIDE_FOOT]));
    look.only_mirrored = all
        && context
            .effect_records
            .get(effect)
            .is_some_and(|record| record.maps > 1);
    for side in 0..SIDES {
        look.goes_on[side] = all || (look.field && look.touches[side]);
    }
    look.goes_on[SIDE_HEAD] |= reach & REACHES_UP != 0;
    look.goes_on[SIDE_FOOT] |= reach & REACHES_DOWN != 0;
    look
}

fn join(own: &Look, next: &Look, side: usize) -> bool {
    let other = side ^ 1;
    if (side == SIDE_FOOT && own.rows != QUARTER)
        || (side == SIDE_HEAD && next.rows != QUARTER)
    {
        return false;
    }
    let here = &own.edges[side];
    let there = &next.edges[other];
    let mut either = 0u32;
    let mut both = 0u32;
    for n in 0..QUARTER_DOTS {
        let one = here.get(n).copied().unwrap_or(false);
        let two = there.get(n).copied().unwrap_or(false);
        if one || two {
            either += 1;
        }
        if one && two {
            both += 1;
        }
    }
    either != 0 && 2 * both >= either
}

fn goes_on(own: &Look, next: &Look, side: usize) -> u8 {
    if own.map == next.map {
        return AS_IT_IS;
    }
    if !own.goes_on[side] {
        return if next.field { WITH_NOTHING } else { AS_IT_IS };
    }
    if join(own, next, side) {
        return AS_IT_IS;
    }
    if own.only_mirrored {
        return MIRRORED;
    }
    if own.edges[side] == own.edges[side ^ 1] {
        REPEATED
    } else {
        MIRRORED
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    looks: [Look; QUARTERS],
    past: [[u8; 2]; SIDES],
}

fn quarter_of(cell: i32) -> i32 {
    cell >> 4
}

fn look_in(layout: &Layout, across: i32, down: i32) -> &Look {
    let index = ((down & 1) * 2 + (across & 1)) as usize;
    &layout.looks[index % QUARTERS]
}

fn lay_out(
    context: &EffectTileMapsContext<'_>,
    layout: &mut Layout,
    now: &SpreadState,
) {
    let left = quarter_of(now.left);
    let right = quarter_of(now.right);
    let top = quarter_of(now.top);
    let foot = quarter_of(now.foot);
    for n in 0..QUARTERS {
        layout.looks[n] = look_at(context, now.maps[n]);
    }
    for n in 0..2i32 {
        layout.past[SIDE_LEFT][n as usize] =
            goes_on(look_in(layout, left, n), look_in(layout, left - 1, n), SIDE_LEFT);
        layout.past[SIDE_RIGHT][n as usize] =
            goes_on(look_in(layout, right, n), look_in(layout, right + 1, n), SIDE_RIGHT);
        layout.past[SIDE_HEAD][n as usize] =
            goes_on(look_in(layout, n, top), look_in(layout, n, top - 1), SIDE_HEAD);
        layout.past[SIDE_FOOT][n as usize] =
            goes_on(look_in(layout, n, foot), look_in(layout, n, foot + 1), SIDE_FOOT);
    }
}

#[derive(Clone, Copy, Debug)]
struct Source {
    cell: usize,
    turned: bool,
}

fn as_it_is(cell: i32) -> Source {
    Source {
        cell: (cell & (QUARTER as i32 - 1)) as usize,
        turned: false,
    }
}

fn gone_on(cell: i32, quarter: i32, size: usize, how: u8) -> Source {
    let size_i = size as i32;
    let round = if how == MIRRORED { 2 * size_i } else { size_i };
    let mut within = (cell - quarter * QUARTER as i32) % round;
    if within < 0 {
        within += round;
    }
    if within >= size_i {
        Source {
            cell: (round - 1 - within) as usize,
            turned: true,
        }
    } else {
        Source {
            cell: within as usize,
            turned: false,
        }
    }
}

fn cell_of(
    layout: &Layout,
    now: &SpreadState,
    x: i32,
    y: i32,
    comes_round: bool,
) -> Cell {
    let empty = Cell {
        tile: EMPTY_TILE,
        ..Cell::default()
    };
    let left = quarter_of(x) < quarter_of(now.left);
    let right = quarter_of(x) > quarter_of(now.right);
    let above = quarter_of(y) < quarter_of(now.top);
    let mut below = quarter_of(y) > quarter_of(now.foot);
    let side = if left { SIDE_LEFT } else { SIDE_RIGHT };
    let end = if above { SIDE_HEAD } else { SIDE_FOOT };
    let near_x = quarter_of(if left {
        now.left
    } else if right {
        now.right
    } else {
        x
    });
    let near_y = quarter_of(if above {
        now.top
    } else if below {
        now.foot
    } else {
        y
    });
    let mut across = if left || right {
        layout.past[side][(near_y & 1) as usize]
    } else {
        AS_IT_IS
    };
    let mut down = AS_IT_IS;
    let column = if across == AS_IT_IS {
        quarter_of(x)
    } else {
        near_x
    };
    let mut look = look_in(layout, column, near_y);
    if y > now.foot
        && quarter_of(y) == quarter_of(now.foot)
        && (y & (QUARTER as i32 - 1)) as usize >= look.rows
        && layout.past[SIDE_FOOT][(column & 1) as usize] >= REPEATED
    {
        below = true;
    }
    if above || below {
        down = layout.past[end][(column & 1) as usize];
    }
    if (above || below) && down == AS_IT_IS && (left || right) {
        across = layout.past[side][(quarter_of(y) & 1) as usize];
    }
    if across == WITH_NOTHING || down == WITH_NOTHING {
        return empty;
    }
    let column = if across == AS_IT_IS {
        quarter_of(x)
    } else {
        near_x
    };
    look = look_in(
        layout,
        column,
        if down == AS_IT_IS {
            quarter_of(y)
        } else {
            near_y
        },
    );
    let Some(picture) = look.picture.as_ref() else {
        return empty;
    };
    if !look.field && (left || right) && !comes_round {
        return empty;
    }
    let from_x = if across == AS_IT_IS {
        as_it_is(x)
    } else {
        gone_on(x, near_x, QUARTER, across)
    };
    let from_y = if down == AS_IT_IS {
        as_it_is(y)
    } else {
        gone_on(y, near_y, look.rows, down)
    };
    let Some(mut cell) = picture
        .get(from_y.cell)
        .and_then(|line| line.get(from_x.cell))
        .copied()
    else {
        return empty;
    };
    if from_x.turned {
        cell.hflip ^= 1;
    }
    if from_y.turned {
        cell.vflip ^= 1;
    }
    cell
}

fn side_cell_of(
    context: &EffectTileMapsContext<'_>,
    layout: &Layout,
    now: &SpreadState,
    x: i32,
    y: i32,
) -> Cell {
    let empty = Cell {
        tile: EMPTY_TILE,
        ..Cell::default()
    };
    let above = quarter_of(y) < quarter_of(now.top);
    let below = quarter_of(y) > quarter_of(now.foot);
    let near_y = quarter_of(if above {
        now.top
    } else if below {
        now.foot
    } else {
        y
    });
    let number = quarter_of(x);
    let column = if look_in(layout, quarter_of(now.left), near_y)
        .picture
        .is_some()
    {
        quarter_of(now.left)
    } else {
        quarter_of(now.right)
    };
    let mut look = *look_in(layout, column, near_y);
    let mut picture = look.picture;
    let down = if above || below {
        layout.past[if above { SIDE_HEAD } else { SIDE_FOOT }][(column & 1) as usize]
    } else {
        AS_IT_IS
    };
    let mut from = as_it_is(y);
    if picture.is_none() || down == WITH_NOTHING {
        return empty;
    }
    if down != AS_IT_IS {
        from = gone_on(y, near_y, look.rows, down);
    } else if above || below {
        look = *look_in(layout, column, quarter_of(y));
        picture = look.picture;
    }
    let Some(mut picture) = picture else {
        return empty;
    };
    if number != 0 {
        let side = if number < 0 {
            0
        } else if now.sides > 1 {
            1 + (number as usize - 1) % (now.sides as usize - 1)
        } else {
            0
        };
        let Some(side_picture) =
            effect_side_picture(context, usize::from(now.effect), usize::from(look.map), side)
        else {
            return empty;
        };
        picture = side_picture;
    }
    let Some(mut cell) = picture
        .get(from.cell)
        .and_then(|line| line.get((x & (QUARTER as i32 - 1)) as usize))
        .copied()
    else {
        return empty;
    };
    if from.turned {
        cell.vflip ^= 1;
    }
    cell
}

fn put_cell(
    context: &mut EffectTileMapsContext<'_>,
    column: usize,
    row: usize,
    cell: Cell,
) {
    for part in 0..4usize {
        let x = (2 * column + part % 2) as u32;
        let y = (2 * row + part / 2) as u32;
        if let Some(place) = context.resources.map_at(context.art.effect_layer_map, x, y) {
            *place = cell;
            place.tile = tile_of(cell, part % 2, part / 2);
        }
    }
}

fn same_spread(one: &SpreadState, other: &SpreadState) -> bool {
    one.left == other.left
        && one.right == other.right
        && one.top == other.top
        && one.foot == other.foot
        && one.effect == other.effect
        && one.sides == other.sides
        && one.maps == other.maps
}

/// `BattleGfxSpreadEffectPicture`: lays the effect's picture out over layer
/// 3's map, round the place where the layer stands.
pub fn battle_gfx_spread_effect_picture(
    context: &mut EffectTileMapsContext<'_>,
    across: i32,
    down: i32,
    comes_round: bool,
) {
    let mut now = SpreadState {
        left: across >> 4,
        right: (across + SCREEN_WIDTH as i32 - 1) >> 4,
        top: (down + 1) >> 4,
        foot: (down + SCREEN_LINES as i32) >> 4,
        effect: context.effect.number,
        maps: context.effect.shown_map,
        ..SpreadState::default()
    };
    let first_x = now.left + QUARTER as i32 / 2 - MAP_COLUMNS as i32 / 2;
    let first_y = now.top + QUARTER as i32 / 2 - 1 - MAP_ROWS as i32 / 2;
    if context.margin > 0 && !comes_round {
        now.sides = effect_sides(context, usize::from(now.effect)) as u8;
    }
    if context.spread.is_spread
        && (context.spread.round_is_spread || !comes_round)
        && same_spread(&now, context.spread)
    {
        return;
    }
    let mut layout = Layout::default();
    lay_out(context, &mut layout, &now);
    for y in first_y..first_y + MAP_ROWS as i32 {
        for x in first_x..first_x + MAP_COLUMNS as i32 {
            let column = (x as u32 as usize) & (MAP_COLUMNS - 1);
            let row = (y as u32 as usize) & (MAP_ROWS - 1);
            let cell = if now.sides != 0 {
                side_cell_of(context, &layout, &now, x, y)
            } else {
                cell_of(&layout, &now, x, y, false)
            };
            put_cell(context, column, row, cell);
            if comes_round {
                let round_cell = cell_of(&layout, &now, x, y, true);
                put_cell(context, column, EFFECT_ROUND_ROWS as usize / 2 + row, round_cell);
            }
        }
    }
    context
        .resources
        .map_changed(context.art.effect_layer_map, 0, EFFECT_PICTURE_ROWS);
    if comes_round {
        context.resources.map_changed(
            context.art.effect_layer_map,
            EFFECT_ROUND_ROWS,
            EFFECT_PICTURE_ROWS,
        );
    }
    *context.spread = now;
    context.spread.is_spread = true;
    context.spread.round_is_spread = comes_round;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::art::BattleArt;
    use crate::data::tables::battle_gfx::EffectRecord;
    use crate::video::lines::Tile;

    fn picture_block(cells: &[Cell]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for cell in cells {
            bytes.extend_from_slice(&cell.tile.to_le_bytes());
            bytes.push(cell.palette);
            bytes.push(cell.priority);
            bytes.push(cell.hflip);
            bytes.push(cell.vflip);
        }
        bytes
    }

    #[test]
    fn effect_colours_maps_and_spread_work() {
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let sets = vec![[10u16, 11, 12], [20, 21, 22]];
        battle_gfx_load_effect_colours(&mut screen, &mut shown, &[0, 1], &sets);
        assert_eq!(&screen[25..28], &[10, 11, 12]);
        assert_eq!(&screen[29..32], &[20, 21, 22]);

        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let cells = vec![Cell {
            tile: 1,
            palette: 0,
            priority: 0,
            hflip: 0,
            vflip: 0,
        }; 256];
        let bytes = picture_block(&cells);
        let starts = vec![0u32, bytes.len() as u32];
        let maps = BlockSet::from_parts(starts.clone(), &bytes);
        let side_bytes: Vec<u8> = Vec::new();
        let side_starts = vec![0u32];
        let side = BlockSet::from_parts(side_starts, &side_bytes);
        let records = vec![EffectRecord {
            maps: 1,
            ..EffectRecord::default()
        }];
        let mut effect = EffectState {
            number: 0,
            shown_map: [0, 0, 0, 0],
            ..EffectState::default()
        };
        let mut spread = SpreadState::default();
        let mut context = EffectTileMapsContext {
            resources: &mut resources,
            art,
            effect: &mut effect,
            effect_records: &records,
            effect_maps: &maps,
            effect_side_maps: &side,
            spread: &mut spread,
            margin: 0,
        };
        battle_gfx_clear_effect_maps(&mut context);
        assert_eq!(context.effect.shown_map, [0xFF; 4]);
        context.effect.map = 0;
        context.effect.map_quarter = 2;
        context.effect.map_waits = true;
        battle_gfx_show_effect_map(&mut context);
        assert_eq!(context.effect.shown_map[2], 0);
        assert!(!context.effect.map_waits);
        context.effect.shown_map = [0; 4];
        battle_gfx_spread_effect_picture(&mut context, 0, 0, false);
        assert!(context.spread.is_spread);
        let cell = context
            .resources
            .map_cell(context.art.effect_layer_map, 0, 0)
            .unwrap_or_default();
        assert_ne!(cell.tile, EMPTY_TILE);
        let _ = Tile::default();
    }
}
