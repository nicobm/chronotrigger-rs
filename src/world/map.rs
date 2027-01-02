//! `map_load.c`, `map_draw.c`, `map_scroll.c`, `map_lookups.c`,
//! `engine_start.c`, `map_keep.c` and `tile_upload.c`: the world's tile sets,
//! maps, layers, places and what stays across another screen.

use crate::data::cursor::parse_records;
use crate::data::tables::world::{
    WorldRecord, DOT_PATTERNS, NO_WORLD_STEP, WORLD_MOST_EVENTS, WORLD_MOST_EXITS,
    WORLD_MOST_MARKS, WORLDS,
};
use crate::data::tables::Cell;
use crate::system::game::{FIRST_WORLD, Game, PARTY};
use crate::video::lines::Tile;
use crate::video::picture::{
    TileSetId, VideoResources, LAYER_1, LAYER_3, SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES,
};
use crate::world::context::WorldCtx;
use crate::world::geometry::{world_way_across, world_way_down, world_wrap_x, world_wrap_y};
use crate::world::types::*;

const GROUND_TILES: u32 = 1024;
const LAYER_3_TILES: u32 = 256;
const SPRITE_TILES: u32 = 512;
const TEXT_COLOURS: usize = 128;
const TEXT_COLOURS_VALUE: [u16; 4] = [0x0000, 0x14A5, 0x294A, 0x6B5A];
const SQUARE: usize = 32;

pub(crate) fn block_bytes<'a>(
    set: Option<&'a crate::data::format::BlockSet<'a>>,
    number: usize,
) -> Option<&'a [u8]> {
    set.and_then(|set| set.get(number))
}

pub(crate) fn bytes_u16(bytes: &[u8], start: usize, count: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let at = start.saturating_add(index * 2);
        match (bytes.get(at), bytes.get(at + 1)) {
            (Some(low), Some(high)) => out.push(u16::from_le_bytes([*low, *high])),
            _ => break,
        }
    }
    out
}

pub(crate) fn colour_line(
    tables: &crate::world::tables::WorldTables<'_>,
    number: u8,
    line: usize,
) -> Vec<u16> {
    let Some(bytes) = block_bytes(tables.world_colour_blocks, usize::from(number)) else {
        return Vec::new();
    };
    bytes_u16(bytes, line * LINE_COLOURS * 2, LINE_COLOURS)
}

/// `WorldPlaceLeader`.
pub fn world_place_leader(ctx: &mut WorldCtx<'_, '_>) {
    ctx.game.travel.walkers[0] = crate::system::game::Spot {
        x: u16::from(ctx.game.arrival.x) * 8,
        y: u16::from(ctx.game.arrival.y) * 8,
    };
}

/// `WorldPlacePicture`: places the picture so that the leader is in its middle.
pub fn world_place_picture(ctx: &mut WorldCtx<'_, '_>) {
    const MIDDLE_COLUMN: i32 = 16;
    const MIDDLE_ROW: i32 = 14;
    for layer in 0..2 {
        ctx.world.world_map.layers[layer].x =
            world_wrap_x((i32::from(ctx.game.arrival.x) - MIDDLE_COLUMN) * 8) as u16;
        ctx.world.world_map.layers[layer].y =
            world_wrap_y((i32::from(ctx.game.arrival.y) - MIDDLE_ROW) * 8) as u16;
    }
}

/// `WorldPutBlock`: puts up to `count` tiles of a block into a set from
/// `first` on.
pub fn world_put_block(
    ctx: &mut WorldCtx<'_, '_>,
    set: TileSetId,
    first: u32,
    blocks: Option<&crate::data::format::BlockSet<'_>>,
    number: usize,
    count: u32,
) {
    let Some(bytes) = block_bytes(blocks, number) else {
        return;
    };
    let there = (bytes.len() / Tile::SIZE) as u32;
    let mut count = count.min(there);
    let Some(set_count) = ctx.resources.tile_set(set).map(|s| s.count) else {
        return;
    };
    if first >= set_count || count == 0 {
        return;
    }
    count = count.min(set_count - first);
    let byte_count = (count as usize).saturating_mul(Tile::SIZE);
    let Some(slice) = bytes.get(..byte_count) else {
        return;
    };
    if let Ok(tiles) = parse_records::<Tile>(slice) {
        ctx.resources.tiles_write(set, first, &tiles);
    }
}

/// `WorldLoadParty`: loads the members' tiles and colours.
pub fn world_load_party(ctx: &mut WorldCtx<'_, '_>) {
    const EXTRA_TILES: usize = 224;
    const TILE_LINE: usize = 16;
    const FIRST_LINE: usize = 12;
    let Some(bytes) = block_bytes(ctx.tables.world_sprite_blocks, BLOCK_CHARACTERS) else {
        return;
    };
    let Ok(tiles) = parse_records::<Tile>(bytes) else {
        return;
    };
    let colours_block = block_bytes(ctx.tables.world_colour_blocks, COLOURS_OF_CHARACTERS);
    for member in 0..PARTY {
        if !crate::system::game::member_there(ctx.game, member) {
            continue;
        }
        let character = usize::from(ctx.game.march.get(member).copied().unwrap_or(0));
        let first = PARTY_TILES as usize + PARTY_MEMBER_TILES * member;
        let src = PARTY_MEMBER_TILES * character;
        if let Some(block) = tiles.get(src..src + PARTY_MEMBER_TILES) {
            ctx.resources
                .tiles_write(ctx.world.world_sprite_tiles, first as u32, block);
        }
        for row in 0..2 {
            let src = EXTRA_TILES + 2 * character + TILE_LINE * row;
            let dst = PARTY_EXTRA_TILES + (2 * member + TILE_LINE * row) as u32;
            if let Some(block) = tiles.get(src..src + 2) {
                ctx.resources
                    .tiles_write(ctx.world.world_sprite_tiles, dst, block);
            }
        }
        if let Some(block) = colours_block {
            let colours = bytes_u16(block, character * LINE_COLOURS * 2, LINE_COLOURS / 2);
            for (n, colour) in colours.into_iter().enumerate() {
                let to = (FIRST_LINE + member) * LINE_COLOURS + n;
                if let Some(slot) = ctx.world.world_map.colours.get_mut(to) {
                    *slot = colour;
                }
                if let Some(slot) = ctx.picture.colours.get_mut(to) {
                    *slot = colour;
                }
            }
        }
    }
}

/// `WorldLoadLongLayer3`.
pub fn world_load_long_layer_3(ctx: &mut WorldCtx<'_, '_>, number: u8) {
    let Some(bytes) = block_bytes(ctx.tables.world_long_layer_3_maps, usize::from(number)) else {
        ctx.world.world_layer_3_is_long = false;
        return;
    };
    let expected = LONG_LAYER_3_COLUMNS * LAYER_3_ROWS * Cell::SIZE;
    ctx.world.world_layer_3_is_long = bytes.len() == expected;
    if ctx.world.world_layer_3_is_long
        && let Ok(cells) = parse_records::<Cell>(bytes)
    {
        let map_id = ctx.world.world_long_layer_3_map;
        if let Some(map) = ctx.resources.tile_map_mut(map_id) {
            for (slot, cell) in map.cells.iter_mut().zip(cells) {
                *slot = cell;
            }
        }
        ctx.resources.map_changed(map_id, 0, LAYER_3_ROWS as u32);
    }
}

fn load_tiles(ctx: &mut WorldCtx<'_, '_>, record: &WorldRecord) {
    let ground = ctx.world.world_ground_tiles;
    let layer3 = ctx.world.world_layer_3_tiles;
    let sprites = ctx.world.world_sprite_tiles;
    ctx.resources.tiles_clear(sprites, 0, SPRITE_TILES);
    ctx.resources.tiles_clear(ground, 0, GROUND_TILES);
    ctx.resources.tiles_clear(layer3, 0, LAYER_3_TILES);
    let layer3_map = ctx.world.world_layer_3_map;
    ctx.resources.map_fill(
        layer3_map,
        0,
        0,
        LAYER_3_COLUMNS as u32,
        LAYER_3_ROWS as u32,
        Cell::default(),
    );
    ctx.world.world_layer_3_is_long = false;

    for (part, number) in record.sprites.iter().copied().enumerate() {
        if number != NO_BLOCK {
            world_put_block(
                ctx,
                sprites,
                (WORLD_PART_TILES * part) as u32,
                ctx.tables.world_sprite_blocks,
                usize::from(number),
                WORLD_PART_TILES as u32,
            );
        }
    }
    for (part, number) in record.tiles.iter().copied().enumerate() {
        if number != NO_BLOCK {
            world_put_block(
                ctx,
                ground,
                (WORLD_PART_TILES * part) as u32,
                ctx.tables.world_tile_blocks,
                usize::from(number),
                WORLD_PART_TILES as u32,
            );
        }
    }
    if record.layer_3_tiles != NO_BLOCK {
        world_put_block(
            ctx,
            layer3,
            0,
            ctx.tables.world_tile_blocks,
            usize::from(record.layer_3_tiles),
            LAYER_3_TILES,
        );
    }
    if record.layer_3_map != NO_BLOCK {
        if let Some(bytes) = block_bytes(ctx.tables.world_layer_3_maps, usize::from(record.layer_3_map))
            && let Ok(cells) = parse_records::<Cell>(bytes)
        {
            for (n, cell) in cells
                .into_iter()
                .take(LAYER_3_COLUMNS * LAYER_3_ROWS)
                .enumerate()
            {
                let x = (n / (SQUARE * SQUARE) * SQUARE + n % SQUARE) as u32;
                let y = (n / SQUARE % SQUARE) as u32;
                ctx.resources.map_put(layer3_map, x, y, cell);
            }
        }
        world_load_long_layer_3(ctx, record.layer_3_map);
    }
}

/// `WorldLoadYearSign`: puts the tiles of the year sign again in the present
/// language.
pub fn world_load_year_sign(ctx: &mut WorldCtx<'_, '_>) {
    const RUNS: [(usize, usize); 5] = [(361, 3), (377, 3), (392, 5), (408, 5), (416, 32)];
    let Some(record) = ctx.world.record(ctx.tables).copied() else {
        return;
    };
    for (first, count) in RUNS {
        let number = usize::from(record.sprites[first / WORLD_PART_TILES]);
        let Some(bytes) = block_bytes(ctx.tables.world_sprite_blocks, number) else {
            continue;
        };
        let from = first % WORLD_PART_TILES;
        let start = from * Tile::SIZE;
        let len = count * Tile::SIZE;
        let Some(slice) = bytes.get(start..start.saturating_add(len)) else {
            continue;
        };
        if let Ok(tiles) = parse_records::<Tile>(slice) {
            ctx.resources
                .tiles_write(ctx.world.world_sprite_tiles, first as u32, &tiles);
        }
    }
}

fn load_colours(ctx: &mut WorldCtx<'_, '_>, record: &WorldRecord) {
    let mut colours = [0u16; 256];
    if record.colours != NO_BLOCK
        && let Some(bytes) = block_bytes(ctx.tables.world_colour_blocks, usize::from(record.colours))
    {
        for (slot, value) in colours.iter_mut().zip(bytes_u16(bytes, 0, 256)) {
            *slot = value;
        }
    }
    for (index, value) in TEXT_COLOURS_VALUE.iter().enumerate() {
        if let Some(slot) = colours.get_mut(TEXT_COLOURS + index) {
            *slot = *value;
        }
    }
    ctx.world.world_map.colours = colours;
    ctx.picture.colours = colours;
    if let Some(fixed) = ctx.tables.world_fixed_colours.get(FIXED_COLOUR_LINES - 1) {
        let last = (COLOUR_LINES - 1) * LINE_COLOURS;
        for (n, value) in fixed.iter().enumerate() {
            if let Some(slot) = ctx.picture.colours.get_mut(last + n) {
                *slot = *value;
            }
        }
    }
}

fn load_late_graphics(ctx: &mut WorldCtx<'_, '_>) {
    const LATE_IN_THE_STORY: u8 = 0xD4;
    const LATE_TILES: u32 = 64;
    const LATE_AT: u32 = 192;
    const LAST_AT: u32 = 0;
    const FIRST: u16 = 0x1F0;
    const SECOND: u16 = 0x1F1;
    const THIRD: u16 = 0x1F2;
    const SEVENTH: u16 = 0x1F6;
    const LINE: usize = 9;
    const SECOND_LINE: usize = 11;
    const SECOND_LINE_FLAGGED: usize = 10;
    const FLAG: u8 = 0x80;

    if ctx.game.story.first().copied().unwrap_or(0) < LATE_IN_THE_STORY {
        return;
    }
    if ctx.world_is(SEVENTH) {
        world_put_block(
            ctx,
            ctx.world.world_sprite_tiles,
            LAST_AT,
            ctx.tables.world_sprite_blocks,
            BLOCK_LATE_SPRITES,
            LATE_TILES,
        );
        return;
    }
    if !ctx.world_is(FIRST) && !ctx.world_is(SECOND) && !ctx.world_is(THIRD) {
        return;
    }
    world_put_block(
        ctx,
        ctx.world.world_sprite_tiles,
        LATE_AT,
        ctx.tables.world_sprite_blocks,
        BLOCK_LATE_SPRITES,
        LATE_TILES,
    );
    let mut line = LINE;
    if ctx.world_is(SECOND) {
        let flag = WorldState::event_flags(ctx.world).get(1).copied().unwrap_or(0) & FLAG != 0;
        line = if flag {
            SECOND_LINE_FLAGGED
        } else {
            SECOND_LINE
        };
    }
    if let Some(bytes) = block_bytes(ctx.tables.world_colour_blocks, COLOURS_LATE) {
        let values = bytes_u16(bytes, 0, 256);
        for (n, value) in values.into_iter().enumerate() {
            if let Some(slot) = ctx.picture.colours.get_mut(line * LINE_COLOURS + n) {
                *slot = value;
            }
        }
    }
}

fn load_graphics(ctx: &mut WorldCtx<'_, '_>) {
    let Some(record) = ctx.world.record(ctx.tables).copied() else {
        return;
    };
    load_tiles(ctx, &record);
    load_colours(ctx, &record);
    world_load_party(ctx);
    load_late_graphics(ctx);
}

/// `WorldPutBigTile`: puts a big tile into the stored map and, as four small
/// ones, into the layer's map.
pub fn world_put_big_tile(
    ctx: &mut WorldCtx<'_, '_>,
    layer: usize,
    column: u32,
    row: u32,
    big_tile: u8,
) {
    if layer >= 2 {
        return;
    }
    let Some(record) = ctx.world.record(ctx.tables).copied() else {
        return;
    };
    let Some(cells) = ctx
        .tables
        .world_big_tiles
        .get(usize::from(record.big_tiles))
        .and_then(|big| big.get(layer))
        .and_then(|layer_tiles| layer_tiles.get(usize::from(big_tile)))
        .copied()
    else {
        return;
    };
    let column = (column % WORLD_BIG_COLUMNS as u32) as usize;
    let row = (row % WORLD_BIG_ROWS as u32) as usize;
    if let Some(slot) = ctx.world.world_map.map.get_mut(layer).and_then(|l| l.get_mut(row)).and_then(|r| r.get_mut(column)) {
        *slot = big_tile;
    }
    let map_id = ctx.world.world_layer_maps[layer];
    for quarter in 0..4 {
        let cell = cells.get(quarter).copied().unwrap_or_default();
        ctx.resources.map_put(
            map_id,
            (2 * column + quarter % 2) as u32,
            (2 * row + quarter / 2) as u32,
            cell,
        );
    }
}

/// `WorldDrawLayer`: shows a layer from a whole small tile on.
pub fn world_draw_layer(ctx: &mut WorldCtx<'_, '_>, layer: usize) {
    if layer < 2 {
        ctx.world.world_map.layers[layer].x &= !7u16;
        ctx.world.world_map.layers[layer].y &= !7u16;
    }
}

fn cell_key(cell: Option<Cell>) -> u32 {
    match cell {
        None => 0,
        Some(cell) => {
            0x8000
                | u32::from(cell.tile)
                | (u32::from(cell.palette) << 10)
                | (u32::from(cell.hflip) << 13)
                | (u32::from(cell.vflip) << 14)
        }
    }
}

fn dot_of(resources: &VideoResources, ground: TileSetId, cell: Option<Cell>, x: usize, y: usize) -> u8 {
    let Some(cell) = cell else {
        return 0;
    };
    let Some(tile) = resources.tile(ground, u32::from(cell.tile)) else {
        return 0;
    };
    let tx = if cell.hflip != 0 { 7 - x } else { x };
    let ty = if cell.vflip != 0 { 7 - y } else { y };
    let dot = tile.dots[ty][tx];
    if dot == 0 {
        0
    } else {
        (cell.palette << 4) | dot
    }
}

/// `WorldDrawPlane`: makes one plane of the whole world, every dot of both
/// layers, the one over the other.
pub fn world_draw_plane(ctx: &mut WorldCtx<'_, '_>, layers: WorldPlaneLayers) {
    const PLACES: usize = 16384;
    let mut found = [0u16; PLACES];
    let mut pairs = [0u32; 4096];
    let mut count = 1u32;

    let plane_tiles = ctx.world.world_plane_tiles;
    let plane_map = ctx.world.world_plane_map;
    let ground = ctx.world.world_ground_tiles;
    let layer0 = ctx.world.world_layer_maps[0];
    let layer1 = ctx.world.world_layer_maps[1];
    ctx.resources.tiles_clear(plane_tiles, 0, 1);

    for row in 0..WORLD_ROWS as u32 {
        for column in 0..WORLD_COLUMNS as u32 {
            let front = if layers == WorldPlaneLayers::Layer2Alone {
                None
            } else {
                ctx.resources.map_cell(layer0, column, row)
            };
            let behind = ctx.resources.map_cell(layer1, column, row);
            let pair = (cell_key(front) << 16) | cell_key(behind);
            let mut place = (pair.wrapping_mul(2654435761) >> 18) as usize % PLACES;
            while found[place] != 0 && pairs[usize::from(found[place])] != pair {
                place = (place + 1) % PLACES;
            }
            if found[place] == 0 && count < 4096 {
                let mut tile = Tile::default();
                for (y, row) in tile.dots.iter_mut().enumerate() {
                    for (x, slot) in row.iter_mut().enumerate() {
                        let dot = dot_of(ctx.resources, ground, front, x, y);
                        *slot = if dot != 0 {
                            dot
                        } else {
                            dot_of(ctx.resources, ground, behind, x, y)
                        };
                    }
                }
                ctx.resources.tiles_write(plane_tiles, count, &[tile]);
                pairs[count as usize] = pair;
                found[place] = count as u16;
                count += 1;
            }
            if let Some(cell) = ctx.resources.map_at(plane_map, column, row) {
                cell.tile = found[place];
            }
        }
    }
    ctx.resources.tiles_changed(plane_tiles, 0, count);
    ctx.resources.map_changed(plane_map, 0, WORLD_ROWS as u32);
}

fn load_maps(ctx: &mut WorldCtx<'_, '_>, record: &WorldRecord) {
    let maps = if record.maps != NO_BLOCK {
        ctx.tables.world_maps.get(usize::from(record.maps))
    } else {
        None
    };
    for layer in 0..2 {
        for row in 0..WORLD_BIG_ROWS {
            for column in 0..WORLD_BIG_COLUMNS {
                let big_tile = maps
                    .and_then(|maps| maps.get(layer))
                    .and_then(|layer_maps| layer_maps.get(row))
                    .and_then(|row_maps| row_maps.get(column))
                    .copied()
                    .unwrap_or(0);
                world_put_big_tile(ctx, layer, column as u32, row as u32, big_tile);
            }
        }
    }
}

fn load_wide_clouds(ctx: &mut WorldCtx<'_, '_>) {
    if !ctx.world_is(WORLD_OVER_CLOUDS) {
        return;
    }
    let set = ctx.world.world_wide_clouds_set;
    let map = ctx.world.world_wide_clouds_map;
    ctx.resources
        .tiles_write(set, 0, ctx.tables.world_wide_clouds_tiles);
    if let Some(target) = ctx.resources.tile_map_mut(map) {
        for (slot, cell) in target.cells.iter_mut().zip(ctx.tables.world_wide_clouds.iter()) {
            *slot = *cell;
        }
    }
    ctx.resources
        .map_changed(map, 0, WIDE_CLOUDS_ROWS as u32);
}

fn load_places(ctx: &mut WorldCtx<'_, '_>, record: &WorldRecord) {
    let exits_start = usize::from(record.first_exit);
    let exits_count = usize::from(record.exits).min(WORLD_MOST_EXITS);
    for n in 0..exits_count {
        if let Some(value) = ctx.tables.world_exits.get(exits_start.saturating_add(n)) {
            ctx.world.world_map.exits[n] = *value;
        }
    }
    let events_start = usize::from(record.first_event);
    let events_count = usize::from(record.events).min(WORLD_MOST_EVENTS);
    for n in 0..events_count {
        if let Some(value) = ctx.tables.world_events.get(events_start.saturating_add(n)) {
            ctx.world.world_map.events[n] = *value;
        }
    }
    let marks_start = usize::from(record.first_mark);
    let marks_count = usize::from(record.marks).min(WORLD_MOST_MARKS);
    for n in 0..marks_count {
        if let Some(value) = ctx.tables.world_marks.get(marks_start.saturating_add(n)) {
            ctx.world.world_map.marks[n] = *value;
        }
    }
}

/// `WorldTakeEventFlags`: copies the world's story bytes into the world's own
/// copy, which its scripts read and write.
pub fn world_take_event_flags(world: &mut WorldState, game: &Game) {
    let flags = game
        .story
        .get(STORY_WORLD_FLAGS..STORY_WORLD_FLAGS + 16)
        .unwrap_or(&[]);
    world.world_event_flags = [0; 16];
    for (slot, value) in world.world_event_flags.iter_mut().zip(flags) {
        *slot = *value;
    }
}

/// `WorldGiveEventFlags`: writes the world's story bytes back into the story.
pub fn world_give_event_flags(world: &WorldState, game: &mut Game) {
    if let Some(flags) = game
        .story
        .get_mut(STORY_WORLD_FLAGS..STORY_WORLD_FLAGS + 16)
    {
        flags.copy_from_slice(&world.world_event_flags);
    }
}

/// `WorldLoad`: loads the world that `game.arrival` names and starts its
/// first script.
pub fn world_load(ctx: &mut WorldCtx<'_, '_>) {
    let map = WorldMap {
        number: ctx.game.arrival.place.wrapping_sub(FIRST_WORLD) as u8 % WORLDS as u8,
        main_state: WorldMainState::Begins,
        exit_found: NOTHING_FOUND,
        event_found: NOTHING_FOUND,
        mark_found: NOTHING_FOUND,
        walker_scripts: [NO_WORLD_STEP; PARTY],
        other_script: NO_WORLD_STEP,
        ..WorldMap::default()
    };
    ctx.world.world_map = map;
    ctx.game.travel.guidance = WorldGuidance::LedByPad as u8;
    ctx.game.travel.guidance_before = WorldGuidance::LedByPad as u8;
    ctx.game.travel.place_signs = 0;
    ctx.game.travel.song = ctx.game.song;
    ctx.game.travel.epoch_status &= !EPOCH_VISIT_ASKED;

    let Some(record) = ctx.world.record(ctx.tables).copied() else {
        return;
    };
    load_graphics(ctx);
    load_maps(ctx, &record);
    load_wide_clouds(ctx);
    load_places(ctx, &record);
    world_place_leader(ctx);
    world_place_picture(ctx);
    let first_step = ctx
        .tables
        .world_first_steps
        .get(usize::from(ctx.world.world_map.number))
        .copied()
        .unwrap_or(NO_WORLD_STEP);
    let _ = crate::world::objects::world_start_script(ctx, first_step);
}

/// `WorldScrollAcross`.
pub fn world_scroll_across(ctx: &mut WorldCtx<'_, '_>, layer: usize, dots: i32) {
    if layer < 2 {
        let current = i32::from(ctx.world.world_map.layers[layer].x);
        ctx.world.world_map.layers[layer].x = world_wrap_x(current + dots) as u16;
    }
}

/// `WorldScrollUpOrDown`.
pub fn world_scroll_up_or_down(ctx: &mut WorldCtx<'_, '_>, layer: usize, dots: i32) {
    if layer < 2 {
        let current = i32::from(ctx.world.world_map.layers[layer].y);
        ctx.world.world_map.layers[layer].y = world_wrap_y(current + dots) as u16;
    }
}

/// `WorldScrollBoth`.
pub fn world_scroll_both(ctx: &mut WorldCtx<'_, '_>, across: i32, down: i32) {
    for layer in 0..2 {
        world_scroll_across(ctx, layer, across);
        world_scroll_up_or_down(ctx, layer, down);
    }
}

/// `WorldOnScreenX`.
#[must_use]
pub fn world_on_screen_x(ctx: &WorldCtx<'_, '_>, x: i32) -> i32 {
    const MIDDLE: i32 = 128;
    world_way_across(i32::from(ctx.world.world_map.layers[1].x) + MIDDLE, x) + MIDDLE
}

/// `WorldOnScreenY`.
#[must_use]
pub fn world_on_screen_y(ctx: &WorldCtx<'_, '_>, y: i32) -> i32 {
    const MIDDLE: i32 = 112;
    world_way_down(i32::from(ctx.world.world_map.layers[1].y) + MIDDLE, y) + MIDDLE
}

/// `WorldShowLayers`: the picture's scrolls by the layers' places.
pub fn world_show_layers(ctx: &mut WorldCtx<'_, '_>) {
    let columns = ctx.picture.last_column(ctx.view) - ctx.picture.first_column(ctx.view) + 1;
    let layer3_width = ctx
        .resources
        .tile_map(ctx.world.world_layer_3_map)
        .map_or(0, |map| i32::from(map.width) * 8);
    let long_one = ctx.world.world_layer_3_is_long && columns > layer3_width;
    let wide_clouds = ctx.world_is(WORLD_OVER_CLOUDS) && ctx.view.margin > 0;

    ctx.picture.layer[LAYER_1].tiles = Some(if wide_clouds {
        ctx.world.world_wide_clouds_set
    } else {
        ctx.world.world_ground_tiles
    });
    ctx.picture.layer[LAYER_1].map = Some(if wide_clouds {
        ctx.world.world_wide_clouds_map
    } else {
        ctx.world.world_layer_maps[0]
    });
    ctx.picture.layer[LAYER_3].map = Some(if long_one {
        ctx.world.world_long_layer_3_map
    } else {
        ctx.world.world_layer_3_map
    });
    for layer in 0..2 {
        ctx.picture.layer[layer].scroll_x = ctx.world.world_map.layers[layer].x as i16;
        ctx.picture.layer[layer].scroll_y = ctx.world.world_map.layers[layer].y as i16;
    }
}

/// `WorldReadExitName`.
pub fn world_read_exit_name(ctx: &mut WorldCtx<'_, '_>) {
    if let Ok(index) = usize::try_from(ctx.world.world_map.exit_found)
        && let Some(exit) = ctx.world.world_map.exits.get(index)
    {
        ctx.world.world_map.place_name = exit.name;
    }
}

/// `WorldReadEventScript`.
#[must_use]
pub fn world_read_event_script(ctx: &WorldCtx<'_, '_>) -> u16 {
    let Ok(index) = usize::try_from(ctx.world.world_map.event_found) else {
        return NO_WORLD_STEP;
    };
    let script = ctx
        .world
        .world_map
        .events
        .get(index)
        .map_or(0, |event| event.script);
    ctx.tables
        .world_event_scripts
        .get(usize::from(ctx.world.world_map.number))
        .and_then(|scripts| scripts.get(usize::from(script)))
        .copied()
        .unwrap_or(NO_WORLD_STEP)
}

/// `WorldReadMark`.
pub fn world_read_mark(ctx: &mut WorldCtx<'_, '_>) {
    if let Ok(index) = usize::try_from(ctx.world.world_map.mark_found)
        && let Some(mark) = ctx.world.world_map.marks.get(index)
    {
        ctx.world.world_map.mark_value = mark.value;
    }
}

/// `WorldReadGround`: what the ground is like at a small tile.
pub fn world_read_ground(ctx: &WorldCtx<'_, '_>, column: i32, row: i32) -> u8 {
    let column = column.rem_euclid(WORLD_COLUMNS as i32) as usize;
    let row = (row as u32 & (WORLD_ROWS as u32 - 1)) as usize;
    let big_tile = ctx
        .world
        .world_map
        .map
        .get(1)
        .and_then(|layer| layer.get(row / 2))
        .and_then(|line| line.get(column / 2))
        .copied()
        .unwrap_or(0);
    let Some(record) = ctx.world.record(ctx.tables) else {
        return 0;
    };
    ctx.tables
        .world_ground_kinds
        .get(usize::from(record.ground_kinds))
        .and_then(|kinds| kinds.get(usize::from(big_tile)))
        .and_then(|quarters| quarters.get((row % 2) * 2 + column % 2))
        .copied()
        .unwrap_or(0)
}

/// `WorldReadRegion`: the number 0 to 15 of the region a big tile lies in.
pub fn world_read_region(ctx: &WorldCtx<'_, '_>, column: i32, row: i32) -> u8 {
    let column = column.rem_euclid(WORLD_BIG_COLUMNS as i32) as usize;
    let row = (row as u32 & (WORLD_BIG_ROWS as u32 - 1)) as usize;
    let Some(record) = ctx.world.record(ctx.tables) else {
        return 0;
    };
    ctx.tables
        .world_regions
        .get(usize::from(record.regions))
        .and_then(|regions| regions.get(row))
        .and_then(|line| line.get(column))
        .copied()
        .unwrap_or(0)
}

/// `WorldSetScreen`: the layers, sprites and settings a world begins with;
/// dark.
pub fn world_set_screen(ctx: &mut WorldCtx<'_, '_>) {
    const MODE_OF_WORLDS: u8 = 1;
    const SMALL: u8 = 16;
    const LARGE: u8 = 32;
    let ground = ctx.world.world_ground_tiles;
    let layer3_tiles = ctx.world.world_layer_3_tiles;
    let sprite_tiles = ctx.world.world_sprite_tiles;
    let layer_maps = ctx.world.world_layer_maps;
    let layer3_map = ctx.world.world_layer_3_map;
    let picture = &mut *ctx.picture;
    picture.reset();
    picture.off = false;
    picture.brightness = 0;
    picture.wide = true;
    picture.tall = true;
    picture.mode = MODE_OF_WORLDS;
    picture.layer_3_front = true;
    for layer in 0..2 {
        picture.layer[layer].tiles = Some(ground);
        picture.layer[layer].map = Some(layer_maps[layer]);
    }
    picture.layer[LAYER_3].tiles = Some(layer3_tiles);
    picture.layer[LAYER_3].map = Some(layer3_map);
    picture.sprite_tiles = Some(sprite_tiles);
    picture.sprite_small = SMALL;
    picture.sprite_large = LARGE;
    picture.main = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
    picture.sub = SHOW_1 | SHOW_2 | SHOW_SPRITES;
    for window in &mut picture.window {
        window.left = 1;
        window.right = 0;
    }
    ctx.world.world_shown = WorldShown::World;
}

/// `WorldKeep`: keeps the objects, colours and picture settings while another
/// screen shows.
pub fn world_keep(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.kept_objects = ctx.world.world_objects;
    ctx.world.kept_lines = ctx.world.world_line_channels;
    ctx.world.kept_fades = ctx.world.world_fades;
    ctx.world.kept_ground = ctx.world.world_tilted_ground;
    ctx.world.kept_mark = ctx.world.world_map.mark;

    let picture = &*ctx.picture;
    let kept = &mut ctx.world.kept_screen;
    kept.colours = picture.colours;
    kept.mode = picture.mode;
    kept.main = picture.main;
    kept.sub = picture.sub;
    for layer in 0..LAYERS {
        kept.mosaic[layer] = picture.layer[layer].mosaic;
    }
    kept.layer_3_x = picture.layer[LAYER_3].scroll_x;
    kept.layer_3_y = picture.layer[LAYER_3].scroll_y;
    kept.window = picture.window;
    kept.window_use = picture.window_use;
    kept.window_main = picture.window_main;
    kept.window_sub = picture.window_sub;
    kept.math_subtract = picture.math_subtract;
    kept.math_half = picture.math_half;
    kept.math_with_sub = picture.math_with_sub;
    kept.math_layers = picture.math_layers;
    kept.math_black = picture.math_black as i32;
    kept.math_off = picture.math_off as i32;
    kept.fixed_colour = picture.fixed_colour;

    crate::world::objects::world_clear_objects(ctx);
    crate::world::objects::world_clear_sprites(ctx);
    crate::world::lines::world_lines_off(ctx);
    crate::world::effects::world_clear_colours(ctx);
    ctx.world.world_tilted_ground.on = false;
}

/// `WorldBringBack`: puts it all back, dark as it was, with the party's tiles
/// and colours as the members are now.
pub fn world_bring_back(ctx: &mut WorldCtx<'_, '_>) {
    world_set_screen(ctx);
    crate::world::objects::world_clear_objects(ctx);
    ctx.world.world_objects = ctx.world.kept_objects;
    ctx.world.world_line_channels = ctx.world.kept_lines;
    ctx.world.world_fades = ctx.world.kept_fades;
    ctx.world.world_tilted_ground = ctx.world.kept_ground;
    ctx.world.world_map.mark = ctx.world.kept_mark;

    let kept = ctx.world.kept_screen.clone();
    ctx.picture.colours = kept.colours;
    ctx.picture.mode = kept.mode;
    ctx.picture.main = kept.main;
    ctx.picture.sub = kept.sub;
    for layer in 0..LAYERS {
        ctx.picture.layer[layer].mosaic = kept.mosaic[layer];
    }
    ctx.picture.layer[LAYER_3].scroll_x = kept.layer_3_x;
    ctx.picture.layer[LAYER_3].scroll_y = kept.layer_3_y;
    ctx.picture.window = kept.window;
    ctx.picture.window_use = kept.window_use;
    ctx.picture.window_main = kept.window_main;
    ctx.picture.window_sub = kept.window_sub;
    ctx.picture.math_subtract = kept.math_subtract;
    ctx.picture.math_half = kept.math_half;
    ctx.picture.math_with_sub = kept.math_with_sub;
    ctx.picture.math_layers = kept.math_layers;
    ctx.picture.math_black = crate::video::lines::ColourRegion::from_i32(kept.math_black);
    ctx.picture.math_off = crate::video::lines::ColourRegion::from_i32(kept.math_off);
    ctx.picture.fixed_colour = kept.fixed_colour;

    // The original calls WorldLoadAgain after putting the kept work RAM back:
    // the world's graphics are loaded from its record again, so changes the
    // scripts made to its first colours and tiles are lost.
    load_graphics(ctx);
    world_load_year_sign(ctx);
}

// ---- tile_upload.c ----

fn fill_beside_screen(ctx: &mut WorldCtx<'_, '_>, none: Cell) {
    let layer3_map = ctx.world.world_layer_3_map;
    ctx.resources
        .map_fill(layer3_map, 32, 0, 32, 32, none);
    let layer0 = ctx.world.world_layer_maps[0];
    let layer1 = ctx.world.world_layer_maps[1];
    for row in 0..WORLD_ROWS {
        for column in 0..WORLD_COLUMNS {
            let big = ctx
                .world
                .world_map
                .map
                .first()
                .and_then(|layer| layer.get(row / 2))
                .and_then(|line| line.get(column / 2))
                .copied()
                .unwrap_or(0);
            if big == 0
                && let Some(cell) = ctx.resources.map_cell(layer1, column as u32, row as u32)
            {
                ctx.resources.map_put(layer0, column as u32, row as u32, cell);
            }
        }
    }
}

fn put_cells(ctx: &mut WorldCtx<'_, '_>, first: u32, from: u32, count: u32) {
    let asked = ctx.world.world_map.asked;
    let Some(bytes) = block_bytes(ctx.tables.world_layer_3_maps, usize::from(asked)) else {
        return;
    };
    let Ok(cells) = parse_records::<Cell>(bytes) else {
        return;
    };
    let there = cells.len() as u32;
    if from == 0 {
        world_load_long_layer_3(ctx, asked);
        if there == (SQUARE * SQUARE) as u32 && ctx.view.margin > 0 {
            fill_beside_screen(ctx, cells.first().copied().unwrap_or_default());
        }
    }
    let map = ctx.world.world_layer_3_map;
    let mut n = from;
    while n < there && n < from.saturating_add(count) {
        let to = first + n - from;
        let x = (to / (SQUARE * SQUARE) as u32) * SQUARE as u32 + to % SQUARE as u32;
        let y = (to / SQUARE as u32) % SQUARE as u32;
        if let Some(cell) = cells.get(n as usize) {
            ctx.resources.map_put(map, x, y, *cell);
        }
        n += 1;
    }
}

fn put_pattern(ctx: &mut WorldCtx<'_, '_>, set: TileSetId, first: u32, from: u32, count: u32) {
    const PATTERN_COPIES: u32 = 2;
    const FULL: u32 = (DOT_PATTERNS as u32) * PATTERN_COPIES;
    const ALL: u32 = FULL + PATTERN_COPIES;
    const DOT_COLOUR: u8 = 1;
    const FULL_COLOUR: u8 = 15;
    let mut n = from;
    while n < ALL && n < from.saturating_add(count) {
        let mut tile = Tile::default();
        let pattern = ctx
            .tables
            .world_dot_patterns
            .get((n / PATTERN_COPIES) as usize)
            .copied();
        let pattern_row = pattern.unwrap_or([0; 8]);
        for (y, row) in tile.dots.iter_mut().enumerate() {
            for (x, slot) in row.iter_mut().enumerate() {
                let dot = n < FULL && (pattern_row[y] << x) & 0x80 != 0;
                *slot = if n >= FULL {
                    FULL_COLOUR
                } else if dot {
                    DOT_COLOUR
                } else {
                    0
                };
            }
        }
        let target = first + n - from;
        ctx.resources.tiles_write(set, target, &[tile]);
        n += 1;
    }
}

/// `WorldStepPutTiles`: puts tiles of the block asked for among the sprites'
/// or layer 3's, or cells into layer 3's map.
pub fn world_step_put_tiles(
    ctx: &mut WorldCtx<'_, '_>,
    step: &crate::data::tables::world::WorldStep,
) -> crate::world::types::ScriptGoes {
    let set = if step.what == 1 {
        ctx.world.world_layer_3_tiles
    } else {
        ctx.world.world_sprite_tiles
    };
    let first = step.x as u32;
    let count = step.y as u32;
    let asked = AskedKind::from_u8(ctx.world.world_map.asked_kind).unwrap_or(AskedKind::Nothing);
    match asked {
        AskedKind::Layer3 => put_cells(ctx, first, u32::from(step.to), count),
        AskedKind::BlockPattern => put_pattern(ctx, set, first, u32::from(step.to), count),
        AskedKind::Tiles | AskedKind::Sprites => {
            let blocks = if asked == AskedKind::Tiles {
                ctx.tables.world_tile_blocks
            } else {
                ctx.tables.world_sprite_blocks
            };
            let Some(bytes) = block_bytes(blocks, usize::from(ctx.world.world_map.asked)) else {
                return crate::world::types::ScriptGoes::GoesOn;
            };
            let there = (bytes.len() / Tile::SIZE) as u32;
            let to = u32::from(step.to);
            let Some(set_count) = ctx.resources.tile_set(set).map(|s| s.count) else {
                return crate::world::types::ScriptGoes::GoesOn;
            };
            if to < there && first < set_count {
                let count = count
                    .min(there - to)
                    .min(set_count - first);
                let byte_start = (to as usize).saturating_mul(Tile::SIZE);
                let byte_end = byte_start.saturating_add((count as usize).saturating_mul(Tile::SIZE));
                if let Some(slice) = bytes.get(byte_start..byte_end)
                    && let Ok(tiles) = parse_records::<Tile>(slice)
                {
                    ctx.resources.tiles_write(set, first, &tiles);
                }
            }
        }
        AskedKind::Nothing => {}
    }
    crate::world::types::ScriptGoes::GoesOn
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::build_file;
    use crate::data::format::Data;
    use crate::data::tables::enums::WorldObjectKind;
    use crate::system::game::{Game, Spot};
    use crate::data::tables::world::WorldBigTiles;
    use crate::system::frame::SystemState;
    use crate::system::game::Arrival;
    use crate::system::types::LanguageState;
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;
    use crate::world::tables::WorldTables;
    use crate::world::text::TextState;
    use crate::world::types::WorldState;

    struct Fixture {
        game: Game,
        picture: Picture,
        resources: VideoResources,
        world: WorldState,
        text: TextState,
        random: crate::system::window_wipe::RandomState,
        wipe: crate::system::window_wipe::WipeState,
        system: SystemState,
        view: View,
        language: LanguageState,
        buttons: crate::input::pads::PadButtons,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                game: Game::default(),
                picture: Picture::new(),
                resources: VideoResources::new(),
                world: WorldState::default(),
                text: TextState::default(),
                random: crate::system::window_wipe::RandomState::default(),
                wipe: crate::system::window_wipe::WipeState::default(),
                system: SystemState::default(),
                view: View::default(),
                language: LanguageState::default(),
                buttons: crate::input::pads::PadButtons::default(),
            }
        }

        fn ctx<'a, 't>(&'a mut self, tables: &'a WorldTables<'t>) -> WorldCtx<'a, 't> {
            WorldCtx::new(
                &mut self.game,
                &mut self.picture,
                &mut self.resources,
                &mut self.world,
                &mut self.text,
                &mut self.random,
                &mut self.wipe,
                &mut self.system,
                &self.view,
                self.language,
                self.buttons,
                tables,
            )
        }
    }

    #[test]
    fn resources_are_initialised_once_and_map_lookups_wrap() {
        let mut fixture = Fixture::new();
        let tables = WorldTables {
            world_records: &[WorldRecord::default()],
            world_ground_kinds: &[
                std::array::from_fn(|_| std::array::from_fn(|_| 0u8))
            ],
            ..WorldTables::minimal()
        };
        let ctx = fixture.ctx(&tables);
        let first_set = ctx.world.world_ground_tiles;
        let first_map = ctx.world.world_layer_maps[0];
        ctx.world.init_resources(ctx.resources);
        assert_eq!(ctx.world.world_ground_tiles, first_set);
        assert_eq!(ctx.world.world_layer_maps[0], first_map);
        assert_eq!(
            ctx.world.world_ground_tiles,
            crate::video::picture::TileSetId(0)
        );
        ctx.world.world_map.map[1][0][0] = 0;
        ctx.world.world_map.map[1][63][95] = 0;
        assert_eq!(world_read_ground(&ctx, 0, 0), 0);
        assert_eq!(world_read_ground(&ctx, WORLD_COLUMNS as i32, 0), 0);
        assert_eq!(world_read_ground(&ctx, -1, -1), 0);
        assert_eq!(world_read_region(&ctx, 0, 0), 0);
        assert_eq!(world_read_region(&ctx, 96, 64), 0);
    }

    #[test]
    fn big_tile_put_writes_both_maps_and_wraps() {
        let mut fixture = Fixture::new();
        let big_tiles: WorldBigTiles = [[[Cell::default(); 4]; 256]; 2];
        let mut tiles = big_tiles;
        tiles[0][7][0] = Cell { tile: 5, palette: 2, ..Cell::default() };
        let records = [WorldRecord { big_tiles: 0, ..WorldRecord::default() }];
        let tables = WorldTables {
            world_big_tiles: &[tiles],
            world_records: &records,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_put_big_tile(&mut ctx, 0, 1, 2, 7);
        assert_eq!(ctx.world.world_map.map[0][2][1], 7);
        assert_eq!(
            ctx.resources.map_cell(ctx.world.world_layer_maps[0], 2, 4),
            Some(Cell { tile: 5, palette: 2, ..Cell::default() })
        );
        // Wrapping columns and rows.
        world_put_big_tile(&mut ctx, 0, 97, 65, 7);
        assert_eq!(ctx.world.world_map.map[0][1][1], 7);
    }

    #[test]
    fn scroll_moves_layers_round_the_world_and_places_on_screen() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_scroll_across(&mut ctx, 0, -1);
        assert_eq!(ctx.world.world_map.layers[0].x, WORLD_WIDTH as u16 - 1);
        world_scroll_up_or_down(&mut ctx, 1, -1);
        assert_eq!(ctx.world.world_map.layers[1].y, WORLD_HEIGHT as u16 - 1);
        ctx.world.world_map.layers[1].x = 0;
        ctx.world.world_map.layers[1].y = 0;
        assert_eq!(world_on_screen_x(&ctx, 128), 128);
        assert_eq!(world_on_screen_x(&ctx, 0), 0);
        assert_eq!(world_on_screen_y(&ctx, 112), 112);
    }

    #[test]
    fn place_leader_and_picture_use_arrival() {
        let mut fixture = Fixture::new();
        fixture.game.arrival = Arrival { place: FIRST_WORLD, x: 20, y: 15, facing: 1 };
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_place_leader(&mut ctx);
        assert_eq!(ctx.game.travel.walkers[0], Spot { x: 160, y: 120 });
        world_place_picture(&mut ctx);
        assert_eq!(ctx.world.world_map.layers[0].x, 32);
        assert_eq!(ctx.world.world_map.layers[0].y, 8);
    }

    #[test]
    fn year_sign_and_colour_line_read_blocks() {
        let starts = [0u32, 128 * 64, 2 * 128 * 64];
        let starts_bytes: Vec<u8> = starts.iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut bytes = vec![0u8; 2 * 128 * 64];
        bytes[105 * 64] = 9;
        bytes[106 * 64] = 8;
        let file = build_file(&[
            ("sprite.starts", 0, 4, starts_bytes),
            ("sprite", 0, 1, bytes),
        ]);
        let data = Data::from_bytes(file).expect("fixture");
        let blocks = data.blocks("sprite", 2).expect("blocks");
        let records = [WorldRecord { sprites: [0, 0, 0, 0], ..WorldRecord::default() }];
        let tables = WorldTables {
            world_sprite_blocks: Some(&blocks),
            world_records: &records,
            ..WorldTables::minimal()
        };
        let mut fixture = Fixture::new();
        let mut ctx = fixture.ctx(&tables);
        world_load_year_sign(&mut ctx);
        let set = ctx.world.world_sprite_tiles;
        assert_eq!(ctx.resources.tile(set, 361).expect("tile").dots[0][0], 9);
    }

    #[test]
    fn bring_back_reloads_first_colours_from_the_world_record() {
        let mut fixture = Fixture::new();
        let records = [WorldRecord::default()];
        let tables = WorldTables {
            world_records: &records,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        world_set_screen(&mut ctx);
        ctx.world.world_map.number = 0;
        ctx.picture.colours[3] = 0x1234;
        world_keep(&mut ctx);
        world_bring_back(&mut ctx);
        // WorldLoadAgain loads the record's colours again, losing the
        // script-set colour.
        assert_eq!(ctx.picture.colours[3], 0);
    }

    #[test]
    fn keep_and_bring_back_store_objects_fades_and_screen() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        world_set_screen(&mut ctx);
        ctx.world.world_map.mark = 5;
        ctx.picture.colours[3] = 0x1234;
        let idx = ctx.world.fill_place(0, WorldObjectKind::Script).expect("slot");
        ctx.world.world_objects[idx].x = 777;
        world_keep(&mut ctx);
        assert_eq!(ctx.world.world_objects[idx].kind, WorldObjectKind::None as u8);
        assert_eq!(ctx.world.world_map.mark, 5);
        ctx.world.world_map.mark = 9;
        world_bring_back(&mut ctx);
        assert_eq!(ctx.world.world_objects[idx].x, 777);
        assert_eq!(ctx.world.world_map.mark, 5);
        assert_eq!(ctx.picture.colours[3], 0x1234);
    }
}