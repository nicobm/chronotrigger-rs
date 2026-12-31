//! `staff_roll.c`: the staff roll over drifting stars, slow or fast.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    LAST_WORDS_COLUMNS, LAST_WORDS_TILES, ROLL_COLUMNS, ROLL_LETTERS, STAR_TILES, SceneCoreTables,
    SceneScript, SceneStaffTables,
};
use crate::scene::video::SceneVideo;
use crate::scene::{
    MOVING_OBJECT, SceneHost, SceneState, VIEW_OBJECT,
};
use crate::sound::SOUND_FAST;
use crate::system::game::PlayTime;
use crate::system::window_wipe::{RandomState, system_random_word};
use crate::video::lines::LINE_FIXED;
use crate::video::picture::{
    Cell, LAYER_1, LAYER_2, LAYER_3, Picture, SHOW_3, SHOW_SPRITES, TileMapId, VideoResources,
};
use crate::video::view::View;

const ROLL_WIDTH: u16 = 128;
const ROLL_HEIGHT: u16 = 512;
const LINE_DOTS: i32 = 8;
const FRAMES_A_LINE: u32 = 16;
const DUSK: i32 = 31;
const LAST_WORDS_TILE: u32 = 0x100;
const LAST_WORDS_WIDTH: u32 = 17;
const LAST_WORDS_HIGH: u32 = 3;
const LAST_WORDS_COLUMN: u32 = 32;
const LAST_WORDS_ROW: u32 = 32;
const STAR_TILE: u32 = 0x60;
const WORDS_COLOURS_FIRST: usize = 16;
const STAR_COLOURS_FIRST: usize = 144;
const COLOURS: usize = 16;
const ROLL_SONG: u8 = 0x1B;
const MOVING_DEPTH: usize = 0;
const MOVING_ACROSS: usize = 1;
const MOVING_DOWN: usize = 2;

/// The staff roll's own state.
#[derive(Clone, Debug, Default)]
pub struct RollState {
    pub layer: u8,
    pub in_flight: bool,
    pub fast: bool,
    pub over: bool,
    pub lines: u16,
    pub frame: u16,
    pub frames: u16,
    pub drift_frames: [u16; 3],
    pub map: Option<TileMapId>,
}

fn dusk(line: i32, picture: &Picture, view: &View) -> i32 {
    const DARK_LINES: i32 = 8;
    const HEAD_DUSK: i32 = 16;
    const FOOT_DUSK: i32 = 17;
    let from_head = line - picture.first_line(view);
    let from_foot = picture.last_line(view) - line;
    if from_head < DARK_LINES || from_foot < DARK_LINES {
        return DUSK;
    }
    let level = if from_head < DARK_LINES + HEAD_DUSK {
        DUSK - 2 * (from_head - DARK_LINES)
    } else if from_foot < DARK_LINES + FOOT_DUSK {
        2 * (DARK_LINES + FOOT_DUSK - 1 - from_foot)
    } else {
        0
    };
    if level < DUSK { level } else { DUSK }
}

fn throw_drift(speed: &mut i16, random: &mut RandomState, time: &PlayTime) -> u16 {
    *speed = ((system_random_word(random, time) & 7) as i16) - 4;
    (system_random_word(random, time) & 0x3FF) + 1
}

impl SceneState {
    /// `RollBegin`: puts the roll's text on its layer.
    pub fn roll_begin(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        tables: &SceneStaffTables,
        in_flight: bool,
    ) {
        let text = if in_flight {
            &tables.roll_long
        } else {
            &tables.roll_short
        };
        let tiles = if in_flight {
            video.tiles
        } else {
            video.over_tiles
        };
        let layer = if in_flight { LAYER_2 } else { LAYER_3 };
        let map = if let Some(map) = self.roll.map {
            map
        } else {
            let map = resources.add_tile_map(ROLL_WIDTH, ROLL_HEIGHT);
            self.roll.map = Some(map);
            map
        };
        self.roll.layer = layer as u8;
        self.roll.in_flight = in_flight;
        self.roll.over = false;
        self.roll.fast = self.roll.fast && !in_flight;
        self.roll.lines = text.count as u16;
        self.roll.frame = 0;
        let per_line = if self.roll.fast { 1 } else { FRAMES_A_LINE };
        self.roll.frames = text.count.wrapping_mul(per_line) as u16;
        resources.tiles_write(
            tiles,
            0,
            tables.roll_letters.get(..ROLL_LETTERS).unwrap_or(&tables.roll_letters),
        );
        resources.map_fill(map, 0, 0, u32::from(ROLL_WIDTH), u32::from(ROLL_HEIGHT), Cell::default());
        for (line, cells) in text.lines.iter().take(text.count as usize).enumerate() {
            for (column, &tile) in cells.iter().take(ROLL_COLUMNS).enumerate() {
                if let Some(slot) = resources.map_at(map, column as u32, line as u32) {
                    *slot = Cell {
                        tile: u16::from(tile),
                        priority: 1,
                        ..Cell::default()
                    };
                }
            }
            resources.map_changed(map, line as u32, 1);
        }
        if let Some(slot) = picture.layer.get_mut(layer) {
            slot.tiles = Some(tiles);
            slot.map = Some(map);
            slot.scroll_x = 0;
        }
        picture.math_with_sub = false;
        picture.math_subtract = true;
        picture.math_layers = 1u8 << layer;
    }

    /// `SceneRollUploadLine`: shows the roll as far up as it has come and
    /// darkens its ends.
    pub fn roll_upload_line(&mut self, picture: &mut Picture, view: &View) {
        const PARTS: f32 = 256.0;
        const ENTERS: f32 = 256.0;
        let gone = if self.roll.frames != 0 {
            f32::from(self.roll.frame) / f32::from(self.roll.frames)
        } else {
            0.0
        };
        let rows_below = picture.rows_below(view) as f32;
        let further = rows_below
            + if self.roll.in_flight {
                picture.rows_above(view) as f32
            } else {
                0.0
            };
        let up = gone * (f32::from(self.roll.lines) * LINE_DOTS as f32 + further)
            - rows_below
            - ENTERS;
        let whole = up.floor();
        if let Some(slot) = picture.layer.get_mut(usize::from(self.roll.layer)) {
            slot.scroll_y = whole as i32 as i16;
            slot.scroll_y_part = ((up - whole) * PARTS) as u8;
        }
        for line in picture.first_line(view)..=picture.last_line(view) {
            let level = dusk(line, picture, view);
            let value = level | (level << 5) | (level << 10);
            picture.lines_tall(LINE_FIXED).set(line, value);
        }
    }

    /// `SceneRollStep`: moves the roll up.
    pub fn roll_step(&mut self) {
        self.roll.frame = self.roll.frame.wrapping_add(1);
        if self.roll.frame >= self.roll.frames {
            self.roll.frame = self.roll.frames;
            self.roll.over = true;
            self.end_task();
        }
    }

    /// `SceneRollWaitForEnd`: once at the end, goes on with what follows.
    pub fn roll_wait_for_end(&mut self, core: &SceneCoreTables) {
        if self.roll.over {
            self.script_start(VIEW_OBJECT, SceneScript::RollOver, &core.scene_script_starts);
        }
    }

    fn roll_lay_last_words(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        tables: &SceneStaffTables,
    ) {
        resources.tiles_write(
            video.tiles,
            LAST_WORDS_TILE,
            tables
                .last_words_tiles
                .get(..LAST_WORDS_TILES)
                .unwrap_or(&tables.last_words_tiles),
        );
        for row in 0..LAST_WORDS_HIGH {
            for column in 0..LAST_WORDS_WIDTH {
                let at = (row * LAST_WORDS_COLUMNS as u32 + column) as usize;
                let Some(mut cell) = tables.last_words_map.get(at).copied() else {
                    continue;
                };
                cell.tile = cell.tile.wrapping_add(LAST_WORDS_TILE as u16);
                if let Some(slot) = resources.map_at(
                    video.maps[LAYER_1],
                    LAST_WORDS_COLUMN + column,
                    LAST_WORDS_ROW + row,
                ) {
                    *slot = cell;
                }
            }
            resources.map_changed(video.maps[LAYER_1], LAST_WORDS_ROW + row, 1);
        }
        video.layer_shows(picture, LAYER_1, video.tiles);
        if let Some(slot) = picture.layer.get_mut(LAYER_1) {
            slot.scroll_x = 0x90;
            slot.scroll_y = 0x48;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn roll_start(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneStaffTables,
        core: &SceneCoreTables,
        view: &View,
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const TEXT_COLOURS: [u16; 4] = [0x0000, 0x77BD, 0x4631, 0x1CE7];
        self.stars_scatter(random, time);
        self.stars_behind();
        resources.tiles_write(
            video.sprite_tiles,
            STAR_TILE,
            tables.star_tiles.get(..STAR_TILES).unwrap_or(&tables.star_tiles),
        );
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(WORDS_COLOURS_FIRST)
            .take(COLOURS)
        {
            *slot = tables
                .last_words_colours
                .get(index - WORDS_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(STAR_COLOURS_FIRST)
            .take(COLOURS)
        {
            *slot = tables
                .star_colours
                .get(index - STAR_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        for (index, colour) in TEXT_COLOURS.into_iter().enumerate() {
            if let Some(slot) = screen.get_mut(index) {
                *slot = colour;
            }
        }
        *shown = *screen;
        self.roll_lay_last_words(video, resources, picture, tables);
        picture.mode = 1;
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.main = SHOW_SPRITES | SHOW_3;
        picture.wide = true;
        picture.tall = true;
        self.roll_begin(video, resources, picture, tables, false);
        self.roll_upload_line(picture, view);
        self.script_start(VIEW_OBJECT, SceneScript::Roll, &core.scene_script_starts);
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
        self.start_music(ROLL_SONG, host);
    }

    /// `SceneRollStartSlow`: begins the roll over slowly drifting stars.
    #[allow(clippy::too_many_arguments)]
    pub fn roll_start_slow(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneStaffTables,
        core: &SceneCoreTables,
        view: &View,
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        self.roll.fast = false;
        self.objects[MOVING_OBJECT].of.words[MOVING_DEPTH] = -2;
        self.roll_start(
            video,
            resources,
            picture,
            screen,
            shown,
            tables,
            core,
            view,
            random,
            time,
            host,
            without_sound,
        );
    }

    /// `SceneRollStartFast`: begins the fast roll over fast stars.
    #[allow(clippy::too_many_arguments)]
    pub fn roll_start_fast(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneStaffTables,
        core: &SceneCoreTables,
        view: &View,
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        host.sound_send_direct(SOUND_FAST, 1, 0, 0);
        self.roll.fast = true;
        self.objects[MOVING_OBJECT].of.words[MOVING_DEPTH] = -7;
        self.roll_start(
            video,
            resources,
            picture,
            screen,
            shown,
            tables,
            core,
            view,
            random,
            time,
            host,
            without_sound,
        );
    }

    /// `SceneRollStartDrift`: sets the stars' first drift times.
    pub fn roll_start_drift(&mut self, random: &mut RandomState, time: &PlayTime) {
        let mut not_yet = 0i16;
        for way in 0..self.roll.drift_frames.len() {
            self.roll.drift_frames[way] = throw_drift(&mut not_yet, random, time);
        }
        self.replace_task(Some(SceneRoutine::RollDrift));
    }

    /// `SceneRollDrift`: lets the stars change course now and then.
    pub fn roll_drift(&mut self, random: &mut RandomState, time: &PlayTime) {
        const OFFSETS: [usize; 3] = [MOVING_ACROSS, MOVING_DOWN, MOVING_DEPTH];
        for (way, offset) in OFFSETS.into_iter().enumerate() {
            let Some(wait) = self.roll.drift_frames.get_mut(way) else {
                continue;
            };
            *wait = wait.wrapping_sub(1);
            if *wait == 0 {
                let mut speed = self.objects[MOVING_OBJECT].of.words[offset];
                *wait = throw_drift(&mut speed, random, time);
                self.objects[MOVING_OBJECT].of.words[offset] = speed;
            }
        }
        let words = &mut self.objects[MOVING_OBJECT].of.words;
        if words[MOVING_ACROSS] == 0 && words[MOVING_DOWN] == 0 && words[MOVING_DEPTH] == 0 {
            words[MOVING_DEPTH] = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        LAST_WORDS_PARTS, LAST_WORDS_ROWS, RollText, SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::sound::SOUND_SONG;
    use crate::video::picture::Tile;

    struct Host {
        sent: Vec<(u8, u8, u8, u8)>,
        direct: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.sent.push((c, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.direct.push((c, v1, v2, v3));
        }
        fn system_restart(&mut self) {}
    }

    fn core() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: Vec::new(),
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    fn tables() -> SceneStaffTables {
        SceneStaffTables {
            roll_letters: vec![Tile::default(); ROLL_LETTERS],
            page_letters: vec![Tile::default(); 48],
            roll_short: RollText {
                lines: vec![[1; ROLL_COLUMNS]; 2],
                count: 2,
            },
            roll_long: RollText {
                lines: vec![[2; ROLL_COLUMNS]; 3],
                count: 3,
            },
            page_names: Vec::new(),
            page_names_starts: vec![0; 6],
            page_duties: Vec::new(),
            page_duties_starts: vec![0; 6],
            star_tiles: vec![Tile::default(); STAR_TILES],
            star_colours: vec![0x1111; COLOURS],
            last_words_tiles: vec![Tile::default(); LAST_WORDS_TILES],
            last_words_map: vec![Cell::default(); LAST_WORDS_COLUMNS * LAST_WORDS_ROWS],
            last_words_colours: vec![0x2222; COLOURS],
            last_words_parts: vec![ScenePart::default(); LAST_WORDS_PARTS],
        }
    }

    #[test]
    fn roll_begin_fills_map_and_sets_layer_state() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut picture = Picture::new();
        let mut scene = SceneState::default();
        let tables = tables();
        scene.roll_begin(&video, &mut resources, &mut picture, &tables, false);
        assert_eq!(scene.roll.layer, LAYER_3 as u8);
        assert!(!scene.roll.in_flight);
        assert_eq!(scene.roll.lines, 2);
        assert_eq!(scene.roll.frames, 32);
        assert_eq!(picture.math_layers, 1 << LAYER_3);
        let map = scene.roll.map.expect("roll map");
        assert_eq!(
            resources.map_cell(map, 0, 0).map(|cell| (cell.tile, cell.priority)),
            Some((1, 1))
        );
        assert_eq!(
            resources.tile_set(video.over_tiles).map(|set| set.tiles[0]),
            Some(Tile::default())
        );
        scene.roll_begin(&video, &mut resources, &mut picture, &tables, true);
        assert_eq!(scene.roll.layer, LAYER_2 as u8);
        assert_eq!(scene.roll.frames, 48);
        assert!(scene.roll.in_flight);
    }

    #[test]
    fn roll_step_upload_and_wait_for_end_work() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut picture = Picture::new();
        picture.tall = true;
        let view = View::default();
        let mut scene = SceneState {
            roll: RollState {
                frames: 2,
                lines: 2,
                layer: LAYER_3 as u8,
                map: Some(resources.add_tile_map(ROLL_WIDTH, ROLL_HEIGHT)),
                ..RollState::default()
            },
            tasks: crate::scene::SceneTasks {
                frame: {
                    let mut frame = [None; crate::scene::FRAME_TASKS];
                    frame[0] = Some(SceneRoutine::RollStep);
                    frame
                },
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.roll_upload_line(&mut picture, &view);
        let first_line = picture.first_line(&view);
        assert_eq!(
            picture.lines_tall(LINE_FIXED).get(first_line),
            Some(DUSK | (DUSK << 5) | (DUSK << 10))
        );
        scene.tasks.running = 0;
        scene.roll_step();
        assert_eq!(scene.roll.frame, 1);
        assert!(!scene.roll.over);
        scene.roll_step();
        assert!(scene.roll.over);
        assert_eq!(scene.tasks.frame[0], None);
        let core = core();
        scene.objects[VIEW_OBJECT].at = 0;
        scene.roll_wait_for_end(&core);
        assert_eq!(scene.objects[VIEW_OBJECT].at, 0);
        let _ = video;
    }

    #[test]
    fn roll_start_sets_art_colours_and_music_and_drift_changes_speeds() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let core = core();
        let view = View::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut host = Host {
            sent: Vec::new(),
            direct: Vec::new(),
        };
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        scene.roll_start_fast(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &core,
            &view,
            &mut random,
            &time,
            &mut host,
            false,
        );
        assert!(scene.roll.fast);
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[MOVING_DEPTH], -7);
        assert_eq!(host.direct.first(), Some(&(SOUND_FAST, 1, 0, 0)));
        assert_eq!(host.sent.last(), Some(&(SOUND_SONG, ROLL_SONG, 0xFF, 0xFF)));
        assert_eq!(screen[0], 0x0000);
        assert_eq!(screen[WORDS_COLOURS_FIRST], 0x2222);
        assert_eq!(screen[STAR_COLOURS_FIRST], 0x1111);
        assert_eq!(shown[0], 0x0000);
        assert_eq!(picture.main, SHOW_SPRITES | SHOW_3);
        assert_eq!(picture.mode, 1);

        scene.tasks.running = 0;
        scene.tasks.frame[0] = Some(SceneRoutine::RollStartDrift);
        scene.roll_start_drift(&mut random, &time);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::RollDrift));
        assert!(scene.roll.drift_frames.iter().all(|wait| *wait >= 1));
        scene.objects[MOVING_OBJECT].of.words[MOVING_ACROSS] = 0;
        scene.objects[MOVING_OBJECT].of.words[MOVING_DOWN] = 0;
        scene.objects[MOVING_OBJECT].of.words[MOVING_DEPTH] = 0;
        scene.roll.drift_frames = [1, 1, 1];
        scene.roll_drift(&mut random, &time);
        let words = &scene.objects[MOVING_OBJECT].of.words;
        assert!(words[MOVING_ACROSS] != 0 || words[MOVING_DOWN] != 0 || words[MOVING_DEPTH] != 0);
    }
}
