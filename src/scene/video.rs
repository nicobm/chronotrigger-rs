//! `scene_video.c`: the scenes' tiles and maps.
//!
//! The reference's global TileSets/TileMaps become typed arena IDs in
//! [`VideoResources`]; one [`SceneVideo`] holds the scene's five sets and maps.

use crate::video::picture::{
    Cell, LAYERS, Picture, Tile, TileMapId, TileSetId, VideoResources,
};

pub const SCENE_PLANE_CELLS: u16 = 128;
pub const SCENE_MAP_WIDTH: u16 = 256;
pub const SCENE_MAP_HEIGHT: u16 = 64;
pub const FIELD_LAYERS: usize = 3;
pub const FIELD_MAP_CELLS: u32 = 128;

/// `FieldCut`: what of the picture shows the place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldCut {
    pub left: i16,
    pub right: i16,
    pub top: i16,
    pub foot: i16,
}

/// The scene's tile sets and maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneVideo {
    pub sprite_tiles: TileSetId,
    pub tiles: TileSetId,
    pub fine_tiles: TileSetId,
    pub over_tiles: TileSetId,
    pub plane_tiles: TileSetId,
    pub plane_map: TileMapId,
    pub maps: [TileMapId; LAYERS],
}

impl SceneVideo {
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        let sprite_tiles = resources.add_tile_set(16, 2048);
        let tiles = resources.add_tile_set(16, 1024);
        let fine_tiles = resources.add_tile_set(256, 512);
        let over_tiles = resources.add_tile_set(4, 512);
        let plane_tiles = resources.add_tile_set(256, 256);
        let plane_map = resources.add_tile_map(SCENE_PLANE_CELLS, SCENE_PLANE_CELLS);
        let maps = [
            resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT),
            resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT),
            resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT),
            resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT),
        ];
        Self {
            sprite_tiles,
            tiles,
            fine_tiles,
            over_tiles,
            plane_tiles,
            plane_map,
            maps,
        }
    }

    /// `SceneVideoClear`: empties the sets and maps for the next scene.
    pub fn clear(&self, resources: &mut VideoResources) {
        resources.tiles_clear(self.sprite_tiles, 0, 2048);
        resources.tiles_clear(self.tiles, 0, 1024);
        resources.tiles_clear(self.fine_tiles, 0, 512);
        resources.tiles_clear(self.over_tiles, 0, 512);
        resources.tiles_clear(self.plane_tiles, 0, 256);
        resources.map_fill(
            self.plane_map,
            0,
            0,
            u32::from(SCENE_PLANE_CELLS),
            u32::from(SCENE_PLANE_CELLS),
            Cell::default(),
        );
        for map in self.maps {
            resources.map_fill(
                map,
                0,
                0,
                u32::from(SCENE_MAP_WIDTH),
                u32::from(SCENE_MAP_HEIGHT),
                Cell::default(),
            );
        }
    }

    /// `SceneMapPut`: cells row by row, `wide` in a row, to a place of a map.
    #[allow(clippy::too_many_arguments)]
    pub fn map_put(
        &self,
        resources: &mut VideoResources,
        map: TileMapId,
        x: u32,
        y: u32,
        wide: u32,
        high: u32,
        cells: &[Cell],
    ) {
        let height = resources.tile_map(map).map_or(1, |m| u32::from(m.height.max(1)));
        for row in 0..high {
            for column in 0..wide {
                let Some(&cell) = cells.get((row * wide + column) as usize) else {
                    continue;
                };
                if let Some(slot) = resources.map_at(map, x + column, y + row) {
                    *slot = cell;
                }
            }
            resources.map_changed(map, (y + row) % height, 1);
        }
    }

    /// `ScenePlaneShows`: only a turned plane and sprites.
    pub fn plane_shows(&self, picture: &mut Picture, outside: u8) {
        picture.mode = 3;
        picture.ground.outside = outside;
        picture.sprite_tiles = Some(self.sprite_tiles);
    }

    /// `SceneLayerShows`: a layer shows a set of scene tiles and its map.
    pub fn layer_shows(&self, picture: &mut Picture, layer: usize, tiles: TileSetId) {
        if let Some(slot) = picture.layer.get_mut(layer) {
            slot.tiles = Some(tiles);
            slot.map = self.maps.get(layer).copied();
        }
    }

    /// `SceneDotOf`: the colour of a dot of a layer, by row and column.
    #[must_use]
    pub fn dot_of(
        &self,
        resources: &VideoResources,
        tiles: TileSetId,
        map: TileMapId,
        x: i32,
        y: i32,
    ) -> u8 {
        let Some(cell) = resources.map_cell(map, (x >> 3) as u32, (y >> 3) as u32) else {
            return 0;
        };
        let column = (x as u32) % 8;
        let row = (y as u32) % 8;
        let tile = resources.tile(tiles, u32::from(cell.tile));
        let Some(tile) = tile else {
            return 0;
        };
        let dot = tile.dots[if cell.vflip != 0 { 7 - row } else { row } as usize]
            [if cell.hflip != 0 { 7 - column } else { column } as usize];
        if dot != 0 {
            let colours = resources
                .tile_set(tiles)
                .map_or(16, |set| set.colours);
            (u32::from(cell.palette) * u32::from(colours) + u32::from(dot)) as u8
        } else {
            0
        }
    }
}

/// `SceneFieldScrollX`: a layer's field scroll less the screen's slide.
#[must_use]
pub const fn scene_field_scroll_x(scroll_x: i32, slide_x: i16) -> i32 {
    scroll_x - slide_x as i32
}

/// `SceneFieldScrollY`: a layer's field scroll less the screen's slide.
#[must_use]
pub const fn scene_field_scroll_y(scroll_y: i32, slide_y: i16) -> i32 {
    scroll_y - slide_y as i32
}

/// `SceneTakeFieldLayer`: copies the place's visible layer onto cells of the
/// same numbers, as far as the place goes.
#[allow(clippy::too_many_arguments)]
pub fn scene_take_field_layer(
    resources: &mut VideoResources,
    to: TileMapId,
    field_map: TileMapId,
    scroll_x: i32,
    scroll_y: i32,
    slide_x: i16,
    slide_y: i16,
    cut: FieldCut,
) {
    const DOTS: i32 = 8;
    const AROUND_COLUMNS: i32 = 32;
    const AROUND_ROWS: i32 = 28;
    let Some(map) = resources.tile_map(to) else {
        return;
    };
    let width = i32::from(map.width);
    let height = i32::from(map.height);
    let scroll_x = scene_field_scroll_x(scroll_x, slide_x);
    let scroll_y = scene_field_scroll_y(scroll_y, slide_y) + 1;
    let left = (scroll_x >> 3) - (width - AROUND_COLUMNS) / 2;
    let top = (scroll_y >> 3) - (height - AROUND_ROWS) / 2;
    for row in top..top + height {
        let line = row * DOTS - scroll_y;
        let there = line + DOTS > i32::from(cut.top) && line <= i32::from(cut.foot);
        for column in left..left + width {
            let x = column * DOTS - scroll_x;
            let cell = if there && x + DOTS > i32::from(cut.left) && x <= i32::from(cut.right) {
                resources
                    .map_cell(
                        field_map,
                        (column as u32) % FIELD_MAP_CELLS,
                        (row as u32) % FIELD_MAP_CELLS,
                    )
                    .unwrap_or_default()
            } else {
                Cell::default()
            };
            if let Some(slot) = resources.map_at(to, column as u32, row as u32) {
                *slot = cell;
            }
        }
    }
    resources.map_changed(to, 0, height.max(0) as u32);
}

/// A tile with one dot set, for tests and synthetic maps.
#[must_use]
pub fn tile_with_dot(dot: u8) -> Tile {
    let mut tile = Tile::default();
    tile.dots[0][0] = dot;
    tile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::lines::Cell;

    #[test]
    fn maps_tiles_and_dots_round_trip() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        resources.tiles_write(
            video.sprite_tiles,
            1,
            &[tile_with_dot(2)],
        );
        let cells = [
            Cell {
                tile: 1,
                palette: 1,
                ..Cell::default()
            },
            Cell::default(),
        ];
        video.map_put(
            &mut resources,
            video.maps[0],
            2,
            3,
            2,
            1,
            &cells,
        );
        let cell = resources.map_cell(video.maps[0], 2, 3).expect("cell");
        assert_eq!(cell.tile, 1);
        assert_eq!(
            video.dot_of(&resources, video.sprite_tiles, video.maps[0], 16, 24),
            18
        );
        assert_eq!(
            video.dot_of(&resources, video.sprite_tiles, video.maps[0], 17, 25),
            0
        );
        video.plane_shows(&mut Picture::new(), 1);
        video.clear(&mut resources);
        assert_eq!(
            resources.map_cell(video.maps[0], 2, 3),
            Some(Cell::default())
        );
    }

    #[test]
    fn field_layer_is_copied_with_scroll_and_cut() {
        let mut resources = VideoResources::new();
        let _video = SceneVideo::new(&mut resources);
        let field = resources.add_tile_map(128, 128);
        let target = resources.add_tile_map(64, 32);
        let cell = Cell {
            tile: 7,
            palette: 2,
            ..Cell::default()
        };
        resources.map_fill(field, 0, 0, 128, 128, cell);
        scene_take_field_layer(
            &mut resources,
            target,
            field,
            0,
            0,
            0,
            0,
            FieldCut {
                left: 0,
                right: 255,
                top: 0,
                foot: 223,
            },
        );
        let copied = resources.map_cell(target, 20, 16).expect("target cell");
        assert_eq!(copied.tile, 7);
        assert_eq!(copied.palette, 2);
    }
}
