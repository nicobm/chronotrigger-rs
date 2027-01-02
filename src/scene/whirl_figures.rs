//! `whirl_figures.c`: the four figures taken along by the whirl.

use std::f32::consts::PI;

use crate::data::cursor::{DataRecord, parse_records};
use crate::data::format::BlockSet;
use crate::data::tables::field::{
    ANIMATION_POSE_END, ANIMATION_STEPS, FIGURE_COLOURS, FigureAnimations, FigureLook, POSE_TILE,
    POSE_TILE_FLIPPED, PoseSprite, look_sprites,
};
use crate::scene::ground::{scene_cosine_fine, scene_sine_fine};
use crate::scene::video::SceneVideo;
use crate::scene::{MOVING_OBJECT, SceneState};
use crate::system::game::{BattleRequest, Game, member_there};
use crate::video::picture::{Picture, Sprite, Tile, VideoResources};

const WHIRLED: usize = 4;
const CALLER: usize = 3;
const CALLERS_LOOK: u8 = 6;
const MIDDLE_X: f32 = 0x80 as f32;
const MIDDLE_Y: f32 = 0x70 as f32;
const SPRITE_COLOURS_FIRST: usize = 128;
const ROOMS: u32 = 2;
const NEXT_ROW: u32 = 16;
const DOTS: u32 = 8;
const ACROSS: u32 = 2;
const ROOM_COLUMNS: u32 = 8;
const ROOM_TILES_DOWN: u32 = 32;
const PARTS: f32 = 256.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WhirledFigure {
    pub there: bool,
    pub look: u8,
    pub pose: u8,
    pub pose_made: u8,
    pub room: u8,
    pub facing: u8,
    pub facing_shown: u8,
    pub begins: bool,
    pub step: u8,
    pub frames_left: u8,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub distance: f32,
}

#[derive(Clone, Debug)]
pub struct WhirlFigures {
    pub figures: [WhirledFigure; WHIRLED],
}

impl Default for WhirlFigures {
    fn default() -> Self {
        Self {
            figures: [WhirledFigure::default(); WHIRLED],
        }
    }
}

/// The field-figure tables the whirl needs, borrowed from the game tables.
pub struct WhirlFigureData<'a, 'b> {
    pub figure_tiles: &'b BlockSet<'a>,
    pub figure_poses: &'b BlockSet<'a>,
    pub figure_animations: &'b [FigureAnimations],
    pub figure_animation_poses: &'b [u8],
    pub figure_animation_times: &'b [u8],
    pub figure_colours: &'b [[u16; FIGURE_COLOURS]],
    pub character_looks: &'b [FigureLook],
    pub whirl_motions: &'b [u8],
    pub whirl_looks: &'b [u8],
}

impl WhirlFigureData<'_, '_> {
    fn pose(&self, look: &FigureLook, pose: usize) -> Option<Vec<PoseSprite>> {
        let block = self.figure_poses.get(usize::from(look.poses))?;
        let count = look_sprites(look.size);
        let start = pose.checked_mul(count)?.checked_mul(PoseSprite::SIZE)?;
        let end = start.checked_add(count.checked_mul(PoseSprite::SIZE)?)?;
        let slice = block.get(start..end)?;
        parse_records(slice).ok()
    }

    fn tiles(&self, look: &FigureLook) -> Option<Vec<Tile>> {
        let block = self.figure_tiles.get(usize::from(look.figure))?;
        parse_records(block).ok()
    }
}

fn room_tile(number: usize, figure: &WhirledFigure) -> u32 {
    let room = number as u32 * ROOMS + u32::from(figure.room);
    room / ACROSS * ROOM_TILES_DOWN + room % ACROSS * ROOM_COLUMNS
}

fn to_circle(figure: &mut WhirledFigure) {
    let across = figure.x - MIDDLE_X;
    let down = figure.y - MIDDLE_Y;
    figure.angle = (-down).atan2(-across) * (crate::data::tables::scenes::HALF_TURN as f32 / PI);
    figure.distance = across.hypot(down);
}

fn make_pose(
    figure: &mut WhirledFigure,
    number: usize,
    data: &WhirlFigureData<'_, '_>,
    video: &SceneVideo,
    resources: &mut VideoResources,
) {
    let Some(look) = data.character_looks.get(usize::from(figure.look)).copied() else {
        return;
    };
    let Some(sprites) = data.pose(&look, usize::from(figure.pose)) else {
        return;
    };
    let Some(tiles) = data.tiles(&look) else {
        return;
    };
    figure.room ^= 1;
    let first = room_tile(number, figure);
    for (n, sprite) in sprites
        .iter()
        .take(look_sprites(look.size))
        .enumerate()
    {
        for (part, entry) in sprite.tiles.iter().copied().enumerate() {
            let at = first
                + 2 * n as u32
                + (part & 1) as u32
                + ((part >> 1) as u32) * NEXT_ROW;
            let Some(source) = tiles.get(usize::from(entry & POSE_TILE)).copied() else {
                continue;
            };
            let mut tile = source;
            if entry & POSE_TILE_FLIPPED != 0 {
                for row in 0..DOTS as usize {
                    for column in 0..DOTS as usize {
                        tile.dots[row][column] =
                            source.dots[row][DOTS as usize - 1 - column];
                    }
                }
            }
            if let Some(set) = resources.tile_set_mut(video.sprite_tiles)
                && let Some(slot) = set.tiles.get_mut(at as usize)
            {
                *slot = tile;
            }
            resources.tiles_changed(video.sprite_tiles, at, 1);
        }
    }
    figure.pose_made = figure.pose;
}

fn step_pose(figure: &mut WhirledFigure, data: &WhirlFigureData<'_, '_>) {
    let Some(look) = data.character_looks.get(usize::from(figure.look)).copied() else {
        return;
    };
    if figure.facing != figure.facing_shown || figure.begins {
        figure.facing_shown = figure.facing;
        figure.begins = false;
        figure.step = 0;
    } else {
        figure.frames_left = figure.frames_left.wrapping_sub(1);
        if figure.frames_left != 0 {
            return;
        }
        figure.step = figure.step.wrapping_add(1);
    }
    let Some(animations) = data.figure_animations.get(usize::from(look.animation)) else {
        return;
    };
    let Some(&motion) = data.whirl_motions.get(usize::from(figure.look)) else {
        return;
    };
    let first = usize::from(motion) * ANIMATION_STEPS;
    let Some(offset) = usize::from(animations.pose_first)
        .checked_add(usize::from(figure.facing) * usize::from(animations.steps))
        .and_then(|base| base.checked_add(first))
    else {
        return;
    };
    // The original has no count of four here: a motion that uses all four
    // poses without an end marker runs on into the next motion's poses.
    let current = data
        .figure_animation_poses
        .get(offset + usize::from(figure.step))
        .copied();
    if current.is_none() || current == Some(ANIMATION_POSE_END) {
        figure.step = 0;
    }
    let Some(&final_pose) = data
        .figure_animation_poses
        .get(offset + usize::from(figure.step))
    else {
        return;
    };
    figure.pose = final_pose;
    let time_index = usize::from(animations.time_first) + first + usize::from(figure.step);
    if let Some(&time) = data.figure_animation_times.get(time_index) {
        figure.frames_left = time;
    }
}

impl SceneState {
    fn whirl_draw_figure(
        &mut self,
        figure: &WhirledFigure,
        number: usize,
        data: &WhirlFigureData<'_, '_>,
    ) {
        let Some(look) = data.character_looks.get(usize::from(figure.look)).copied() else {
            return;
        };
        let Some(sprites) = data.pose(&look, usize::from(figure.pose)) else {
            return;
        };
        let x = figure.x.floor();
        let y = figure.y.floor();
        let x_part = ((figure.x - x) * PARTS) as u8;
        let y_part = ((figure.y - y) * PARTS) as u8;
        let x_i = x as i32;
        let y_i = y as i32;
        for (n, sprite) in sprites
            .iter()
            .take(look_sprites(look.size))
            .enumerate()
        {
            self.sprite_add(Sprite {
                x: (x_i + i32::from(sprite.dx)) as i16,
                y: (y_i + i32::from(sprite.dy)) as i16,
                x_part,
                y_part,
                tile: (room_tile(number, figure) + 2 * n as u32) as u16,
                palette: number as u8,
                priority: 3,
                large: true,
                ..Sprite::default()
            });
        }
    }

    /// `WhirlFiguresStart`: sets up the four figures where the battle request
    /// says they stood and draws them.
    #[allow(clippy::too_many_arguments)]
    pub fn whirl_figures_start(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        shown: &mut [u16; 256],
        data: &WhirlFigureData<'_, '_>,
        game: &Game,
        battle_request: &BattleRequest,
    ) {
        self.whirl_figures = WhirlFigures::default();
        for (index, slot) in self.whirl_figures.figures.iter_mut().enumerate() {
            let stood = if index < CALLER {
                battle_request.party.get(index).copied().unwrap_or_default()
            } else {
                battle_request
                    .enemies
                    .first()
                    .map(|enemy| enemy.place)
                    .unwrap_or_default()
            };
            let there = index == CALLER || member_there(game, index);
            if !there {
                continue;
            }
            let look_index = if index < CALLER {
                game.march.get(index).copied().unwrap_or(0) & 7
            } else {
                CALLERS_LOOK
            };
            let mut figure = WhirledFigure {
                there: true,
                look: look_index,
                pose: stood.pose,
                pose_made: !stood.pose,
                begins: true,
                x: f32::from(stood.column) * 16.0 + f32::from(stood.dot_x),
                y: f32::from(stood.row) * 16.0 + f32::from(stood.dot_y),
                ..WhirledFigure::default()
            };
            to_circle(&mut figure);
            if let Some(look) = data
                .character_looks
                .get(usize::from(figure.look))
                .copied()
                && let Some(colours) = data.figure_colours.get(usize::from(look.colours))
            {
                let base = SPRITE_COLOURS_FIRST + 16 * index + 1;
                for (offset, colour) in colours.iter().take(FIGURE_COLOURS).enumerate() {
                    if let Some(colour_slot) = shown.get_mut(base + offset) {
                        *colour_slot = *colour;
                    }
                }
            }
            *slot = figure;
        }
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.sprite_small = 8;
        picture.sprite_large = 16;
        self.whirl_figure_draw_all(video, resources, data);
        self.send_sprites(picture);
    }

    /// `SceneWhirlDrawIn`: draws the three characters in to the middle.
    pub fn whirl_draw_in(&mut self) {
        for figure in self.whirl_figures.figures.iter_mut().take(CALLER) {
            figure.distance = (figure.distance - 1.0).max(0.0);
        }
    }

    /// `SceneFigureCircle`: moves the three characters along their circles.
    pub fn whirl_figure_circle(&mut self, data: &WhirlFigureData<'_, '_>) {
        let turn = crate::data::tables::scenes::TURN as f32;
        let circling = f32::from(self.objects[MOVING_OBJECT].of.words[2]);
        self.whirl.turned = (self.whirl.turned + circling) % turn;
        let quarter = crate::data::tables::scenes::QUARTER_TURN;
        let turn_i = crate::data::tables::scenes::TURN as i32;
        for index in 0..CALLER {
            let mut figure = self.whirl_figures.figures[index];
            let angle = figure.angle + self.whirl.turned;
            let eighth_on =
                angle.floor() as i32 + (quarter / 2) as i32;
            let look_at = ((eighth_on & (turn_i - 1)) as usize) / quarter;
            figure.facing = data.whirl_looks.get(look_at).copied().unwrap_or(0);
            figure.x = MIDDLE_X + figure.distance * scene_cosine_fine(angle);
            figure.y = MIDDLE_Y + figure.distance * scene_sine_fine(angle);
            self.whirl_figures.figures[index] = figure;
        }
    }

    /// `SceneFigureDrawAll`: draws the four figures and moves their animations
    /// on.
    pub fn whirl_figure_draw_all(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        data: &WhirlFigureData<'_, '_>,
    ) {
        for index in 0..WHIRLED {
            let mut figure = self.whirl_figures.figures[index];
            if figure.there {
                if figure.pose != figure.pose_made {
                    make_pose(&mut figure, index, data, video, resources);
                }
                self.whirl_draw_figure(&figure, index, data);
                step_pose(&mut figure, data);
            }
            self.whirl_figures.figures[index] = figure;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{
        FigureAnimations, FigureLook, LookSize, PoseSprite,
    };
    use crate::scene::video::SceneVideo;
    use crate::system::game::{BattleEnemyPlace, BattlePlace, BattleRequest, Game};
    use crate::video::picture::VideoResources;

    fn tile_block() -> Vec<u8> {
        let mut bytes = vec![0u8; 64 * 20];
        for (tile, chunk) in bytes.chunks_mut(64).enumerate() {
            for (at, dot) in chunk.iter_mut().enumerate() {
                *dot = ((tile + at) % 251) as u8;
            }
        }
        bytes
    }

    fn pose_block() -> Vec<u8> {
        let mut sprites = Vec::new();
        for n in 0..24u16 {
            sprites.push(PoseSprite {
                dx: n as i8,
                dy: -(n as i8),
                tiles: [n, n + 1, n + 2, n + 3],
            });
        }
        let mut bytes = Vec::new();
        for sprite in sprites {
            bytes.extend_from_slice(&(sprite.dx as u8).to_le_bytes());
            bytes.extend_from_slice(&(sprite.dy as u8).to_le_bytes());
            for tile in sprite.tiles {
                bytes.extend_from_slice(&tile.to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn figures_start_draw_and_animate_with_battle_places() {
        let tiles_bytes = tile_block();
        let poses_bytes = pose_block();
        let tiles_blocks = BlockSet::from_parts(vec![0, tiles_bytes.len() as u32], &tiles_bytes);
        let poses_blocks = BlockSet::from_parts(vec![0, poses_bytes.len() as u32], &poses_bytes);
        let looks = vec![
            FigureLook {
                figure: 0,
                colours: 0,
                poses: 0,
                animation: 0,
                size: LookSize::Small as u8,
                marks: 0,
            };
            7
        ];
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 20,
            time_first: 0,
        }];
        let animation_poses = vec![0u8; 4 * 20];
        let animation_times = vec![2u8; 4 * 4];
        let colours = vec![[0x1234u16; FIGURE_COLOURS]; 2];
        let motions = vec![0u8; 7];
        let looks_table = vec![0u8, 0, 0, 0];
        let data = WhirlFigureData {
            figure_tiles: &tiles_blocks,
            figure_poses: &poses_blocks,
            figure_animations: &animations,
            figure_animation_poses: &animation_poses,
            figure_animation_times: &animation_times,
            figure_colours: &colours,
            character_looks: &looks,
            whirl_motions: &motions,
            whirl_looks: &looks_table,
        };
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut picture = Picture::new();
        let mut shown = [0u16; 256];
        let mut game = Game::default();
        game.march[0] = 0;
        game.march[1] = 0x80;
        game.march[2] = 0;
        let mut request = BattleRequest::default();
        request.party[0] = BattlePlace {
            column: 8,
            row: 7,
            dot_x: 3,
            dot_y: 4,
            pose: 2,
        };
        request.party[1] = BattlePlace::default();
        request.party[2] = BattlePlace {
            column: 10,
            row: 8,
            ..BattlePlace::default()
        };
        request.enemies[0] = BattleEnemyPlace {
            place: BattlePlace {
                column: 12,
                row: 7,
                pose: 1,
                ..BattlePlace::default()
            },
            ..BattleEnemyPlace::default()
        };
        let mut scene = SceneState::default();
        scene.whirl_figures_start(
            &video,
            &mut resources,
            &mut picture,
            &mut shown,
            &data,
            &game,
            &request,
        );
        assert!(scene.whirl_figures.figures[0].there);
        assert!(!scene.whirl_figures.figures[1].there);
        assert!(scene.whirl_figures.figures[2].there);
        assert!(scene.whirl_figures.figures[3].there);
        assert_eq!(scene.whirl_figures.figures[0].pose, 0);
        assert_eq!(scene.whirl_figures.figures[3].pose, 0);
        assert_eq!(shown[SPRITE_COLOURS_FIRST + 1], 0x1234);
        assert_eq!(picture.sprite_tiles, Some(video.sprite_tiles));
        assert_eq!(picture.sprite_small, 8);
        assert_eq!(picture.sprite_large, 16);
        assert!(picture.sprites.iter().filter(|sprite| sprite.shown).count() >= 3 * 4);
        let set = resources.tile_set(video.sprite_tiles).expect("sprites");
        assert!(set.changed.iter().any(|&word| word != 0));
        let before = scene.whirl_figures.figures[0].pose;
        scene.whirl_figure_draw_all(&video, &mut resources, &data);
        assert_eq!(scene.whirl_figures.figures[0].pose, before);
    }

    #[test]
    fn four_pose_motion_without_end_marker_runs_into_next_motion() {
        let looks = vec![
            FigureLook {
                animation: 0,
                ..FigureLook::default()
            };
            7
        ];
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 20,
            time_first: 0,
        }];
        let mut animation_poses = vec![0u8; 80];
        animation_poses[..4].copy_from_slice(&[10, 11, 12, 13]);
        animation_poses[4] = 20;
        let animation_times = vec![1u8; 80];
        let data = WhirlFigureData {
            figure_tiles: &BlockSet::from_parts(Vec::new(), &[]),
            figure_poses: &BlockSet::from_parts(Vec::new(), &[]),
            figure_animations: &animations,
            figure_animation_poses: &animation_poses,
            figure_animation_times: &animation_times,
            figure_colours: &[],
            character_looks: &looks,
            whirl_motions: &[0u8; 7],
            whirl_looks: &[0u8; 4],
        };
        let mut figure = WhirledFigure {
            there: true,
            look: 0,
            begins: true,
            ..WhirledFigure::default()
        };
        for _ in 0..5 {
            step_pose(&mut figure, &data);
        }
        assert_eq!(figure.pose, 20);
}

    #[test]
    fn circle_draw_in_and_look_direction_step() {
        let tiles_bytes = tile_block();
        let poses_bytes = pose_block();
        let tiles_blocks = BlockSet::from_parts(vec![0, tiles_bytes.len() as u32], &tiles_bytes);
        let poses_blocks = BlockSet::from_parts(vec![0, poses_bytes.len() as u32], &poses_bytes);
        let looks = vec![
            FigureLook {
                figure: 0,
                colours: 0,
                poses: 0,
                animation: 0,
                size: LookSize::Small as u8,
                marks: 0,
            };
            7
        ];
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 20,
            time_first: 0,
        }];
        let animation_poses = vec![0u8; 4 * 20];
        let animation_times = vec![2u8; 4 * 4];
        let colours = vec![[0u16; FIGURE_COLOURS]; 2];
        let motions = vec![0u8; 7];
        let looks_table = vec![1u8, 2, 3, 0];
        let data = WhirlFigureData {
            figure_tiles: &tiles_blocks,
            figure_poses: &poses_blocks,
            figure_animations: &animations,
            figure_animation_poses: &animation_poses,
            figure_animation_times: &animation_times,
            figure_colours: &colours,
            character_looks: &looks,
            whirl_motions: &motions,
            whirl_looks: &looks_table,
        };
        let mut scene = SceneState::default();
        scene.whirl_figures.figures[0] = WhirledFigure {
            there: true,
            look: 0,
            angle: 0.0,
            distance: 10.0,
            ..WhirledFigure::default()
        };
        scene.objects[MOVING_OBJECT].of.words[2] = 256;
        scene.whirl.turned = 0.0;
        scene.whirl_figure_circle(&data);
        assert_eq!(scene.whirl.turned, 256.0);
        assert_eq!(scene.whirl_figures.figures[0].facing, 2);
        assert!(scene.whirl_figures.figures[0].y != MIDDLE_Y);
        let before = scene.whirl_figures.figures[0].distance;
        scene.whirl_draw_in();
        assert_eq!(scene.whirl_figures.figures[0].distance, before - 1.0);
    }
}
