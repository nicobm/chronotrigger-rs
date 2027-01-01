//! `field_video.c`: the tiles, the maps and the state that a place's picture
//! is made of, and their way into `picture`.

use crate::field::field_view::{field_layer_slide_x, field_layer_slide_y, field_view_fit};
use crate::field::map_rooms::MapRoomsState;
use crate::field::map_sides::MapSidesState;
use crate::field::map_tiles_draw::{MapDrawTables, MapTilesWaiting};
use crate::field::screen_shapes::ScreenShapesState;
use crate::field::{
    field_tint_colour, FieldMap, FieldScreen, ObjectPalette, FIELD_LAYERS, FIELD_OBJECTS, LAYER_1,
    LAYER_3,
};
use crate::video::lines::{ColourRegion, LineSet, WINDOW_USE_COUNT};
use crate::video::picture::{
    Cell, Picture, PictureCut, Sprite, TileMapId, TileSetId, VideoResources, Window, SPRITES,
};
use crate::video::view::View;

pub const FIELD_SIDE_TILES: u32 = 1024;
pub const FIELD_GROUND_TILES: u32 = FIELD_SIDE_TILES + 8192;
pub const FIELD_FRAME_TILES: u32 = 0x0F0;
pub const FIELD_FRAME_TILES_MORE: u32 = 0x3FC;
pub const FIELD_OVER_TILES: u32 = FIELD_SIDE_TILES + 8192;
pub const FIELD_OVER_POINTER: u32 = 0x0FC;
pub const FIELD_OVER_LETTERS: u32 = 0x100;
pub const FIELD_SPRITE_TILES: u32 = 0x200 + 64 * 2 * (6 * 16);
pub const FIELD_FIGURE_PALETTES: u8 = 8;
pub const FIELD_MAP_CELLS: usize = 128;
pub const FIELD_MAP_ROWS: u16 = 192;

/// The state and engine handles of the field's picture.
#[derive(Clone, Debug)]
pub struct FieldVideo {
    pub ground_tiles: TileSetId,
    pub over_tiles: TileSetId,
    pub sprite_tiles: TileSetId,
    pub maps: [TileMapId; FIELD_LAYERS],
    pub sprites: [Sprite; SPRITES],
    pub sprite_count: u16,
    pub slide_x: i16,
    pub slide_y: i16,
    pub cut: PictureCut,
    pub waiting: MapTilesWaiting,
    pub sides: MapSidesState,
    pub rooms: MapRoomsState,
    pub screen_shapes: ScreenShapesState,
}

impl FieldVideo {
    /// Sets up the field's tile sets and maps in the picture resources.
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        let ground_tiles = resources.add_tile_set(16, FIELD_GROUND_TILES);
        let over_tiles = resources.add_tile_set(4, FIELD_OVER_TILES);
        let sprite_tiles = resources.add_tile_set(16, FIELD_SPRITE_TILES);
        let maps = [
            resources.add_tile_map(FIELD_MAP_CELLS as u16, FIELD_MAP_ROWS),
            resources.add_tile_map(FIELD_MAP_CELLS as u16, FIELD_MAP_ROWS),
            resources.add_tile_map(FIELD_MAP_CELLS as u16, FIELD_MAP_ROWS),
        ];
        Self {
            ground_tiles,
            over_tiles,
            sprite_tiles,
            maps,
            sprites: [Sprite::default(); SPRITES],
            sprite_count: 0,
            slide_x: 0,
            slide_y: 0,
            cut: PictureCut::default(),
            waiting: MapTilesWaiting::default(),
            sides: MapSidesState::default(),
            rooms: MapRoomsState::default(),
            screen_shapes: ScreenShapesState::default(),
        }
    }
}

/// `FieldPictureStart`: sets the picture up for the field.
pub fn field_picture_start(video: &FieldVideo, picture: &mut Picture) {
    picture.reset();
    picture.wide = true;
    picture.tall = true;
    picture.mode = 1;
    picture.layer_3_front = true;
    for layer in 0..FIELD_LAYERS {
        let shown = &mut picture.layer[layer];
        shown.tiles = Some(if layer == LAYER_3 {
            video.over_tiles
        } else {
            video.ground_tiles
        });
        shown.map = Some(video.maps[layer]);
    }
    picture.sprite_tiles = Some(video.sprite_tiles);
    picture.sprite_small = 8;
    picture.sprite_large = 16;
    picture.window = [Window { left: 1, right: 0 }; 2];
    picture.math_with_sub = true;
}

/// `FieldRowScroll`: the row scroll of a layer on a line, kept within the
/// place's own rows.
#[must_use]
pub fn field_row_scroll(scroll: i32, line: i32, rows: i32) -> i32 {
    let dots = rows * 8;
    let row = (scroll + line + 1) & (dots - 1);
    row - line - 1
}

fn show_layer(
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    picture: &mut Picture,
    view: &View,
    layer: usize,
) {
    const ROWS: i32 = FIELD_MAP_CELLS as i32 * 8;
    let first = picture.first_line(view);
    let last = picture.last_line(view);
    let shakes = !field_map.layers[layer].on_its_own;
    let across = field_screen.scroll_x[layer]
        + if shakes {
            i32::from(field_screen.shake_x)
        } else {
            0
        }
        - field_layer_slide_x(video, field_map, layer);
    let down = field_screen.scroll_y[layer]
        + if shakes {
            i32::from(field_screen.shake_y)
        } else {
            0
        }
        - field_layer_slide_y(video, field_map, layer);
    let scroll = field_row_scroll(down, first, FIELD_MAP_CELLS as i32);
    {
        let shown = &mut picture.layer[layer];
        shown.scroll_x = (across & (ROWS - 1)) as i16;
        shown.scroll_y = scroll as i16;
    }
    if scroll + last + 1 >= ROWS {
        let field = crate::video::lines::LINE_SCROLL_Y + layer as u32;
        let mut lines = picture.lines_tall(field);
        for line in first..=last {
            lines.set(
                line,
                field_row_scroll(down, line, FIELD_MAP_CELLS as i32),
            );
        }
    }
}

/// `FieldScreenShow`: shows `field_screen` in the picture.
#[allow(clippy::too_many_arguments)]
pub fn field_screen_show(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    picture: &mut Picture,
    view: &View,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    shown_colours: &[u16; 256],
) {
    picture.lines_off_all();
    for set in [
        LineSet::Main,
        LineSet::Sub,
        LineSet::WindowMain,
        LineSet::WindowSub,
    ] {
        picture.line_sets_off(set);
    }
    for window in 0..2 {
        picture.window[window] = Window { left: 1, right: 0 };
        picture.window_edges_off(window);
    }
    picture.window_use = [0; WINDOW_USE_COUNT];
    picture.window_main = 0;
    picture.window_sub = 0;
    picture.cut_on = false;
    field_view_fit(
        video,
        resources,
        field_map,
        field_screen,
        tables,
        picture,
        view,
    );
    for layer in 0..FIELD_LAYERS {
        show_layer(video, field_map, field_screen, picture, view, layer);
    }
    picture.off = field_screen.brightness == 0;
    picture.brightness = field_screen.brightness;
    picture.main = field_screen.main;
    picture.sub = field_screen.sub;
    picture.math_with_sub = true;
    picture.math_layers = field_screen.mixing.layers;
    picture.math_subtract = field_screen.mixing.subtract;
    picture.math_half = field_screen.mixing.half;
    picture.math_black = ColourRegion::Never;
    picture.math_off = field_screen.unmixed;
    picture.fixed_colour = field_tint_colour(field_screen.tint);
    picture.colours = *shown_colours;
}

/// `FieldSpritesShow`: shows the frame's sprites, with the objects' own
/// palettes.
#[allow(clippy::too_many_arguments)]
pub fn field_sprites_show(
    video: &FieldVideo,
    field_screen: &FieldScreen,
    picture: &mut Picture,
    object_palettes: &[ObjectPalette; FIELD_OBJECTS],
) {
    const OWN: usize = (FIELD_FIGURE_PALETTES as usize - 8) * 16;
    let right = i32::from(video.slide_x) - i32::from(field_screen.shake_x);
    let down = i32::from(video.slide_y) - i32::from(field_screen.shake_y);
    picture.sprite_tiles = Some(video.sprite_tiles);
    picture.sprite_small = 8;
    picture.sprite_large = 16;
    for (n, sprite) in picture.sprites.iter_mut().enumerate() {
        if n >= usize::from(video.sprite_count) {
            sprite.shown = false;
            continue;
        }
        let Some(source) = video.sprites.get(n) else {
            sprite.shown = false;
            continue;
        };
        *sprite = *source;
        sprite.x = (i32::from(sprite.x) + right) as i16;
        sprite.y = (i32::from(sprite.y) + down) as i16;
    }
    picture.side_sprites.clear();
    for (object, palette) in object_palettes.iter().enumerate() {
        let start = OWN + object * 16;
        if let Some(dest) = picture.more_colours.get_mut(start..start + 16) {
            dest.copy_from_slice(&palette.shown);
        }
    }
}

/// `FieldCutShow`: blackens what lies beyond the field's cut.
pub fn field_cut_show(video: &FieldVideo, picture: &mut Picture, view: &View) {
    picture.cut = video.cut;
    picture.cut_on = video.cut.left > picture.first_column(view) as i16
        || video.cut.right < picture.last_column(view) as i16
        || video.cut.top > picture.first_line(view) as i16
        || video.cut.foot < picture.last_line(view) as i16;
}

const _: () = {
    let _ = (Cell::default, LAYER_1, LAYER_3);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, PlaceRecord,
    };
    use crate::field::{
        FieldMap, FieldScreen, MapLayer, ObjectPalette, FIELD_OBJECTS,
    };
    use crate::video::picture::{Picture, Sprite, VideoResources};
    use crate::video::view::View;

    #[test]
    fn picture_start_screen_sprites_and_cut_work() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
        let mut picture = Picture::new();
        field_picture_start(&video, &mut picture);
        assert!(picture.wide && picture.tall);
        assert_eq!(picture.mode, 1);
        assert!(picture.layer_3_front);
        assert_eq!(picture.layer[0].tiles, Some(video.ground_tiles));
        assert_eq!(picture.layer[2].tiles, Some(video.over_tiles));
        assert_eq!(picture.layer[2].map, Some(video.maps[2]));
        assert_eq!(picture.sprite_tiles, Some(video.sprite_tiles));
        assert_eq!(picture.window[0], Window { left: 1, right: 0 });
        assert!(picture.math_with_sub);
        let empty = BlockSet::from_parts(vec![0, 0], &[]);
        let places = FieldPlacesTables {
            place_records: vec![],
            place_layouts: vec![],
            layout_tiles: vec![],
            layout_ground: vec![],
            ground_kinds: vec![],
            place_tile_sets: empty.clone(),
            place_over_sets: empty.clone(),
            ground_sheet_sets: vec![],
            ground_sheets: empty.clone(),
            over_sheets: empty.clone(),
            place_colours: vec![],
            place_exits: empty.clone(),
            place_chests: empty.clone(),
        };
        let sides = FieldSidesTables {
            side_set_of_place: vec![],
            side_sets: empty.clone(),
            side_looks: empty.clone(),
            side_art: empty.clone(),
            side_over_art: empty.clone(),
            side_tiles: vec![],
            place_rooms: empty,
        };
        let place = PlaceRecord::default();
        let tables = MapDrawTables {
            places: &places,
            sides: &sides,
            place: &place,
            place_index: 0,
        };
        let map = FieldMap {
            layers: [MapLayer {
                columns: 32,
                rows: 32,
                column_mask: 31,
                row_mask: 31,
                there: true,
                ..MapLayer::default()
            }; 3],
            limits: crate::data::tables::field::ScrollLimits {
                left: 0,
                right: 31,
                top: 0,
                bottom: 31,
            },
            ..FieldMap::default()
        };
        let mut screen = FieldScreen {
            brightness: 15,
            main: 3,
            sub: 1,
            ..FieldScreen::default()
        };
        screen.mixing.half = true;
        let view = View::default();
        let shown = [0u16; 256];
        field_screen_show(
            &mut video,
            &mut resources,
            &mut picture,
            &view,
            &map,
            &screen,
            &tables,
            &shown,
        );
        assert_eq!(picture.brightness, 15);
        assert!(!picture.off);
        assert_eq!(picture.main, 3);
        assert_eq!(picture.sub, 1);
        assert!(picture.math_half);
        assert_eq!(picture.layer[0].map, Some(video.maps[0]));
        video.sprites[0] = Sprite {
            x: 10,
            y: 20,
            tile: 5,
            palette: 8,
            priority: 3,
            shown: true,
            ..Sprite::default()
        };
        video.sprite_count = 1;
        let mut palettes = [ObjectPalette::default(); FIELD_OBJECTS];
        palettes[0].shown[1] = 0x1234;
        screen.shake_x = 2;
        screen.shake_y = -1;
        field_sprites_show(&video, &screen, &mut picture, &palettes);
        assert_eq!(picture.sprites[0].x, 8);
        assert_eq!(picture.sprites[0].y, 21);
        assert_eq!(picture.sprites[0].tile, 5);
        assert!(!picture.sprites[1].shown);
        assert_eq!(picture.more_colours[1], 0x1234);
        assert!(picture.side_sprites.is_empty());
        video.cut = PictureCut {
            left: 10,
            right: 300,
            top: 0,
            foot: 250,
        };
        field_cut_show(&video, &mut picture, &view);
        assert!(picture.cut_on);
        assert_eq!(picture.cut.left, 10);
        video.cut = PictureCut {
            left: 0,
            right: 255,
            top: 0,
            foot: 223,
        };
        field_cut_show(&video, &mut picture, &view);
        assert!(!picture.cut_on);
    }
}
