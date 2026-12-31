//! `future_refused.c`: the future refused to change.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    FUTURE_MAP_CELLS, SceneCommand, SceneCoreTables, SceneFutureTables, SceneScript,
};
use crate::scene::colours::{copy_colours, set_letter_colors};
use crate::scene::video::SceneVideo;
use crate::scene::{
    ColourGoal, SCENE_FUTURE_OTHER, SCENE_MASK, SceneHost, SceneState, VIEW_OBJECT,
};
use crate::sound::SOUND_SONG_VOLUME;
use crate::system::game::PlayTime;
use crate::system::window_wipe::{RandomState, system_random};
use crate::video::picture::{
    LAYER_1, Picture, SHOW_1, SHOW_SPRITES, VideoResources,
};

pub const LIGHTS: usize = 24;
const STAGES: u8 = 10;
const FRAMES_A_STAGE: u8 = 4;
const LIGHT_TILE: u16 = 0x80;
const FRAMES_TO_RESTART: i16 = 0x80;
const COLOURS_FIRST: usize = 16;
const LETTER_COLOURS_FIRST: usize = 224;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FutureLight {
    pub x: u8,
    pub y: u8,
    pub wait: u8,
    pub stage: u8,
    pub frames_left: u8,
}

/// The lights and restart countdown of the future-refused scene.
#[derive(Clone, Debug)]
pub struct FutureLights {
    pub lights: Vec<FutureLight>,
    pub frames_until_restart: i16,
}

impl Default for FutureLights {
    fn default() -> Self {
        Self {
            lights: vec![FutureLight::default(); LIGHTS],
            frames_until_restart: 0,
        }
    }
}

fn copy_into(screen: &mut [u16; 256], first: usize, source: &[u16]) {
    for (index, value) in source.iter().enumerate() {
        if let Some(slot) = screen.get_mut(first + index) {
            *slot = *value;
            if first + index + 1 >= 256 {
                break;
            }
        }
    }
}

fn upto<T>(values: &[T], count: u32) -> &[T] {
    let count = usize::try_from(count).unwrap_or(usize::MAX).min(values.len());
    &values[..count]
}

fn place_light(
    light: &mut FutureLight,
    dark: bool,
    random: &mut RandomState,
    time: &PlayTime,
) {
    const OUT_OF_SIGHT: u8 = 0xE0;
    light.x = (system_random(random, time) & 0x7F) + 0x40;
    light.y = OUT_OF_SIGHT;
    if !dark {
        light.y = (system_random(random, time) & 0x7F) + 0x30;
    }
    light.wait = (system_random(random, time) & 0x3F) + 1;
    light.stage = STAGES;
    light.frames_left = FRAMES_A_STAGE;
}

fn light_goes_on(light: &mut FutureLight) -> bool {
    light.frames_left = light.frames_left.wrapping_sub(1);
    if light.frames_left == 0 {
        light.frames_left = FRAMES_A_STAGE;
        light.stage = light.stage.wrapping_sub(1);
    }
    light.stage != 0
}

impl SceneState {
    /// `SceneFutureSetUp` (and `SceneLightsStart`): sets up the lost future.
    #[allow(clippy::too_many_arguments)]
    pub fn future_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneFutureTables,
        scripts: &[SceneCommand],
        starts: &[u16],
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        resources.tiles_write(
            video.sprite_tiles,
            0,
            tables.scene_letter_pictures.get(..128).unwrap_or(&tables.scene_letter_pictures),
        );
        resources.tiles_write(
            video.sprite_tiles,
            u32::from(LIGHT_TILE),
            upto(&tables.future_light_tiles, tables.future_light_tile_count),
        );
        resources.tiles_write(
            video.fine_tiles,
            0,
            upto(&tables.future_tiles, tables.future_tile_count),
        );
        video.map_put(
            resources,
            video.maps[LAYER_1],
            0,
            0,
            FUTURE_MAP_CELLS as u32,
            FUTURE_MAP_CELLS as u32,
            &tables.future_map,
        );
        copy_into(screen, COLOURS_FIRST, &tables.future_colours);
        set_letter_colors(screen);
        copy_into(
            screen,
            LETTER_COLOURS_FIRST,
            &tables.future_letter_colours,
        );
        copy_colours(screen, shown);

        self.future_is_dark = false;
        self.future_lights.frames_until_restart = FRAMES_TO_RESTART;
        let script = if (self.number & SCENE_MASK) as u8 == SCENE_FUTURE_OTHER {
            SceneScript::FutureOther
        } else {
            SceneScript::Future
        };
        self.script_start(VIEW_OBJECT, script, starts);
        self.script_run(VIEW_OBJECT, scripts, picture, host, without_sound);
        for index in 0..LIGHTS {
            let mut light = self
                .future_lights
                .lights
                .get(index)
                .copied()
                .unwrap_or_default();
            place_light(&mut light, self.future_is_dark, random, time);
            if let Some(slot) = self.future_lights.lights.get_mut(index) {
                *slot = light;
            }
        }

        picture.mode = 3;
        video.layer_shows(picture, LAYER_1, video.fine_tiles);
        picture.sprite_tiles = Some(video.sprite_tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            layer.scroll_x = -0x48;
            layer.scroll_y = -0x34;
        }
        picture.main = SHOW_1;
        picture.sub = SHOW_SPRITES;
        picture.math_with_sub = true;
        picture.math_layers = SHOW_1;
        picture.wide = true;
        picture.tall = true;
    }

    /// `SceneFutureWaitForButton`: any button ends the lost future.
    pub fn future_wait_for_button(&mut self, host: &mut dyn SceneHost) {
        if self.buttons != 0 {
            host.sound_send_direct(SOUND_SONG_VOLUME, 0x40, 0, 0);
            self.add_frame_task(SceneRoutine::FadeOut);
            self.replace_task(Some(SceneRoutine::FutureRestart));
        }
    }

    /// `SceneFutureRestart`: counts down while the scene fades, then restarts.
    pub fn future_restart(&mut self, host: &mut dyn SceneHost) {
        self.future_lights.frames_until_restart =
            self.future_lights.frames_until_restart.wrapping_sub(1);
        if self.future_lights.frames_until_restart == 0 {
            host.system_restart();
            self.end_task();
        }
    }

    fn change_future_colours(&mut self, goal: ColourGoal) {
        self.colours_change(goal);
        self.fade_frames = 8;
        self.fade_left = 8;
    }

    /// `SceneFutureColoursOne`: the planet begins to burn out.
    pub fn future_colours_one(&mut self) {
        self.change_future_colours(ColourGoal::FutureBurnt);
    }

    /// `SceneFutureColoursTwo`: on to the first set of colours.
    pub fn future_colours_two(&mut self) {
        self.change_future_colours(ColourGoal::FutureDark);
    }

    /// `SceneFutureColoursSlowly`: on to the first set at half speed.
    pub fn future_colours_slowly(&mut self) {
        self.colours_change_slowly(ColourGoal::FutureDark);
    }

    /// `SceneFutureDrawText`: draws the words that say the future refused
    /// to change.
    pub fn future_draw_text(&mut self, tables: &SceneFutureTables, core: &SceneCoreTables) {
        const TEXT_PALETTE: u8 = 7;
        let mut column = 0u8;
        let mut line = 0u8;
        self.text_draw(
            &tables.future_text,
            &mut column,
            &mut line,
            0,
            TEXT_PALETTE,
            core,
        );
    }

    /// `SceneLightsGlimmer`: lets the lost future's lights glimmer and draw
    /// them.
    pub fn lights_glimmer(
        &mut self,
        tables: &SceneFutureTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        for index in 0..LIGHTS {
            let Some(mut light) = self
                .future_lights
                .lights
                .get(index)
                .copied()
            else {
                continue;
            };
            if light.wait != 0 {
                light.wait -= 1;
            } else if light_goes_on(&mut light) {
                let mut part = tables.future_light.first().copied().unwrap_or_default();
                part.tile = LIGHT_TILE
                    + u16::from(STAGES).saturating_sub(u16::from(light.stage));
                self.draw_part(&part, i32::from(light.x), i32::from(light.y));
            } else {
                place_light(&mut light, self.future_is_dark, random, time);
            }
            if let Some(slot) = self.future_lights.lights.get_mut(index) {
                *slot = light;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        FUTURE_COLOURS, FUTURE_GOAL_COLOURS, FUTURE_LETTER_COLOURS, SCENE_DIGITS, SCENE_SCRIPTS,
        TURN,
    };
    use crate::video::picture::VideoResources;

    struct Host {
        restart: bool,
        direct: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn sound_send_direct(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.direct.push((c, v1, v2, v3));
        }
        fn system_restart(&mut self) {
            self.restart = true;
        }
    }

    fn core() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: Vec::new(),
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![Default::default(); SCENE_DIGITS],
        }
    }

    fn future_tables() -> SceneFutureTables {
        SceneFutureTables {
            scene_letter_pictures: vec![Default::default(); 128],
            future_light_tiles: vec![Default::default(); 4],
            future_light_tile_count: 4,
            future_tiles: vec![Default::default(); 4],
            future_tile_count: 4,
            future_map: vec![Default::default(); FUTURE_MAP_CELLS * FUTURE_MAP_CELLS],
            future_colours: vec![0x1234; FUTURE_COLOURS],
            future_goals: vec![[0; FUTURE_GOAL_COLOURS]; 2],
            future_letter_colours: vec![0x5678; FUTURE_LETTER_COLOURS],
            future_light: vec![Default::default()],
            future_text: vec![b'A', 0x40],
        }
    }

    #[test]
    fn set_up_lays_art_colours_scripts_and_lights() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let tables = future_tables();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut host = Host {
            restart: false,
            direct: Vec::new(),
        };
        scene.future_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &[],
            &[0; 38],
            &mut random,
            &time,
            &mut host,
            false,
        );
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.layer[LAYER_1].scroll_x, -0x48);
        assert_eq!(picture.sprite_tiles, Some(video.sprite_tiles));
        assert_eq!(screen[COLOURS_FIRST], 0x1234);
        assert_eq!(screen[LETTER_COLOURS_FIRST], 0x5678);
        assert_eq!(shown[COLOURS_FIRST], 0x1234);
        assert!(!scene.future_is_dark);
        assert_eq!(scene.future_lights.frames_until_restart, FRAMES_TO_RESTART);
        assert_eq!(scene.future_lights.lights.len(), LIGHTS);
        assert!(scene.future_lights.lights.iter().all(|light| light.wait >= 1));
    }

    #[test]
    fn buttons_start_fade_and_restart_and_lights_glimmer() {
        let tables = future_tables();
        let core = core();
        let mut scene = SceneState::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut host = Host {
            restart: false,
            direct: Vec::new(),
        };
        scene.tasks.frame[0] = Some(SceneRoutine::FutureWaitForButton);
        scene.tasks.running = 0;
        scene.buttons = 1;
        scene.future_wait_for_button(&mut host);
        assert_eq!(host.direct.last(), Some(&(SOUND_SONG_VOLUME, 0x40, 0, 0)));
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::FutureRestart));
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::FadeOut));
        scene.future_restart(&mut host);
        assert!(!host.restart);
        scene.future_lights.frames_until_restart = 1;
        scene.tasks.running = 0;
        scene.future_restart(&mut host);
        assert!(host.restart);
        assert_eq!(scene.tasks.frame[0], None);

        scene.future_lights.lights[0] = FutureLight {
            x: 1,
            y: 2,
            wait: 0,
            stage: STAGES,
            frames_left: 1,
        };
        scene.lights_glimmer(&tables, &mut random, &time);
        assert_eq!(scene.sprites.drawn_count, 1);
        assert_eq!(scene.sprites.lists[0][0].tile, LIGHT_TILE + 1);
        scene.future_draw_text(&tables, &core);
        assert_eq!(scene.sprites.drawn_count, 2);
    }
}
