//! `whirl_scene.c`: the whirl's turning pattern, waves and round windows.

use crate::data::tables::scenes::{SceneCoreTables, SceneScript};
use crate::scene::ground::{
    scene_cosine_fine, scene_ground_turned, scene_sine_fine,
};
use crate::scene::video::{FIELD_MAP_CELLS, SCENE_MAP_HEIGHT, SCENE_MAP_WIDTH, SceneVideo};
use crate::scene::whirl_figures::WhirlFigureData;
use crate::scene::{
    MOSAIC_JUMPS, MOVING_OBJECT, SceneEye, SceneHost, SceneState, VIEW_OBJECT, WhirlState,
};
use crate::system::game::{BattleRequest, Game};
use crate::system::game::PlayTime;
use crate::system::window_shapes::window_circle;
use crate::system::window_wipe::RandomState;
use crate::video::lines::{
    ColourRegion, LINE_SCROLL_X, LINE_SCROLL_X_SUB, LINE_SCROLL_Y, LINE_SCROLL_Y_SUB, LINES_FIRST,
};
use crate::video::picture::{
    Cell, GROUND_REPEATS, Ground, GroundEdge, LAYER_1, LAYER_2, LAYER_3, LAYERS, Layer, Picture,
    SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES, TileMapId, TileSetId, VideoResources, WINDOW_WIN1,
    WINDOW_WIN1_INVERT, WINDOW_WIN2, WINDOW_WIN2_INVERT,
};
use crate::video::view::View;

const MIDDLE_X: i16 = 0x80;
const MIDDLE_Y: i16 = 0x70;
const INNER: usize = 1;
const OUTER: usize = 0;
const PATTERN_CELLS: i32 = 32;
const NATURAL_SIZE: f32 = 32.0;
const BLOCK_CELLS_ACROSS: u32 = 64;
const BLOCK_CELLS_DOWN: u32 = 32;
const PART_COUNT: f32 = 256.0;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_ANGLE: usize = 5;
const WHIRL_INNER: usize = 0;
const WHIRL_OUTER: usize = 6;
const WHIRL_WAVE_SPEED: usize = 8;

/// The field's own layers and scroll that the whirl takes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WhirlField {
    pub ground_tiles: TileSetId,
    pub over_tiles: TileSetId,
    pub maps: [TileMapId; LAYERS],
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub cut: crate::scene::video::FieldCut,
}

/// The whirl's own maps and block tiles.
#[derive(Clone, Debug, Default)]
pub struct WhirlVideo {
    pub pattern_map: Option<TileMapId>,
    pub block_tiles: Option<TileSetId>,
    pub block_map: Option<TileMapId>,
}

fn line_index(line: i32) -> Option<usize> {
    usize::try_from(line - LINES_FIRST).ok()
}

fn pattern_eye(words: &[i16; 16], field: &WhirlField) -> SceneEye {
    let part_x = (field.scroll_x & 7) as f32;
    let part_y = ((field.scroll_y + 1) & 7) as f32;
    SceneEye {
        centre_x: -f32::from(words[VIEW_SCROLL_X]) * 8.0 + part_x,
        centre_y: -f32::from(words[VIEW_SCROLL_Y]) * 8.0 + part_y,
        scroll_x: part_x,
        scroll_y: part_y - 1.0,
    }
}

impl SceneState {
    fn ensure_whirl_video(&mut self, resources: &mut VideoResources) {
        if self.whirl_video.pattern_map.is_none() {
            self.whirl_video.pattern_map =
                Some(resources.add_tile_map(PATTERN_CELLS as u16, PATTERN_CELLS as u16));
        }
        if self.whirl_video.block_tiles.is_none() {
            self.whirl_video.block_tiles = Some(resources.add_tile_set(
                256,
                BLOCK_CELLS_ACROSS * BLOCK_CELLS_DOWN,
            ));
        }
        if self.whirl_video.block_map.is_none() {
            self.whirl_video.block_map =
                Some(resources.add_tile_map(BLOCK_CELLS_ACROSS as u16, BLOCK_CELLS_DOWN as u16));
        }
    }

    fn take_pattern(
        &mut self,
        resources: &mut VideoResources,
        field: &WhirlField,
    ) {
        self.ensure_whirl_video(resources);
        let Some(pattern_map) = self.whirl_video.pattern_map else {
            return;
        };
        let Some(block_map) = self.whirl_video.block_map else {
            return;
        };
        let left = field.scroll_x >> 3;
        let top = (field.scroll_y + 1) >> 3;
        for row in 0..PATTERN_CELLS {
            for column in 0..PATTERN_CELLS {
                let x = ((left + column) as u32) % FIELD_MAP_CELLS;
                let y = ((top + row) as u32) % FIELD_MAP_CELLS;
                let cell = resources
                    .map_cell(field.maps[LAYER_1], x, y)
                    .unwrap_or_default();
                if let Some(slot) = resources.map_at(pattern_map, column as u32, row as u32) {
                    *slot = cell;
                }
            }
        }
        resources.map_changed(pattern_map, 0, PATTERN_CELLS as u32);
        for n in 0..BLOCK_CELLS_ACROSS * BLOCK_CELLS_DOWN {
            if let Some(slot) =
                resources.map_at(block_map, n % BLOCK_CELLS_ACROSS, n / BLOCK_CELLS_ACROSS)
            {
                *slot = Cell {
                    tile: n as u16,
                    ..Cell::default()
                };
            }
        }
        resources.map_changed(block_map, 0, BLOCK_CELLS_DOWN);
    }

    /// `SceneWhirlStart`: sets up the whirl over the picture that is there.
    #[allow(clippy::too_many_arguments)]
    pub fn whirl_start(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        shown: &mut [u16; 256],
        field: &WhirlField,
        core: &SceneCoreTables,
        view: &View,
        host: &mut dyn SceneHost,
        data: &WhirlFigureData<'_, '_>,
        game: &Game,
        battle_request: &BattleRequest,
        without_sound: bool,
    ) {
        self.whirl = WhirlState::default();
        picture.lines_off_all();
        self.take_pattern(resources, field);
        crate::scene::video::scene_take_field_layer(
            resources,
            video.maps[LAYER_2],
            field.maps[LAYER_1],
            field.scroll_x,
            field.scroll_y,
            0,
            0,
            field.cut,
        );
        video.layer_shows(picture, LAYER_2, field.ground_tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_2) {
            layer.scroll_x = (field.scroll_x % (SCENE_MAP_WIDTH as i32 * 8)) as i16;
            layer.scroll_y = (field.scroll_y % (SCENE_MAP_HEIGHT as i32 * 8)) as i16;
        }
        for row in 0..SCENE_MAP_HEIGHT as u32 {
            for column in 0..SCENE_MAP_WIDTH as u32 {
                let cell = resources
                    .map_cell(
                        field.maps[LAYER_3],
                        column % FIELD_MAP_CELLS,
                        row,
                    )
                    .unwrap_or_default();
                if let Some(slot) = resources.map_at(video.maps[LAYER_3], column, row) {
                    *slot = cell;
                }
            }
        }
        resources.map_changed(video.maps[LAYER_3], 0, SCENE_MAP_HEIGHT as u32);
        video.layer_shows(picture, LAYER_3, field.over_tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            *layer = Layer::default();
        }
        picture.ground = Ground {
            layer: LAYER_1 as u8,
            outside: GROUND_REPEATS,
            keeps_mode: true,
            ..Ground::default()
        };
        picture.mode = 1;
        picture.layer_3_front = false;
        picture.main = SHOW_2 | SHOW_3 | SHOW_SPRITES;
        picture.sub = SHOW_1;
        picture.window_main = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
        picture.window_sub = SHOW_1;
        picture.window_use.fill(0);
        if let Some(slot) = picture.window_use.get_mut(LAYER_1) {
            *slot = WINDOW_WIN1 | WINDOW_WIN1_INVERT | WINDOW_WIN2;
        }
        if let Some(slot) = picture.window_use.get_mut(LAYER_2) {
            *slot = WINDOW_WIN2;
        }
        if let Some(slot) = picture.window_use.get_mut(LAYER_3) {
            *slot = WINDOW_WIN2 | WINDOW_WIN2_INVERT;
        }
        picture.math_with_sub = true;
        picture.math_layers = SHOW_2;
        picture.math_half = true;
        picture.math_subtract = false;
        picture.math_black = ColourRegion::Never;
        picture.math_off = ColourRegion::Never;
        picture.fixed_colour = 0;
        picture.wide = true;
        picture.tall = true;
        self.light = 15;
        self.fade_frames = 2;
        self.fade_left = 2;
        self.script_start(
            MOVING_OBJECT,
            SceneScript::WhirlWindows,
            &core.scene_script_starts,
        );
        self.script_start(
            VIEW_OBJECT,
            SceneScript::WhirlPattern,
            &core.scene_script_starts,
        );
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
        self.script_run(
            MOVING_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
        self.whirl_size_windows(picture, view);
        self.whirl_figures_start(
            video,
            resources,
            picture,
            shown,
            data,
            game,
            battle_request,
        );
    }

    /// `SceneWhirlStepMosaic`: the pattern's blocks grow step by step.
    pub fn whirl_step_mosaic(&mut self) {
        const SIZES: u8 = 8;
        self.whirl.frames_left = self.whirl.frames_left.wrapping_sub(1);
        if self.whirl.frames_left == 0 {
            self.whirl.frames_left = self.whirl.step_frames;
            self.whirl.mosaic = (self.whirl.mosaic + 1) % SIZES;
        }
    }

    /// `SceneWhirlPickScript`: chance picks one of the four movements.
    pub fn whirl_pick_script(
        &mut self,
        core: &SceneCoreTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        const MOVES: usize = 4;
        if self.whirl.moves {
            let index = SceneScript::WhirlMoves as usize
                + usize::from(crate::system::window_wipe::system_random(random, time) % MOVES as u8);
            self.script_start_index(VIEW_OBJECT, index, &core.scene_script_starts);
        }
    }

    /// `SceneWhirlSizeWindows`: draws the two round windows at the scripted
    /// sizes.
    pub fn whirl_size_windows(&mut self, picture: &mut Picture, view: &View) {
        let words = &self.objects[MOVING_OBJECT].of.words;
        let mut outer = i32::from(words[WHIRL_OUTER]);
        let inner = i32::from(words[WHIRL_INNER]);
        if view.margin > 0 || view.margin_rows > 0 {
            let across = f32::from(MIDDLE_X) + f32::from(view.margin);
            let down = f32::from(MIDDLE_Y) + f32::from(view.margin_rows);
            outer = (outer as f32 * across.hypot(down)
                / f32::from(MIDDLE_X).hypot(f32::from(MIDDLE_Y))) as i32;
        }
        window_circle(picture, OUTER, MIDDLE_X, MIDDLE_Y, outer as u16);
        window_circle(picture, INNER, MIDDLE_X, MIDDLE_Y, inner as u16);
    }

    /// `SceneWhirlShowMosaic`: where block sizes jump about, a new one every
    /// fourth frame.
    pub fn whirl_show_mosaic(&mut self, random: &mut RandomState, time: &PlayTime) {
        const SIZES: u8 = 4;
        const SMALLEST: u8 = 2;
        if self.whirl.mosaic != MOSAIC_JUMPS || self.frame & 3 != 0 {
            return;
        }
        loop {
            let size = (crate::system::window_wipe::system_random(random, time) % SIZES) + SMALLEST;
            if size != self.whirl.jumped {
                self.whirl.jumped = size;
                return;
            }
        }
    }

    /// `SceneWhirlWave`: lets a wave run up the inner window by line scroll.
    pub fn whirl_wave(&mut self, picture: &mut Picture, view: &View) {
        let foot = picture.last_line(view);
        let first = picture.first_line(view);
        let wave_speed = i32::from(self.objects[MOVING_OBJECT].of.words[WHIRL_WAVE_SPEED]);
        self.whirl.frames = self.whirl.frames.wrapping_add(1);
        let turn = crate::data::tables::scenes::TURN as f32;
        self.whirl.wave_angle = (self.whirl.wave_angle + wave_speed as f32) % turn;
        for line in first..=foot {
            let strength = PART_COUNT / 4.0;
            let mut moved = 0.0f32;
            if foot - line < i32::from(self.whirl.frames) {
                moved = strength
                    * scene_sine_fine(
                        self.whirl.wave_angle
                            - (wave_speed * (foot - line)) as f32,
                    );
            }
            let whole = moved.floor();
            let x = whole as i32;
            let y = ((moved - whole) * PART_COUNT) as i32;
            picture
                .lines_tall(LINE_SCROLL_X + LAYER_3 as u32)
                .set(line, x);
            picture
                .lines_tall(LINE_SCROLL_X_SUB + LAYER_3 as u32)
                .set(line, y);
            picture
                .lines_tall(LINE_SCROLL_Y + LAYER_3 as u32)
                .set(line, x);
            picture
                .lines_tall(LINE_SCROLL_Y_SUB + LAYER_3 as u32)
                .set(line, y);
        }
    }

    fn show_blocks(
        &mut self,
        size: i32,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        view: &View,
        field: &WhirlField,
    ) {
        let words = self.objects[VIEW_OBJECT].of.words;
        let eye = pattern_eye(&words, field);
        let angle = f32::from(words[VIEW_ANGLE]);
        let size_field = f32::from(words[VIEW_SIZE]);
        let along = scene_cosine_fine(angle) * size_field / NATURAL_SIZE;
        let aside = scene_sine_fine(angle) * size_field / NATURAL_SIZE;
        let left = (picture.first_column(view) - size + 1) / size;
        let top = (picture.first_line(view) - size + 1) / size;
        let columns = (picture.last_column(view) / size + 1 - left)
            .min((BLOCK_CELLS_ACROSS * 8) as i32);
        let rows = (picture.last_line(view) / size + 1 - top)
            .min((BLOCK_CELLS_DOWN * 8) as i32);
        let Some(block_tiles) = self.whirl_video.block_tiles else {
            return;
        };
        let Some(block_map) = self.whirl_video.block_map else {
            return;
        };
        let Some(pattern_map) = self.whirl_video.pattern_map else {
            return;
        };
        let first_line = picture.first_line(view);
        let last_line = picture.last_line(view);
        let edges = picture.ground(block_tiles, block_map, first_line, last_line + 1);
        for row in 0..rows {
            for column in 0..columns {
                let across_dot = ((left + column) * size) as f32 + eye.scroll_x - eye.centre_x;
                let down_dot =
                    ((top + row) * size + 1) as f32 + eye.scroll_y - eye.centre_y;
                let x = (eye.centre_x + along * across_dot + aside * down_dot).floor() as i32;
                let y = (eye.centre_y - aside * across_dot + along * down_dot).floor() as i32;
                let dot = video.dot_of(resources, field.ground_tiles, pattern_map, x, y);
                let tile_index = (row as u32 / 8 * BLOCK_CELLS_ACROSS
                    + column as u32 / 8) as usize;
                if let Some(set) = resources.tile_set_mut(block_tiles)
                    && let Some(tile) = set.tiles.get_mut(tile_index)
                {
                    tile.dots[(row % 8) as usize][(column % 8) as usize] = dot;
                }
            }
        }
        resources.tiles_changed(block_tiles, 0, BLOCK_CELLS_ACROSS * BLOCK_CELLS_DOWN);
        for line in first_line..=last_line + 1 {
            if let Some(index) = line_index(line)
                && let Some(slot) = edges.get_mut(index)
            {
                *slot = GroundEdge {
                    x: -left as f32,
                    y: line as f32 / size as f32 - top as f32,
                    across_x: 1.0 / size as f32,
                    across_y: 0.0,
                };
            }
        }
    }

    /// `SceneWhirlSetTurn`: shows the pattern as it is turned and swollen
    /// now, in blocks when there are any.
    pub fn whirl_set_turn(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        view: &View,
        field: &WhirlField,
    ) {
        const WHOLE: f32 = 256.0;
        let more = if self.whirl.mosaic == MOSAIC_JUMPS {
            self.whirl.jumped
        } else {
            self.whirl.mosaic
        };
        let words = self.objects[VIEW_OBJECT].of.words;
        let eye = pattern_eye(&words, field);
        if more != 0 {
            self.show_blocks(
                i32::from(more) + 1,
                video,
                resources,
                picture,
                view,
                field,
            );
        } else {
            let Some(pattern_map) = self.whirl_video.pattern_map else {
                return;
            };
            scene_ground_turned(
                field.ground_tiles,
                pattern_map,
                &eye,
                f32::from(words[VIEW_ANGLE]),
                f32::from(words[VIEW_SIZE]) * WHOLE / NATURAL_SIZE,
                picture,
                view,
            );
        }
    }

    /// `SceneWhirlCycleColors`: three colours run round every eighth frame.
    pub fn whirl_cycle_colors(&mut self, shown: &mut [u16; 256]) {
        const FIRST: usize = 21;
        if self.frame & 7 != 0 {
            return;
        }
        let (Some(a), Some(b), Some(c)) = (
            shown.get(FIRST).copied(),
            shown.get(FIRST + 1).copied(),
            shown.get(FIRST + 2).copied(),
        ) else {
            return;
        };
        if let Some(slot) = shown.get_mut(FIRST) {
            *slot = b;
        }
        if let Some(slot) = shown.get_mut(FIRST + 1) {
            *slot = c;
        }
        if let Some(slot) = shown.get_mut(FIRST + 2) {
            *slot = a;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::field::{FigureAnimations, FigureLook, LookSize};
    use crate::data::tables::scenes::{
        SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::scene::whirl_figures::WhirlFigureData;
    use crate::video::picture::{Tile, VideoResources};

    struct Host;

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn sound_send_direct(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn system_restart(&mut self) {}
    }

    fn core() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: Vec::new(),
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: (0..TURN).map(|n| (n % 256) as u8).collect(),
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    fn field(resources: &mut VideoResources) -> WhirlField {
        let ground_tiles = resources.add_tile_set(16, 64);
        let over_tiles = resources.add_tile_set(4, 64);
        let mut tile = Tile::default();
        tile.dots[0][0] = 7;
        resources.tiles_write(ground_tiles, 1, &[tile]);
        let maps = [
            resources.add_tile_map(128, 128),
            resources.add_tile_map(128, 128),
            resources.add_tile_map(128, 128),
            resources.add_tile_map(128, 128),
        ];
        for (index, map) in maps.iter().enumerate() {
            resources.map_fill(
                *map,
                0,
                0,
                128,
                128,
                Cell {
                    tile: if index == 0 { 1 } else { 0 },
                    ..Cell::default()
                },
            );
        }
        WhirlField {
            ground_tiles,
            over_tiles,
            maps,
            scroll_x: 0,
            scroll_y: 0,
            cut: crate::scene::video::FieldCut {
                left: -128,
                right: 1024,
                top: -128,
                foot: 1024,
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn figure_data<'a>(
        tiles_blocks: &'a BlockSet<'a>,
        poses_blocks: &'a BlockSet<'a>,
        looks: &'a [FigureLook],
        animations: &'a [FigureAnimations],
        animation_poses: &'a [u8],
        animation_times: &'a [u8],
        colours: &'a [[u16; crate::data::tables::field::FIGURE_COLOURS]],
        motions: &'a [u8],
        look_table: &'a [u8],
    ) -> WhirlFigureData<'a, 'a> {
        WhirlFigureData {
            figure_tiles: tiles_blocks,
            figure_poses: poses_blocks,
            figure_animations: animations,
            figure_animation_poses: animation_poses,
            figure_animation_times: animation_times,
            figure_colours: colours,
            character_looks: looks,
            whirl_motions: motions,
            whirl_looks: look_table,
        }
    }

    #[allow(clippy::type_complexity)]
    fn setup_figure_data() -> (
        Vec<u8>,
        Vec<u8>,
        Vec<FigureLook>,
        Vec<FigureAnimations>,
        Vec<u8>,
        Vec<u8>,
        Vec<[u16; crate::data::tables::field::FIGURE_COLOURS]>,
        Vec<u8>,
        Vec<u8>,
    ) {
        let tiles_bytes = vec![0u8; 64 * 20];
        let mut pose_bytes = Vec::new();
        for n in 0..24u16 {
            pose_bytes.extend_from_slice(&(n as i8 as u8).to_le_bytes());
            pose_bytes.extend_from_slice(&(-(n as i8) as u8).to_le_bytes());
            for part in 0..4u16 {
                pose_bytes.extend_from_slice(&(n + part).to_le_bytes());
            }
        }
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
        (
            tiles_bytes,
            pose_bytes,
            looks,
            animations,
            vec![0; 80],
            vec![2; 16],
            vec![[0x1111; 12]; 2],
            vec![0; 7],
            vec![0; 4],
        )
    }

    #[test]
    fn whirl_start_sets_layers_windows_scripts_and_figures() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let field = field(&mut resources);
        let core = core();
        let view = View::default();
        let mut host = Host;
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut shown = [0u16; 256];
        let (tiles_bytes, pose_bytes, looks, animations, animation_poses, animation_times, colours, motions, look_table) =
            setup_figure_data();
        let tiles_blocks = BlockSet::from_parts(vec![0, tiles_bytes.len() as u32], &tiles_bytes);
        let poses_blocks = BlockSet::from_parts(vec![0, pose_bytes.len() as u32], &pose_bytes);
        let data = figure_data(
            &tiles_blocks,
            &poses_blocks,
            &looks,
            &animations,
            &animation_poses,
            &animation_times,
            &colours,
            &motions,
            &look_table,
        );
        let game = Game::default();
        let request = BattleRequest::default();
        scene.whirl_start(
            &video,
            &mut resources,
            &mut picture,
            &mut shown,
            &field,
            &core,
            &view,
            &mut host,
            &data,
            &game,
            &request,
            false,
        );
        assert_eq!(picture.mode, 1);
        assert_eq!(picture.main, SHOW_2 | SHOW_3 | SHOW_SPRITES);
        assert_eq!(picture.sub, SHOW_1);
        assert_eq!(picture.window_use[LAYER_1], WINDOW_WIN1 | WINDOW_WIN1_INVERT | WINDOW_WIN2);
        assert_eq!(picture.window_use[LAYER_2], WINDOW_WIN2);
        assert_eq!(picture.window_use[LAYER_3], WINDOW_WIN2 | WINDOW_WIN2_INVERT);
        assert_eq!(picture.math_layers, SHOW_2);
        assert!(picture.math_half);
        assert!(picture.wide && picture.tall);
        assert_eq!(scene.light, 15);
        assert_eq!(scene.fade_frames, 2);
        assert_eq!(picture.ground.layer, LAYER_1 as u8);
        assert_eq!(picture.ground.outside, GROUND_REPEATS);
        assert!(scene.whirl_video.pattern_map.is_some());
        assert!(scene.whirl_video.block_tiles.is_some());
        assert_eq!(scene.sprites.drawn_count, 0);
        assert!(picture.sprites.iter().any(|sprite| sprite.shown));
        assert!(picture.window_edges.iter().any(|edges| !edges.is_empty()));
    }

    #[test]
    fn mosaic_wave_turn_and_colours_work() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let field = field(&mut resources);
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let view = View::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut scene = SceneState::default();
        scene
            .whirl_video
            .pattern_map
            .replace(resources.add_tile_map(32, 32));
        scene
            .whirl_video
            .block_tiles
            .replace(resources.add_tile_set(256, 2048));
        scene
            .whirl_video
            .block_map
            .replace(resources.add_tile_map(64, 32));
        resources.map_fill(
            scene.whirl_video.pattern_map.expect("pattern"),
            0,
            0,
            32,
            32,
            Cell {
                tile: 1,
                ..Cell::default()
            },
        );
        scene.objects[MOVING_OBJECT].of.words[WHIRL_WAVE_SPEED] = 4;
        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x20;
        scene.objects[VIEW_OBJECT].of.words[VIEW_ANGLE] = 0;
        scene.whirl.frames_left = 1;
        scene.whirl.step_frames = 5;
        scene.whirl_step_mosaic();
        assert_eq!(scene.whirl.frames_left, 5);
        assert_eq!(scene.whirl.mosaic, 1);
        scene.whirl.mosaic = MOSAIC_JUMPS;
        scene.whirl.jumped = 0;
        scene.frame = 4;
        scene.whirl_show_mosaic(&mut random, &time);
        assert!((2..=5).contains(&scene.whirl.jumped));
        scene.whirl_wave(&mut picture, &view);
        assert_eq!(scene.whirl.frames, 1);
        assert!(picture.lines.iter().any(|line| line.on));
        scene.whirl.mosaic = 0;
        scene.whirl_set_turn(&video, &mut resources, &mut picture, &view, &field);
        assert!(picture.ground.on);
        scene.whirl.mosaic = 1;
        scene.whirl_set_turn(&video, &mut resources, &mut picture, &view, &field);
        assert!(!picture.ground_edges.is_empty());
        let mut shown = [0u16; 256];
        shown[21] = 10;
        shown[22] = 20;
        shown[23] = 30;
        scene.frame = 8;
        scene.whirl_cycle_colors(&mut shown);
        assert_eq!(shown[21], 20);
        assert_eq!(shown[22], 30);
        assert_eq!(shown[23], 10);
    }
}
