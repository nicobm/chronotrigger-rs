//! `flight_parts.c`: the later parts of the ending flight: the moon, the
//! clouds, the stars, the planet and the staff roll.

use crate::data::tables::scenes::{
    CLOUD_COLOURS, CLOUD_COLUMNS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS,
    FUTURE_COLOURS, FUTURE_MAP_CELLS, MOON_CELLS, STAR_TILES, SceneCoreTables,
    SceneFlightTables, SceneFutureTables, SceneScript, SceneStaffTables,
};
use crate::scene::colours::{copy_colours, send_colours};
use crate::scene::video::{
    SCENE_MAP_HEIGHT, SCENE_MAP_WIDTH, SCENE_PLANE_CELLS, SceneVideo,
};
use crate::scene::{
    FLIGHT_BOX, FlightPlane, SCENE_FLIGHT_THIRD, SceneState, VIEW_OBJECT,
};
use crate::system::game::PlayTime;
use crate::system::window_wipe::RandomState;
use crate::video::picture::{
    Cell, GROUND_ENDS, LAYER_1, LAYER_2, Picture, SHOW_1, SHOW_2, SHOW_BACKDROP, SHOW_SPRITES,
    VideoResources,
};
use crate::video::view::View;

const PLANET_COLOURS_FIRST: usize = 16;
const STAR_TILE: u32 = 0x60;
const STAR_COLOURS_FIRST: usize = 144;

fn upto<T>(values: &[T], count: usize) -> &[T] {
    &values[..count.min(values.len())]
}

fn upto_u32<T>(values: &[T], count: u32) -> &[T] {
    upto(values, usize::try_from(count).unwrap_or(usize::MAX))
}

#[allow(clippy::too_many_arguments)]
fn lay_clouds(
    video: &SceneVideo,
    resources: &mut VideoResources,
    picture: &mut Picture,
    layer: usize,
    cells: &[Cell],
    columns: usize,
    rows: usize,
    first: u16,
) {
    let Some(map) = video.maps.get(layer).copied() else {
        return;
    };
    resources.map_fill(
        map,
        0,
        0,
        SCENE_MAP_WIDTH as u32,
        SCENE_MAP_HEIGHT as u32,
        Cell::default(),
    );
    for row in 0..rows {
        for column in 0..usize::from(SCENE_MAP_WIDTH) {
            let Some(mut cell) = cells
                .get(row * columns + column % columns.max(1))
                .copied()
            else {
                continue;
            };
            cell.tile = cell.tile.wrapping_add(first);
            if let Some(slot) = resources.map_at(map, column as u32, row as u32) {
                *slot = cell;
            }
        }
        resources.map_changed(map, row as u32, 1);
    }
    video.layer_shows(picture, layer, video.tiles);
}

fn lay_both_clouds(
    video: &SceneVideo,
    resources: &mut VideoResources,
    picture: &mut Picture,
    tables: &SceneFlightTables,
    view: &View,
) {
    resources.tiles_write(
        video.tiles,
        0,
        upto_u32(&tables.cloud_tiles, tables.cloud_tile_count),
    );
    if view.margin == 0 {
        lay_clouds(
            video,
            resources,
            picture,
            LAYER_1,
            &tables.cloud_map,
            CLOUD_COLUMNS,
            CLOUD_ROWS,
            0,
        );
        lay_clouds(
            video,
            resources,
            picture,
            LAYER_2,
            &tables.cloud_far_map,
            CLOUD_COLUMNS,
            CLOUD_FAR_ROWS,
            0,
        );
        return;
    }
    let first = tables.cloud_tile_count as u16;
    let second = first.wrapping_add(tables.cloud_wide_tile_count as u16);
    resources.tiles_write(
        video.tiles,
        u32::from(first),
        upto_u32(&tables.cloud_wide_tiles, tables.cloud_wide_tile_count),
    );
    resources.tiles_write(
        video.tiles,
        u32::from(second),
        upto_u32(
            &tables.cloud_wide_far_tiles,
            tables.cloud_wide_far_tile_count,
        ),
    );
    lay_clouds(
        video,
        resources,
        picture,
        LAYER_1,
        &tables.cloud_wide_map,
        CLOUD_WIDE_COLUMNS,
        CLOUD_ROWS,
        first,
    );
    lay_clouds(
        video,
        resources,
        picture,
        LAYER_2,
        &tables.cloud_wide_far_map,
        CLOUD_WIDE_COLUMNS,
        CLOUD_FAR_ROWS,
        second,
    );
}

fn set_text_colours(screen: &mut [u16; 256]) {
    const COLOURS: [u16; 4] = [0x0000, 0x77BD, 0x4631, 0x1CE7];
    for (index, colour) in COLOURS.into_iter().enumerate() {
        if let Some(slot) = screen.get_mut(index) {
            *slot = colour;
        }
    }
}

impl SceneState {
    /// `SceneFlightPartGround`: the part with the moon.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_part_ground(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneFlightTables,
        view: &View,
    ) {
        self.no_tasks();
        self.flight_view_off(picture);
        self.flight.plane = FlightPlane::Moon;
        self.flight.large = false;
        let plane_tile_count = resources
            .tile_set(video.plane_tiles)
            .map_or(0, |set| set.count);
        resources.tiles_clear(video.plane_tiles, 0, plane_tile_count);
        resources.tiles_write(
            video.plane_tiles,
            0,
            upto_u32(&tables.moon_tiles, tables.moon_tile_count),
        );
        resources.map_fill(
            video.plane_map,
            0,
            0,
            SCENE_PLANE_CELLS as u32,
            SCENE_PLANE_CELLS as u32,
            Cell::default(),
        );
        for row in 0..MOON_CELLS {
            for column in 0..MOON_CELLS {
                let at = row * MOON_CELLS + column;
                let tile = u16::from(tables.moon_map.get(at).copied().unwrap_or(0));
                if let Some(slot) = resources.map_at(video.plane_map, column as u32, row as u32) {
                    *slot = Cell {
                        tile,
                        ..Cell::default()
                    };
                }
            }
            resources.map_changed(video.plane_map, row as u32, 1);
        }
        lay_both_clouds(video, resources, picture, tables, view);
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .take(CLOUD_COLOURS.min(256))
        {
            *slot = tables.cloud_colours.get(index).copied().unwrap_or(0);
        }
        copy_colours(screen, shown);
        send_colours(shown, picture);

        video.plane_shows(picture, GROUND_ENDS);
        self.flight.lines |= FLIGHT_BOX;
        picture.main = SHOW_1 | SHOW_SPRITES;
        picture.sub = SHOW_SPRITES;
        picture.window_main = SHOW_SPRITES;
        picture.math_with_sub = true;
        picture.math_layers = SHOW_1 | SHOW_BACKDROP;
    }

    /// `SceneFlightPartHorizon`: the moon sinks behind the clouds.
    pub fn flight_part_horizon(&mut self, picture: &mut Picture) {
        self.no_tasks();
        self.flight_view_off(picture);
        picture.mode = 1;
        picture.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
        picture.sub = 0;
        picture.math_layers = 0;
    }

    /// `SceneFlightPartStars`: the part among the stars.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_part_stars(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneStaffTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        self.no_tasks();
        self.flight_view_off(picture);
        self.stars_scatter(random, time);
        resources.tiles_write(
            video.sprite_tiles,
            STAR_TILE,
            upto(&tables.star_tiles, STAR_TILES),
        );
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(STAR_COLOURS_FIRST)
            .take(16)
        {
            *slot = tables
                .star_colours
                .get(index - STAR_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        copy_colours(screen, shown);
    }

    /// `SceneFlightPartTurning`: the part in which the planet comes nearer.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_part_turning(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        future: &SceneFutureTables,
    ) {
        self.no_tasks();
        self.flight_view_off(picture);
        self.flight.plane = FlightPlane::Planet;
        resources.tiles_write(
            video.fine_tiles,
            0,
            upto_u32(&future.future_tiles, future.future_tile_count),
        );
        resources.map_fill(
            video.maps[LAYER_1],
            0,
            0,
            SCENE_MAP_WIDTH as u32,
            SCENE_MAP_HEIGHT as u32,
            Cell::default(),
        );
        video.map_put(
            resources,
            video.maps[LAYER_1],
            0,
            0,
            FUTURE_MAP_CELLS as u32,
            FUTURE_MAP_CELLS as u32,
            &future.future_map,
        );
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(PLANET_COLOURS_FIRST)
            .take(FUTURE_COLOURS.min(256 - PLANET_COLOURS_FIRST))
        {
            *slot = future
                .future_colours
                .get(index - PLANET_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        set_text_colours(screen);
        copy_colours(screen, shown);
        send_colours(shown, picture);

        video.plane_shows(picture, GROUND_ENDS);
        picture.main = SHOW_1;
        picture.sub = SHOW_SPRITES;
        picture.math_with_sub = true;
    }

    /// `SceneFlightPartRoll`: gets the staff roll ready.
    pub fn flight_part_roll(&mut self, core: &SceneCoreTables) {
        self.frame_tasks(&[]);
        if self.flight.scene == SCENE_FLIGHT_THIRD {
            self.script_start(
                VIEW_OBJECT,
                SceneScript::FlightLast,
                &core.scene_script_starts,
            );
        }
    }

    /// `RollStartInFlight`: the full staff roll begins on the second layer.
    pub fn roll_start_in_flight(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        tables: &SceneStaffTables,
    ) {
        self.roll_begin(video, resources, picture, tables, true);
        picture.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
        picture.sub = 0;
        self.end_task();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        CLOUD_COLOURS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS, FALLING_STAR_PARTS,
        FIREWORK_TILES, FLIGHT_DAY_CELLS, FLIGHT_DAY_COLOURS, FLIGHT_DAY_LIGHTS,
        FLIGHT_LAND_TILES, FLIGHT_NIGHT_CELLS, FLIGHT_NIGHT_COLOURS, FLIGHT_NIGHT_ROWS,
        FLIGHT_SPRITE_COLOURS, FLIGHT_MORE_COLOURS, FLYER_COLOURS, FLYER_TILES,
        FUTURE_GOAL_COLOURS, FUTURE_LETTER_COLOURS, LAST_WORDS_PARTS, LAST_WORDS_ROWS,
        LETTER_PICTURES, READY_PICTURES, ROLL_COLUMNS, ROLL_LETTERS, SCENE_DIGITS, SCENE_SCRIPTS,
        ScenePart, TURN,
    };
    use crate::scene::flight_view::FlightVideoState;
    use crate::scene::staff_roll::RollState;
    use crate::data::tables::scenes::{ReadySize, RollText};
    use crate::video::picture::{Tile, VideoResources};

    fn flight_tables() -> SceneFlightTables {
        SceneFlightTables {
            flight_land_tiles: vec![Tile::default(); FLIGHT_LAND_TILES],
            flight_night_map: vec![0; FLIGHT_NIGHT_CELLS * FLIGHT_NIGHT_ROWS],
            flight_day_map: vec![0; FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS],
            flight_night_colours: vec![0; FLIGHT_NIGHT_COLOURS],
            flight_day_colours: vec![[0; FLIGHT_DAY_COLOURS]; FLIGHT_DAY_LIGHTS],
            flight_sprite_colours: vec![0; FLIGHT_SPRITE_COLOURS],
            flight_more_colours: vec![0; FLIGHT_MORE_COLOURS],
            firework_tiles: vec![Tile::default(); FIREWORK_TILES],
            firework_steps: Vec::new(),
            firework_motions: Vec::new(),
            firework_parts: Vec::new(),
            firework_parts_starts: Vec::new(),
            ready_tiles: Vec::new(),
            ready_tile_starts: Vec::new(),
            ready_sizes: vec![ReadySize::default(); READY_PICTURES],
            ready_parts: Vec::new(),
            ready_parts_starts: Vec::new(),
            flyer_tiles: vec![Tile::default(); FLYER_TILES],
            flyer_colours: vec![0; FLYER_COLOURS],
            moon_tiles: vec![Tile::default(); 4],
            moon_tile_count: 4,
            moon_map: vec![0; MOON_CELLS * MOON_CELLS],
            cloud_tiles: vec![Tile::default(); 4],
            cloud_tile_count: 4,
            cloud_map: vec![Cell::default(); CLOUD_COLUMNS * CLOUD_ROWS],
            cloud_far_map: vec![Cell::default(); CLOUD_COLUMNS * CLOUD_FAR_ROWS],
            cloud_colours: vec![0x1111; CLOUD_COLOURS],
            cloud_wide_tiles: vec![Tile::default(); 4],
            cloud_wide_tile_count: 4,
            cloud_wide_far_tiles: vec![Tile::default(); 4],
            cloud_wide_far_tile_count: 4,
            cloud_wide_map: vec![Cell::default(); CLOUD_WIDE_COLUMNS * CLOUD_ROWS],
            cloud_wide_far_map: vec![Cell::default(); CLOUD_WIDE_COLUMNS * CLOUD_FAR_ROWS],
            star_dust_tiles: vec![Tile::default(); 16],
            star_dust_colours: vec![0; 16],
            falling_star_colours: vec![0; 16],
            falling_star: vec![ScenePart::default(); FALLING_STAR_PARTS],
            flight_names: Vec::new(),
            flight_names_size: 0,
        }
    }

    fn future_tables() -> SceneFutureTables {
        SceneFutureTables {
            scene_letter_pictures: vec![Tile::default(); LETTER_PICTURES],
            future_light_tiles: Vec::new(),
            future_light_tile_count: 0,
            future_tiles: vec![Tile::default(); 4],
            future_tile_count: 4,
            future_map: vec![Cell::default(); FUTURE_MAP_CELLS * FUTURE_MAP_CELLS],
            future_colours: vec![0x2222; FUTURE_COLOURS],
            future_goals: vec![[0; FUTURE_GOAL_COLOURS]; 2],
            future_letter_colours: vec![0; FUTURE_LETTER_COLOURS],
            future_light: Vec::new(),
            future_text: Vec::new(),
        }
    }

    fn staff_tables() -> SceneStaffTables {
        SceneStaffTables {
            roll_letters: vec![Tile::default(); ROLL_LETTERS],
            page_letters: vec![Tile::default(); 48],
            roll_short: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 1],
                count: 1,
            },
            roll_long: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 1],
                count: 1,
            },
            page_names: Vec::new(),
            page_names_starts: vec![0; 6],
            page_duties: Vec::new(),
            page_duties_starts: vec![0; 6],
            star_tiles: vec![Tile::default(); STAR_TILES],
            star_colours: vec![0x3333; 16],
            last_words_tiles: vec![Tile::default(); 80],
            last_words_map: vec![Cell::default(); LAST_WORDS_ROWS * 32],
            last_words_colours: vec![0; 16],
            last_words_parts: vec![ScenePart::default(); LAST_WORDS_PARTS],
        }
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

    #[test]
    fn moon_part_lays_clouds_colours_and_lines() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = flight_tables();
        let view = View::default();
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        scene.flight_part_ground(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &view,
        );
        assert_eq!(scene.flight.plane, FlightPlane::Moon);
        assert!(!scene.flight.large);
        assert!(scene.flight.lines & FLIGHT_BOX != 0);
        assert_eq!(picture.mode, 3);
        assert_eq!(picture.ground.outside, GROUND_ENDS);
        assert_eq!(picture.sprite_tiles, Some(video.sprite_tiles));
        assert_eq!(picture.main, SHOW_1 | SHOW_SPRITES);
        assert_eq!(picture.window_main, SHOW_SPRITES);
        assert_eq!(picture.math_layers, SHOW_1 | SHOW_BACKDROP);
        assert_eq!(screen[0], 0x1111);
        assert_eq!(picture.colours[0], 0x1111);
        assert_eq!(picture.layer[LAYER_1].tiles, Some(video.tiles));
        assert_eq!(picture.layer[LAYER_2].tiles, Some(video.tiles));
        assert!(scene.tasks.frame.iter().all(Option::is_none));
        assert!(scene.tasks.blank.iter().all(Option::is_none));
        let _ = (&mut shown, &mut screen);
    }

    #[test]
    fn stars_turning_and_roll_start_work() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let future = future_tables();
        let staff = staff_tables();
        let core = core();
        let mut picture = Picture::new();
        let mut scene = SceneState {
            flight: crate::scene::FlightState {
                scene: SCENE_FLIGHT_THIRD,
                ..crate::scene::FlightState::default()
            },
            ..SceneState::default()
        };
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut random = RandomState::default();
        let time = PlayTime::default();
        scene.flight_part_stars(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &staff,
            &mut random,
            &time,
        );
        assert_eq!(screen[STAR_COLOURS_FIRST], 0x3333);
        assert_eq!(shown[STAR_COLOURS_FIRST], 0x3333);
        scene.flight_part_turning(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &future,
        );
        assert_eq!(scene.flight.plane, FlightPlane::Planet);
        assert_eq!(screen[PLANET_COLOURS_FIRST], 0x2222);
        assert_eq!(screen[0], 0x0000);
        assert_eq!(picture.colours[0], 0x0000);
        assert_eq!(picture.main, SHOW_1);
        scene.flight_part_horizon(&mut picture);
        assert_eq!(picture.mode, 1);
        assert_eq!(picture.sub, 0);
        assert_eq!(picture.math_layers, 0);

        scene.tasks.frame[0] = Some(SceneRoutine::RollStep);
        scene.objects[VIEW_OBJECT].at = 0;
        scene.flight_part_roll(&core);
        assert!(scene.tasks.frame.iter().all(Option::is_none));
        scene.roll_start_in_flight(&video, &mut resources, &mut picture, &staff);
        assert_eq!(scene.roll.layer, LAYER_2 as u8);
        assert_eq!(picture.main, SHOW_1 | SHOW_2 | SHOW_SPRITES);
        assert_eq!(picture.sub, 0);
        let _ = (RollState::default(), FlightVideoState::default());
    }
}
