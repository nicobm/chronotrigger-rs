//! `turning_picture.c`: a burning thing that turns and falls through the stars.

use crate::data::tables::scenes::{
    TURNING_COLUMNS, TURNING_EDGE_PARTS, TURNING_ROWS, SceneCommand, SceneScript,
    SceneTurningTables,
};
use crate::scene::ground::scene_ground_turned;
use crate::scene::numbers::{scene_cosine, scene_sine};
use crate::scene::video::SceneVideo;
use crate::scene::{MOVING_OBJECT, SceneEye, SceneHost, SceneState, VIEW_OBJECT};
use crate::system::game::PlayTime;
use crate::system::window_wipe::RandomState;
use crate::video::picture::{
    GROUND_ENDS, Picture, SHOW_SPRITES, Sprite, VideoResources,
};
use crate::video::view::View;

const EDGE_LINE: i32 = 0x70;
const LARGE: i32 = 16;
const FIRST_SPRITE_COLOUR: usize = 128;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_CENTRE_X: usize = 3;
const VIEW_CENTRE_Y: usize = 4;
const VIEW_ANGLE: usize = 5;
const MOVING_DEPTH: usize = 0;
const MOVING_ACROSS: usize = 1;
const MOVING_ANGLE: usize = 5;

impl SceneState {
    /// `SceneTurningPictureSetUp`: sets up pictures, map, colours, scripts,
    /// stars and layers.
    #[allow(clippy::too_many_arguments)]
    pub fn turning_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        shown: &mut [u16; 256],
        tables: &SceneTurningTables,
        scripts: &[SceneCommand],
        starts: &[u16],
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        resources.tiles_write(
            video.plane_tiles,
            0,
            tables
                .turning_tiles
                .get(..usize::try_from(tables.turning_tile_count).unwrap_or(0))
                .unwrap_or(&tables.turning_tiles),
        );
        video.map_put(
            resources,
            video.plane_map,
            0,
            0,
            TURNING_COLUMNS as u32,
            TURNING_ROWS as u32,
            &tables.turning_map,
        );
        resources.tiles_write(
            video.sprite_tiles,
            0,
            tables
                .turning_sprite_tiles
                .get(..usize::try_from(tables.turning_sprite_tile_count).unwrap_or(0))
                .unwrap_or(&tables.turning_sprite_tiles),
        );
        for (index, colour) in tables.turning_colours.iter().enumerate() {
            if let Some(slot) = shown.get_mut(index) {
                *slot = *colour;
            }
        }
        for (index, colour) in tables.turning_sprite_colours.iter().enumerate() {
            if let Some(slot) = shown.get_mut(FIRST_SPRITE_COLOUR + index) {
                *slot = *colour;
            }
        }
        if let Some(slot) = shown.first_mut() {
            *slot = 0;
        }
        self.script_start(VIEW_OBJECT, SceneScript::Turning, starts);
        self.script_start(MOVING_OBJECT, SceneScript::TurningStars, starts);
        picture.main = SHOW_SPRITES;
        self.script_run(VIEW_OBJECT, scripts, picture, host, without_sound);
        self.stars_scatter(random, time);
        video.plane_shows(picture, GROUND_ENDS);
        picture.math_with_sub = true;
        picture.wide = true;
        picture.tall = true;
        self.fade_frames = 6;
        self.fade_left = 6;
    }

    /// `SceneStarsQuicken`: the way the stars fly turns faster.
    pub fn stars_quicken(&mut self) {
        if let Some(object) = self.objects.get_mut(MOVING_OBJECT)
            && let Some(angle) = object.of.words.get_mut(MOVING_ANGLE)
        {
            *angle = angle.wrapping_add(2);
        }
    }

    /// `ScenePictureNextScript`: starts the picture's next script and puts
    /// all stars behind it.
    pub fn picture_next_script(&mut self, starts: &[u16]) {
        self.stars_behind();
        self.script_start(VIEW_OBJECT, SceneScript::TurningNext, starts);
    }

    /// `ScenePictureLastScript`: the picture goes away from us.
    pub fn picture_last_script(&mut self, starts: &[u16]) {
        self.script_start(VIEW_OBJECT, SceneScript::TurningLast, starts);
    }

    /// `ScenePictureShow`: shows the picture as it is turned now.
    pub fn picture_show(
        &self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        let words = &self.objects[VIEW_OBJECT].of.words;
        let eye = SceneEye {
            centre_x: f32::from(words[VIEW_CENTRE_X]),
            centre_y: f32::from(words[VIEW_CENTRE_Y]),
            scroll_x: f32::from(words[VIEW_SCROLL_X]),
            scroll_y: f32::from(words[VIEW_SCROLL_Y]),
        };
        scene_ground_turned(
            video.plane_tiles,
            video.plane_map,
            &eye,
            f32::from(words[VIEW_ANGLE]),
            words[VIEW_SIZE] as u16 as f32,
            picture,
            view,
        );
    }

    /// `ScenePictureTurn`: turns the picture on.
    pub fn picture_turn(&mut self) {
        if let Some(object) = self.objects.get_mut(VIEW_OBJECT)
            && let Some(angle) = object.of.words.get_mut(VIEW_ANGLE)
        {
            *angle = angle.wrapping_add(22);
        }
    }

    fn seen(part: &crate::data::tables::scenes::ScenePart, view: &View, picture: &Picture) -> bool {
        let y = i32::from(part.y) + EDGE_LINE;
        i32::from(part.x) + LARGE > picture.first_column(view)
            && i32::from(part.x) <= picture.last_column(view)
            && y + LARGE > picture.first_line(view)
            && y <= picture.last_line(view)
    }

    /// `ScenePictureSprites`: draws the planet's edge before the stars.
    pub fn picture_sprites(
        &mut self,
        tables: &SceneTurningTables,
        view: &View,
        picture: &Picture,
    ) {
        self.sprites_clear();
        let edge = tables
            .turning_edge
            .get(..TURNING_EDGE_PARTS)
            .unwrap_or(&tables.turning_edge);
        self.draw_parts(edge, 0, EDGE_LINE);
        let count = usize::try_from(tables.turning_edge_beyond_count)
            .unwrap_or(0)
            .min(tables.turning_edge_beyond.len());
        for part in tables.turning_edge_beyond.iter().take(count) {
            if (view.margin > 0 || view.margin_rows > 0) && Self::seen(part, view, picture) {
                self.sprite_add(Sprite {
                    x: part.x,
                    y: (i32::from(part.y) + EDGE_LINE) as i16,
                    tile: part.tile,
                    large: true,
                    ..Sprite::default()
                });
            }
        }
        self.stars_draw(view, picture);
    }

    /// `SceneStarsSteer`: turns the way the stars fly into their speeds.
    pub fn stars_steer(&mut self, sines: &[u8]) {
        let angle = self.objects[MOVING_OBJECT].of.words[MOVING_ANGLE];
        let across = scene_sine(sines, i32::from(angle)) >> 5;
        let depth = scene_cosine(sines, i32::from(angle)) >> 5;
        if let Some(object) = self.objects.get_mut(MOVING_OBJECT) {
            if let Some(slot) = object.of.words.get_mut(MOVING_ACROSS) {
                *slot = across;
            }
            if let Some(slot) = object.of.words.get_mut(MOVING_DEPTH) {
                *slot = depth;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        SCENE_DIGITS, SCENE_SCRIPTS, SceneCoreTables, ScenePart, TURN,
    };
    use crate::scene::SceneState;
    use crate::video::view::View;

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
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![Default::default(); SCENE_DIGITS],
        }
    }

    fn turning_tables() -> SceneTurningTables {
        SceneTurningTables {
            turning_tiles: vec![Default::default(); 4],
            turning_tile_count: 4,
            turning_map: vec![Default::default(); TURNING_COLUMNS * TURNING_ROWS],
            turning_colours: vec![0x1234; 16],
            turning_sprite_colours: vec![0x5678; 32],
            turning_sprite_tiles: vec![Default::default(); 4],
            turning_sprite_tile_count: 4,
            turning_edge: vec![ScenePart::default(); TURNING_EDGE_PARTS],
            turning_edge_beyond: Vec::new(),
            turning_edge_beyond_count: 0,
        }
    }

    #[test]
    fn setup_lays_colours_layers_and_stars() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut shown = [0u16; 256];
        let tables = turning_tables();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut host = Host;
        let core = core();
        scene.turning_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut shown,
            &tables,
            &core.scene_scripts,
            &core.scene_script_starts,
            &mut random,
            &time,
            &mut host,
            false,
        );
        assert_eq!(shown[0], 0);
        assert_eq!(shown[1], 0x1234);
        assert_eq!(shown[128], 0x5678);
        assert_eq!(picture.main, SHOW_SPRITES);
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.ground.outside, GROUND_ENDS);
        assert_eq!(scene.fade_frames, 6);
    }

    #[test]
    fn steering_turning_and_sprite_drawing_match_the_objects() {
        let mut scene = SceneState::default();
        let tables = turning_tables();
        let view = View::default();
        let mut picture = Picture::new();
        picture.tall = true;
        scene.stars_quicken();
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[MOVING_ANGLE], 2);
        scene.stars_steer(&vec![0u8; TURN]);
        let mut scene = SceneState::default();
        scene.picture_turn();
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_ANGLE], 22);
        scene.picture_sprites(&tables, &view, &picture);
        assert!(scene.sprites.drawn_count >= TURNING_EDGE_PARTS);
        scene.picture_next_script(&[0; 38]);
        scene.picture_last_script(&[0; 38]);
    }
}
