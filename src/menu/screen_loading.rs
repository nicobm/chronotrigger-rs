//! `screen_loading.c`: the menus' tiles and colours.

use crate::menu::{
    menu_colours, FACES, FACE_TILES, FRONT_EXCHANGE, FRONT_LOADED, TILES_FACES,
    TILES_LOADED, TILES_MODE, TILES_SHOP_NUMBERS,
};
use crate::video::lines::Tile;
use crate::video::picture::{Picture, TileSetId, VideoResources};

/// The picture tables a menu loads.
pub struct MenuPictureData<'a> {
    pub loaded_tiles: &'a [Tile],
    pub loaded_front_tiles: &'a [Tile],
    pub loaded_sprite_tiles: &'a [Tile],
    pub first_colours: &'a [u16],
    pub face_tiles: &'a [[Tile; FACE_TILES]],
    pub shop_number_tiles: &'a [Tile],
    pub mode_tiles: &'a [Tile],
    pub exchange_tiles: &'a [Tile],
}

/// What loading the player's window design asks of the settings module.
pub trait ScreenLoadingHost {
    fn menu_settings_load_window(
        &mut self,
        resources: &mut VideoResources,
        picture: &mut Picture,
        menu_tiles: TileSetId,
        game: &crate::system::game::Game,
    );
}

/// `MenuLoadPictures`: loads what is there when the menus open: letters,
/// windows, small pictures, faces, the numbers of the shops and the hand, and
/// the colours that are the same for all screens. Last come the tiles and
/// colours of the player's window design.
#[allow(clippy::too_many_arguments)]
pub fn menu_load_pictures(
    resources: &mut VideoResources,
    picture: &mut Picture,
    tiles: TileSetId,
    front_tiles: TileSetId,
    sprite_tiles: TileSetId,
    data: &MenuPictureData<'_>,
    game: &crate::system::game::Game,
    host: &mut dyn ScreenLoadingHost,
) {
    resources.tiles_write(tiles, u32::from(TILES_LOADED), data.loaded_tiles);
    for (face, face_tiles) in data.face_tiles.iter().enumerate().take(FACES) {
        resources.tiles_write(
            tiles,
            u32::from(TILES_FACES) + face as u32 * FACE_TILES as u32,
            face_tiles,
        );
    }
    resources.tiles_write(
        tiles,
        u32::from(TILES_SHOP_NUMBERS),
        data.shop_number_tiles,
    );
    resources.tiles_write(tiles, u32::from(TILES_MODE), data.mode_tiles);
    resources.tiles_write(
        front_tiles,
        u32::from(FRONT_LOADED),
        data.loaded_front_tiles,
    );
    resources.tiles_write(
        front_tiles,
        u32::from(FRONT_EXCHANGE),
        data.exchange_tiles,
    );
    resources.tiles_write(sprite_tiles, 0, data.loaded_sprite_tiles);
    menu_colours(picture, 0, data.first_colours);
    host.menu_settings_load_window(resources, picture, tiles, game);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{MENU_FRONT_TILES, MENU_SPRITE_TILES, MENU_TILES};

    struct Host {
        loaded: bool,
    }

    impl ScreenLoadingHost for Host {
        fn menu_settings_load_window(
            &mut self,
            _resources: &mut VideoResources,
            _picture: &mut Picture,
            _menu_tiles: TileSetId,
            _game: &crate::system::game::Game,
        ) {
            self.loaded = true;
        }
    }

    #[test]
    fn loading_writes_every_tile_group_and_colours() {
        let mut resources = VideoResources::new();
        let tiles = resources.add_tile_set(16, MENU_TILES as u32);
        let front = resources.add_tile_set(4, MENU_FRONT_TILES as u32);
        let sprite = resources.add_tile_set(16, MENU_SPRITE_TILES as u32);
        let mut picture = Picture::new();
        let loaded = vec![Tile { dots: [[3; 8]; 8] }; 2];
        let front_loaded = vec![Tile { dots: [[5; 8]; 8] }];
        let sprite_loaded = vec![Tile { dots: [[7; 8]; 8] }];
        let faces = vec![[Tile { dots: [[9; 8]; 8] }; FACE_TILES]; 1];
        let exchange = vec![Tile { dots: [[11; 8]; 8] }];
        let colours: Vec<u16> = (0..256).map(|n| n as u16).collect();
        let data = MenuPictureData {
            loaded_tiles: &loaded,
            loaded_front_tiles: &front_loaded,
            loaded_sprite_tiles: &sprite_loaded,
            first_colours: &colours,
            face_tiles: &faces,
            shop_number_tiles: &[],
            mode_tiles: &[],
            exchange_tiles: &exchange,
        };
        let mut host = Host { loaded: false };
        let game = crate::system::game::Game::default();
        menu_load_pictures(&mut resources, &mut picture, tiles, front, sprite, &data, &game, &mut host);
        assert!(host.loaded);
        assert_eq!(resources.tile(tiles, 1).map(|t| t.dots[0][0]), Some(3));
        assert_eq!(
            resources
                .tile(tiles, u32::from(TILES_FACES))
                .map(|t| t.dots[0][0]),
            Some(9)
        );
        assert_eq!(
            resources
                .tile(front, u32::from(FRONT_EXCHANGE))
                .map(|t| t.dots[0][0]),
            Some(11)
        );
        assert_eq!(resources.tile(sprite, 0).map(|t| t.dots[0][0]), Some(7));
        assert_eq!(picture.colours[255], 255);
    }
}
