//! `scene_ground.c`: planes turned, scaled or seen in depth.

use crate::data::tables::scenes::{QUARTER_TURN, TURN};
use crate::scene::{SCENE_NEARNESS_LEAST, SceneEye, SceneGround};
use crate::video::lines::LINES_FIRST;
use crate::video::picture::{GroundEdge, Picture, TileMapId, TileSetId};
use crate::video::view::View;

const WHOLE_SINE: f64 = 255.0 / 256.0;

/// `SceneSineFine`: the scene sine as a fraction of 1, full precision.
#[must_use]
pub fn scene_sine_fine(angle: f32) -> f32 {
    let turns = f64::from(angle) * (2.0 * std::f64::consts::PI / TURN as f64);
    (-(turns.sin() * WHOLE_SINE)) as f32
}

/// `SceneCosineFine`: the fine cosine.
#[must_use]
pub fn scene_cosine_fine(angle: f32) -> f32 {
    scene_sine_fine(angle + QUARTER_TURN as f32)
}

fn edge_of(eye: &SceneEye, row: i32, along: f32, aside: f32) -> GroundEdge {
    let across = eye.scroll_x - eye.centre_x;
    let down = (row + 1) as f32 + eye.scroll_y - eye.centre_y;
    GroundEdge {
        x: eye.centre_x + along * across + aside * down,
        y: eye.centre_y - aside * across + along * down,
        across_x: along,
        across_y: -aside,
    }
}

#[must_use]
fn edge_index(row: i32) -> Option<usize> {
    usize::try_from(row.checked_sub(LINES_FIRST)?).ok()
}

/// `SceneGroundTurned`: a turned and scaled plane.
pub fn scene_ground_turned(
    tiles: TileSetId,
    map: TileMapId,
    eye: &SceneEye,
    angle: f32,
    size: f32,
    picture: &mut Picture,
    view: &View,
) {
    let first = picture.first_line(view);
    let end = picture.last_line(view) + 1;
    let along = scene_cosine_fine(angle) * size / 256.0f32;
    let aside = scene_sine_fine(angle) * size / 256.0f32;
    let edges = picture.ground(tiles, map, first, end);
    for row in first..=end {
        let edge = edge_of(eye, row, along, aside);
        if let Some(index) = edge_index(row)
            && let Some(slot) = edges.get_mut(index)
        {
            *slot = edge;
        }
    }
}

/// `SceneGroundEdge`: one edge of a turned plane.
#[must_use]
pub fn scene_ground_edge(eye: &SceneEye, row: i32, angle: f32, size: f32) -> GroundEdge {
    edge_of(
        eye,
        row,
        scene_cosine_fine(angle) * size,
        scene_sine_fine(angle) * size,
    )
}

/// `SceneGroundEdgeStraight`: one edge of an unturned plane.
#[must_use]
pub fn scene_ground_edge_straight(eye: &SceneEye, row: i32, size: f32) -> GroundEdge {
    edge_of(eye, row, size, 0.0)
}

/// `SceneGroundRows`: a plane seen in depth, row by row.
pub fn scene_ground_rows(edges: &mut [GroundEdge], eye: &SceneEye, ground: &SceneGround) {
    let along = scene_cosine_fine(ground.angle) * ground.length;
    let aside = scene_sine_fine(ground.angle) * ground.length;
    for row in i32::from(ground.first)..=i32::from(ground.end) {
        let mut nearness = ground.nearness
            + ground.step * (row - i32::from(ground.first)) as f32;
        if nearness < SCENE_NEARNESS_LEAST {
            nearness = SCENE_NEARNESS_LEAST;
        }
        let edge = edge_of(eye, row, along / nearness, aside / nearness);
        if let Some(index) = edge_index(row)
            && let Some(slot) = edges.get_mut(index)
        {
            *slot = edge;
        }
    }
}

/// `SceneGroundDeep`: shows a plane as ground seen in depth.
pub fn scene_ground_deep(
    tiles: TileSetId,
    map: TileMapId,
    eye: &SceneEye,
    ground: &SceneGround,
    picture: &mut Picture,
) {
    let first = i32::from(ground.first);
    let end = i32::from(ground.end);
    let edges = picture.ground(tiles, map, first, end);
    scene_ground_rows(edges, eye, ground);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::TURN;

    #[test]
    fn fine_sine_and_cosine_match_the_angle_turn() {
        assert_eq!(scene_sine_fine(0.0), 0.0);
        assert!((scene_sine_fine(TURN as f32 / 4.0) + 255.0 / 256.0).abs() < 1e-6);
        assert!((scene_cosine_fine(0.0) + 255.0 / 256.0).abs() < 1e-6);
    }

    #[test]
    fn ground_rows_apply_nearness_and_clamp_it() {
        let eye = SceneEye {
            centre_x: 10.0,
            centre_y: 20.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
        };
        let ground = SceneGround {
            first: 0,
            end: 2,
            angle: 0.0,
            length: 100.0,
            nearness: 1.0,
            step: 0.0,
        };
        let mut edges = vec![GroundEdge::default(); 5000];
        scene_ground_rows(&mut edges, &eye, &ground);
        let row0 = edges[edge_index(0).expect("row 0")];
        let along = scene_cosine_fine(0.0) * 100.0;
        assert!((row0.x - (10.0 + along * (0.0 - 10.0))).abs() < 1e-3);
        let edge = scene_ground_edge_straight(&eye, 0, 100.0);
        assert_eq!(edge.across_x, 100.0);
        assert_eq!(edge.across_y, 0.0);
    }
}
