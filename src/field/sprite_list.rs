//! `sprite_list.c`: the sprites of a place, built from the objects' own every
//! frame in drawing order.

use crate::data::tables::field::look_sprites;
use crate::field::field_view::field_in_place;
use crate::field::map_rooms::map_room_hides;
use crate::field::field_video::FieldVideo;
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::{
    object_tile, FieldMap, FieldScreen, FieldState, DEPTH_BEHIND, DEPTH_BEFORE,
    DEPTH_ORDINARY, FIELD_FIGURE_PALETTES, LOOK_HUGE, NO_OBJECT, OBJECT_ROW_END, OBJECT_ROW_FIRST,
};
use crate::video::picture::{Sprite, SPRITES};

fn waits_beside(
    object: &crate::field::FieldObject,
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
) -> bool {
    !field_in_place(
        video,
        field_map,
        field_screen,
        tables,
        i32::from(object.screen_x),
    ) && object.steps_left == 0
        && !object.command_under_way
}

#[allow(clippy::too_many_arguments)]
fn add_object(
    state: &mut FieldState,
    number: usize,
    video: &mut FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
) {
    const HUGE_PRIORITY: u8 = 2;
    let Some(object) = state.field_objects.get(number).cloned() else {
        return;
    };
    let count = look_sprites(object.look.size);
    if !object.has_sprites
        || waits_beside(&object, video, field_map, field_screen, tables)
        || map_room_hides(
            video,
            field_screen,
            tables,
            i32::from(object.screen_x),
            i32::from(object.screen_y),
        )
    {
        return;
    }
    for n in 0..count {
        if usize::from(video.sprite_count) >= SPRITES {
            break;
        }
        let Some(part) = state
            .object_sprites
            .get(number)
            .and_then(|sprites| sprites.get(n))
            .copied()
        else {
            break;
        };
        let priority = if part.upper {
            object.upper_priority
        } else {
            object.lower_priority
        };
        let sprite = Sprite {
            x: object.screen_x.wrapping_add(i16::from(part.dx)),
            y: object.screen_y.wrapping_add(i16::from(part.dy)),
            tile: object_tile(state, number, n),
            palette: FIELD_FIGURE_PALETTES.wrapping_add(number as u8),
            priority: if object.look.size == LOOK_HUGE {
                HUGE_PRIORITY
            } else {
                priority
            },
            large: true,
            shown: true,
            ..Sprite::default()
        };
        let index = usize::from(video.sprite_count);
        if let Some(slot) = video.sprites.get_mut(index) {
            *slot = sprite;
        }
        video.sprite_count = video.sprite_count.wrapping_add(1);
    }
}

/// `SpriteListBuild`: builds the frame's list of sprites from all objects that
/// are seen.
pub fn sprite_list_build(
    state: &mut FieldState,
    video: &mut FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
) {
    const FRONT_TO_BACK: [u8; 3] = [DEPTH_BEFORE, DEPTH_ORDINARY, DEPTH_BEHIND];
    video.sprite_count = 0;
    for room in &mut state.object_rooms {
        room.listed = room.made;
    }
    for &depth in &FRONT_TO_BACK {
        for row in (OBJECT_ROW_FIRST..OBJECT_ROW_END).rev() {
            let Some(index) = usize::try_from(row - OBJECT_ROW_FIRST).ok() else {
                continue;
            };
            let Some(&head) = state.row_first.get(index) else {
                continue;
            };
            let mut number = head;
            while number != NO_OBJECT {
                let at = usize::from(number);
                let matches = state
                    .field_objects
                    .get(at)
                    .is_some_and(|object| object.depth_list == depth);
                if matches {
                    add_object(state, at, video, field_map, field_screen, tables);
                }
                number = state
                    .field_objects
                    .get(at)
                    .map_or(NO_OBJECT, |object| object.after);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldPlacesTables, FieldSidesTables, FigureLook, PlaceRecord,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{
        FieldMap, FieldObject, FieldScreen, FieldState, MapLayer, ObjectSprite, LOOK_SMALL,
    };
    use crate::video::picture::VideoResources;

    #[test]
    fn sprite_list_orders_builds_and_skips_hidden_objects() {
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
                columns: 64,
                rows: 64,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        let screen = FieldScreen::default();
        let mut state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            screen_x: 100,
            screen_y: 80,
            upper_priority: 3,
            lower_priority: 2,
            has_sprites: true,
            depth_list: DEPTH_ORDINARY,
            after: NO_OBJECT,
            look: FigureLook {
                size: LOOK_SMALL,
                ..FigureLook::default()
            },
            ..FieldObject::default()
        };
        state.object_rooms[0].made = 1;
        state.object_sprites[0][0] = ObjectSprite {
            dx: 1,
            dy: 0,
            upper: true,
        };
        state.object_sprites[0][1] = ObjectSprite {
            dx: 2,
            dy: 0,
            upper: false,
        };
        state.object_sprites[0][2] = ObjectSprite {
            dx: 3,
            dy: 0,
            upper: false,
        };
        state.object_sprites[0][3] = ObjectSprite {
            dx: 4,
            dy: 0,
            upper: false,
        };
        let row = 80 >> 2;
        let index = usize::try_from(row - OBJECT_ROW_FIRST).unwrap_or(0);
        state.row_first[index] = 0;
        sprite_list_build(&mut state, &mut video, &map, &screen, &tables);
        assert_eq!(state.object_rooms[0].listed, 1);
        assert_eq!(video.sprite_count, 4);
        assert_eq!(video.sprites[0].x, 101);
        assert_eq!(video.sprites[0].y, 80);
        assert_eq!(video.sprites[0].palette, FIELD_FIGURE_PALETTES);
        assert_eq!(video.sprites[0].priority, 3);
        assert_eq!(video.sprites[1].x, 102);
        assert_eq!(video.sprites[1].priority, 2);
        assert_eq!(
            video.sprites[0].tile,
            crate::field::object_tile(&state, 0, 0)
        );
        assert!(video.sprites[0].large);
        assert!(video.sprites[0].shown);
        state.field_objects[0].has_sprites = false;
        sprite_list_build(&mut state, &mut video, &map, &screen, &tables);
        assert_eq!(video.sprite_count, 0);
        state.field_objects[0].has_sprites = true;
        state.field_objects[0].out_of_play = true;
        state.field_objects[0].depth_list = DEPTH_BEHIND;
        sprite_list_build(&mut state, &mut video, &map, &screen, &tables);
        assert_eq!(video.sprite_count, 4);
    }
}
