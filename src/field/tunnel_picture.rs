//! `tunnel_picture.c`: what the flight through the tunnel of light is made of:
//! a floor and ceiling of coloured waves, a star of rays, and their colours.

use crate::data::tables::field::{
    FieldScreenTables, TUNNEL_GROUND_COLOURS, TUNNEL_STAR_BLUES, TUNNEL_TINTS,
};
use crate::video::lines::{Cell, Tile, LINES_FIRST};
use crate::video::picture::{
    GroundEdge, Picture, SHOW_1, SHOW_SPRITES, Sprite, TileMapId, TileSetId, VideoResources,
};
use crate::video::view::View;

const MIDDLE_COLUMN: i32 = 128;
const MIDDLE_LINE: i32 = 112;
const GROUND_CELLS: usize = 128;
const GROUND_ROWS_AGAIN: usize = 64;
const GROUND_TILES: usize = 128;
const STAR_COLOURS: usize = 128;
const STAR_TURN: usize = 15;
const BLOCK_TILES: u32 = 8;
const BLOCK_DOTS: u32 = 64;
const BLOCKS_ACROSS: u32 = 8;
const BLOCKS_DOWN: u32 = 5;
const BLOCKS: u32 = BLOCKS_ACROSS * BLOCKS_DOWN;
const TILES_A_ROW: u32 = 16;
const BLOCK_PAIR_TILES: u32 = BLOCK_TILES * TILES_A_ROW;
const STAR_WIDTH: u32 = BLOCKS_ACROSS * BLOCK_DOTS;
const STAR_HEIGHT: u32 = BLOCKS_DOWN * BLOCK_DOTS;
const STAR_TILES_COUNT: u32 = BLOCKS / 2 * BLOCK_PAIR_TILES;

/// The tunnel's own tile sets and map.
#[derive(Clone, Debug)]
pub struct TunnelPicture {
    pub ground_tiles: TileSetId,
    pub ground_map: TileMapId,
    pub star_tiles: TileSetId,
}

impl TunnelPicture {
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        Self {
            ground_tiles: resources.add_tile_set(256, GROUND_TILES as u32),
            ground_map: resources.add_tile_map(GROUND_CELLS as u16, GROUND_CELLS as u16),
            star_tiles: resources.add_tile_set(16, STAR_TILES_COUNT),
        }
    }
}

fn sine_from_0(sine_table: &[i8], angle: u32) -> u32 {
    let value = i32::from(
        sine_table
            .get((angle & 0xFF) as usize)
            .copied()
            .unwrap_or(0),
    );
    (value + 0x80) as u32
}

fn make_ground(
    picture: &TunnelPicture,
    resources: &mut VideoResources,
    sine_table: &[i8],
) {
    const ANGLE_A_ROW: u32 = 4;
    for colour in 0..GROUND_TILES {
        if let Some(tile) = resources.tile_at(picture.ground_tiles, colour as u32) {
            *tile = Tile {
                dots: [[colour as u8; 8]; 8],
            };
        }
    }
    resources.tiles_changed(picture.ground_tiles, 0, GROUND_TILES as u32);
    for row in 0..GROUND_CELLS {
        let first = sine_from_0(
            sine_table,
            (row % GROUND_ROWS_AGAIN) as u32 * ANGLE_A_ROW,
        ) / 2;
        for column in 0..GROUND_CELLS {
            resources.map_put(
                picture.ground_map,
                column as u32,
                row as u32,
                Cell {
                    tile: ((first + column as u32) % GROUND_TILES as u32) as u16,
                    ..Cell::default()
                },
            );
        }
    }
}

fn ground_size(edge: i32) -> f32 {
    const MOST: f32 = 65535.0 * 255.0 / 16384.0;
    const DISTANCE: f32 = 240.0;
    const FALL: f32 = 1.75;
    const ABOVE: f32 = 15.5;
    const BELOW: f32 = 239.5;
    let way = if edge < MIDDLE_LINE {
        edge as f32 + ABOVE
    } else {
        BELOW - edge as f32
    };
    MOST / (DISTANCE - FALL * way)
}

fn show_ground(
    picture_tunnel: &TunnelPicture,
    picture: &mut Picture,
    view: &View,
    frame: u32,
) {
    const AGAIN: f32 = GROUND_ROWS_AGAIN as f32 * 8.0;
    const DOTS_A_FRAME: f32 = 4.0;
    let first = picture.first_line(view);
    let end = picture.last_line(view) + 1;
    let edges = picture.ground(
        picture_tunnel.ground_tiles,
        picture_tunnel.ground_map,
        first,
        end,
    );
    let ceiling = MIDDLE_LINE as f32 + DOTS_A_FRAME * frame as f32;
    let mut floor_at = -DOTS_A_FRAME * (frame + 1) as f32;
    floor_at += AGAIN * ((ceiling - floor_at) / AGAIN).round();
    for edge in first..=end {
        let size = ground_size(edge);
        let Some(index) = usize::try_from(edge - LINES_FIRST).ok() else {
            continue;
        };
        if let Some(slot) = edges.get_mut(index) {
            *slot = GroundEdge {
                x: MIDDLE_COLUMN as f32 - size * (MIDDLE_COLUMN as f32 + 0.5),
                y: size * ((edge - MIDDLE_LINE) as f32 + 0.5)
                    + if edge < MIDDLE_LINE {
                        ceiling
                    } else {
                        floor_at
                    },
                across_x: size,
                across_y: 0.0,
            };
        }
    }
}

fn block_first_tile(block: u32) -> u32 {
    block / 2 * BLOCK_PAIR_TILES + block % 2 * BLOCK_TILES
}

fn star_dot(
    picture_tunnel: &TunnelPicture,
    resources: &mut VideoResources,
    x: u32,
    y: u32,
    colour: u32,
) {
    let block = y / BLOCK_DOTS * BLOCKS_ACROSS + x / BLOCK_DOTS;
    let tile = block_first_tile(block)
        + y % BLOCK_DOTS / 8 * TILES_A_ROW
        + x % BLOCK_DOTS / 8;
    if let Some(slot) = resources.tile_at(picture_tunnel.star_tiles, tile)
        && let Some(dots) = slot.dots.get_mut((y % 8) as usize)
        && let Ok(column) = usize::try_from(x % 8)
        && let Some(dot) = dots.get_mut(column)
    {
        *dot = colour as u8;
    }
}

fn draw_ray(
    picture_tunnel: &TunnelPicture,
    resources: &mut VideoResources,
    sine_table: &[i8],
    angle: u32,
) {
    const QUARTER_TURN: u32 = 0x40;
    const PARTS: u32 = 256;
    const OWN_DOTS: u32 = 128;
    const SLOWEST: i32 = 0x20;
    const COLOURS: u32 = 16;
    let step_x = i32::from(
        sine_table
            .get(angle as usize)
            .copied()
            .unwrap_or(0),
    ) as u32;
    let step_y = i32::from(
        sine_table
            .get((angle + QUARTER_TURN) as usize)
            .copied()
            .unwrap_or(0),
    ) as u32;
    let mut x = 0u32;
    let mut y = 0u32;
    let mut colour = PARTS;
    let mut speed =
        PARTS as i32 + (sine_from_0(sine_table, (angle + QUARTER_TURN) * 16) / 8) as i32;
    while x < STAR_WIDTH * PARTS && y < STAR_HEIGHT * PARTS {
        star_dot(
            picture_tunnel,
            resources,
            x / PARTS,
            y / PARTS,
            COLOURS - colour / PARTS % COLOURS,
        );
        colour = colour.wrapping_add(speed as u32) & 0xFFFF;
        if (colour / PARTS).is_multiple_of(COLOURS) {
            colour += PARTS;
        }
        if x < OWN_DOTS * PARTS && y < OWN_DOTS * PARTS {
            speed -= 1;
        } else if speed > -SLOWEST && speed < SLOWEST {
            speed = if speed < 0 { -SLOWEST } else { SLOWEST };
        }
        x = x.wrapping_add(step_x);
        y = y.wrapping_add(step_y);
    }
}

fn put_block(sprite: &mut Sprite, block: u32, left: bool, up: bool) {
    let x = (block % BLOCKS_ACROSS) as i32 * BLOCK_DOTS as i32;
    let y = (block / BLOCKS_ACROSS) as i32 * BLOCK_DOTS as i32;
    *sprite = Sprite {
        x: (MIDDLE_COLUMN + if left { -x - 64 } else { x }) as i16,
        y: (MIDDLE_LINE + if up { -y - 64 } else { y }) as i16,
        tile: block_first_tile(block) as u16,
        priority: 3,
        hflip: left,
        vflip: up,
        shown: true,
        wide: BLOCK_TILES as u8,
        high: BLOCK_TILES as u8,
        ..Sprite::default()
    };
}

fn make_star(
    picture_tunnel: &TunnelPicture,
    resources: &mut VideoResources,
    picture: &mut Picture,
    sine_table: &[i8],
) {
    const RAYS: u32 = 65;
    const WAYS: u32 = 4;
    resources.tiles_clear(picture_tunnel.star_tiles, 0, STAR_TILES_COUNT);
    for angle in 0..RAYS {
        draw_ray(picture_tunnel, resources, sine_table, angle);
    }
    resources.tiles_changed(picture_tunnel.star_tiles, 0, STAR_TILES_COUNT);
    for n in 0..BLOCKS * WAYS {
        let block = n / WAYS;
        if let Some(sprite) = picture.sprites.get_mut(n as usize) {
            put_block(sprite, block, n & 1 != 0, n & 2 != 0);
        }
    }
}

fn show_ground_colours(
    picture: &mut Picture,
    screen: &FieldScreenTables<'_>,
    sine_table: &[i8],
    frame: u32,
) {
    const FIRST_TINTED: usize = 16;
    const BLUE: u16 = 0x7C00;
    for (n, colour) in picture
        .colours
        .iter_mut()
        .take(TUNNEL_GROUND_COLOURS)
        .enumerate()
    {
        let blue = screen
            .tunnel_ground_blues
            .get(n)
            .copied()
            .unwrap_or(0);
        let red = screen
            .tunnel_ground_reds
            .get(n)
            .copied()
            .unwrap_or(0);
        *colour = (blue << 10) | red;
    }
    for n in 0..TUNNEL_TINTS {
        let Some(colour) = picture.colours.get_mut(FIRST_TINTED + n) else {
            break;
        };
        let shade = u32::from(screen.tunnel_tint_shades.get(n).copied().unwrap_or(0));
        let red = (sine_from_0(sine_table, frame) * shade) >> 8;
        let green = (sine_from_0(sine_table, !frame) * shade) >> 8;
        *colour = (*colour & BLUE) | ((green as u16) << 5) | red as u16;
    }
}

fn show_star_colours(
    picture: &mut Picture,
    screen: &FieldScreenTables<'_>,
    frame: u32,
) {
    for n in 0..STAR_TURN {
        let value = screen
            .tunnel_star_blues
            .get(1 + (n + 2 * frame as usize) % STAR_TURN)
            .copied()
            .unwrap_or(0);
        if let Some(colour) = picture.colours.get_mut(STAR_COLOURS + 1 + n) {
            *colour = value << 10;
        }
    }
}

/// `TunnelPictureMake`: sets the tunnel's picture up.
pub fn tunnel_picture_make(
    picture_tunnel: &TunnelPicture,
    resources: &mut VideoResources,
    picture: &mut Picture,
    sine_table: &[i8],
) {
    const MODE: u8 = 3;
    picture.reset();
    picture.wide = true;
    picture.tall = true;
    picture.mode = MODE;
    picture.sprite_tiles = Some(picture_tunnel.star_tiles);
    picture.sub = SHOW_SPRITES;
    picture.math_with_sub = true;
    picture.math_half = true;
    picture.math_layers = SHOW_1;
    make_ground(picture_tunnel, resources, sine_table);
    make_star(picture_tunnel, resources, picture, sine_table);
}

/// `TunnelPictureShow`: shows a frame of the tunnel.
pub fn tunnel_picture_show(
    picture_tunnel: &TunnelPicture,
    picture: &mut Picture,
    view: &View,
    screen: &FieldScreenTables<'_>,
    sine_table: &[i8],
    frame: u32,
) {
    show_ground(picture_tunnel, picture, view, frame);
    show_ground_colours(picture, screen, sine_table, frame);
    show_star_colours(picture, screen, frame);
}

const _: () = {
    let _ = (TUNNEL_GROUND_COLOURS, TUNNEL_STAR_BLUES);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::FieldScreenTables;
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    fn screen_tables() -> FieldScreenTables<'static> {
        FieldScreenTables {
            window_frame_tiles: vec![],
            window_design_colours: vec![],
            window_pointer_tiles: vec![],
            small_sprite_tiles: vec![],
            credits_tiles: vec![],
            credits_texts: BlockSet::from_parts(vec![0, 0], &[]),
            tunnel_window_sizes: vec![],
            tunnel_flicker_levels: vec![],
            tunnel_ground_reds: vec![1; TUNNEL_GROUND_COLOURS],
            tunnel_ground_blues: vec![2; TUNNEL_GROUND_COLOURS],
            tunnel_star_blues: vec![3; TUNNEL_STAR_BLUES],
            tunnel_tint_shades: vec![1; TUNNEL_TINTS],
        }
    }

    #[test]
    fn tunnel_picture_makes_ground_star_and_colours() {
        let mut resources = VideoResources::new();
        let tunnel = TunnelPicture::new(&mut resources);
        let mut picture = Picture::new();
        let sine = vec![127i8; 256];
        let screen = screen_tables();
        tunnel_picture_make(&tunnel, &mut resources, &mut picture, &sine);
        assert!(picture.wide && picture.tall);
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.sub, SHOW_SPRITES);
        assert_eq!(picture.sprite_tiles, Some(tunnel.star_tiles));
        assert_eq!(
            resources
                .tile(tunnel.ground_tiles, 5)
                .map(|t| t.dots[0][0]),
            Some(5)
        );
        assert_eq!(
            resources
                .map_cell(tunnel.ground_map, 0, 0)
                .map(|c| c.tile),
            Some(127)
        );
        assert_eq!(picture.sprites[0].x, 128);
        assert_eq!(picture.sprites[0].y, 112);
        assert_eq!(picture.sprites[1].x, 64);
        assert!(picture.sprites[1].hflip);
        assert!(picture.sprites[0].shown);
        assert_eq!(picture.sprites[0].wide, 8);
        let view = View::default();
        tunnel_picture_show(&tunnel, &mut picture, &view, &screen, &sine, 0);
        assert!(picture.ground.on);
        assert_eq!(picture.ground.tiles, Some(tunnel.ground_tiles));
        assert!(picture.ground_edge(0).x.is_finite());
        assert_eq!(picture.colours[0], (2 << 10) | 1);
        assert_eq!(picture.colours[16] & 0x7C00, 2 << 10);
        assert_eq!(picture.colours[129], 3 << 10);
    }
}
