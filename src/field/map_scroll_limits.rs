//! `map_scroll_limits.c`: where the view has to stop, at the map's limits
//! and while the leader is away from the middle of the original's screen.

use crate::field::{
    FieldMap, FieldObject, WalkStep, LAYER_1, STEP_DOT, TILE_DOTS,
};

const MIDDLE_X: u8 = 0x80;
const MIDDLE_Y: u8 = 0x88;

fn stops_onward(edge: u8, limit: u8, dot: i32, dots: i32, leader: u8, middle: u8) -> bool {
    let tile = edge >> 1;
    if tile > limit {
        return true;
    }
    if tile == limit {
        return dot + dots >= TILE_DOTS;
    }
    middle >= leader
}

fn stops_back(edge: u8, limit: u8, dot: i32, dots: i32, leader: u8, middle: u8) -> bool {
    let tile = edge >> 1;
    if tile < limit {
        return true;
    }
    if tile == limit {
        return dot - dots < 0;
    }
    leader >= middle
}

/// `MapViewStepAtLimits`: takes away the part of the frame's step the view
/// must not make.
pub fn map_view_step_at_limits(
    field_map: &FieldMap,
    leader: Option<&FieldObject>,
    walk_step: &mut WalkStep,
) {
    let Some(leader) = leader else {
        walk_step.x = 0;
        walk_step.y = 0;
        return;
    };
    let limits = &field_map.limits;
    let layer = &field_map.layers[LAYER_1];
    let dot_x = layer.x & (TILE_DOTS - 1);
    let dot_y = layer.y & (TILE_DOTS - 1);
    let x = i32::from(walk_step.x);
    let y = i32::from(walk_step.y);
    let at_x = leader.screen_x as u8;
    let at_y = leader.screen_y as u8;
    let step = STEP_DOT;
    if (x > 0 && stops_onward(field_map.view_right(), limits.right, dot_x, x / step, at_x, MIDDLE_X))
        || (x < 0
            && stops_back(
                field_map.view_left(),
                limits.left,
                dot_x,
                (-x) / step,
                at_x,
                MIDDLE_X,
            ))
    {
        walk_step.x = 0;
    }
    if (y > 0
        && stops_onward(
            field_map.view_bottom(),
            limits.bottom,
            dot_y,
            y / step,
            at_y,
            MIDDLE_Y,
        ))
        || (y < 0
            && stops_back(
                field_map.view_top(),
                limits.top,
                dot_y,
                (-y) / step,
                at_y,
                MIDDLE_Y,
            ))
    {
        walk_step.y = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, MapLayer};

    fn map() -> FieldMap {
        let mut map = FieldMap::default();
        map.limits.left = 0;
        map.limits.right = 30;
        map.limits.top = 0;
        map.limits.bottom = 30;
        map.layers[0].x = 16;
        map.layers[0].y = 16;
        map
    }

    #[test]
    fn limits_stop_past_edges_and_wait_for_middle() {
        let map = map();
        let mut leader = FieldObject {
            screen_x: 0x90,
            screen_y: 0x98,
            ..FieldObject::default()
        };
        let mut step = WalkStep {
            x: 32,
            y: 32,
            ..WalkStep::default()
        };
        map_view_step_at_limits(&map, Some(&leader), &mut step);
        assert_eq!(step.x, 32);
        assert_eq!(step.y, 32);
        leader.screen_x = 0x70;
        map_view_step_at_limits(&map, Some(&leader), &mut step);
        assert_eq!(step.x, 0);
        assert_eq!(step.y, 32);
        leader.screen_x = 0x90;
        let mut step = WalkStep {
            x: 0,
            y: 0,
            ..WalkStep::default()
        };
        map_view_step_at_limits(&map, None, &mut step);
        assert_eq!((step.x, step.y), (0, 0));
        let mut right = map;
        right.layers[0].x = 30 * 16;
        right.limits.right = 30;
        let mut step = WalkStep {
            x: 32,
            ..WalkStep::default()
        };
        map_view_step_at_limits(&right, Some(&leader), &mut step);
        assert_eq!(step.x, 0);
        let _ = MapLayer::default();
    }
}
