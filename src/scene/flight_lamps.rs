//! `flight_lamps.c`: the far lamps of the villages under the ending flight.

use crate::data::tables::scenes::FLIGHT_DAY_CELLS;
use crate::scene::video::SceneVideo;
use crate::scene::{SCENE_NEARNESS_LEAST, SceneEye, SceneGround, SceneState};
use crate::video::picture::{
    Figure, LAYER_1, Picture, SCREEN_WIDTH, TileSetId, VideoResources,
};
use crate::video::view::View;

const LAND_DOTS: i32 = (FLIGHT_DAY_CELLS * 8) as i32;
const LAMPS_MOST: usize = 4096;
const SHOWN_MOST: usize = 1023;
const LAMP_COLOURS: [u8; 9] = [16, 17, 18, 20, 21, 32, 48, 64, 80];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lamp {
    pub x: u16,
    pub y: u16,
    pub kind: u8,
    pub rank: f32,
}

/// The flight's lamps and their small tile set.
#[derive(Clone, Debug, Default)]
pub struct FlightLamps {
    pub lamps: Vec<Lamp>,
    pub found: bool,
    pub tiles: Option<TileSetId>,
}

#[derive(Clone, Copy)]
struct Sight {
    along: f32,
    aside: f32,
    square: f32,
    centre_x: f32,
    centre_y: f32,
    turning_row: f32,
    nearness: f32,
    first: f32,
    end: f32,
}

fn kind_of(colour: u8) -> Option<u8> {
    LAMP_COLOURS
        .iter()
        .position(|&lamp| lamp == colour)
        .map(|kind| kind as u8)
}

fn place_on_screen(
    sight: &Sight,
    to_x: f32,
    to_y: f32,
    picture: &Picture,
    view: &View,
) -> Option<(f32, f32, f32)> {
    let across = (sight.along * to_x - sight.aside * to_y) / sight.square;
    let down = (sight.aside * to_x + sight.along * to_y) / sight.square;
    if down >= 1.0 {
        return None;
    }
    let row = (sight.turning_row + down * (sight.nearness - sight.first)) / (1.0 - down);
    let near = sight.nearness + row - sight.first;
    if near < SCENE_NEARNESS_LEAST || row < sight.first || row >= sight.end {
        return None;
    }
    let x = across * near + SCREEN_WIDTH as f32 / 2.0;
    let y = row;
    let dots = sight.square / (near * near) * (near + sight.turning_row - row) / near;
    if x > picture.first_column(view) as f32
        && x < picture.last_column(view) as f32 + 1.0
    {
        Some((x, y, dots))
    } else {
        None
    }
}

fn nearest_way(lamp: f32, from: f32) -> f32 {
    let value = lamp + 0.5 - from;
    let round = LAND_DOTS as f32;
    let quotient = (value / round).round_ties_even();
    value - quotient * round
}

impl SceneState {
    fn flight_find_lamps(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        day_map: &[u8],
    ) {
        if self.flight_lamps.found {
            return;
        }
        let tiles = if let Some(tiles) = self.flight_lamps.tiles {
            tiles
        } else {
            let tiles = resources.add_tile_set(256, LAMP_COLOURS.len() as u32);
            self.flight_lamps.tiles = Some(tiles);
            tiles
        };
        for (kind, &colour) in LAMP_COLOURS.iter().enumerate() {
            for dot in 0..64 {
                if let Some(tile) = resources
                    .tile_set_mut(tiles)
                    .and_then(|set| set.tiles.get_mut(kind))
                {
                    tile.dots[dot / 8][dot % 8] = colour;
                }
            }
        }
        resources.tiles_changed(tiles, 0, LAMP_COLOURS.len() as u32);
        self.flight_lamps.lamps.clear();
        for row in 0..FLIGHT_DAY_CELLS as u32 {
            for column in 0..FLIGHT_DAY_CELLS as u32 {
                let at = (row as usize) * FLIGHT_DAY_CELLS + column as usize;
                let tile_index = usize::from(day_map.get(at).copied().unwrap_or(0));
                let Some(tile) = resources
                    .tile_set(video.plane_tiles)
                    .and_then(|set| set.tiles.get(tile_index))
                    .copied()
                else {
                    continue;
                };
                for y in 0..8u32 {
                    for x in 0..8u32 {
                        let Some(kind) = kind_of(tile.dots[y as usize][x as usize]) else {
                            continue;
                        };
                        if self.flight_lamps.lamps.len() >= LAMPS_MOST {
                            continue;
                        }
                        let lx = (8 * column + x) as u16;
                        let ly = (8 * row + y) as u16;
                        let mixed = (u32::from(lx)
                            .wrapping_mul(0x9E37_79B1)
                            ^ u32::from(ly).wrapping_mul(0x85EB_CA77))
                        .wrapping_mul(0xC2B2_AE3D);
                        self.flight_lamps.lamps.push(Lamp {
                            x: lx,
                            y: ly,
                            kind,
                            rank: (mixed >> 16) as f32 / 65536.0,
                        });
                    }
                }
            }
        }
        self.flight_lamps.found = true;
    }

    /// `FlightLampsShow`: shows the far lamps of a ground seen in depth,
    /// under the flyer if there is one.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_lamps_show(
        &mut self,
        eye: &SceneEye,
        ground: &SceneGround,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        view: &View,
        day_map: &[u8],
    ) {
        let sight = Sight {
            along: crate::scene::ground::scene_cosine_fine(ground.angle) * ground.length,
            aside: crate::scene::ground::scene_sine_fine(ground.angle) * ground.length,
            square: ground.length * ground.length,
            centre_x: eye.centre_x,
            centre_y: eye.centre_y,
            turning_row: eye.centre_y - eye.scroll_y - 1.0,
            nearness: ground.nearness,
            first: f32::from(ground.first),
            end: f32::from(ground.end),
        };
        self.flight_find_lamps(video, resources, day_map);
        let Some(tiles) = self.flight_lamps.tiles else {
            return;
        };
        if sight.square == 0.0 {
            return;
        }
        let middle = -(sight.turning_row - sight.first) / sight.nearness / 2.0;
        let from_x = sight.centre_x + sight.aside * middle;
        let from_y = sight.centre_y + sight.along * middle;
        let mut shown = Vec::with_capacity(SHOWN_MOST + 1);
        for lamp in &self.flight_lamps.lamps {
            if shown.len() >= SHOWN_MOST {
                break;
            }
            let to_x = from_x + nearest_way(f32::from(lamp.x), from_x) - sight.centre_x;
            let to_y = from_y + nearest_way(f32::from(lamp.y), from_y) - sight.centre_y;
            if let Some((x, y, dots)) = place_on_screen(&sight, to_x, to_y, picture, view)
                && dots > 1.0
                && lamp.rank * dots < 1.0
            {
                let left = x - 0.5;
                let top = y - 0.5;
                shown.push(Figure {
                    tiles: Some(tiles),
                    tile: u16::from(lamp.kind),
                    wide: 1,
                    high: 1,
                    first_colour: 0,
                    layer: LAYER_1 as u8,
                    corner: [
                        [left, top],
                        [left + 1.0, top],
                        [left, top + 1.0],
                        [left + 1.0, top + 1.0],
                    ],
                });
            }
        }
        if let Some(flyer) = picture.figures.first().copied() {
            shown.push(flyer);
        }
        picture.figures = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::picture::{Tile, VideoResources};

    fn lamp_tables() -> Vec<u8> {
        let mut day = vec![0u8; FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS];
        day[0] = 1;
        day
    }

    #[test]
    fn finds_lamp_dots_and_builds_their_tiles() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let day_map = lamp_tables();
        let mut tile = Tile::default();
        tile.dots[0][0] = 16;
        tile.dots[1][1] = 17;
        tile.dots[2][2] = 99;
        resources.tiles_write(video.plane_tiles, 1, &[tile]);
        scene.flight_find_lamps(&video, &mut resources, &day_map);
        assert!(scene.flight_lamps.found);
        assert_eq!(scene.flight_lamps.lamps.len(), 2);
        assert_eq!(scene.flight_lamps.lamps[0].kind, 0);
        assert_eq!(scene.flight_lamps.lamps[0].x, 0);
        assert_eq!(scene.flight_lamps.lamps[0].y, 0);
        assert_eq!(scene.flight_lamps.lamps[1].kind, 1);
        assert_eq!(scene.flight_lamps.lamps[1].x, 1);
        assert_eq!(scene.flight_lamps.lamps[1].y, 1);
        assert!(scene.flight_lamps.lamps.iter().all(|lamp| (0.0..1.0).contains(&lamp.rank)));
        let tiles = scene.flight_lamps.tiles.expect("lamp tiles");
        let set = resources.tile_set(tiles).expect("lamp set");
        assert_eq!(set.tiles[0].dots[0][0], LAMP_COLOURS[0]);
        assert_eq!(set.tiles[8].dots[7][7], LAMP_COLOURS[8]);
    }

    #[test]
    fn show_keeps_flyer_and_handles_empty_sight() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let day_map = lamp_tables();
        let eye = SceneEye::default();
        let ground = SceneGround {
            first: 0,
            end: 10,
            angle: 0.0,
            length: 0.0,
            nearness: 1.0,
            step: 1.0,
        };
        let mut picture = Picture::new();
        let view = View::default();
        let flyer = Figure {
            tile: 42,
            ..Figure::default()
        };
        picture.figures.push(flyer);
        scene.flight_lamps_show(
            &eye,
            &ground,
            &video,
            &mut resources,
            &mut picture,
            &view,
            &day_map,
        );
        assert_eq!(picture.figures.len(), 1);
        assert_eq!(picture.figures[0].tile, 42);
    }
}
