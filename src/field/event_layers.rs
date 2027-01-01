//! `event_layers.c`: event commands that work on the map's layers: a piece
//! of the map copied, layers that scroll and the third layer for credits.

use crate::field::map_block_copy::{map_copy_block, map_draw_copy_unseen};
use crate::field::{
    event_byte, event_go_on, event_stop, EventNext, FieldMap, FieldState, MapCopy, MapHost,
    COPY_LAYER_1, COPY_LAYER_1_SET, COPY_LAYER_2, COPY_LAYER_2_SET, COPY_LAYER_3, COPY_SHAPES,
    LAYER_3,
};

const SHOW_1: u8 = 1;
const SHOW_2: u8 = 2;
const SHOW_3: u8 = 4;
const SCROLL_NO_GOAL: u8 = 0;
const SCROLL_UNDER_WAY: u8 = 1;

/// What the layer commands ask of the map's picture.
pub trait FieldLayerHost {
    fn map_load_other_layer3_tiles(&mut self);
    fn map_clear_layer_picture(&mut self, layer: usize);
}

fn copy_named(state: &FieldState, at: u16) -> MapCopy {
    MapCopy {
        first_column: event_byte(state, at.wrapping_add(1)),
        first_row: event_byte(state, at.wrapping_add(2)),
        last_column: event_byte(state, at.wrapping_add(3)),
        last_row: event_byte(state, at.wrapping_add(4)),
        to_column: event_byte(state, at.wrapping_add(5)),
        to_row: event_byte(state, at.wrapping_add(6)),
        parts: event_byte(state, at.wrapping_add(7)),
    }
}

fn layers_changed(parts: u8) -> u8 {
    let mut layers = parts & (COPY_LAYER_1 | COPY_LAYER_2 | COPY_LAYER_3);
    if parts & (COPY_SHAPES | COPY_LAYER_1_SET) != 0 {
        layers |= SHOW_1;
    }
    if parts & (COPY_SHAPES | COPY_LAYER_2_SET) != 0 {
        layers |= SHOW_2;
    }
    layers
}

/// `EventCopyMapPiece`: command $E4.
#[must_use]
pub fn event_copy_map_piece(
    state: &FieldState,
    field_map: &mut FieldMap,
    host: &mut dyn MapHost,
    at: u16,
) -> EventNext {
    let copy = copy_named(state, at);
    map_copy_block(field_map, &copy);
    map_draw_copy_unseen(&copy, layers_changed(copy.parts), &*field_map, &state.field_screen, host);
    event_stop(at.wrapping_add(8))
}

/// `EventCopyMapPieceLater`: command $E5.
#[must_use]
pub fn event_copy_map_piece_later(state: &mut FieldState, at: u16) -> EventNext {
    let copy = copy_named(state, at);
    state.map_copy = copy;
    state.field_requests.layers_to_redraw = copy.parts & (SHOW_1 | SHOW_2 | SHOW_3);
    state.field_requests.map_copy = true;
    event_stop(at.wrapping_add(8))
}

/// `EventScrollLayers`: command $E6.
#[must_use]
pub fn event_scroll_layers(
    state: &FieldState,
    field_map: &mut FieldMap,
    at: u16,
) -> EventNext {
    let x = event_byte(state, at.wrapping_add(1)) as i8;
    let y = event_byte(state, at.wrapping_add(2)) as i8;
    let layers = event_byte(state, at.wrapping_add(3));
    for (layer, of) in field_map.layers.iter_mut().enumerate() {
        if layers & (SHOW_1 << layer) != 0 {
            of.event_x = x;
            of.event_y = y;
        }
    }
    field_map.event_scroll_frames = event_byte(state, at.wrapping_add(4));
    event_go_on(at.wrapping_add(5))
}

/// `EventScrollTo`: command $E7.
#[must_use]
pub fn event_scroll_to(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    at: u16,
) -> EventNext {
    match field_map.goal_state {
        SCROLL_NO_GOAL => {
            field_map.goal_left = event_byte(state, at.wrapping_add(1)).wrapping_mul(2);
            field_map.goal_top = event_byte(state, at.wrapping_add(2)).wrapping_mul(2);
            field_map.goal_state = SCROLL_UNDER_WAY;
            state.field_party.player_control = false;
            event_stop(at)
        }
        SCROLL_UNDER_WAY => event_stop(at),
        _ => {
            field_map.goal_state = SCROLL_NO_GOAL;
            event_go_on(at.wrapping_add(3))
        }
    }
}

/// `EventBeginCredits`: command $29.
#[must_use]
pub fn event_begin_credits(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    host: &mut dyn FieldLayerHost,
    at: u16,
) -> EventNext {
    const TALL: u8 = 0x80;
    const TEXT: u8 = 0x7F;
    let how = event_byte(state, at.wrapping_add(1));
    let layer = &mut field_map.layers[LAYER_3];
    layer.on_its_own = true;
    layer.goes_round = true;
    layer.loop_columns = if how & TALL != 0 { 32 } else { 64 };
    layer.loop_rows = if how & TALL != 0 { 64 } else { 32 };
    layer.drift_x = 0;
    layer.drift_y = 0;
    host.map_load_other_layer3_tiles();
    host.map_clear_layer_picture(LAYER_3);
    state.credits.text = how & TEXT;
    state.credits.text_at = 0;
    event_go_on(at.wrapping_add(2))
}

/// `EventClearCreditsUpper`: command $2A.
#[must_use]
pub fn event_clear_credits_upper(state: &mut FieldState, at: u16) -> EventNext {
    state.credits.wipe_upper = true;
    event_stop(at.wrapping_add(1))
}

/// `EventClearCreditsLower`: command $2B.
#[must_use]
pub fn event_clear_credits_lower(state: &mut FieldState, at: u16) -> EventNext {
    state.credits.wipe_lower = true;
    event_stop(at.wrapping_add(1))
}

/// `EventNextCreditsLine`: command $32.
#[must_use]
pub fn event_next_credits_line(state: &mut FieldState, at: u16) -> EventNext {
    state.credits.write_line = true;
    event_stop(at.wrapping_add(1))
}

/// `EventPlaceThirdLayer`: command $2C.
#[must_use]
pub fn event_place_third_layer(
    state: &mut FieldState,
    field_map: &mut FieldMap,
    at: u16,
) -> EventNext {
    let x = i32::from(event_byte(state, at.wrapping_add(1)) * 8);
    let y = i32::from(event_byte(state, at.wrapping_add(2)) * 8);
    let layer = &mut field_map.layers[LAYER_3];
    layer.rest_x = 0;
    layer.rest_y = 0;
    layer.x = x;
    layer.y = y;
    state.field_screen.scroll_x[LAYER_3] = x;
    state.field_screen.scroll_y[LAYER_3] = y;
    event_stop(at.wrapping_add(3))
}

/// `EventPlaceCreditsLine`: command $2F.
#[must_use]
pub fn event_place_credits_line(state: &mut FieldState, at: u16) -> EventNext {
    state.credits.column = event_byte(state, at.wrapping_add(1));
    state.credits.row = event_byte(state, at.wrapping_add(2));
    event_go_on(at.wrapping_add(3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldState, MapCopy, MapGround};

    struct Host {
        wait: Vec<usize>,
        loads: usize,
        cleared: Vec<usize>,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {}
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_tiles_wait(&mut self, layer: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {
            self.wait.push(layer);
        }
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }
    impl FieldLayerHost for Host {
        fn map_load_other_layer3_tiles(&mut self) {
            self.loads += 1;
        }
        fn map_clear_layer_picture(&mut self, layer: usize) {
            self.cleared.push(layer);
        }
    }

    #[test]
    fn layer_commands_copy_scroll_credits_and_place() {
        let mut state = FieldState::default();
        let mut map = FieldMap::default();
        let mut host = Host {
            wait: Vec::new(),
            loads: 0,
            cleared: Vec::new(),
        };
        state.script_data[1] = 2;
        state.script_data[2] = 1;
        state.script_data[3] = 2;
        state.script_data[4] = 1;
        state.script_data[5] = 4;
        state.script_data[6] = 3;
        state.script_data[7] = COPY_LAYER_1 | COPY_SHAPES;
        map.tiles[0][1][2] = 0x1AB;
        map.ground[1][2] = MapGround {
            shape: 5,
            ..MapGround::default()
        };
        let next = event_copy_map_piece(&state, &mut map, &mut host, 0);
        assert_eq!(next.at, 8);
        assert_eq!(map.tiles[0][3][4], 0x1AB);
        assert_eq!(map.ground[3][4].shape, 5);
        assert_eq!(host.wait, vec![0, 1]);
        let next = event_copy_map_piece_later(&mut state, 0);
        assert_eq!(next.at, 8);
        assert!(state.field_requests.map_copy);
        assert_eq!(state.map_copy.to_column, 4);
        assert_eq!(state.field_requests.layers_to_redraw, 1);
        state.script_data[11] = 4;
        state.script_data[12] = (-2i8) as u8;
        state.script_data[13] = SHOW_1 | SHOW_3;
        state.script_data[14] = 9;
        let next = event_scroll_layers(&state, &mut map, 10);
        assert_eq!(next.at, 15);
        assert_eq!(map.layers[0].event_x, 4);
        assert_eq!(map.layers[2].event_y, -2);
        assert_eq!(map.layers[1].event_x, 0);
        assert_eq!(map.event_scroll_frames, 9);
        state.script_data[21] = 3;
        state.script_data[22] = 4;
        state.field_party.player_control = true;
        let next = event_scroll_to(&mut state, &mut map, 20);
        assert!(!next.more);
        assert_eq!(map.goal_left, 6);
        assert_eq!(map.goal_top, 8);
        assert_eq!(map.goal_state, SCROLL_UNDER_WAY);
        assert!(!state.field_party.player_control);
        assert!(!event_scroll_to(&mut state, &mut map, 20).more);
        map.goal_state = 2;
        let next = event_scroll_to(&mut state, &mut map, 20);
        assert!(next.more);
        assert_eq!(next.at, 23);
        assert_eq!(map.goal_state, SCROLL_NO_GOAL);
        state.script_data[31] = 0x80 | 5;
        let next = event_begin_credits(&mut state, &mut map, &mut host, 30);
        assert_eq!(next.at, 32);
        assert!(map.layers[2].on_its_own);
        assert!(map.layers[2].goes_round);
        assert_eq!(map.layers[2].loop_columns, 32);
        assert_eq!(map.layers[2].loop_rows, 64);
        assert_eq!(state.credits.text, 5);
        assert_eq!(host.loads, 1);
        assert_eq!(host.cleared, vec![2]);
        let _ = event_clear_credits_upper(&mut state, 40);
        let _ = event_clear_credits_lower(&mut state, 41);
        assert!(state.credits.wipe_upper && state.credits.wipe_lower);
        let next = event_next_credits_line(&mut state, 42);
        assert_eq!(next.at, 43);
        assert!(state.credits.write_line);
        state.script_data[51] = 4;
        state.script_data[52] = 5;
        let next = event_place_credits_line(&mut state, 50);
        assert_eq!(next.at, 53);
        assert_eq!(state.credits.column, 4);
        assert_eq!(state.credits.row, 5);
        state.script_data[61] = 2;
        state.script_data[62] = 3;
        let next = event_place_third_layer(&mut state, &mut map, 60);
        assert_eq!(next.at, 63);
        assert_eq!(map.layers[2].x, 16);
        assert_eq!(map.layers[2].y, 24);
        assert_eq!(state.field_screen.scroll_x[2], 16);
        assert_eq!(state.field_screen.scroll_y[2], 24);
    }
}
