//! `map_layer_setup.c`: where the three layers begin as a place comes up:
//! how large they are, how far the view may go, and which part is shown first.

use crate::data::tables::field::{PlaceRecord, ScrollLimits};
use crate::field::{
    FieldMap, FieldScreen, MapLayer, WalkStep, FIELD_LAYERS, LAYER_1, VIEW_COLUMNS, VIEW_ROWS,
};
use crate::system::game::Game;

const SCROLL_NO_GOAL: u8 = 0;

/// `MapClearLayerState`: forgets everything about the layers and their
/// scrolling.
pub fn map_clear_layer_state(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    walk_step: &mut WalkStep,
) {
    field_map.layers = [MapLayer::default(); FIELD_LAYERS];
    let height = walk_step.leader_height;
    *walk_step = WalkStep {
        leader_height: height,
        ..WalkStep::default()
    };
    field_map.goal_state = SCROLL_NO_GOAL;
    field_map.goal_column_reached = false;
    field_map.goal_row_reached = false;
    field_map.goal_left = 0;
    field_map.goal_top = 0;
    field_map.event_scroll_frames = 0;
    field_screen.scroll_x.fill(0);
    field_screen.scroll_y.fill(0);
    field_screen.waves.fill(false);
    field_screen.wave_line = 0;
}

fn mask_of(size: u8) -> u8 {
    if size == 16 {
        15
    } else if size == 32 {
        31
    } else {
        63
    }
}

/// `MapSetSizes`: works out what the layers' sizes and the place's record mean
/// for drawing and for scrolling.
pub fn map_set_sizes(field_map: &mut FieldMap, place: &PlaceRecord) {
    for of in field_map.layers.iter_mut().take(FIELD_LAYERS) {
        of.column_mask = mask_of(of.columns);
        of.row_mask = mask_of(of.rows);
        of.loop_columns = 64;
        of.loop_rows = 32;
        if of.columns == 16 && of.rows != 16 {
            of.loop_columns = 32;
            of.loop_rows = 64;
        }
    }
    if place.no_limits {
        let columns = field_map.layers[LAYER_1].columns;
        let rows = field_map.layers[LAYER_1].rows;
        field_map.limits = ScrollLimits {
            left: 0,
            right: columns.wrapping_sub(1),
            top: 0,
            bottom: rows.wrapping_sub(1),
        };
    } else {
        field_map.limits = place.limits;
    }
}

fn centre_on_player(tile: u8, lowest: u8, highest: u8, length: u8, to_end: u8) -> u8 {
    const MIDDLE: u8 = 8;
    if i32::from(tile) <= i32::from(lowest) + i32::from(MIDDLE) {
        return lowest.wrapping_mul(2);
    }
    if highest.wrapping_sub(to_end) < tile {
        return highest
            .wrapping_add(1)
            .wrapping_mul(2)
            .wrapping_sub(length);
    }
    tile.wrapping_sub(MIDDLE).wrapping_mul(2)
}

/// `MapPlacePicture`: chooses the part of the place that is shown as it comes
/// up.
pub fn map_place_picture(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    game: &Game,
) {
    const TO_RIGHT_EDGE: u8 = 8;
    const TO_LOWER_EDGE: u8 = 6;
    let limits = field_map.limits;
    let left = centre_on_player(
        game.arrival.x,
        limits.left,
        limits.right,
        VIEW_COLUMNS,
        TO_RIGHT_EDGE,
    );
    let top = centre_on_player(
        game.arrival.y,
        limits.top,
        limits.bottom,
        VIEW_ROWS,
        TO_LOWER_EDGE,
    );
    for layer in 0..FIELD_LAYERS {
        let of = &mut field_map.layers[layer];
        if of.goes_round {
            of.x = 0;
            of.y = 0;
        } else {
            let left_i = i32::from(left);
            let top_i = i32::from(top);
            let x = if (left as i8) < 0 && left >= 0xF0 {
                (left_i - 0x100) * 8
            } else {
                left_i * 8
            };
            let y = if (top as i8) < 0 && top >= 0xE0 {
                (top_i - 0x100) * 8
            } else {
                top_i * 8
            };
            if of.half_speed {
                of.x = ((left_i >> 1) & !1) * 8 * 2;
                of.y = (top_i >> 1) * 8 * 2;
            } else {
                of.x = x;
                of.y = y;
            }
        }
        field_screen.scroll_x[layer] = of.x_dots();
        field_screen.scroll_y[layer] = of.y_dots();
    }
}

/// `MapRestartLayer`: a layer that goes round by itself begins at its corner
/// again.
pub fn map_restart_layer(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    layer: usize,
) {
    let Some(of) = field_map.layers.get_mut(layer) else {
        return;
    };
    if of.goes_round {
        of.x = 0;
        of.y = 0;
        field_screen.scroll_x[layer] = 0;
        field_screen.scroll_y[layer] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::PlaceRecord;
    use crate::field::{FieldMap, FieldScreen, MapLayer, WalkStep};
    use crate::system::game::{Arrival, Game};

    #[test]
    fn layer_state_sizes_placement_and_restart_work() {
        let mut map = FieldMap {
            layers: [MapLayer {
                columns: 48,
                rows: 48,
                ..MapLayer::default()
            }; 3],
            goal_state: 2,
            goal_left: 4,
            event_scroll_frames: 9,
            ..FieldMap::default()
        };
        let mut screen = FieldScreen {
            scroll_x: [1, 2, 3],
            scroll_y: [4, 5, 6],
            waves: [true, true, true],
            wave_line: 7,
            ..FieldScreen::default()
        };
        let mut walk = WalkStep {
            push_x: 1,
            pad_y: 2,
            x: 3,
            y: 4,
            leader_x: 5,
            leader_y: 6,
            on_ladder: true,
            is_pushed: true,
            leader_height: 4,
            ..WalkStep::default()
        };
        map_clear_layer_state(&mut map, &mut screen, &mut walk);
        assert_eq!(map.layers[0], MapLayer::default());
        assert_eq!(map.goal_state, 0);
        assert_eq!(map.goal_left, 0);
        assert_eq!(map.event_scroll_frames, 0);
        assert_eq!(screen.scroll_x, [0, 0, 0]);
        assert_eq!(screen.scroll_y, [0, 0, 0]);
        assert_eq!(screen.waves, [false, false, false]);
        assert_eq!(screen.wave_line, 0);
        assert_eq!(walk.x, 0);
        assert!(!walk.on_ladder);
        assert_eq!(walk.leader_height, 4);
        map.layers[0].columns = 48;
        map.layers[0].rows = 48;
        map.layers[1].columns = 16;
        map.layers[1].rows = 32;
        map.layers[2].columns = 16;
        map.layers[2].rows = 16;
        let place = PlaceRecord {
            no_limits: true,
            ..PlaceRecord::default()
        };
        map_set_sizes(&mut map, &place);
        assert_eq!(map.layers[0].column_mask, 63);
        assert_eq!(map.layers[0].loop_columns, 64);
        assert_eq!(map.layers[0].loop_rows, 32);
        assert_eq!(map.layers[1].column_mask, 15);
        assert_eq!(map.layers[1].row_mask, 31);
        assert_eq!(map.layers[1].loop_columns, 32);
        assert_eq!(map.layers[1].loop_rows, 64);
        assert_eq!(map.limits.right, 47);
        assert_eq!(map.limits.bottom, 47);
        let place = PlaceRecord {
            no_limits: false,
            limits: ScrollLimits {
                left: 2,
                right: 10,
                top: 3,
                bottom: 12,
            },
            ..PlaceRecord::default()
        };
        map_set_sizes(&mut map, &place);
        assert_eq!(map.limits.left, 2);
        map.layers[1].goes_round = true;
        map.layers[1].half_speed = false;
        map.layers[2].half_speed = true;
        let game = Game {
            arrival: Arrival {
                x: 8,
                y: 8,
                ..Arrival::default()
            },
            ..Game::default()
        };
        map_place_picture(&mut map, &mut screen, &game);
        assert_eq!(map.layers[0].x, 32);
        assert_eq!(screen.scroll_x[0], 32);
        assert_eq!(map.layers[1].x, 0);
        assert_eq!(map.layers[2].x, 32);
        assert_eq!(screen.scroll_x[2], 16);
        map.layers[1].x = 5;
        map.layers[1].y = 6;
        screen.scroll_x[1] = 5;
        screen.scroll_y[1] = 6;
        map_restart_layer(&mut map, &mut screen, 1);
        assert_eq!(map.layers[1].x, 0);
        assert_eq!(screen.scroll_x[1], 0);
        map.layers[0].goes_round = true;
        map.layers[0].x = 9;
        map_restart_layer(&mut map, &mut screen, 0);
        assert_eq!(map.layers[0].x, 0);
    }
}
