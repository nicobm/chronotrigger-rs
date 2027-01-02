//! `object_poses.c`: making an object's picture from its figure's pose.

use crate::data::cursor::DataRecord;
use crate::data::tables::field::{
    FieldFiguresTables, FigureLook, PoseSprite, LOOK_SPRITES_MOST, POSE_TILE, POSE_TILE_FLIPPED,
};
use crate::field::object_poses_run::object_pose_look_up;
use crate::field::{
    object_tile, FieldState, ANIMATE_STILL, LOOK_HUGE, LOOK_SMALL, NO_POSE, OBJECT_SECOND,
    OBJECT_THIRD,
};
use crate::video::lines::Tile;
use crate::video::picture::{TileSetId, VideoResources};

fn is_drawn(object: &crate::field::FieldObject) -> bool {
    !object.out_of_play
        && object.drawing_state > 0
        && (object.on_screen || object.in_picture)
}

fn copy_tile(to: &mut Tile, figure: &[u8], wanted: u16) {
    let number = usize::from(wanted & POSE_TILE);
    let start = number.saturating_mul(Tile::SIZE);
    let Some(source) = figure.get(start..start + Tile::SIZE) else {
        *to = Tile::default();
        return;
    };
    let flipped = wanted & POSE_TILE_FLIPPED != 0;
    for (row, dots) in to.dots.iter_mut().enumerate() {
        for (column, dot) in dots.iter_mut().enumerate() {
            let source_column = if flipped { 7 - column } else { column };
            *dot = source.get(row * 8 + source_column).copied().unwrap_or(0);
        }
    }
}

fn is_upper(look: &FigureLook, sprite: &PoseSprite, number: usize) -> bool {
    const LOWER_PART: i8 = -24;
    if look.size == LOOK_SMALL {
        sprite.dy < LOWER_PART || sprite.dy >= 0
    } else {
        number < 4
    }
}

fn make(
    state: &mut FieldState,
    resources: &mut VideoResources,
    field_sprite_tiles: TileSetId,
    tables: &FieldFiguresTables<'_>,
    object_index: usize,
    pose: u8,
    new_pose: bool,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    let look = object.look;
    let count = crate::data::tables::field::look_sprites(look.size);
    let Some(pose_block) = tables.figure_poses.get(usize::from(look.poses)) else {
        return;
    };
    let needed = (usize::from(pose) + 1)
        .saturating_mul(count)
        .saturating_mul(PoseSprite::SIZE);
    if needed > pose_block.len() {
        return;
    }
    let Some(sprites) = tables.figure_pose(&look, usize::from(pose)) else {
        return;
    };
    let Some(figure) = tables.figure_tiles.get(usize::from(look.figure)) else {
        return;
    };
    if let Some(room) = state.object_rooms.get_mut(object_index) {
        room.made = if room.listed == 0 { 1 } else { 0 };
    }
    for n in 0..count.min(LOOK_SPRITES_MOST).min(sprites.len()) {
        let first = object_tile(state, object_index, n);
        let sprite = sprites[n];
        for (part, &tile_number) in sprite.tiles.iter().enumerate() {
            let at = first
                .wrapping_add((part / 2 * 16 + part % 2) as u16);
            if let Some(tile) = resources.tile_at(field_sprite_tiles, u32::from(at)) {
                copy_tile(tile, figure, tile_number);
            }
        }
        if let Some(slot) = state
            .object_sprites
            .get_mut(object_index)
            .and_then(|sprites| sprites.get_mut(n))
        {
            *slot = crate::field::ObjectSprite {
                dx: sprite.dx,
                dy: sprite.dy,
                upper: is_upper(&look, &sprite, n),
            };
        }
    }
    let first = object_tile(state, object_index, 0);
    resources.tiles_changed(
        field_sprite_tiles,
        u32::from(first),
        (count.div_ceil(8) * 32) as u32,
    );
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.pose = pose;
        object.has_sprites = true;
        object.pose_new = new_pose;
    }
}

/// The large (12 sprite) fixed-pose object that the original's pose queue
/// never gets past.
#[must_use]
pub fn object_pose_stuck_fixed_large(object: &crate::field::FieldObject) -> bool {
    crate::data::tables::field::look_sprites(object.look.size) == 12
        && object.animation_kind == ANIMATE_STILL
}

/// `ObjectPoseMake`, `ObjectPoseMake4`, `ObjectPoseMake8`, `ObjectPoseMake12`,
/// `ObjectPoseMake24`: makes the pose an object is to show now.
pub fn object_pose_make(
    state: &mut FieldState,
    resources: &mut VideoResources,
    field_sprite_tiles: TileSetId,
    tables: &FieldFiguresTables<'_>,
    object_index: usize,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if object_pose_stuck_fixed_large(&object) {
        return;
    }
    if let Some(object) = state.field_objects.get_mut(object_index) {
        object.pose_waits = false;
    }
    let pose = if object.look.size == LOOK_HUGE {
        0
    } else if !is_drawn(&object) {
        return;
    } else if object.animation_kind == ANIMATE_STILL {
        object.fixed_pose
    } else {
        object_pose_look_up(state, tables, object_index)
    };
    if pose != NO_POSE && (pose != object.pose || !object.has_sprites) {
        make(
            state,
            resources,
            field_sprite_tiles,
            tables,
            object_index,
            pose,
            true,
        );
    }
}

/// `ObjectPoseRestore`: makes the tiles and sprites of the pose an object has.
pub fn object_pose_restore(
    state: &mut FieldState,
    resources: &mut VideoResources,
    field_sprite_tiles: TileSetId,
    tables: &FieldFiguresTables<'_>,
    object_index: usize,
) {
    let Some(object) = state.field_objects.get(object_index).cloned() else {
        return;
    };
    if is_drawn(&object) && object.pose != NO_POSE {
        make(
            state,
            resources,
            field_sprite_tiles,
            tables,
            object_index,
            object.pose,
            false,
        );
    }
}

const _: () = {
    let _ = (OBJECT_SECOND, OBJECT_THIRD);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{FigureAnimations, FigureLook};
    use crate::field::{FieldObject, FieldState, LOOK_SMALL};
    use crate::video::picture::VideoResources;

    #[test]
    fn pose_copy_flips_and_restores_sprites() {
        let mut resources = VideoResources::new();
        let sprite_tiles = resources.add_tile_set(16, 1024);
        let mut figure_bytes = vec![0u8; 64];
        for (n, byte) in figure_bytes.iter_mut().enumerate() {
            *byte = n as u8;
        }
        let mut pose_bytes = Vec::new();
        let mut poses = Vec::new();
        for _ in 0..4 {
            let pose = PoseSprite {
                dx: 1,
                dy: 2,
                tiles: [0, 0, 0, 0],
            };
            let mut bytes = Vec::new();
            bytes.push(pose.dx as u8);
            bytes.push(pose.dy as u8);
            for tile in pose.tiles {
                bytes.extend_from_slice(&tile.to_le_bytes());
            }
            poses.extend_from_slice(&bytes);
        }
        for _ in 0..24 {
            pose_bytes.extend_from_slice(&poses[..10]);
        }
        let pose_block = BlockSet::from_parts(vec![0, pose_bytes.len() as u32], &pose_bytes);
        let figure_block = BlockSet::from_parts(vec![0, figure_bytes.len() as u32], &figure_bytes);
        let figures = vec![FigureLook {
            figure: 0,
            colours: 0,
            poses: 0,
            animation: 0,
            size: LOOK_SMALL,
            marks: 0,
        }];
        let tables = FieldFiguresTables {
            figure_tiles: figure_block,
            figure_poses: pose_block,
            figure_animations: vec![FigureAnimations {
                pose_first: 0,
                steps: 4,
                time_first: 0,
            }],
            figure_animation_poses: vec![0; 16],
            figure_animation_times: vec![1; 16],
            figure_colours: vec![[0; 12]],
            character_looks: figures,
            person_looks: vec![],
            enemy_looks: vec![],
            enemy_bodies: vec![],
        };
        let mut state = FieldState {
            object_count: 1,
            ..FieldState::default()
        };
        state.field_objects[0] = FieldObject {
            look: FigureLook::default(),
            drawing_state: 1,
            on_screen: true,
            ..FieldObject::default()
        };
        object_pose_make(&mut state, &mut resources, sprite_tiles, &tables, 0);
        assert!(state.field_objects[0].has_sprites);
        assert_eq!(state.field_objects[0].pose, 0);
        assert_eq!(state.object_sprites[0][0].dx, 1);
        assert_eq!(state.object_sprites[0][0].dy, 2);
        let tile = resources.tile(sprite_tiles, u32::from(crate::field::FIELD_FIGURE_TILES));
        assert_eq!(tile.map(|tile| tile.dots[0][0]), Some(0));
    }
}
