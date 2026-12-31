//! `flight_start.c`: how the ending flight begins: its art, colours and
//! scripts, and the change to the land by day.

use crate::data::tables::scenes::{
    FIREWORK_TILES, FLIGHT_LAND_TILES, FLIGHT_MORE_COLOURS, FLIGHT_NIGHT_CELLS,
    FLIGHT_NIGHT_COLOURS, FLIGHT_NIGHT_ROWS, FLIGHT_SPRITE_COLOURS, FLYER_COLOURS, FLYER_TILES,
    LETTER_PICTURES, READY_PICTURES, SceneCoreTables, SceneFlightTables, SceneFutureTables,
    SceneScript,
};
use crate::scene::colours::set_letter_colors;
use crate::scene::video::SceneVideo;
use crate::scene::{
    FLIGHT_FLYER_TILE, FLIGHT_LETTERS_TILE, FLIGHT_READY_TILE, FlightPlane, FlightState,
    MOVING_OBJECT, SCENE_FLIGHT, SCENE_FLIGHT_READY, SCENE_MASK, SceneHost, SceneState,
    VIEW_OBJECT,
};
use crate::system::game::PlayTime;
use crate::system::window_wipe::RandomState;
use crate::video::picture::{
    Cell, GROUND_TILE_0, LAYER_SPRITES, Picture, SHOW_1, SHOW_SPRITES, VideoResources,
    WINDOW_WIN1, WINDOW_WIN1_INVERT,
};

const SPRITE_COLOURS_FIRST: usize = 128;
const MORE_COLOURS_FIRST: usize = 192;
const BLACK_AT_FIRST: usize = 120;

fn upto<T>(values: &[T], count: usize) -> &[T] {
    &values[..count.min(values.len())]
}

fn lay_night(
    video: &SceneVideo,
    resources: &mut VideoResources,
    tables: &SceneFlightTables,
) {
    resources.tiles_write(
        video.plane_tiles,
        0,
        upto(&tables.flight_land_tiles, FLIGHT_LAND_TILES),
    );
    for row in 0..FLIGHT_NIGHT_ROWS as u32 {
        for column in 0..FLIGHT_NIGHT_CELLS as u32 {
            let at = (row as usize) * FLIGHT_NIGHT_CELLS + column as usize;
            let tile = u16::from(tables.flight_night_map.get(at).copied().unwrap_or(0));
            if let Some(slot) = resources.map_at(video.plane_map, column, row) {
                *slot = Cell {
                    tile,
                    ..Cell::default()
                };
            }
        }
        resources.map_changed(video.plane_map, row, 1);
    }
}

fn lay_ready_pictures(
    video: &SceneVideo,
    resources: &mut VideoResources,
    tables: &SceneFlightTables,
) {
    const APART: u16 = 256;
    for index in 0..READY_PICTURES {
        let (Some(&first), Some(&end)) = (
            tables.ready_tile_starts.get(index),
            tables.ready_tile_starts.get(index + 1),
        ) else {
            continue;
        };
        let first = usize::from(first);
        let end = usize::from(end);
        if let Some(tiles) = tables.ready_tiles.get(first..end) {
            let target = u32::from(FLIGHT_READY_TILE) + u32::from(APART) * index as u32;
            resources.tiles_write(video.sprite_tiles, target, tiles);
        }
    }
}

fn take_colours(
    screen: &mut [u16; 256],
    shown: &mut [u16; 256],
    flight: &SceneFlightTables,
) {
    for (index, slot) in screen
        .iter_mut()
        .enumerate()
        .take(FLIGHT_NIGHT_COLOURS)
    {
        *slot = flight.flight_night_colours.get(index).copied().unwrap_or(0);
    }
    for (index, slot) in screen
        .iter_mut()
        .enumerate()
        .skip(SPRITE_COLOURS_FIRST)
        .take(FLIGHT_SPRITE_COLOURS)
    {
        *slot = flight
            .flight_sprite_colours
            .get(index - SPRITE_COLOURS_FIRST)
            .copied()
            .unwrap_or(0);
    }
    set_letter_colors(screen);
    for (index, slot) in screen
        .iter_mut()
        .enumerate()
        .skip(MORE_COLOURS_FIRST)
        .take(FLIGHT_MORE_COLOURS)
    {
        *slot = flight
            .flight_more_colours
            .get(index - MORE_COLOURS_FIRST)
            .copied()
            .unwrap_or(0);
    }
    *shown = *screen;
    for slot in shown.iter_mut().take(BLACK_AT_FIRST) {
        *slot = 0;
    }
}

impl SceneState {
    /// `SceneFlightStart`: sets up the ending flight for the four scenes
    /// that use it.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_start(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneFlightTables,
        future: &SceneFutureTables,
        core: &SceneCoreTables,
        random: &mut RandomState,
        time: &PlayTime,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const PAUSE: u16 = 0x40;
        const TIME: u16 = 0x140;
        let scene = (self.number & SCENE_MASK) as u8;
        self.flight = FlightState {
            scene,
            plane: FlightPlane::Night,
            names_frames_left: 1,
            names_pause: PAUSE,
            names_time: TIME,
            ..FlightState::default()
        };
        let (view_script, moving_script) = if scene == SCENE_FLIGHT {
            (SceneScript::FlightReady, SceneScript::FlightReadyFlyer)
        } else if scene == SCENE_FLIGHT_READY {
            (SceneScript::FlightCircle, SceneScript::FlightCircleFlyer)
        } else {
            (SceneScript::Flight, SceneScript::FlightFlyer)
        };
        lay_night(video, resources, tables);
        resources.tiles_write(
            video.sprite_tiles,
            0,
            upto(&tables.firework_tiles, FIREWORK_TILES),
        );
        resources.tiles_write(
            video.sprite_tiles,
            u32::from(FLIGHT_LETTERS_TILE),
            upto(&future.scene_letter_pictures, LETTER_PICTURES),
        );
        lay_ready_pictures(video, resources, tables);
        take_colours(screen, shown, tables);
        self.no_colour_fades();
        self.flight_fireworks_start(tables, random, time);
        self.no_restart = true;
        self.fade_frames = 1;
        self.fade_left = 1;

        video.plane_shows(picture, GROUND_TILE_0);
        picture.main = SHOW_1 | SHOW_SPRITES;
        picture.sub = SHOW_SPRITES;
        picture.math_with_sub = true;
        picture.math_layers = SHOW_1;
        if let Some(slot) = picture.window_use.get_mut(LAYER_SPRITES) {
            *slot = WINDOW_WIN1 | WINDOW_WIN1_INVERT;
        }
        picture.window_main = SHOW_SPRITES;
        picture.wide = true;
        picture.tall = true;
        self.script_start(VIEW_OBJECT, view_script, &core.scene_script_starts);
        self.script_start(MOVING_OBJECT, moving_script, &core.scene_script_starts);
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
    }

    /// `SceneFlightLoadFlyer`: the flyer that is seen near and far, and its
    /// colours.
    pub fn flight_load_flyer(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneFlightTables,
    ) {
        resources.tiles_write(
            video.sprite_tiles,
            u32::from(FLIGHT_FLYER_TILE),
            upto(&tables.flyer_tiles, FLYER_TILES),
        );
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(SPRITE_COLOURS_FIRST)
            .take(FLYER_COLOURS)
        {
            *slot = tables
                .flyer_colours
                .get(index - SPRITE_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        for (index, slot) in shown
            .iter_mut()
            .enumerate()
            .skip(SPRITE_COLOURS_FIRST)
            .take(FLYER_COLOURS)
        {
            *slot = tables
                .flyer_colours
                .get(index - SPRITE_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
    }

    /// `SceneFlightLoadLandscape`: the land by day and the flyer.
    pub fn flight_load_landscape(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneFlightTables,
    ) {
        *shown = *screen;
        self.flight.plane = FlightPlane::Day;
        self.flight_load_flyer(video, resources, screen, shown, tables);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        CLOUD_COLOURS, CLOUD_COLUMNS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS,
        FALLING_STAR_PARTS, FIREWORK_LAST, FLIGHT_DAY_CELLS, FLIGHT_DAY_COLOURS,
        FLIGHT_DAY_LIGHTS, FLIGHT_LAND_TILES, FLIGHT_NIGHT_CELLS, FLIGHT_NIGHT_ROWS,
        FUTURE_COLOURS, FUTURE_GOAL_COLOURS, FUTURE_LETTER_COLOURS, FUTURE_MAP_CELLS, MOON_CELLS,
        READY_PICTURES, SCENE_DIGITS, SCENE_SCRIPTS, STAR_DUST_CELLS, ScenePart, TURN,
    };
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
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    fn future() -> SceneFutureTables {
        SceneFutureTables {
            scene_letter_pictures: vec![Tile::default(); LETTER_PICTURES],
            future_light_tiles: Vec::new(),
            future_light_tile_count: 0,
            future_tiles: Vec::new(),
            future_tile_count: 0,
            future_map: vec![Cell::default(); FUTURE_MAP_CELLS * FUTURE_MAP_CELLS],
            future_colours: vec![0; FUTURE_COLOURS],
            future_goals: vec![[0; FUTURE_GOAL_COLOURS]; 2],
            future_letter_colours: vec![0; FUTURE_LETTER_COLOURS],
            future_light: Vec::new(),
            future_text: Vec::new(),
        }
    }

    fn flight() -> SceneFlightTables {
        let mut land = vec![Tile::default(); FLIGHT_LAND_TILES];
        land[0].dots[0][0] = 5;
        SceneFlightTables {
            flight_land_tiles: land,
            flight_night_map: vec![0; FLIGHT_NIGHT_CELLS * FLIGHT_NIGHT_ROWS],
            flight_day_map: vec![0; FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS],
            flight_night_colours: vec![0x1000; FLIGHT_NIGHT_COLOURS],
            flight_day_colours: vec![[0; FLIGHT_DAY_COLOURS]; FLIGHT_DAY_LIGHTS],
            flight_sprite_colours: vec![0x2000; FLIGHT_SPRITE_COLOURS],
            flight_more_colours: vec![0x3000; FLIGHT_MORE_COLOURS],
            firework_tiles: vec![Tile::default(); FIREWORK_TILES],
            firework_steps: vec![[2, 0]],
            firework_motions: vec![0; FIREWORK_LAST + 2],
            firework_parts: vec![ScenePart::default()],
            firework_parts_starts: vec![0, 1],
            ready_tiles: vec![Tile::default(); 8],
            ready_tile_starts: vec![0, 2, 4, 6, 8],
            ready_sizes: vec![
                crate::data::tables::scenes::ReadySize {
                    wide: 8,
                    high: 4
                };
                READY_PICTURES
            ],
            ready_parts: vec![ScenePart::default(); READY_PICTURES],
            ready_parts_starts: vec![0, 1, 2, 3, 4],
            flyer_tiles: vec![Tile::default(); FLYER_TILES],
            flyer_colours: vec![0x4000; FLYER_COLOURS],
            moon_tiles: Vec::new(),
            moon_tile_count: 0,
            moon_map: vec![0; MOON_CELLS * MOON_CELLS],
            cloud_tiles: Vec::new(),
            cloud_tile_count: 0,
            cloud_map: vec![Cell::default(); CLOUD_COLUMNS * CLOUD_ROWS],
            cloud_far_map: vec![Cell::default(); CLOUD_COLUMNS * CLOUD_FAR_ROWS],
            cloud_colours: vec![0; CLOUD_COLOURS],
            cloud_wide_tiles: Vec::new(),
            cloud_wide_tile_count: 0,
            cloud_wide_far_tiles: Vec::new(),
            cloud_wide_far_tile_count: 0,
            cloud_wide_map: vec![Cell::default(); CLOUD_WIDE_COLUMNS * CLOUD_ROWS],
            cloud_wide_far_map: vec![Cell::default(); CLOUD_WIDE_COLUMNS * CLOUD_FAR_ROWS],
            star_dust_tiles: vec![Tile::default(); STAR_DUST_CELLS * STAR_DUST_CELLS],
            star_dust_colours: vec![0; 16],
            falling_star_colours: vec![0; 16],
            falling_star: vec![ScenePart::default(); FALLING_STAR_PARTS],
            flight_names: Vec::new(),
            flight_names_size: 0,
        }
    }

    #[test]
    fn flight_start_ready_lays_art_colours_and_scripts() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut picture = Picture::new();
        let mut scene = SceneState {
            number: SCENE_FLIGHT as u16,
            ..SceneState::default()
        };
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let tables = flight();
        let future = future();
        let core = core();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut host = Host;
        scene.flight_start(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &future,
            &core,
            &mut random,
            &time,
            &mut host,
            false,
        );
        assert_eq!(scene.flight.scene, SCENE_FLIGHT);
        assert_eq!(scene.flight.plane, FlightPlane::Night);
        assert_eq!(scene.flight.names_frames_left, 1);
        assert_eq!(scene.flight.names_pause, 0x40);
        assert_eq!(scene.flight.names_time, 0x140);
        assert!(scene.no_restart);
        assert_eq!(scene.fade_frames, 1);
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.ground.outside, GROUND_TILE_0);
        assert_eq!(picture.main, SHOW_1 | SHOW_SPRITES);
        assert_eq!(picture.sub, SHOW_SPRITES);
        assert_eq!(picture.window_main, SHOW_SPRITES);
        assert_eq!(picture.window_use[LAYER_SPRITES], WINDOW_WIN1 | WINDOW_WIN1_INVERT);
        assert_eq!(screen[0], 0);
        assert_eq!(screen[SPRITE_COLOURS_FIRST], 0x2000);
        assert_eq!(shown[0], 0);
        assert_eq!(shown[SPRITE_COLOURS_FIRST], 0x2000);
        assert_eq!(shown[MORE_COLOURS_FIRST], 0x3000);
        assert_eq!(scene.flight_flyer.fireworks[0].x, 0x80);
        let plane = resources.tile_set(video.plane_tiles).expect("plane tiles");
        assert_eq!(plane.tiles[0].dots[0][0], 5);
        let sprites = resources.tile_set(video.sprite_tiles).expect("sprite tiles");
        assert_eq!(sprites.tiles[FLIGHT_FLYER_TILE as usize].dots, Tile::default().dots);
    }

    #[test]
    fn load_flyer_and_landscape_switch_to_day() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = flight();
        let mut scene = SceneState::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        screen[SPRITE_COLOURS_FIRST] = 0xAAAA;
        shown[SPRITE_COLOURS_FIRST] = 0xBBBB;
        scene.flight_load_landscape(&video, &mut resources, &mut screen, &mut shown, &tables);
        assert_eq!(scene.flight.plane, FlightPlane::Day);
        assert_eq!(screen[SPRITE_COLOURS_FIRST], 0x4000);
        assert_eq!(shown[SPRITE_COLOURS_FIRST], 0x4000);
        assert_eq!(shown[0], 0);
    }
}
