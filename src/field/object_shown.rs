//! `object_shown.c`: which of the objects are on the screen: taken in when
//! near its edges, let go when they leave, with colours, poses and drawing
//! order.

use crate::data::tables::field::FieldFiguresTables;
use crate::field::field_video::FieldVideo;
use crate::field::field_view::{field_in_picture, field_view_fit};
use crate::field::map_tiles_draw::MapDrawTables;
use crate::field::object_ahead::{object_column, object_row};
use crate::field::object_move::{object_move, object_screen_place};
use crate::field::object_poses::object_pose_make;
use crate::field::object_poses_run::object_animation_tick;
use crate::field::object_rows::{object_row_enter, object_row_leave};
use crate::field::sprite_list::sprite_list_build;
use crate::field::sprite_palettes::{
    object_load_colours, object_release_palette, object_take_palette,
};
use crate::field::{
    party_object, FieldColoursTables, FieldMap, FieldObject, FieldScreen, FieldState,
    ANIMATE_COUNTED, DIALOGUE_BY_GAME, DIALOGUE_NONE, DIALOGUE_ROLLS_UP, FIELD_OBJECTS, NO_POSE,
    OBJECT_BARE, OBJECT_FREE, VIEW_COLUMNS, VIEW_ROWS,
};
use crate::video::picture::{Picture, VideoResources};
use crate::video::view::View;

const ROWS_ABOVE: i32 = 2;
const NO_ROWS_ABOVE: i32 = 0;
const REACH: i32 = 144;

/// The tables that the object frame works read.
pub struct ObjectShowTables<'a> {
    pub map: &'a MapDrawTables<'a>,
    pub figures: &'a FieldFiguresTables<'a>,
    pub colours: &'a FieldColoursTables<'a>,
}

fn can_be_drawn(object: &FieldObject) -> bool {
    !object.out_of_play && object.drawing_state > 0
}

fn near_screen(object: &FieldObject, field_map: &FieldMap, above: i32) -> bool {
    const ASIDE: i32 = 4;
    const BELOW: i32 = 5;
    let left = field_map.layers[crate::field::LAYER_1].x >> 3;
    let top = field_map.layers[crate::field::LAYER_1].y >> 3;
    let column = i32::from(object_column(object)) * 2;
    let row = i32::from(object_row(object)) * 2;
    column >= left - ASIDE
        && column < left + i32::from(VIEW_COLUMNS) + ASIDE
        && row >= top - above
        && row < top + i32::from(VIEW_ROWS) + BELOW
}

fn in_sight(
    video: &FieldVideo,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    tables: &MapDrawTables<'_>,
    object: &FieldObject,
) -> bool {
    if object.x == crate::field::NO_PLACE_YET && object.y == crate::field::NO_PLACE_YET {
        return false;
    }
    field_in_picture(
        video,
        field_map,
        field_screen,
        tables,
        i32::from(object.screen_x) - REACH,
        i32::from(object.screen_y) - REACH,
        2 * REACH,
        2 * REACH,
    )
}

fn begin_animation(object: &mut FieldObject) {
    object.animation_step = 0;
    object.pose_ticks = 0;
}

fn hold_counted(object: &mut FieldObject) {
    const TURNS_LAST: u8 = 2;
    if !object.on_screen && object.animation_turns != 0 {
        object.animation_turns = TURNS_LAST;
    }
}

fn leave_screen(state: &mut FieldState, object_index: usize) {
    let object = &state.field_objects[object_index];
    let text_shown = object.text_shown;
    let speaker = state.dialogue.speaker;
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.on_screen = false;
    }
    object_release_palette(state, object_index);
    if text_shown
        && speaker == object_index as u8
        && state.dialogue.step != DIALOGUE_NONE
        && state.dialogue.place_wanted == DIALOGUE_BY_GAME
    {
        state.dialogue.step = DIALOGUE_ROLLS_UP;
    }
}

/// `ObjectLetGo`: an object is let go: its colours, row and sprites.
pub fn object_let_go(state: &mut FieldState, object_index: usize) {
    let on_screen = state
        .field_objects
        .get(object_index)
        .is_some_and(|object| object.on_screen);
    if on_screen {
        leave_screen(state, object_index);
    }
    object_row_leave(state, object_index);
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.in_picture = false;
        object.has_sprites = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn shown_check(
    state: &mut FieldState,
    field_map: &FieldMap,
    field_screen: &FieldScreen,
    video: &FieldVideo,
    tables: &ObjectShowTables<'_>,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    object_index: usize,
    above: i32,
) -> bool {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return false;
    };
    let can = can_be_drawn(&object);
    let on = can && near_screen(&object, field_map, above);
    let was_seen = object.in_picture;
    if !on && !(can && in_sight(video, field_map, field_screen, tables.map, &object)) {
        object_let_go(state, object_index);
        if let Some(of) = state.field_objects.get_mut(object_index) {
            hold_counted(of);
        }
        return false;
    }
    if !was_seen
        && let Some(of) = state.field_objects.get_mut(object_index)
    {
        of.in_picture = true;
        of.has_sprites = false;
        of.pose = NO_POSE;
        begin_animation(of);
    }
    let still_on = state
        .field_objects
        .get(object_index)
        .is_some_and(|object| object.on_screen);
    if !on {
        if still_on {
            leave_screen(state, object_index);
        }
        if !was_seen {
            object_load_colours(
                state,
                screen_colours,
                shown_colours,
                tables.colours,
                object_index,
            );
        }
    } else if !still_on || !was_seen {
        let kind = state.field_objects[object_index].animation_kind;
        if let Some(of) = state.field_objects.get_mut(object_index) {
            of.on_screen = true;
            if kind == ANIMATE_COUNTED {
                begin_animation(of);
            }
        }
        object_take_palette(
            state,
            screen_colours,
            shown_colours,
            tables.colours,
            object_index,
        );
    }
    true
}

fn bare_check(object: &mut FieldObject, field_map: &FieldMap) {
    object.on_screen = near_screen(object, field_map, NO_ROWS_ABOVE);
}

fn bring_party_forward(state: &mut FieldState) {
    for member in (0..=1usize).rev() {
        let Some(object) = party_object(state, member) else {
            continue;
        };
        let in_picture = state
            .field_objects
            .get(object)
            .is_some_and(|object| object.in_picture);
        if in_picture {
            object_row_leave(state, object);
            object_row_enter(state, object);
        }
    }
}

/// `ObjectsMoveAndShow`: the objects' frame.
#[allow(clippy::too_many_arguments)]
pub fn objects_move_and_show(
    state: &mut FieldState,
    field_map: &FieldMap,
    field_screen: FieldScreen,
    video: &FieldVideo,
    tables: &ObjectShowTables<'_>,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
) {
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    let mut last_party = false;
    for number in 0..count {
        let object = state.field_objects[number].clone();
        last_party = !object.out_of_play && object.object_type <= crate::field::OBJECT_THIRD;
        if !object.out_of_play && object.object_type == OBJECT_FREE {
            continue;
        }
        if !object.out_of_play && object.object_type == OBJECT_BARE {
            if let Some(of) = state.field_objects.get_mut(number) {
                object_screen_place(of, field_map);
                bare_check(of, field_map);
            }
            continue;
        }
        if let Some(of) = state.field_objects.get_mut(number) {
            object_move(of);
            object_screen_place(of, field_map);
        }
        if shown_check(
            state,
            field_map,
            &field_screen,
            video,
            tables,
            screen_colours,
            shown_colours,
            number,
            ROWS_ABOVE,
        ) {
            if let Some(of) = state.field_objects.get_mut(number) {
                of.seen_y = of.screen_y;
            }
            object_animation_tick(state, tables.figures, number);
            if let Some(of) = state.field_objects.get_mut(number) {
                hold_counted(of);
            }
            object_row_leave(state, number);
            object_row_enter(state, number);
        }
    }
    if !last_party {
        bring_party_forward(state);
    }
}

/// `ObjectsShowAtStart`: shows the objects that are to be seen when a place
/// begins or comes back, before its first picture.
#[allow(clippy::too_many_arguments)]
pub fn objects_show_at_start(
    state: &mut FieldState,
    field_map: &FieldMap,
    field_screen: FieldScreen,
    video: &mut FieldVideo,
    resources: &mut VideoResources,
    tables: &ObjectShowTables<'_>,
    picture: &mut Picture,
    view: &View,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
) {
    crate::field::field_video::field_picture_start(video, picture);
    field_view_fit(
        video,
        resources,
        field_map,
        &field_screen,
        tables.map,
        picture,
        view,
    );
    let count = usize::from(state.object_count).min(FIELD_OBJECTS);
    for number in 0..count {
        let object = state.field_objects[number].clone();
        if object.out_of_play
            || object.object_type == OBJECT_BARE
            || object.object_type == OBJECT_FREE
        {
            continue;
        }
        if let Some(of) = state.field_objects.get_mut(number) {
            object_screen_place(of, field_map);
        }
        if shown_check(
            state,
            field_map,
            &field_screen,
            video,
            tables,
            screen_colours,
            shown_colours,
            number,
            NO_ROWS_ABOVE,
        ) {
            if let Some(of) = state.field_objects.get_mut(number) {
                of.seen_y = of.screen_y;
                hold_counted(of);
            }
            object_row_enter(state, number);
            let sprite_tiles = video.sprite_tiles;
            object_pose_make(state, resources, sprite_tiles, tables.figures, number);
        }
    }
    bring_party_forward(state);
    sprite_list_build(state, video, field_map, &field_screen, tables.map);
}

/// `ObjectStatesClear`: begins a map with no object on the screen.
pub fn object_states_clear(state: &mut FieldState) {
    for object in &mut state.field_objects {
        object.on_screen = false;
        object.in_picture = false;
        object.pose_waits = false;
        object.pose = NO_POSE;
    }
}

/// `ObjectSpritesClear`: marks every object as having no sprites yet.
pub fn object_sprites_clear(state: &mut FieldState) {
    for object in &mut state.field_objects {
        object.has_sprites = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{
        FieldFiguresTables, FieldPlacesTables, FieldSidesTables, FigureAnimations, FigureLook,
        PlaceRecord, PoseSprite,
    };
    use crate::field::field_video::FieldVideo;
    use crate::field::{
        FieldColoursTables, FieldMap, FieldObject, FieldScreen, FieldState, MapLayer,
        OBJECT_PERSON,
    };
    use crate::video::picture::{Picture, VideoResources};
    use crate::video::view::View;

    fn pose_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        for _ in 0..24 {
            let pose = PoseSprite {
                dx: 1,
                dy: 2,
                tiles: [0, 0, 0, 0],
            };
            bytes.push(pose.dx as u8);
            bytes.push(pose.dy as u8);
            for tile in pose.tiles {
                bytes.extend_from_slice(&tile.to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn object_showing_start_moving_clearing_and_letting_go_work() {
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
        let map_tables = MapDrawTables {
            places: &places,
            sides: &sides,
            place: &place,
            place_index: 0,
        };
        let pose_data = pose_bytes();
        let figures = FieldFiguresTables {
            figure_tiles: BlockSet::from_parts(vec![0, 0], &[]),
            figure_poses: BlockSet::from_parts(vec![0, pose_data.len() as u32], &pose_data),
            figure_animations: vec![FigureAnimations {
                pose_first: 0,
                steps: 4,
                time_first: 0,
            }],
            figure_animation_poses: vec![0; 64],
            figure_animation_times: vec![1; 64],
            figure_colours: vec![[0; 12]],
            character_looks: vec![],
            person_looks: vec![],
            enemy_looks: vec![],
            enemy_bodies: vec![],
        };
        let figure_colours = vec![[0u16; 12]];
        let place_colours = vec![[[0u16; 15]; 7]];
        let window_colours = vec![[0u16; 8]];
        let moves = vec![[crate::data::tables::field::PlaceColourMove::default(); 6]];
        let colours = FieldColoursTables {
            figure_colours: &figure_colours,
            place_colours: &place_colours,
            window_design_colours: &window_colours,
            moving_colours: &moves,
            moving_colour_pictures: &[],
            moving_colour_lists: &[],
        };
        let tables = ObjectShowTables {
            map: &map_tables,
            figures: &figures,
            colours: &colours,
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
            limits: crate::data::tables::field::ScrollLimits {
                left: 0,
                right: 31,
                top: 0,
                bottom: 31,
            },
            ..FieldMap::default()
        };
        let screen = FieldScreen::default();
        let mut state = FieldState {
            object_count: 1,
            palette_numbers_stay: true,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_PERSON,
            drawing_state: 1,
            x: 0x0100,
            y: 0x0100,
            row: crate::field::object_rows::NO_ROW_FIELD,
            before: crate::field::NO_OBJECT,
            after: crate::field::NO_OBJECT,
            look: FigureLook {
                size: 0,
                ..FigureLook::default()
            },
            ..FieldObject::default()
        };
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let mut picture = Picture::new();
        let view = View::default();
        objects_show_at_start(
            &mut state,
            &map,
            screen,
            &mut video,
            &mut resources,
            &tables,
            &mut picture,
            &view,
            &mut screen_colours,
            &mut shown_colours,
        );
        assert!(state.field_objects[0].on_screen);
        assert!(state.field_objects[0].in_picture);
        assert!(state.field_objects[0].has_sprites);
        assert_eq!(state.field_objects[0].pose, 0);
        assert_eq!(video.sprite_count, 4);
        assert_eq!(video.sprites[0].x, state.field_objects[0].screen_x + 1);
        assert_eq!(video.sprites[0].y, state.field_objects[0].screen_y + 2);
        objects_move_and_show(
            &mut state,
            &map,
            screen,
            &video,
            &tables,
            &mut screen_colours,
            &mut shown_colours,
        );
        assert_eq!(
            state.field_objects[0].seen_y,
            state.field_objects[0].screen_y
        );
        state.field_objects[0].text_shown = true;
        state.dialogue.speaker = 0;
        state.dialogue.step = DIALOGUE_NONE;
        state.dialogue.place_wanted = DIALOGUE_BY_GAME;
        object_let_go(&mut state, 0);
        assert!(!state.field_objects[0].on_screen);
        assert!(!state.field_objects[0].in_picture);
        assert!(!state.field_objects[0].has_sprites);
        state.field_objects[0].text_shown = true;
        state.field_objects[0].on_screen = true;
        state.dialogue.step = 1;
        state.dialogue.place_wanted = DIALOGUE_BY_GAME;
        object_let_go(&mut state, 0);
        assert_eq!(state.dialogue.step, DIALOGUE_ROLLS_UP);
        object_states_clear(&mut state);
        assert!(!state.field_objects[0].on_screen);
        assert!(!state.field_objects[0].in_picture);
        assert_eq!(state.field_objects[0].pose, NO_POSE);
        object_sprites_clear(&mut state);
        assert!(!state.field_objects[0].has_sprites);

        // The party is not brought forward when the last object is a party member.
        let mut party_state = FieldState {
            object_count: 2,
            palette_numbers_stay: true,
            ..FieldState::default()
        };
        party_state.field_party.members = [0, 1, crate::field::NO_OBJECT];
        for (index, object) in party_state.field_objects.iter_mut().take(2).enumerate() {
            *object = FieldObject {
                object_type: if index == 0 {
                    crate::field::OBJECT_LEADER
                } else {
                    crate::field::OBJECT_SECOND
                },
                drawing_state: 1,
                x: 0x0100,
                y: 0x0100,
                row: crate::field::object_rows::NO_ROW_FIELD,
                before: crate::field::NO_OBJECT,
                after: crate::field::NO_OBJECT,
                ..FieldObject::default()
            };
        }
        objects_move_and_show(
            &mut party_state,
            &map,
            screen,
            &video,
            &tables,
            &mut screen_colours,
            &mut shown_colours,
        );
        let row = party_state.field_objects[0].row;
        let row_at = usize::try_from(i32::from(row) - crate::field::OBJECT_ROW_FIRST).unwrap_or(0);
        assert_eq!(party_state.row_first[row_at], 1);
        party_state.object_count = 3;
        party_state.field_objects[2] = FieldObject {
            object_type: crate::field::OBJECT_PERSON,
            drawing_state: 1,
            x: 0x0100,
            y: 0x0100,
            row: crate::field::object_rows::NO_ROW_FIELD,
            before: crate::field::NO_OBJECT,
            after: crate::field::NO_OBJECT,
            ..FieldObject::default()
        };
        objects_move_and_show(
            &mut party_state,
            &map,
            screen,
            &video,
            &tables,
            &mut screen_colours,
            &mut shown_colours,
        );
        assert_eq!(party_state.row_first[row_at], 0);
    }
}
