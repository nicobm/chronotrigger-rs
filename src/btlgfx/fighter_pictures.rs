//! `fighter_pictures.c`: a figure's picture: the tiles and sprites of one
//! pose.

use crate::btlgfx::art::{BattleArt, figure_tile};
use crate::btlgfx::figures::{FIGHTERS, FigurePicture};
use crate::data::cursor::DataRecord;
use crate::data::tables::GameTables;
use crate::data::tables::field::{
    FigureLook, LookSize, POSE_TILE, POSE_TILE_FLIPPED, PoseSprite, look_sprites,
};
use crate::video::picture::{Sprite, Tile, VideoResources};

/// Where a figure's poses and tiles come from (`figure_tiles`, `figure_poses`
/// and `character_looks`).
pub trait FigurePictureSource {
    fn pose_count(&self, look: &FigureLook) -> usize;
    fn pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>>;
    fn tiles(&self, look: &FigureLook) -> Option<Vec<Tile>>;
}

impl FigurePictureSource for GameTables<'_> {
    fn pose_count(&self, look: &FigureLook) -> usize {
        let count = look_sprites(look.size);
        if count == 0 {
            return 0;
        }
        self.figure_poses
            .get(usize::from(look.poses))
            .map_or(0, |block| block.len() / (count * PoseSprite::SIZE))
    }

    fn pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>> {
        self.figure_pose(look, pose)
    }

    fn tiles(&self, look: &FigureLook) -> Option<Vec<Tile>> {
        let block = self.figure_tiles.get(usize::from(look.figure))?;
        crate::data::cursor::parse_records(block).ok()
    }
}

fn put_tile(
    resources: &mut VideoResources,
    art: BattleArt,
    place: u32,
    tiles: &[Tile],
    wanted: u16,
) {
    const DOTS: usize = 8;
    let number = usize::from(wanted & POSE_TILE);
    let source = if number == 0 { None } else { tiles.get(number) };
    let tile = if let Some(source) = source {
        let mut tile = *source;
        if wanted & POSE_TILE_FLIPPED != 0 {
            for row in 0..DOTS {
                for column in 0..DOTS {
                    tile.dots[row][column] = source.dots[row][DOTS - 1 - column];
                }
            }
        }
        tile
    } else {
        Tile::default()
    };
    if let Some(set) = resources.tile_set_mut(art.sprite_tiles)
        && let Some(slot) = set.tiles.get_mut(place as usize)
    {
        *slot = tile;
    }
}

/// `BattleGfxBuildPicture`: gives a figure the picture of one pose unless it
/// already has it.
pub fn battle_gfx_build_picture<S: FigurePictureSource + ?Sized>(
    resources: &mut VideoResources,
    art: BattleArt,
    pictures: &mut [FigurePicture; FIGHTERS],
    figure: usize,
    requested: u8,
    source: &S,
) {
    let Some(own) = pictures.get_mut(figure) else {
        return;
    };
    let count = look_sprites(own.look.size);
    let mut picture = requested;
    if own.look.size == LookSize::Huge as u8 {
        picture = own.first_picture;
    }
    if own.picture == picture || usize::from(picture) >= source.pose_count(&own.look) {
        return;
    }
    let Some(pose) = source.pose(&own.look, usize::from(picture)) else {
        return;
    };
    let Some(tiles) = source.tiles(&own.look) else {
        return;
    };
    own.picture = picture;
    own.room = if own.room_listed == 0 { 1 } else { 0 };
    own.sprite_count = count as u8;
    for n in 0..count {
        let Some(sprite) = pose.get(n).copied() else {
            continue;
        };
        let tile = figure_tile(figure as u32, u32::from(own.room), n as u32);
        put_tile(resources, art, u32::from(tile), &tiles, sprite.tiles[0]);
        put_tile(resources, art, u32::from(tile) + 1, &tiles, sprite.tiles[1]);
        put_tile(resources, art, u32::from(tile) + 16, &tiles, sprite.tiles[2]);
        put_tile(resources, art, u32::from(tile) + 17, &tiles, sprite.tiles[3]);
        if let Some(slot) = own.sprites.get_mut(n) {
            *slot = Sprite {
                x: i16::from(sprite.dx),
                y: i16::from(sprite.dy),
                tile,
                large: true,
                shown: true,
                ..Sprite::default()
            };
        }
    }
    resources.tiles_changed(
        art.sprite_tiles,
        u32::from(figure_tile(figure as u32, u32::from(own.room), 0)),
        crate::btlgfx::art::FIGURE_ROOM,
    );
}

/// `forget_picture`: asks for the picture to be built again.
pub fn forget_picture(picture: &mut FigurePicture) {
    picture.picture = crate::btlgfx::figures::NO_PICTURE;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigurePicture;
    use std::collections::HashMap;

    struct Source {
        poses: HashMap<u16, Vec<Vec<PoseSprite>>>,
        tiles: Vec<Tile>,
    }

    impl FigurePictureSource for Source {
        fn pose_count(&self, look: &FigureLook) -> usize {
            self.poses
                .get(&look.poses)
                .map_or(0, |poses| poses.len())
        }

        fn pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>> {
            self.poses.get(&look.poses)?.get(pose).cloned()
        }

        fn tiles(&self, _look: &FigureLook) -> Option<Vec<Tile>> {
            Some(self.tiles.clone())
        }
    }

    fn sprite(n: u16) -> PoseSprite {
        PoseSprite {
            dx: n as i8,
            dy: -(n as i8),
            tiles: [1, 2, 3, 4 | POSE_TILE_FLIPPED],
        }
    }

    fn source() -> Source {
        let mut tiles = vec![Tile::default(); 8];
        for (index, tile) in tiles.iter_mut().enumerate().skip(1) {
            tile.dots[0][0] = index as u8;
            tile.dots[0][7] = 100 + index as u8;
        }
        let mut poses = HashMap::new();
        poses.insert(
            0,
            vec![
                vec![sprite(0), sprite(1), sprite(2), sprite(3)],
                vec![sprite(4), sprite(5), sprite(6), sprite(7)],
            ],
        );
        Source { poses, tiles }
    }

    #[test]
    fn builds_pose_tiles_sprites_and_toggles_room() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let source = source();
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[2].look = FigureLook {
            figure: 0,
            poses: 0,
            size: LookSize::Small as u8,
            ..FigureLook::default()
        };
        pictures[2].room_listed = 0;
        battle_gfx_build_picture(&mut resources, art, &mut pictures, 2, 1, &source);
        assert_eq!(pictures[2].picture, 1);
        assert_eq!(pictures[2].room, 1);
        assert_eq!(pictures[2].sprite_count, 4);
        assert_eq!(pictures[2].sprites[0].tile, figure_tile(2, 1, 0));
        assert!(pictures[2].sprites[0].large);
        let set = resources.tile_set(art.sprite_tiles).expect("battle sprites");
        let first = usize::from(figure_tile(2, 1, 0));
        assert_eq!(set.tiles[first].dots[0][0], 1);
        assert_eq!(set.tiles[first + 1].dots[0][0], 2);
        assert_eq!(set.tiles[first + 16].dots[0][0], 3);
        assert_eq!(set.tiles[first + 17].dots[0][0], 100 + 4);
        assert_eq!(set.tiles[first + 17].dots[0][7], 4);
        assert_eq!(set.tiles[first + 16].dots[0][7], 100 + 3);
        assert_eq!(pictures[2].room, 1);
        pictures[2].room_listed = 1;
        battle_gfx_build_picture(&mut resources, art, &mut pictures, 2, 0, &source);
        assert_eq!(pictures[2].room, 0);
        assert_eq!(pictures[2].sprites[0].x, 0);
        assert_eq!(pictures[2].sprites[0].tile, figure_tile(2, 0, 0));
    }

    #[test]
    fn huge_figures_keep_their_first_picture_and_invalid_requests_do_nothing() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let source = source();
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].look = FigureLook {
            poses: 0,
            size: LookSize::Huge as u8,
            ..FigureLook::default()
        };
        pictures[0].first_picture = 1;
        battle_gfx_build_picture(&mut resources, art, &mut pictures, 0, 0, &source);
        assert_eq!(pictures[0].picture, 1);
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].look = FigureLook {
            poses: 0,
            size: LookSize::Small as u8,
            ..FigureLook::default()
        };
        battle_gfx_build_picture(&mut resources, art, &mut pictures, 0, 4, &source);
        assert_eq!(pictures[0].picture, 0xFF);
        forget_picture(&mut pictures[0]);
        assert_eq!(pictures[0].picture, 0xFF);
    }
}
