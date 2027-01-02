//! `map_scroll_frame.c`: a frame of walking and scrolling: from the step that
//! the pad, the ground or a script asks for to the dots that each map layer
//! goes, and bringing the view to a whole tile.

use crate::data::tables::field::{GroundSlope, PlaceExit};
use crate::field::map_scroll_limits::map_view_step_at_limits;
use crate::field::map_scroll_pixels::map_scroll_layers;
use crate::field::object_ahead::{
    object_reached_left_edge, object_reached_lower_edge, object_reached_right_edge,
    object_reached_upper_edge,
};
use crate::field::walk_pad::map_walk_by_pad;
use crate::field::walk_walls::map_step_against_walls;
use crate::field::{
    party_object, FieldMap, FieldScreen, FieldState, MapHost, WalkStep, CHOICE_NONE, FIELD_LAYERS,
    LAYER_1, NO_OBJECT, STEP_DOT, TILE_DOTS,
};
use crate::input::pads::Buttons;

const SCROLL_NO_GOAL: u8 = 0;
const SCROLL_ARRIVED: u8 = 2;

fn leader_step_at_edges(
    state: &FieldState,
    field_map: &FieldMap,
    walk_step: &mut WalkStep,
) {
    let x = walk_step.x;
    let y = walk_step.y;
    walk_step.leader_x = 0;
    walk_step.leader_y = 0;
    let Some(leader) = party_object(state, 0).and_then(|index| state.field_objects.get(index)) else {
        return;
    };
    if x != 0
        && !(if x < 0 {
            object_reached_left_edge(leader, field_map)
        } else {
            object_reached_right_edge(leader, field_map)
        })
    {
        walk_step.leader_x = x as i8;
    }
    if y != 0
        && !(if y < 0 {
            object_reached_upper_edge(leader, field_map)
        } else {
            object_reached_lower_edge(leader, field_map)
        })
    {
        walk_step.leader_y = y as i8;
    }
}

/// `MapWalkAndScroll`: one frame of the player's walking and the map's
/// scrolling.
#[allow(clippy::too_many_arguments)]
pub fn map_walk_and_scroll(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    slopes: &[GroundSlope],
    exits: &[PlaceExit],
    walk_step: &mut WalkStep,
    held: Buttons,
    frame: u8,
    host: &mut dyn MapHost,
) {
    state.field_party.talk = NO_OBJECT;
    walk_step.x = i16::from(walk_step.push_x);
    walk_step.y = i16::from(walk_step.push_y);
    walk_step.pad_x = 0;
    walk_step.pad_y = 0;
    if state.dialogue.choice == CHOICE_NONE && state.field_party.player_control {
        let leader_present = party_object(state, 0).is_some();
        map_walk_by_pad(
            walk_step,
            state.field_view_align,
            leader_present,
            held,
        );
    }
    if field_map.scrolls {
        map_step_against_walls(state, field_map, slopes, exits, walk_step);
    }
    leader_step_at_edges(state, field_map, walk_step);
    let leader = party_object(state, 0).and_then(|index| state.field_objects.get(index));
    map_view_step_at_limits(field_map, leader, walk_step);
    map_layer_travel(
        field_map,
        &mut state.field_screen,
        walk_step,
        frame,
        host,
    );
}

/// `MapAlignViewToTile`: scrolls the view, a dot a frame, until its corner
/// stands on a whole tile.
pub fn map_align_view_to_tile(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    walk_step: &mut WalkStep,
    frame: u8,
    host: &mut dyn MapHost,
) {
    const ALIGN_NOT: u8 = 0;
    const ALIGN_BEGINS: u8 = 1;
    const ALIGN_GOES_ON: u8 = 2;
    const MIDDLE_X: u8 = 0x80;
    const MIDDLE_Y: u8 = 0x88;
    let off_x = field_map.layers[LAYER_1].x % TILE_DOTS != 0;
    let off_y = field_map.layers[LAYER_1].y % TILE_DOTS != 0;
    if state.field_view_align == ALIGN_NOT {
        return;
    }
    let leader = party_object(state, 0).and_then(|index| state.field_objects.get(index));
    walk_step.leader_x = 0;
    walk_step.leader_y = 0;
    if state.field_view_align == ALIGN_BEGINS {
        walk_step.x = if leader.is_some_and(|leader| leader.screen_x as u8 >= MIDDLE_X) {
            STEP_DOT as i16
        } else {
            -(STEP_DOT as i16)
        };
        walk_step.y = if leader.is_some_and(|leader| leader.screen_y as u8 >= MIDDLE_Y) {
            STEP_DOT as i16
        } else {
            -(STEP_DOT as i16)
        };
    }
    if !off_x {
        walk_step.x = 0;
    }
    if !off_y {
        walk_step.y = 0;
    }
    if !off_x && !off_y {
        state.field_view_align = ALIGN_NOT;
        return;
    }
    state.field_view_align = ALIGN_GOES_ON;
    map_layer_travel(
        field_map,
        &mut state.field_screen,
        walk_step,
        frame,
        host,
    );
}

fn step_to_goal(now: i32, goal: u8, step: &mut i16) -> bool {
    const BEFORE_THE_MAP: u8 = 0xE0;
    let wanted = if goal >= BEFORE_THE_MAP {
        i32::from(goal) - 0x100
    } else {
        i32::from(goal)
    } * 8;
    if now == wanted {
        return true;
    }
    *step = if wanted > now {
        STEP_DOT as i16
    } else {
        -(STEP_DOT as i16)
    };
    false
}

fn step_to_goals(field_map: &mut FieldMap, walk_step: &mut WalkStep) {
    let x = field_map.layers[LAYER_1].x;
    let y = field_map.layers[LAYER_1].y;
    if step_to_goal(x, field_map.goal_left, &mut walk_step.x) {
        field_map.goal_column_reached = true;
    }
    if step_to_goal(y, field_map.goal_top, &mut walk_step.y) {
        field_map.goal_row_reached = true;
        if field_map.goal_column_reached {
            field_map.goal_state = SCROLL_ARRIVED;
            field_map.goal_column_reached = false;
            field_map.goal_row_reached = false;
        }
    }
}

fn shake(field_map: &FieldMap, field_screen: &mut FieldScreen, frame: u8) -> (i32, i32) {
    field_screen.shake_x = 0;
    field_screen.shake_y = 0;
    if !field_map.shakes {
        return (0, 0);
    }
    let sign = if frame & 1 != 0 { -1 } else { 1 };
    let mut x = if frame & 4 != 0 { sign * 16 } else { 0 };
    let mut y = if frame & 2 != 0 { sign * 16 } else { 0 };
    if field_map.view_left() == 0 {
        x = 0;
    }
    if field_map.view_top() == 0 {
        y = 0;
    }
    (x, y)
}

fn take_dots(rest: &mut i8, step: i32) -> i32 {
    let sum = i32::from((i32::from(*rest) + step) as i8);
    let dots = sum / STEP_DOT;
    *rest = (sum - dots * STEP_DOT) as i8;
    dots
}

fn count_event_scroll(field_map: &mut FieldMap) {
    if field_map.event_scroll_frames == 0 {
        return;
    }
    field_map.event_scroll_frames = field_map.event_scroll_frames.wrapping_sub(1);
    if field_map.event_scroll_frames != 0 {
        return;
    }
    for of in field_map.layers.iter_mut().take(FIELD_LAYERS) {
        of.event_x = 0;
        of.event_y = 0;
    }
}

/// `MapLayerTravel`: works out how many dots each layer scrolls in this frame.
pub fn map_layer_travel(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    walk_step: &mut WalkStep,
    frame: u8,
    host: &mut dyn MapHost,
) {
    let mut dots_x = [0i32; FIELD_LAYERS];
    let mut dots_y = [0i32; FIELD_LAYERS];
    if field_map.goal_state != SCROLL_NO_GOAL {
        step_to_goals(field_map, walk_step);
    }
    let (shake_x, shake_y) = shake(field_map, field_screen, frame);
    for layer in 0..FIELD_LAYERS {
        let of = &mut field_map.layers[layer];
        let step_x = if of.on_its_own {
            0
        } else {
            i32::from(walk_step.x) + shake_x
        };
        let step_y = if of.on_its_own {
            0
        } else {
            i32::from(walk_step.y) + shake_y
        };
        dots_x[layer] = take_dots(
            &mut of.rest_x,
            step_x + i32::from(of.drift_x) + i32::from(of.event_x),
        );
        dots_y[layer] = take_dots(
            &mut of.rest_y,
            step_y + i32::from(of.drift_y) + i32::from(of.event_y),
        );
    }
    count_event_scroll(field_map);
    map_scroll_layers(field_map, field_screen, &dots_x, &dots_y, host);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{GroundLevel, GroundShape, MapGround, PlaceExit};
    use crate::field::{FieldMap, FieldObject, FieldState, MapCopy, MapHost, MapLayer, NO_CHEST};
    use crate::input::pads::BUTTON_RIGHT;

    struct Host {
        waiting: usize,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {
            self.waiting += 1;
        }
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_tiles_wait(&mut self, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }

    fn open_map() -> FieldMap {
        let ground = MapGround {
            shape: GroundShape::First as u8,
            levels: [
                GroundLevel {
                    height: 1,
                    apart: false,
                },
                GroundLevel {
                    height: 1,
                    apart: false,
                },
            ],
            ..MapGround::default()
        };
        FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            ground: [[ground; 64]; 64],
            chests: [[NO_CHEST; 64]; 64],
            limits: crate::data::tables::field::ScrollLimits {
                left: 0,
                right: 63,
                top: 0,
                bottom: 63,
            },
            scrolls: true,
            ..FieldMap::default()
        }
    }

    #[test]
    fn walk_scroll_align_goal_shake_and_event_scroll_work() {
        let slopes: Vec<GroundSlope> = Vec::new();
        let exits: Vec<PlaceExit> = Vec::new();
        let mut host = Host { waiting: 0 };
        let mut state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state.field_party.members = [0, crate::field::NO_OBJECT, crate::field::NO_OBJECT];
        state.field_party.player_control = true;
        state.field_objects[0] = FieldObject {
            x: 0x1000,
            y: 0x1000,
            speed: 0x10,
            screen_x: 0x90,
            screen_y: 0x80,
            ..FieldObject::default()
        };
        let mut map = open_map();
        let mut walk = WalkStep {
            leader_height: 1,
            ..WalkStep::default()
        };
        map_walk_and_scroll(
            &mut state,
            &mut map,
            &slopes,
            &exits,
            &mut walk,
            BUTTON_RIGHT,
            0,
            &mut host,
        );
        assert_eq!(walk.pad_x, 16);
        assert_eq!(walk.leader_x, 16);
        assert_eq!(map.layers[0].x, 1);
        assert_eq!(state.field_screen.scroll_x[0], 1);
        assert_eq!(host.waiting, 1);
        map.layers[0].x = 5;
        map.layers[0].y = 0;
        state.field_view_align = 1;
        state.field_objects[0].screen_x = 0x90;
        state.field_objects[0].screen_y = 0x10;
        for _ in 0..20 {
            if state.field_view_align == 0 {
                break;
            }
            map_align_view_to_tile(&mut state, &mut map, &mut walk, 0, &mut host);
        }
        assert_eq!(state.field_view_align, 0);
        assert_eq!(map.layers[0].x % 16, 0);
        map.goal_left = 2;
        map.goal_top = 2;
        map.goal_state = 1;
        map.goal_column_reached = false;
        map.goal_row_reached = false;
        map.layers[0].x = 0;
        map.layers[0].y = 0;
        let mut walk = WalkStep {
            leader_height: 1,
            ..WalkStep::default()
        };
        let mut screen = FieldScreen::default();
        for _ in 0..40 {
            walk.x = 0;
            walk.y = 0;
            map_layer_travel(&mut map, &mut screen, &mut walk, 0, &mut host);
            if map.goal_state == SCROLL_ARRIVED {
                break;
            }
        }
        assert_eq!((map.layers[0].x, map.layers[0].y), (16, 16));
        assert_eq!(map.goal_state, SCROLL_ARRIVED);
        assert!(!map.goal_column_reached);
        assert!(!map.goal_row_reached);
        map.event_scroll_frames = 2;
        map.layers[2].event_x = 3;
        map.layers[2].event_y = 4;
        let mut walk = WalkStep::default();
        map_layer_travel(&mut map, &mut screen, &mut walk, 0, &mut host);
        assert_eq!(map.event_scroll_frames, 1);
        assert_eq!(map.layers[2].event_x, 3);
        map_layer_travel(&mut map, &mut screen, &mut walk, 0, &mut host);
        assert_eq!(map.event_scroll_frames, 0);
        assert_eq!(map.layers[2].event_x, 0);
        assert_eq!(map.layers[2].event_y, 0);
        map.shakes = true;
        map.layers[0].x = 16;
        map.layers[0].y = 16;
        let mut screen = FieldScreen::default();
        assert_eq!(shake(&map, &mut screen, 4), (16, 0));
        assert_eq!((screen.shake_x, screen.shake_y), (0, 0));
        assert_eq!(shake(&map, &mut screen, 2), (0, 16));
        assert_eq!(shake(&map, &mut screen, 7), (-16, -16));
        assert_eq!(shake(&map, &mut screen, 5), (-16, 0));
        assert_eq!(shake(&map, &mut screen, 1), (0, 0));
        // A layer that is on its own does not shake.
        let mut map_shake = open_map();
        map_shake.shakes = true;
        map_shake.layers[0].x = 16;
        map_shake.layers[1].on_its_own = true;
        let mut screen = FieldScreen::default();
        let mut walk = WalkStep::default();
        let mut host = Host { waiting: 0 };
        map_shake.layers[1].x = 0;
        map_shake.layers[2].x = 0;
        map_layer_travel(&mut map_shake, &mut screen, &mut walk, 4, &mut host);
        assert_eq!(map_shake.layers[0].x, 17);
        assert_eq!(map_shake.layers[1].x, 0);
        assert_eq!(map_shake.layers[2].x, 1);
        // Turning the shake off leaves the layers where it last moved them.
        map_shake.shakes = false;
        map_layer_travel(&mut map_shake, &mut screen, &mut walk, 0, &mut host);
        assert_eq!(map_shake.layers[0].x, 17);
        // No shake at the start edge of the view.
        let mut edge = open_map();
        edge.shakes = true;
        edge.layers[0].x = 0;
        edge.layers[0].y = 0;
        let mut screen = FieldScreen::default();
        map_layer_travel(&mut edge, &mut screen, &mut walk, 6, &mut host);
        assert_eq!((edge.layers[0].x, edge.layers[0].y), (0, 0));
        map.layers[1].rest_x = 8;
        let mut dots = 0;
        dots += take_dots(&mut map.layers[1].rest_x, 8);
        assert_eq!(dots, 1);
        assert_eq!(map.layers[1].rest_x, 0);
        let _ = map.layers[0].rest_y;
    }
}
