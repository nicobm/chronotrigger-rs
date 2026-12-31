//! `title_screen.c`: the pendulum title, its emblem, letters and waves.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    HALF_TURN, SceneCoreTables, SceneScript, SceneTitleTables, TITLE_COLOURS, TITLE_FOOT,
    TITLE_FOOT_REST, TITLE_GROUPS, TITLE_GROUP, TITLE_LATE_LINE, TITLE_LINE, TITLE_LOWER_HALF,
    TITLE_PENDULUM_CELLS, TITLE_PICTURE_TILES, TITLE_PLANE_TILES, TITLE_UPPER_HALF,
    TITLE_WORD_COLUMNS, TITLE_WORD_ROWS,
};
use crate::input::pads::{BUTTON_L, BUTTON_R};
use crate::scene::ground::{scene_cosine_fine, scene_ground_turned};
use crate::scene::numbers::{scene_cosine, scene_divide, scene_sine};
use crate::scene::video::{SCENE_MAP_HEIGHT, SceneVideo};
use crate::scene::{
    ColourFade, ColourFadeKind, ColourFadeParts, SceneEye, SceneHost, SceneState,
    TITLE_WAVE_COLUMNS,
};
use crate::system::game::Game;
use crate::system::game::story_byte::TITLE_LEFT;
use crate::video::picture::{
    GROUND_ENDS, LAYER_1, LAYER_2, Picture, SCREEN_COLUMNS, SHOW_1, SHOW_2, SHOW_BACKDROP,
    SHOW_SPRITES, SideScrollY, VideoResources,
};
use crate::video::view::View;

const TITLE_MUSIC: u8 = 0x30;
const THREAD_ROWS: u32 = 8;
const PLANE_ROW: u32 = 64;
const ARC_START: i16 = 0xF8;
const ARC_END: i16 = 0x70;
const WAVE_BASE: i16 = -0x4A;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_HORIZON: usize = 6;

fn upto<T>(values: &[T], count: usize) -> &[T] {
    &values[..count.min(values.len())]
}

fn share(of: i16, size: u16) -> i16 {
    let part = ((u32::from(of.unsigned_abs()) * u32::from(size)) >> 8) as u16 as i16;
    if of < 0 { part.wrapping_neg() } else { part }
}

fn hang_up(
    video: &SceneVideo,
    resources: &mut VideoResources,
    map: crate::video::picture::TileMapId,
    row: u32,
    rows: u32,
    tables: &SceneTitleTables,
) {
    let height = resources
        .tile_map(map)
        .map_or(0, |map| u32::from(map.height));
    for above in 1..=rows {
        let y = row.wrapping_add(height).wrapping_sub(above);
        video.map_put(
            resources,
            map,
            0,
            y,
            TITLE_PENDULUM_CELLS as u32,
            1,
            &tables.title_pendulum,
        );
    }
}

fn load_picture(
    video: &SceneVideo,
    resources: &mut VideoResources,
    tables: &SceneTitleTables,
) {
    resources.tiles_write(
        video.sprite_tiles,
        0,
        upto(&tables.title_sprite_tiles, usize::try_from(tables.title_sprite_tile_count).unwrap_or(0)),
    );
    resources.tiles_write(
        video.tiles,
        0,
        upto(&tables.title_picture_tiles, TITLE_PICTURE_TILES),
    );
    resources.tiles_write(
        video.plane_tiles,
        0,
        upto(&tables.title_picture_tiles, TITLE_PLANE_TILES),
    );
    video.map_put(
        resources,
        video.plane_map,
        0,
        PLANE_ROW,
        TITLE_PENDULUM_CELLS as u32,
        TITLE_PENDULUM_CELLS as u32,
        &tables.title_pendulum,
    );
    hang_up(video, resources, video.plane_map, PLANE_ROW, THREAD_ROWS, tables);
    video.map_put(
        resources,
        video.maps[LAYER_1],
        0,
        0,
        TITLE_WORD_COLUMNS as u32,
        TITLE_WORD_ROWS as u32,
        &tables.title_word,
    );
    video.map_put(
        resources,
        video.maps[LAYER_2],
        0,
        0,
        TITLE_PENDULUM_CELLS as u32,
        TITLE_PENDULUM_CELLS as u32,
        &tables.title_pendulum,
    );
    hang_up(
        video,
        resources,
        video.maps[LAYER_2],
        0,
        u32::from(SCENE_MAP_HEIGHT) - TITLE_PENDULUM_CELLS as u32,
        tables,
    );
}

impl SceneState {
    /// `SceneTitleSetUp`: sets up the title's pictures, maps, colours, places
    /// and music.
    #[allow(clippy::too_many_arguments)]
    pub fn title_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneTitleTables,
        core: &SceneCoreTables,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const WHITE: u16 = 0x7FFF;
        const LETTERS_COLOUR: usize = 241;
        const GROUPS_START: i16 = 0x05A0;
        const GOALS: [i16; TITLE_GROUPS] = [0x0670, 0x0770, 0x0860, 0x09A0, 0x0A90];

        load_picture(video, resources, tables);
        for (index, colour) in tables.title_colours.iter().take(TITLE_COLOURS).enumerate() {
            if let Some(slot) = screen.get_mut(index) {
                *slot = *colour;
            }
        }
        if let Some(slot) = screen.get_mut(LETTERS_COLOUR) {
            *slot = WHITE;
        }
        *shown = *screen;
        self.title = crate::scene::TitleState {
            arc: ARC_START,
            emblem_x: 0xD8,
            emblem_y: 0x82,
            swing: 0x14C8,
            swing_width: 0x0200,
            ..crate::scene::TitleState::default()
        };
        for index in 0..TITLE_GROUPS {
            self.title.group_x[index] = GROUPS_START;
            self.title.group_goal[index] = GOALS[index];
        }
        self.script_start(
            crate::scene::VIEW_OBJECT,
            SceneScript::Title,
            &core.scene_script_starts,
        );
        self.script_run(
            crate::scene::VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );

        video.plane_shows(picture, GROUND_ENDS);
        video.layer_shows(picture, LAYER_2, video.tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_2) {
            layer.scroll_x = -0xC0;
        }
        picture.main = SHOW_1;
        picture.sub = SHOW_SPRITES;
        picture.math_with_sub = true;
        picture.math_layers = SHOW_1 | SHOW_BACKDROP;
        picture.wide = true;
        picture.tall = true;
        self.light = 15;
        self.fade_frames = 1;
        self.fade_left = 1;
        self.no_colour_fades();
        self.start_music(TITLE_MUSIC, host);
    }

    /// `SceneTitleLeaveByButton`: any button ends the title unless a lock is
    /// set.
    pub fn title_leave_by_button(&mut self, game: &mut Game) {
        if self.title.closes || self.title.left || self.buttons == 0 {
            return;
        }
        self.title.left = true;
        self.add_frame_task(SceneRoutine::FadeOutWithSound);
        if self.buttons & (BUTTON_L | BUTTON_R) == 0
            && let Some(slot) = game.story.get_mut(TITLE_LEFT)
        {
            *slot = 1;
        }
        self.end_task();
    }

    /// `SceneTitleCalmWaves`: lowers the waves until they are flat.
    pub fn title_calm_waves(&mut self) {
        if self.frame & 0x1F == 0 {
            let horizon = &mut self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_HORIZON];
            *horizon = horizon.wrapping_sub(1);
            if *horizon == 0 {
                self.end_task();
            }
        }
    }

    /// `SceneTitleSwing`: swings the pendulum, less far each time.
    pub fn title_swing(&mut self) {
        self.title.swing = self.title.swing.wrapping_add(7);
        self.title.angle = HALF_TURN as f32
            + scene_cosine_fine(f32::from(self.title.swing)) * f32::from(self.title.swing_width)
                / 4.0;
        let size = self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SIZE] as u16;
        let scroll_y = scene_divide(0x10000, u32::from(size)).wrapping_sub(0x100) as i16;
        self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = scroll_y;
        if self.title.swing_width > 1 {
            self.title.swing_width -= 1;
        }
    }

    /// `SceneTitleShowPicture`: shows the swinging picture, or the word that
    /// has its place.
    pub fn title_show_picture(&mut self, video: &SceneVideo, picture: &mut Picture, view: &View) {
        let scroll_x = self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SCROLL_X];
        let scroll_y = self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SCROLL_Y];
        if !self.title.word_shows {
            let raw = self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SIZE] as u16;
            let size = if raw > 0 { f32::from(raw) } else { 1.0 };
            let eye = SceneEye {
                centre_x: 0x20 as f32,
                centre_y: -0x40 as f32 + PLANE_ROW as f32 * 8.0,
                scroll_x: f32::from(scroll_x),
                scroll_y: 65536.0 / size - 0x100 as f32 + PLANE_ROW as f32 * 8.0,
            };
            scene_ground_turned(
                video.plane_tiles,
                video.plane_map,
                &eye,
                self.title.angle,
                size,
                picture,
                view,
            );
        } else {
            const WORD_FROM: i32 = -0x100;
            const WORD_TO: i32 = -0x30;
            if let Some(layer) = picture.layer.get_mut(LAYER_1) {
                layer.scroll_x = (i32::from(scroll_x)
                    - i32::from(view.margin) * (WORD_TO - i32::from(scroll_x))
                        / (WORD_TO - WORD_FROM)) as i16;
                layer.scroll_y = scroll_y;
            }
        }
    }

    /// `SceneTitleWheelIn`: brings the large letter round its arc to rest.
    pub fn title_wheel_in(
        &mut self,
        core: &SceneCoreTables,
        picture: &mut Picture,
        view: &View,
    ) {
        const WIDTH: i16 = 0xD8;
        const HEIGHT: i32 = 0xC3;
        const MIDDLE_X: i32 = 0xE0;
        const MIDDLE_Y: i32 = -0x40;
        const EMBLEM_HALF: i32 = 40;
        let angle = self.title.arc.wrapping_sub(2);
        if angle < ARC_END {
            picture.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
            picture.sub = 0;
            self.script_start(
                crate::scene::VIEW_OBJECT,
                SceneScript::TitleStands,
                &core.scene_script_starts,
            );
            self.title.emblem_x = 0x38;
            self.title.emblem_y = 0x3A;
            self.end_task();
            return;
        }
        self.title.arc = angle;
        self.title.emblem_x = (MIDDLE_X
            + i32::from(share(scene_cosine(&core.scene_sines, i32::from(angle)), WIDTH as u16)))
            as i16;
        self.title.emblem_y = (MIDDLE_Y
            + ((i32::from(scene_sine(&core.scene_sines, i32::from(angle))).abs() * HEIGHT) >> 8))
            as i16;
        if view.margin > 0 {
            self.title.emblem_x = (i32::from(self.title.emblem_x)
                + (i32::from(view.margin) + EMBLEM_HALF) * (i32::from(angle) - i32::from(ARC_END))
                    / (i32::from(ARC_START) - i32::from(ARC_END)))
                as i16;
        }
    }

    fn draw_title_list(
        &mut self,
        tables: &SceneTitleTables,
        core: &SceneCoreTables,
        list: usize,
        x: i32,
        y: i32,
    ) {
        if let Some(parts) =
            core.scene_part_list(&tables.title_parts, &tables.title_parts_starts, list)
        {
            self.draw_parts(parts, x, y);
        }
    }

    /// `SceneTitleDrawEmblem`: draws the large letter in two halves.
    pub fn title_draw_emblem(&mut self, tables: &SceneTitleTables, core: &SceneCoreTables) {
        self.draw_title_list(
            tables,
            core,
            TITLE_UPPER_HALF,
            i32::from(self.title.emblem_x),
            i32::from(self.title.emblem_y),
        );
        self.draw_title_list(
            tables,
            core,
            TITLE_LOWER_HALF,
            i32::from(self.title.emblem_x),
            i32::from(self.title.emblem_y) + 0x40,
        );
    }

    /// `SceneTitleDrawLine`: draws the stroke that belongs to the emblem.
    pub fn title_draw_line(&mut self, tables: &SceneTitleTables, core: &SceneCoreTables) {
        self.draw_title_list(tables, core, TITLE_LINE, 0x3A, 0x64);
    }

    /// `SceneTitleDrawLateLine`: draws the licence line for a time, then lets
    /// buttons end the title.
    pub fn title_draw_late_line(
        &mut self,
        tables: &SceneTitleTables,
        core: &SceneCoreTables,
        japanese: bool,
    ) {
        const LAST_SECOND: i16 = 60;
        if japanese {
            self.add_frame_task(SceneRoutine::TitleLeaveByButton);
            self.no_restart = false;
            self.end_task();
            return;
        }
        self.draw_title_list(tables, core, TITLE_LATE_LINE, 0x90, 0xB0);
        self.title.late_line_frames = self.title.late_line_frames.wrapping_sub(1);
        if self.title.late_line_frames == 0 {
            self.end_task();
        } else if self.title.late_line_frames == LAST_SECOND {
            self.add_frame_task(SceneRoutine::TitleLeaveByButton);
            self.no_restart = false;
        }
    }

    /// `SceneTitleSlideGroups`: slides five letters out to their places.
    pub fn title_slide_groups(&mut self, tables: &SceneTitleTables, core: &SceneCoreTables) {
        for index in 0..TITLE_GROUPS {
            let Some(&speed) = tables.title_group_speeds.get(index) else {
                continue;
            };
            let goal = self.title.group_goal[index];
            let x = i32::from(self.title.group_x[index]) + i32::from(speed);
            let next = (if x < i32::from(goal) { x } else { i32::from(goal) }) as i16;
            self.title.group_x[index] = next;
            self.draw_title_list(
                tables,
                core,
                TITLE_GROUP + index,
                i32::from(next >> 4),
                0x52,
            );
        }
    }

    /// `SceneTitleShowWaves`: the pendulum lies flat, and the word shows with
    /// waving columns.
    pub fn title_show_waves(&mut self, video: &SceneVideo, picture: &mut Picture) {
        self.title.word_shows = true;
        picture.ground_off();
        picture.mode = 2;
        video.layer_shows(picture, LAYER_1, video.tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            layer.by_column = true;
            layer.side_scroll_y = Some(SideScrollY::Columns(self.title.waves.to_vec()));
        }
        self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = -0x47;
    }

    /// `SceneTitleColoursOne`: the line at the foot comes up out of the dark.
    pub fn title_colours_one(&mut self) {
        if let Some(fade) = self.colour_fades.first_mut() {
            *fade = ColourFade {
                kind: ColourFadeKind::Dark,
                first: 192,
                count: 16,
                step: 4,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::All,
                level: 0,
                end: 0xFF,
            };
        }
    }

    /// `SceneTitleColoursTwo`: the stroke flashes yellow and calms down.
    pub fn title_colours_two(&mut self) {
        if let Some(fade) = self.colour_fades.first_mut() {
            *fade = ColourFade {
                kind: ColourFadeKind::Light,
                first: 176,
                count: 11,
                step: 2,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::RedGreen,
                level: 0x80,
                end: 0,
            };
        }
    }

    /// `SceneTitleDrawFoot`: draws the line at the title's foot.
    pub fn title_draw_foot(&mut self, tables: &SceneTitleTables, core: &SceneCoreTables) {
        self.draw_title_list(tables, core, TITLE_FOOT, 0x78, 0xD0);
        self.draw_title_list(tables, core, TITLE_FOOT_REST, 0xB8, 0xD0);
    }

    /// `SceneTitleWaves`: lets waves run through the word from left to right.
    pub fn title_waves(&mut self, sines: &[u8]) {
        let horizon =
            self.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_HORIZON] as u16;
        let wave = share(scene_sine(sines, i32::from(self.frame) << 4), horizon)
            .wrapping_add(WAVE_BASE);
        self.title
            .waves
            .copy_within(0..TITLE_WAVE_COLUMNS - 1, 1);
        self.title.waves[0] = wave;
    }

    /// `SceneTitleSendWaves`: gives the word's columns their heights.
    pub fn title_send_waves(&mut self, picture: &mut Picture) {
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            layer
                .column_scroll_y
                .copy_from_slice(&self.title.waves[..SCREEN_COLUMNS]);
            if let Some(SideScrollY::Columns(columns)) = &mut layer.side_scroll_y {
                columns.clear();
                columns.extend_from_slice(&self.title.waves);
            }
        }
    }
}

/// A synthetic title table layout for tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN, TITLE_PART_LISTS,
    };
    use crate::sound::SOUND_SONG;
    use crate::video::picture::{Cell, Tile, VideoResources};

    struct Host {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.requests.push((c, v1, v2, v3));
        }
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

    fn tables() -> SceneTitleTables {
        let mut starts = vec![0u16; TITLE_PART_LISTS + 1];
        for (index, slot) in starts.iter_mut().enumerate().skip(1) {
            *slot = index as u16;
        }
        let mut pendulum = vec![Cell::default(); TITLE_PENDULUM_CELLS * TITLE_PENDULUM_CELLS];
        pendulum[0].tile = 6;
        let mut word = vec![Cell::default(); TITLE_WORD_COLUMNS * TITLE_WORD_ROWS];
        word[0].tile = 5;
        SceneTitleTables {
            title_sprite_tiles: vec![Tile::default(); 4],
            title_sprite_tile_count: 4,
            title_picture_tiles: vec![Tile::default(); TITLE_PICTURE_TILES],
            title_pendulum: pendulum,
            title_word: word,
            title_colours: vec![0x1234; TITLE_COLOURS],
            title_parts: vec![ScenePart::default(); TITLE_PART_LISTS],
            title_parts_starts: starts,
            title_group_speeds: vec![1; TITLE_GROUPS],
        }
    }

    #[test]
    fn set_up_builds_title_maps_colours_and_music() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let core = core();
        let tables = tables();
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut host = Host {
            requests: Vec::new(),
        };
        scene.title_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &core,
            &mut host,
            false,
        );
        assert_eq!(scene.title.arc, ARC_START);
        assert_eq!(scene.title.group_x[0], 0x05A0);
        assert_eq!(scene.title.group_goal[4], 0x0A90);
        assert_eq!(scene.light, 15);
        assert_eq!(scene.music, TITLE_MUSIC);
        assert_eq!(scene.music_started, TITLE_MUSIC);
        assert_eq!(host.requests.last(), Some(&(SOUND_SONG, TITLE_MUSIC, 0xFF, 0xFF)));
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.ground.outside, GROUND_ENDS);
        assert_eq!(picture.layer[LAYER_2].scroll_x, -0xC0);
        assert_eq!(screen[241], 0x7FFF);
        assert_eq!(shown[241], 0x7FFF);
        assert_eq!(
            resources
                .map_cell(video.plane_map, 0, PLANE_ROW)
                .map(|cell| cell.tile),
            Some(6)
        );
        assert_eq!(
            resources
                .map_cell(video.plane_map, 0, PLANE_ROW + 128 - THREAD_ROWS)
                .map(|cell| cell.tile),
            Some(6)
        );
        assert_eq!(
            resources
                .map_cell(video.maps[LAYER_1], 0, 0)
                .map(|cell| cell.tile),
            Some(5)
        );
        assert_eq!(
            resources
                .map_cell(video.maps[LAYER_2], 0, 32)
                .map(|cell| cell.tile),
            Some(6)
        );
    }

    #[test]
    fn buttons_swing_emblem_slides_and_waves_work() {
        let core = core();
        let tables = tables();
        let view = View::default();
        let mut picture = Picture::new();
        let mut video_resources = VideoResources::new();
        let video = SceneVideo::new(&mut video_resources);
        let mut scene = SceneState::default();
        let mut game = Game::default();
        scene.tasks.frame[0] = Some(SceneRoutine::TitleLeaveByButton);
        scene.tasks.running = 0;
        scene.buttons = BUTTON_L | BUTTON_R;
        scene.title_leave_by_button(&mut game);
        assert!(scene.title.left);
        assert_eq!(game.story[TITLE_LEFT], 0);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::FadeOutWithSound));
        let mut scene = SceneState::default();
        let mut game = Game::default();
        scene.tasks.frame[0] = Some(SceneRoutine::TitleLeaveByButton);
        scene.tasks.running = 0;
        scene.buttons = 1;
        scene.title_leave_by_button(&mut game);
        assert_eq!(game.story[TITLE_LEFT], 1);

        scene.title.swing_width = 2;
        scene.title_swing();
        assert_eq!(scene.title.swing, 7);
        assert_eq!(scene.title.swing_width, 1);
        assert!(scene.title.angle > 0.0);

        scene.title.arc = ARC_START;
        scene.title.arc = ARC_START;
        scene.title_wheel_in(&core, &mut picture, &view);
        assert_eq!(scene.title.arc, ARC_START - 2);

        scene.title.arc = ARC_END + 1;
        scene.title_wheel_in(&core, &mut picture, &view);
        assert_eq!(scene.title.emblem_x, 0x38);
        assert_eq!(scene.title.emblem_y, 0x3A);
        assert_eq!(picture.main, SHOW_1 | SHOW_2 | SHOW_SPRITES);

        scene.title.group_x[0] = 0x05A0;
        scene.title.group_goal[0] = 0x05A2;
        scene.title_slide_groups(&tables, &core);
        assert_eq!(scene.title.group_x[0], 0x05A1);

        scene.title.word_shows = false;
        scene.title_show_waves(&video, &mut picture);
        assert!(scene.title.word_shows);
        assert_eq!(picture.mode, 2);
        scene.frame = 5;
        scene.objects[crate::scene::VIEW_OBJECT].of.words[VIEW_HORIZON] = 10;
        scene.title_waves(&core.scene_sines);
        scene.title_send_waves(&mut picture);
        assert_ne!(scene.title.waves[0], 0);
        assert_eq!(picture.layer[LAYER_1].column_scroll_y[0], scene.title.waves[0]);
        assert_eq!(scene.title.waves[1], 0);

        scene.title_colours_one();
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Dark);
        assert_eq!(scene.colour_fades[0].first, 192);
        scene.title_colours_two();
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Light);
        assert_eq!(scene.colour_fades[0].parts, ColourFadeParts::RedGreen);
        scene.title_draw_emblem(&tables, &core);
        scene.title_draw_line(&tables, &core);
        scene.title_draw_foot(&tables, &core);
        assert!(scene.sprites.drawn_count >= 4);
    }

    #[test]
    fn late_line_handles_japanese_and_english_buttons() {
        let core = core();
        let tables = tables();
        let mut scene = SceneState::default();
        scene.tasks.frame[0] = Some(SceneRoutine::TitleDrawLateLine);
        scene.tasks.running = 0;
        scene.title_draw_late_line(&tables, &core, true);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::TitleLeaveByButton));
        assert!(!scene.no_restart);

        let mut scene = SceneState::default();
        scene.tasks.frame[0] = Some(SceneRoutine::TitleDrawLateLine);
        scene.tasks.running = 0;
        scene.title.late_line_frames = 61;
        scene.title_draw_late_line(&tables, &core, false);
        assert_eq!(scene.title.late_line_frames, 60);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::TitleDrawLateLine));
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::TitleLeaveByButton));

        let mut scene = SceneState::default();
        scene.tasks.frame[0] = Some(SceneRoutine::TitleDrawLateLine);
        scene.tasks.running = 0;
        scene.title.late_line_frames = 1;
        scene.title_draw_late_line(&tables, &core, false);
        assert_eq!(scene.title.late_line_frames, 0);
        assert_eq!(scene.tasks.frame[0], None);
    }
}
