//! `field_view.c`: what the picture shows of a place round what the original's
//! screen showed of it.

use crate::field::map_rooms::{map_room_hides, map_room_stands, map_rooms_fit};
use crate::field::map_sides::{map_sides_fit, map_sides_open};
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::field_video::FieldVideo;
use crate::field::{FieldMap, FieldScreen, FIELD_LAYERS, LAYER_1, TILE_DOTS};
use crate::video::picture::{Picture, VideoResources, SCREEN_LINES, SCREEN_WIDTH};
use crate::video::view::View;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewBounds {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy)]
enum Way {
    Across,
    Down,
}

#[derive(Clone, Copy)]
struct Reach {
    first: i32,
    last: i32,
    own: i32,
}

fn reach(way: Way, picture: &Picture, view: &View) -> Reach {
    if matches!(way, Way::Across) {
        Reach {
            first: picture.first_column(view),
            last: picture.last_column(view),
            own: SCREEN_WIDTH as i32,
        }
    } else {
        Reach {
            first: picture.first_line(view),
            last: picture.last_line(view),
            own: SCREEN_LINES as i32,
        }
    }
}

fn own_dot(way: Way, field_screen: &FieldScreen) -> i32 {
    if matches!(way, Way::Across) {
        field_screen.scroll_x[LAYER_1]
    } else {
        field_screen.scroll_y[LAYER_1] + 1
    }
}

/// `FieldViewBounds`: the limits that the view is held in.
#[must_use]
pub fn field_view_bounds(
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    picture: &Picture,
    view: &View,
) -> ViewBounds {
    let (left, right) = map_sides_open(video, tables);
    if map_room_stands(video, field_map, tables) && left == 0 && right == 0 {
        return ViewBounds {
            left: own_dot(Way::Across, field_screen) + picture.first_column(view),
            right: own_dot(Way::Across, field_screen) + picture.last_column(view) + 1,
            top: i32::from(field_map.limits.top) * TILE_DOTS,
            bottom: (i32::from(field_map.limits.bottom) + 1) * TILE_DOTS,
        };
    }
    ViewBounds {
        left: i32::from(field_map.limits.left) * TILE_DOTS - left,
        right: (i32::from(field_map.limits.right) + 1) * TILE_DOTS + right,
        top: i32::from(field_map.limits.top) * TILE_DOTS,
        bottom: (i32::from(field_map.limits.bottom) + 1) * TILE_DOTS,
    }
}

fn find_slide(
    way: Way,
    first: i32,
    end: i32,
    field_screen: &FieldScreen,
    picture: &Picture,
    view: &View,
) -> i32 {
    let seen = reach(way, picture, view);
    let size = seen.last - seen.first + 1;
    let here = own_dot(way, field_screen) + seen.first;
    let wanted = if size >= end - first {
        first - (size - (end - first)) / 2
    } else if here < first {
        first
    } else if here > end - size {
        end - size
    } else {
        here
    };
    let slide = here - wanted;
    if slide < seen.first {
        return seen.first;
    }
    let mut most = seen.last + 1 - seen.own;
    if matches!(way, Way::Down) {
        most += 1;
    }
    if slide > most { most } else { slide }
}

fn find_cut(
    way: Way,
    slide: i32,
    first: i32,
    end: i32,
    field_screen: &FieldScreen,
    picture: &Picture,
    view: &View,
) -> (i16, i16) {
    let seen = reach(way, picture, view);
    let corner = own_dot(way, field_screen) - slide;
    let mut from = first - corner;
    let mut to = end - 1 - corner;
    if from > slide {
        from = slide;
    }
    if to < slide + seen.own - 1 {
        to = slide + seen.own - 1;
    }
    let cut_first = if from < seen.first { seen.first } else { from } as i16;
    let cut_last = if to > seen.last { seen.last } else { to } as i16;
    (cut_first, cut_last)
}

/// `FieldViewFit`: fits the picture round the original's screen and sets what
/// shows the place.
#[allow(clippy::too_many_arguments)]
pub fn field_view_fit(
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    picture: &Picture,
    view: &View,
) {
    map_sides_fit(video, resources, field_map, field_screen, tables, picture, view);
    map_rooms_fit(video, resources, field_map, field_screen, tables, picture, view);
    let bounds = field_view_bounds(video, field_map, field_screen, tables, picture, view);
    let slide_x = find_slide(Way::Across, bounds.left, bounds.right, field_screen, picture, view);
    let slide_y = find_slide(Way::Down, bounds.top, bounds.bottom, field_screen, picture, view);
    video.slide_x = slide_x as i16;
    video.slide_y = slide_y as i16;
    let (left, right) = find_cut(
        Way::Across,
        slide_x,
        bounds.left,
        bounds.right,
        field_screen,
        picture,
        view,
    );
    let (top, foot) = find_cut(
        Way::Down,
        slide_y,
        bounds.top,
        bounds.bottom,
        field_screen,
        picture,
        view,
    );
    video.cut.left = left;
    video.cut.right = right;
    video.cut.top = top;
    video.cut.foot = foot;
}

fn layer_slide(field_map: &FieldMap, layer: usize, slide: i32) -> i32 {
    let of = &field_map.layers[layer];
    if of.on_its_own {
        0
    } else if of.half_speed {
        slide / 2
    } else {
        slide
    }
}

/// `FieldLayerSlideX`: how far a layer stands to the right in the picture.
#[must_use]
pub fn field_layer_slide_x(video: &FieldVideo, field_map: &FieldMap, layer: usize) -> i32 {
    layer_slide(field_map, layer, i32::from(video.slide_x))
}

/// `FieldLayerSlideY`: how far a layer stands down in the picture.
#[must_use]
pub fn field_layer_slide_y(video: &FieldVideo, field_map: &FieldMap, layer: usize) -> i32 {
    layer_slide(field_map, layer, i32::from(video.slide_y))
}

/// `FieldInPlace`: whether a place on screen is within the place's own limits.
#[must_use]
pub fn field_in_place(
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    x: i32,
) -> bool {
    let (left, right) = map_sides_open(video, tables);
    let dot = own_dot(Way::Across, field_screen) + x;
    (left == 0 || dot >= i32::from(field_map.limits.left) * TILE_DOTS)
        && (right == 0 || dot < (i32::from(field_map.limits.right) + 1) * TILE_DOTS)
}

/// `FieldInPicture`: whether something can be seen in the picture.
#[allow(clippy::too_many_arguments)]
pub fn field_in_picture(
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> bool {
    if !field_in_place(
        video,
        field_map,
        field_screen,
        tables,
        x + width / 2,
    ) || map_room_hides(
        video,
        field_screen,
        tables,
        x + width / 2,
        y + height / 2,
    ) {
        return false;
    }
    let x = x + i32::from(video.slide_x);
    let y = y + i32::from(video.slide_y);
    let cut = video.cut;
    x + width > i32::from(cut.left)
        && x <= i32::from(cut.right)
        && y + height > i32::from(cut.top)
        && y <= i32::from(cut.foot)
}

const _: () = {
    let _ = FIELD_LAYERS;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, PlaceRecord,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldMap, FieldScreen, MapLayer};
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    #[test]
    fn view_fit_limits_layer_slide_and_visibility_work() {
        let mut resources = VideoResources::new();
        let mut video = FieldVideo::new(&mut resources);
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
        let screen = FieldScreen::default();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let view = View {
            margin: 16,
            ..View::default()
        };
        let bounds = field_view_bounds(&video, &map, &screen, &tables, &picture, &view);
        assert_eq!(bounds.left, 0);
        assert_eq!(bounds.right, 32 * 16);
        field_view_fit(
            &mut video,
            &mut resources,
            &map,
            &screen,
            &tables,
            &picture,
            &view,
        );
        assert_eq!(video.slide_x, -16);
        assert_eq!(video.cut.left, -16);
        assert_eq!(video.cut.right, 271);
        assert!(field_in_place(
            &video,
            &map,
            &screen,
            &tables,
            0
        ));
        assert!(field_in_place(
            &video,
            &map,
            &screen,
            &tables,
            600
        ));
        assert!(!field_in_picture(
            &video,
            &map,
            &screen,
            &tables,
            600,
            0,
            16,
            16
        ));
        assert!(field_in_picture(
            &video,
            &map,
            &screen,
            &tables,
            0,
            0,
            16,
            16
        ));
        let mut half = map.clone();
        half.layers[1].half_speed = true;
        half.layers[2].on_its_own = true;
        video.slide_x = 20;
        video.slide_y = 20;
        assert_eq!(field_layer_slide_x(&video, &half, 1), 10);
        assert_eq!(field_layer_slide_x(&video, &half, 2), 0);
        assert_eq!(field_layer_slide_y(&video, &half, 0), 20);
    }
}
