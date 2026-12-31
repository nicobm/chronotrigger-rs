//! `race_load.c`: the bike race's start and the race that is only watched.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    RACE_CITY_BLOCKS, RACE_CITY_HIGH, RACE_CITY_WIDE, RACE_HORIZON_CELLS, RACE_LAND_CELLS,
    RACE_LAND_TILES, RACE_MOUNTAIN_ROWS, RACE_SKY_ROWS, RACE_START_TILE, SceneCoreTables,
    SceneRaceTables, SceneScript,
};
use crate::scene::race::{RACE_BIKE_TILES_FIRST, RaceBike, RaceState};
use crate::scene::video::{SCENE_MAP_HEIGHT, SCENE_MAP_WIDTH, SceneVideo};
use crate::scene::{
    SCENE_KEEPS_MUSIC, SCENE_MASK, SCENE_RACE_OTHER, SCENE_SHORT, SceneHost, SceneState,
    VIEW_OBJECT, MOVING_OBJECT,
};
use crate::sound::{SOUND_EFFECT, SOUND_MIDDLE};
use crate::system::game::PlayTime;
use crate::system::window_wipe::{
    RandomState, WipeState, WipeWay, system_random, window_wipe_draw, window_wipe_start,
    window_wipe_step,
};
use crate::video::picture::{
    Cell, GROUND_REPEATS, LAYER_1, LAYER_2, LAYER_3, LAYER_SPRITES, Picture, SHOW_1, SHOW_2,
    SHOW_3, SHOW_SPRITES, TileMapId, TileSetId, VideoResources, WINDOW_WIN1,
    WINDOW_WIN1_INVERT,
};
use crate::video::view::View;

const WIPE_WINDOW: usize = 0;
const LINE_FIRST_ROW: u32 = 22;
const LINE_ROWS: u32 = 19;
const SPRITE_TILES_FIRST: u32 = 0x100;
const RACE_MUSIC: u8 = 0x2C;
const FADE_FRAMES: u8 = 8;
const WIPE_SOUND: u8 = 0xBA;
const COUNT_DOWN_FRAMES: u16 = 32;

/// The race's land, horizon and wide-window resources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaceVideo {
    pub land_map: TileMapId,
    pub wide_city_tiles: TileSetId,
    pub wide_sky_tiles: TileSetId,
    pub wide_mountain_tiles: TileSetId,
    pub wide_sky_map: TileMapId,
    pub wide_mountain_map: TileMapId,
    pub wide_land_map: TileMapId,
    pub wide_land_tiles: TileSetId,
}

impl RaceVideo {
    #[must_use]
    pub fn new(resources: &mut VideoResources) -> Self {
        let land_map = resources.add_tile_map(RACE_LAND_CELLS as u16, RACE_LAND_CELLS as u16);
        let wide_city_tiles = resources.add_tile_set(
            256,
            (RACE_CITY_BLOCKS * RACE_CITY_WIDE * RACE_CITY_HIGH) as u32,
        );
        let wide_sky_tiles = resources.add_tile_set(256, 2048);
        let wide_mountain_tiles = resources.add_tile_set(4, 1024);
        let wide_sky_map = resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT);
        let wide_mountain_map = resources.add_tile_map(SCENE_MAP_WIDTH, SCENE_MAP_HEIGHT);
        let wide_land_map = resources.add_tile_map(RACE_LAND_CELLS as u16, RACE_LAND_CELLS as u16);
        let wide_land_tiles = resources.add_tile_set(256, 2048);
        Self {
            land_map,
            wide_city_tiles,
            wide_sky_tiles,
            wide_mountain_tiles,
            wide_sky_map,
            wide_mountain_map,
            wide_land_map,
            wide_land_tiles,
        }
    }
}

fn upto<T>(values: &[T], count: usize) -> &[T] {
    &values[..count.min(values.len())]
}

fn upto_u32<T>(values: &[T], count: u32) -> &[T] {
    upto(values, usize::try_from(count).unwrap_or(usize::MAX))
}

fn lay_land(
    resources: &mut VideoResources,
    rv: RaceVideo,
    tables: &SceneRaceTables,
) {
    for row in 0..RACE_LAND_CELLS {
        for column in 0..RACE_LAND_CELLS {
            let at = row * RACE_LAND_CELLS + column;
            let narrow = tables.race_land.get(at).copied().unwrap_or(0);
            let wide = tables.race_wide_land.get(at).copied().unwrap_or(0);
            if let Some(slot) =
                resources.map_at(rv.land_map, column as u32, row as u32)
            {
                *slot = Cell {
                    tile: u16::from(narrow),
                    ..Cell::default()
                };
            }
            if let Some(slot) =
                resources.map_at(rv.wide_land_map, column as u32, row as u32)
            {
                *slot = Cell {
                    tile: wide,
                    ..Cell::default()
                };
            }
        }
    }
    resources.map_changed(rv.land_map, 0, RACE_LAND_CELLS as u32);
    resources.map_changed(rv.wide_land_map, 0, RACE_LAND_CELLS as u32);
    resources.tiles_write(
        rv.wide_land_tiles,
        0,
        upto_u32(&tables.race_wide_land_tiles, tables.race_wide_land_tile_count),
    );
}

fn lay_wide_horizon(
    video: &SceneVideo,
    resources: &mut VideoResources,
    rv: RaceVideo,
    tables: &SceneRaceTables,
) {
    resources.tiles_write(
        rv.wide_city_tiles,
        0,
        upto(
            &tables.race_wide_city_tiles,
            RACE_CITY_BLOCKS * RACE_CITY_WIDE * RACE_CITY_HIGH,
        ),
    );
    resources.tiles_write(
        rv.wide_sky_tiles,
        0,
        upto_u32(&tables.race_wide_sky_tiles, tables.race_wide_sky_tile_count),
    );
    resources.tiles_write(
        rv.wide_mountain_tiles,
        0,
        upto_u32(
            &tables.race_wide_mountain_tiles,
            tables.race_wide_mountain_tile_count,
        ),
    );
    video.map_put(
        resources,
        rv.wide_sky_map,
        0,
        0,
        RACE_HORIZON_CELLS as u32,
        RACE_SKY_ROWS as u32,
        &tables.race_wide_sky,
    );
    video.map_put(
        resources,
        rv.wide_mountain_map,
        0,
        0,
        RACE_HORIZON_CELLS as u32,
        RACE_MOUNTAIN_ROWS as u32,
        &tables.race_wide_mountains,
    );
}

fn lay_art(
    video: &SceneVideo,
    resources: &mut VideoResources,
    rv: RaceVideo,
    tables: &SceneRaceTables,
    screen: &mut [u16; 256],
    shown: &mut [u16; 256],
) {
    for (index, slot) in screen.iter_mut().enumerate() {
        *slot = tables.race_colours.get(index).copied().unwrap_or(0);
    }
    *shown = *screen;
    resources.tiles_write(
        video.plane_tiles,
        0,
        upto(&tables.race_land_tiles, RACE_LAND_TILES),
    );
    lay_land(resources, rv, tables);
    resources.tiles_write(
        video.tiles,
        0,
        upto_u32(&tables.race_sky_tiles, tables.race_sky_tile_count),
    );
    resources.tiles_write(
        video.tiles,
        u32::from(RACE_BIKE_TILES_FIRST),
        upto_u32(&tables.race_bike_tiles, tables.race_bike_tile_count),
    );
    resources.tiles_write(
        video.over_tiles,
        0,
        upto_u32(&tables.race_mountain_tiles, tables.race_mountain_tile_count),
    );
    resources.tiles_write(
        video.fine_tiles,
        0,
        upto(
            &tables.race_city_tiles,
            RACE_CITY_BLOCKS * RACE_CITY_WIDE * RACE_CITY_HIGH,
        ),
    );
    resources.tiles_write(
        video.sprite_tiles,
        SPRITE_TILES_FIRST,
        upto_u32(&tables.race_sprite_tiles, tables.race_sprite_tile_count),
    );
    video.map_put(
        resources,
        video.maps[LAYER_2],
        0,
        0,
        RACE_HORIZON_CELLS as u32,
        RACE_SKY_ROWS as u32,
        &tables.race_sky,
    );
    video.map_put(
        resources,
        video.maps[LAYER_3],
        0,
        0,
        RACE_HORIZON_CELLS as u32,
        RACE_MOUNTAIN_ROWS as u32,
        &tables.race_mountains,
    );
    lay_wide_horizon(video, resources, rv, tables);
}

fn lay_line(
    resources: &mut VideoResources,
    rv: RaceVideo,
    tables: &SceneRaceTables,
    there: bool,
) {
    for row in LINE_FIRST_ROW..LINE_FIRST_ROW + LINE_ROWS {
        let at = (row * RACE_LAND_CELLS as u32) as usize;
        let narrow = if there {
            RACE_START_TILE as u16
        } else {
            u16::from(tables.race_land.get(at).copied().unwrap_or(0))
        };
        let wide = if there {
            RACE_START_TILE as u16
        } else {
            tables.race_wide_land.get(at).copied().unwrap_or(0)
        };
        if let Some(slot) = resources.map_at(rv.land_map, 0, row) {
            *slot = Cell {
                tile: narrow,
                ..Cell::default()
            };
        }
        if let Some(slot) = resources.map_at(rv.wide_land_map, 0, row) {
            *slot = Cell {
                tile: wide,
                ..Cell::default()
            };
        }
        resources.map_changed(rv.land_map, row, 1);
        resources.map_changed(rv.wide_land_map, row, 1);
    }
}

impl SceneState {
    fn ensure_race_video(&mut self, resources: &mut VideoResources) -> RaceVideo {
        if let Some(rv) = self.race_video {
            return rv;
        }
        let rv = RaceVideo::new(resources);
        self.race_video = Some(rv);
        rv
    }

    /// `SceneRaceLoad`: sets up the bike race, ridden or only watched.
    #[allow(clippy::too_many_arguments)]
    pub fn race_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneRaceTables,
        core: &SceneCoreTables,
        view: &View,
        wipe: &mut WipeState,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const CUT: u8 = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
        const BOOSTS: u8 = 3;
        const BOOST_WAIT: u16 = 0x80;
        const NOT_TOUCHING: u8 = 0x20;
        const WAY_LESS: u8 = 24;

        if self.number & SCENE_KEEPS_MUSIC == 0 {
            self.start_music(RACE_MUSIC, host);
        }
        self.race = RaceState {
            watched: self.number & SCENE_SHORT != 0,
            other_form: (self.number & SCENE_MASK) as u8 == SCENE_RACE_OTHER,
            player: RaceBike {
                side: 0x6000,
                limit_ahead: 0x4000,
                limit_behind: 0x4000,
                ..RaceBike::default()
            },
            rival: RaceBike {
                side: 0x2000,
                limit_ahead: 0x3000,
                limit_behind: 0x5000,
                ..RaceBike::default()
            },
            apart_before: NOT_TOUCHING,
            boost_held: true,
            way_less: WAY_LESS,
            ..RaceState::default()
        };
        if !self.race.other_form {
            self.race.boost_wait = BOOST_WAIT;
            self.race.boosts = BOOSTS;
        }
        let rv = self.ensure_race_video(resources);
        lay_art(video, resources, rv, tables, screen, shown);
        lay_line(resources, rv, tables, false);
        self.race.line_lies = false;
        self.fade_frames = FADE_FRAMES;
        self.fade_left = FADE_FRAMES;

        picture.mode = 1;
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.ground.layer = LAYER_1 as u8;
        picture.ground.outside = GROUND_REPEATS;
        video.layer_shows(picture, LAYER_2, video.tiles);
        video.layer_shows(picture, LAYER_3, video.over_tiles);
        picture.math_with_sub = true;
        picture.wide = true;
        picture.tall = true;
        picture.at_head = true;

        if self.race.watched {
            self.wipe_out = WipeWay::Uncovers;
            window_wipe_start(wipe, WipeWay::Rests);
            window_wipe_draw(picture, view, wipe, WIPE_WINDOW);
            for slot in picture.window_use.iter_mut().take(LAYER_SPRITES + 1) {
                *slot = WINDOW_WIN1 | WINDOW_WIN1_INVERT;
            }
            picture.window_main = CUT;
            picture.window_sub = SHOW_3;
            self.race_watched_count = self.race_watched_count.wrapping_add(1);
            let script = if self.race_watched_count & 1 != 0 {
                SceneScript::RaceWatchedTwo
            } else {
                SceneScript::RaceWatchedOne
            };
            self.script_start(VIEW_OBJECT, script, &core.scene_script_starts);
            self.script_start(
                MOVING_OBJECT,
                SceneScript::RaceWatchedRoad,
                &core.scene_script_starts,
            );
        } else {
            self.script_start(
                VIEW_OBJECT,
                SceneScript::RaceView,
                &core.scene_script_starts,
            );
            self.script_start(
                MOVING_OBJECT,
                SceneScript::RaceStart,
                &core.scene_script_starts,
            );
        }
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
    }

    /// `RaceShowHorizon`: puts the horizon layers in place and returns the
    /// city tiles, wide or narrow.
    pub fn race_show_horizon(
        &self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) -> Option<TileSetId> {
        let rv = self.race_video?;
        let wide = picture.wide && view.margin > 0;
        if wide {
            if let Some(layer) = picture.layer.get_mut(LAYER_2) {
                layer.tiles = Some(rv.wide_sky_tiles);
                layer.map = Some(rv.wide_sky_map);
            }
            if let Some(layer) = picture.layer.get_mut(LAYER_3) {
                layer.tiles = Some(rv.wide_mountain_tiles);
                layer.map = Some(rv.wide_mountain_map);
            }
            Some(rv.wide_city_tiles)
        } else {
            video.layer_shows(picture, LAYER_2, video.tiles);
            video.layer_shows(picture, LAYER_3, video.over_tiles);
            Some(video.fine_tiles)
        }
    }

    /// `RaceLandForWindow`: the land with the road in it, wide or narrow.
    #[must_use]
    pub fn race_land_for_window(
        &self,
        video: &SceneVideo,
        view: &View,
    ) -> Option<(TileSetId, TileMapId)> {
        let rv = self.race_video?;
        if view.margin > 0 || view.margin_rows > 0 {
            Some((rv.wide_land_tiles, rv.wide_land_map))
        } else {
            Some((video.plane_tiles, rv.land_map))
        }
    }

    /// `SceneRacePickScript`: chance chooses between two opening scripts.
    pub fn race_pick_script(
        &mut self,
        core: &SceneCoreTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        let script = if system_random(random, time) & 2 != 0 {
            SceneScript::RaceOpeningTwo
        } else {
            SceneScript::RaceOpeningOne
        };
        self.script_start(VIEW_OBJECT, script, &core.scene_script_starts);
    }

    /// `SceneRaceStripBlank`: lays the white line across the road.
    pub fn race_strip_blank(
        &mut self,
        resources: &mut VideoResources,
        tables: &SceneRaceTables,
    ) {
        if let Some(rv) = self.race_video {
            lay_line(resources, rv, tables, true);
            self.race.line_lies = true;
        }
        self.end_task();
    }

    /// `SceneRaceStripRestore`: takes the white line away again.
    pub fn race_strip_restore(
        &mut self,
        resources: &mut VideoResources,
        tables: &SceneRaceTables,
    ) {
        if let Some(rv) = self.race_video {
            lay_line(resources, rv, tables, false);
            self.race.line_lies = false;
        }
        self.end_task();
    }

    /// `SceneRaceWipe`: moves the watched race's wipe on by a step.
    pub fn race_wipe(
        &mut self,
        picture: &mut Picture,
        view: &View,
        wipe: &mut WipeState,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        if window_wipe_step(wipe, random, time) {
            window_wipe_draw(picture, view, wipe, WIPE_WINDOW);
        }
    }

    /// `SceneRaceStopWatching`: a button ends the watched race.
    pub fn race_stop_watching(
        &mut self,
        wipe: &mut WipeState,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        if self.buttons == 0 || wipe.going() != WipeWay::Rests {
            return;
        }
        window_wipe_start(wipe, self.wipe_out);
        if !without_sound {
            host.sound_request(SOUND_EFFECT, WIPE_SOUND, SOUND_MIDDLE, 0);
        }
        self.race.frames_left = COUNT_DOWN_FRAMES;
        self.replace_task(Some(SceneRoutine::RaceCountDown));
    }

    /// `SceneRaceCountDown`: ends the scene when the frames have gone by.
    pub fn race_count_down(&mut self) {
        self.race.frames_left = self.race.frames_left.wrapping_sub(1);
        if self.race.frames_left == 0 {
            self.over = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        RACE_BOOST_LOOKS, RACE_EQUAL_DIGITS, RACE_LARGE_PARTS, RACE_MARKS, RACE_SMALL_PARTS,
        RACE_STEERS, RACE_WAYS, SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::video::picture::{Tile, VideoResources};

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
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    fn tables() -> SceneRaceTables {
        SceneRaceTables {
            race_colours: vec![0x1234; 256],
            race_land_tiles: vec![Tile::default(); RACE_LAND_TILES],
            race_land: vec![7; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_city_tiles: vec![Tile::default(); 512],
            race_mountain_tiles: vec![Tile::default(); 4],
            race_sky_tiles: vec![Tile::default(); 4],
            race_bike_tiles: vec![Tile::default(); 4],
            race_sprite_tiles: vec![Tile::default(); 4],
            race_mountain_tile_count: 4,
            race_sky_tile_count: 4,
            race_bike_tile_count: 4,
            race_sprite_tile_count: 4,
            race_mountains: vec![Cell::default(); RACE_HORIZON_CELLS * RACE_MOUNTAIN_ROWS],
            race_sky: vec![Cell::default(); RACE_HORIZON_CELLS * RACE_SKY_ROWS],
            race_wide_land_tiles: vec![Tile::default(); 4],
            race_wide_land_tile_count: 4,
            race_wide_land: vec![9; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_wide_city_tiles: vec![Tile::default(); 512],
            race_wide_mountain_tiles: vec![Tile::default(); 4],
            race_wide_sky_tiles: vec![Tile::default(); 4],
            race_wide_mountain_tile_count: 4,
            race_wide_sky_tile_count: 4,
            race_wide_mountains: vec![Cell::default(); RACE_HORIZON_CELLS * RACE_MOUNTAIN_ROWS],
            race_wide_sky: vec![Cell::default(); RACE_HORIZON_CELLS * RACE_SKY_ROWS],
            race_player_pictures: vec![0; RACE_STEERS * 2 * RACE_WAYS],
            race_rival_pictures: vec![0; 2 * RACE_WAYS],
            race_large_parts: vec![ScenePart::default(); RACE_LARGE_PARTS],
            race_small_parts: vec![ScenePart::default(); RACE_SMALL_PARTS],
            race_boosts: vec![ScenePart::default(); RACE_BOOST_LOOKS],
            race_markers: vec![ScenePart::default(); RACE_MARKS],
            race_steer_buttons: vec![0; 2 * RACE_WAYS],
            race_equal_digits: vec![0; RACE_EQUAL_DIGITS],
        }
    }

    #[test]
    fn race_set_up_lays_art_and_starts_the_right_scripts() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let core = core();
        let view = View::default();
        let mut wipe = WipeState::default();
        let mut host = Host {
            requests: Vec::new(),
        };
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        scene.race_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &core,
            &view,
            &mut wipe,
            &mut host,
            false,
        );
        assert!(!scene.race.watched);
        assert_eq!(scene.race.boosts, 3);
        assert_eq!(scene.race.boost_wait, 0x80);
        assert_eq!(scene.race.player.side, 0x6000);
        assert_eq!(scene.race.rival.limit_behind, 0x5000);
        assert_eq!(scene.music, RACE_MUSIC);
        assert_eq!(host.requests.last(), Some(&(0x10, RACE_MUSIC, 0xFF, 0xFF)));
        assert_eq!(screen[0], 0x1234);
        assert_eq!(shown[0], 0x1234);
        assert_eq!(picture.mode, 1);
        assert_eq!(picture.main, 0);
        let (tiles, map) = scene
            .race_land_for_window(&video, &view)
            .expect("race land");
        assert_eq!(tiles, video.plane_tiles);
        assert_eq!(
            resources.map_cell(map, 0, LINE_FIRST_ROW).map(|cell| cell.tile),
            Some(7)
        );
        assert_eq!(
            resources.tile_set(video.over_tiles).map(|set| set.tiles[0].dots),
            Some(Tile::default().dots)
        );
    }

    #[test]
    fn watched_race_sets_wipe_and_counts_and_stops_on_button() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let core = core();
        let view = View::default();
        let mut wipe = WipeState::default();
        let mut host = Host {
            requests: Vec::new(),
        };
        let mut scene = SceneState {
            number: SCENE_SHORT,
            ..SceneState::default()
        };
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        scene.race_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &core,
            &view,
            &mut wipe,
            &mut host,
            false,
        );
        assert!(scene.race.watched);
        assert_eq!(scene.wipe_out, WipeWay::Uncovers);
        assert_eq!(picture.window_main, SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES);
        assert_eq!(picture.window_sub, SHOW_3);
        assert_eq!(scene.race_watched_count, 1);
        assert_eq!(scene.tasks.frame[0], None);
        scene.buttons = 1;
        scene.tasks.running = 0;
        scene.race_stop_watching(&mut wipe, &mut host, false);
        assert_eq!(wipe.going(), WipeWay::Uncovers);
        assert_eq!(scene.race.frames_left, 32);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::RaceCountDown));
        assert_eq!(host.requests.last(), Some(&(SOUND_EFFECT, WIPE_SOUND, SOUND_MIDDLE, 0)));
        scene.race_count_down();
        assert_eq!(scene.race.frames_left, 31);
        scene.race.frames_left = 1;
        scene.race_count_down();
        assert!(scene.over);
    }
}
