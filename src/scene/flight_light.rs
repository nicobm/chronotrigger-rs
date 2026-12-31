//! `flight_light.c`: the last picture of the ending flight: a falling star,
//! its beam, the dust and the last words.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    FALLING_STAR_PARTS, LAST_WORDS_FIRST_TILE, LAST_WORDS_PARTS, LAST_WORDS_TILES,
    STAR_DUST_CELLS, SceneCommandKind, SceneCoreTables, SceneFlightTables, SceneStaffTables,
};
use crate::scene::colours::copy_colours;
use crate::scene::flight_view::{flight_across, flight_down};
use crate::scene::video::{SCENE_MAP_HEIGHT, SCENE_MAP_WIDTH, SceneVideo};
use crate::scene::{FLIGHT_LAST_WORDS_TILE, SceneState, VIEW_OBJECT};
use crate::system::window_shapes::{WindowCorner, window_four_corners};
use crate::video::lines::LINE_FIXED;
use crate::video::picture::{
    Cell, LAYER_2, Picture, SHOW_1, SHOW_2, SHOW_BACKDROP, SHOW_SPRITES, VideoResources, Window,
    WINDOW_WIN1, WINDOW_WIN1_INVERT,
};
use crate::video::view::View;

const LIGHT_WINDOW: usize = 0;
const DUST_TILE: u16 = 0x80;
const WORDS_COLOURS_FIRST: usize = 224;
const STAR_COLOURS_FIRST: usize = 240;
const COLOURS: usize = 16;
const START_X: i16 = 0xE0;
const START_Y: i16 = 0x80;
const THROUGH: i16 = 0x390;
const VIEW_SCROLL_Y: usize = 2;

/// The light window's corners, the falling star and the sinking dust.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlightLightState {
    pub point_x: i16,
    pub star: i16,
    pub left_lower: i16,
    pub right_lower: i16,
    pub right_upper: i16,
    pub dust_y: f32,
}

fn upto<T>(values: &[T], count: usize) -> &[T] {
    &values[..count.min(values.len())]
}

fn lay_dust(
    video: &SceneVideo,
    resources: &mut VideoResources,
    view: &View,
) {
    const CELLS: u32 = (STAR_DUST_CELLS * STAR_DUST_CELLS) as u32;
    let mut chance = 0u32;
    let Some(map) = video.maps.get(LAYER_2).copied() else {
        return;
    };
    resources.map_fill(
        map,
        0,
        0,
        u32::from(SCENE_MAP_WIDTH),
        u32::from(SCENE_MAP_HEIGHT),
        Cell::default(),
    );
    for row in 0..u32::from(SCENE_MAP_HEIGHT) {
        for column in 0..u32::from(SCENE_MAP_WIDTH) {
            let mut cell = row % STAR_DUST_CELLS as u32 * STAR_DUST_CELLS as u32
                + column % STAR_DUST_CELLS as u32;
            if view.margin > 0 {
                chance = chance.wrapping_mul(1_103_515_245).wrapping_add(12345);
                cell = (chance >> 16) % CELLS;
            }
            if let Some(slot) = resources.map_at(map, column, row) {
                *slot = Cell {
                    tile: DUST_TILE.wrapping_add(cell as u16),
                    ..Cell::default()
                };
            }
        }
        resources.map_changed(map, row, 1);
    }
}

fn sink(height: &mut i16, step: i16) {
    if *height < THROUGH {
        *height = height.wrapping_add(step);
    }
}

fn line_of(height: i16, below: i32, picture: &Picture, view: &View) -> f32 {
    flight_down(f32::from(height) / 4.0 + below as f32, picture, view)
}

fn lrintf(value: f32) -> i32 {
    value.round_ties_even() as i32
}

impl SceneState {
    /// `SceneFlightPartLight`: gets the last part ready: art, colours and the
    /// light window's corners.
    #[allow(clippy::too_many_arguments)]
    pub fn flight_part_light(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        flight: &SceneFlightTables,
        staff: &SceneStaffTables,
        view: &View,
    ) {
        resources.tiles_write(
            video.sprite_tiles,
            u32::from(FLIGHT_LAST_WORDS_TILE),
            upto(&staff.last_words_tiles, LAST_WORDS_TILES),
        );
        resources.tiles_write(
            video.tiles,
            u32::from(DUST_TILE),
            upto(
                &flight.star_dust_tiles,
                STAR_DUST_CELLS * STAR_DUST_CELLS,
            ),
        );
        lay_dust(video, resources, view);
        for (index, slot) in screen
            .iter_mut()
            .enumerate()
            .skip(STAR_COLOURS_FIRST)
            .take(COLOURS)
        {
            *slot = flight
                .falling_star_colours
                .get(index - STAR_COLOURS_FIRST)
                .copied()
                .unwrap_or(0);
        }
        for (index, slot) in screen.iter_mut().enumerate().take(COLOURS) {
            *slot = flight
                .star_dust_colours
                .get(index)
                .copied()
                .unwrap_or(0);
        }
        copy_colours(screen, shown);
        for slot in shown
            .iter_mut()
            .skip(WORDS_COLOURS_FIRST)
            .take(COLOURS)
        {
            *slot = 0;
        }
        self.flight_light = FlightLightState {
            point_x: START_X,
            star: START_Y,
            left_lower: START_Y,
            right_lower: START_Y,
            right_upper: START_Y,
            dust_y: f32::from(self.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_Y]),
        };
        self.flight.light_opens = true;
    }

    /// `SceneFlightShowLight`: from now on the dust and the sprites are added
    /// to the picture, the dust only in the light.
    pub fn flight_show_light(&mut self, video: &SceneVideo, picture: &mut Picture) {
        picture.lines_off(LINE_FIXED);
        picture.fixed_colour = 0;
        video.layer_shows(picture, LAYER_2, video.tiles);
        if let Some(layer) = picture.layer.get_mut(LAYER_2) {
            layer.scroll_x = 0;
        }
        picture.main = SHOW_1;
        picture.sub = SHOW_2 | SHOW_SPRITES;
        if let Some(slot) = picture.window_use.get_mut(LAYER_2) {
            *slot = WINDOW_WIN1 | WINDOW_WIN1_INVERT;
        }
        picture.window_main = 0;
        picture.window_sub = SHOW_2;
        picture.math_with_sub = true;
        picture.math_subtract = false;
        picture.math_layers = SHOW_1 | SHOW_BACKDROP;
        self.remove_frame_task(SceneRoutine::RollStep);
        self.remove_blank_task(SceneRoutine::RollUploadLine);
        self.end_task();
    }

    /// `SceneFlightShowScroll`: shows the dust as far as it has sunk.
    pub fn flight_show_scroll(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        const PARTS: f32 = 256.0;
        let whole = self.flight_light.dust_y.floor();
        if let Some(layer) = picture.layer.get_mut(LAYER_2) {
            layer.scroll_y = whole as i32 as i16;
            layer.scroll_y_part = ((self.flight_light.dust_y - whole) * PARTS) as u8;
        }
        self.flight_show_ground(video, picture, view);
    }

    /// `SceneFlightDrawStanding`: draws the last words.
    pub fn flight_draw_standing(&mut self, tables: &SceneStaffTables) {
        const X: i32 = 0x3C;
        const Y: i32 = 0x90;
        let offset = FLIGHT_LAST_WORDS_TILE.wrapping_sub(LAST_WORDS_FIRST_TILE as u16);
        for part in tables.last_words_parts.iter().take(LAST_WORDS_PARTS) {
            let mut part = *part;
            part.tile = part.tile.wrapping_add(offset);
            self.draw_part(&part, X, Y);
        }
    }

    fn flight_draw_star(&mut self, tables: &SceneFlightTables, x: f32, y: f32) {
        const TAIL: i32 = 0x0C;
        let offset = FLIGHT_LAST_WORDS_TILE.wrapping_sub(LAST_WORDS_FIRST_TILE as u16);
        let x = lrintf(x) - TAIL;
        let y = lrintf(y);
        for part in tables.falling_star.iter().take(FALLING_STAR_PARTS) {
            let mut part = *part;
            part.tile = part.tile.wrapping_add(offset);
            self.draw_part(&part, x, y);
        }
    }

    /// `SceneFlightOpenLight`: opens the light: the star runs in, draws a
    /// beam, and the beam sinks out of the picture.
    pub fn flight_open_light(
        &mut self,
        picture: &mut Picture,
        view: &View,
        tables: &SceneFlightTables,
    ) {
        const STAR_ACROSS: i16 = 2;
        const STAR_DOWN: i16 = 4;
        const SLOW: i16 = 1;
        const FAST: i16 = 3;
        const UPPER_LEFT: i32 = 8;
        const LOWER_LEFT: i32 = 9;
        let light = self.flight_light;
        let right = picture.last_column(view) as f32;
        let left = flight_across(f32::from(light.point_x), picture, view);
        let corners = [
            WindowCorner {
                x: left,
                y: line_of(light.star, UPPER_LEFT, picture, view),
            },
            WindowCorner {
                x: left,
                y: line_of(light.left_lower, LOWER_LEFT, picture, view),
            },
            WindowCorner {
                x: right,
                y: line_of(light.right_lower, 0, picture, view),
            },
            WindowCorner {
                x: right,
                y: line_of(light.right_upper, 0, picture, view),
            },
        ];
        window_four_corners(picture, LIGHT_WINDOW, &corners);
        let mut light = light;
        if light.point_x != 0 {
            self.flight_draw_star(
                tables,
                left,
                line_of(light.star, 0, picture, view),
            );
            light.point_x = light.point_x.wrapping_sub(STAR_ACROSS);
            light.star = light.star.wrapping_add(STAR_DOWN);
            light.left_lower = light.star;
        } else {
            sink(&mut light.star, SLOW);
            sink(&mut light.left_lower, FAST);
        }
        if light.right_upper >= THROUGH {
            picture.window_edges_off(LIGHT_WINDOW);
            if let Some(window) = picture.window.first_mut() {
                *window = Window { left: 1, right: 0 };
            }
            self.flight_light = light;
            self.end_task();
            return;
        }
        sink(&mut light.right_upper, SLOW);
        sink(&mut light.right_lower, FAST);
        light.dust_y -= 0.5;
        self.flight_light = light;
    }

    /// `FlightIsOver`: the flight's script has come to its last command.
    #[must_use]
    pub fn flight_is_over(&self, core: &SceneCoreTables) -> bool {
        let at = self.objects[VIEW_OBJECT].at;
        let Some(command) = core.scene_scripts.get(usize::from(at)) else {
            return false;
        };
        self.flight.light_opens
            && SceneCommandKind::from_u8(command.does) == Some(SceneCommandKind::GoOnNextFrame)
            && command.to == at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        CLOUD_COLOURS, CLOUD_COLUMNS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS,
        FIREWORK_LAST, FIREWORK_TILES, FLIGHT_DAY_CELLS, FLIGHT_DAY_COLOURS, FLIGHT_DAY_LIGHTS,
        FLIGHT_LAND_TILES, FLIGHT_NIGHT_CELLS, FLIGHT_NIGHT_COLOURS, FLIGHT_NIGHT_ROWS,
        FLIGHT_SPRITE_COLOURS, FLIGHT_MORE_COLOURS, FLYER_COLOURS, FLYER_TILES, MOON_CELLS,
        READY_PICTURES, ROLL_COLUMNS, ROLL_LETTERS, SCENE_DIGITS, SCENE_SCRIPTS, SceneCommand,
        ScenePart, TURN,
    };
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
            firework_motions: vec![0; FIREWORK_LAST + 2],
            firework_parts: Vec::new(),
            firework_parts_starts: Vec::new(),
            ready_tiles: Vec::new(),
            ready_tile_starts: Vec::new(),
            ready_sizes: vec![ReadySize::default(); READY_PICTURES],
            ready_parts: Vec::new(),
            ready_parts_starts: Vec::new(),
            flyer_tiles: vec![Tile::default(); FLYER_TILES],
            flyer_colours: vec![0; FLYER_COLOURS],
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
            star_dust_colours: vec![0x1111; 16],
            falling_star_colours: vec![0x2222; 16],
            falling_star: vec![ScenePart::default(); FALLING_STAR_PARTS],
            flight_names: Vec::new(),
            flight_names_size: 0,
        }
    }

    fn staff_tables() -> SceneStaffTables {
        SceneStaffTables {
            roll_letters: vec![Tile::default(); ROLL_LETTERS],
            page_letters: vec![Tile::default(); 48],
            roll_short: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 0],
                count: 0,
            },
            roll_long: RollText {
                lines: vec![[0; ROLL_COLUMNS]; 0],
                count: 0,
            },
            page_names: Vec::new(),
            page_names_starts: vec![0; 6],
            page_duties: Vec::new(),
            page_duties_starts: vec![0; 6],
            star_tiles: Vec::new(),
            star_colours: Vec::new(),
            last_words_tiles: vec![Tile::default(); LAST_WORDS_TILES],
            last_words_map: Vec::new(),
            last_words_colours: Vec::new(),
            last_words_parts: vec![ScenePart::default(); LAST_WORDS_PARTS],
        }
    }

    fn core() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: vec![SceneCommand::default()],
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    #[test]
    fn part_light_lays_dust_words_and_starts_at_the_right() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let flight = flight_tables();
        let staff = staff_tables();
        let view = View::default();
        let mut scene = SceneState::default();
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = 7;
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        scene.flight_part_light(
            &video,
            &mut resources,
            &mut screen,
            &mut shown,
            &flight,
            &staff,
            &view,
        );
        assert!(scene.flight.light_opens);
        assert_eq!(scene.flight_light.point_x, 0xE0);
        assert_eq!(scene.flight_light.star, 0x80);
        assert_eq!(scene.flight_light.dust_y, 7.0);
        assert_eq!(screen[0], 0x1111);
        assert_eq!(screen[STAR_COLOURS_FIRST], 0x2222);
        assert_eq!(shown[WORDS_COLOURS_FIRST], 0);
        let map = video.maps[LAYER_2];
        assert_eq!(
            resources.map_cell(map, 0, 0).map(|cell| cell.tile),
            Some(DUST_TILE)
        );
        let sprites = resources.tile_set(video.sprite_tiles).expect("sprite tiles");
        assert_eq!(
            sprites.tiles[FLIGHT_LAST_WORDS_TILE as usize].dots,
            Tile::default().dots
        );
    }

    #[test]
    fn light_opens_sinks_closes_and_draws_words_and_star() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let flight = flight_tables();
        let staff = staff_tables();
        let view = View::default();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let mut scene = SceneState {
            flight: crate::scene::FlightState {
                light_opens: true,
                ..crate::scene::FlightState::default()
            },
            flight_light: FlightLightState {
                point_x: 0xE0,
                star: 0x80,
                left_lower: 0x80,
                right_lower: 0x80,
                right_upper: 0x80,
                dust_y: 7.5,
            },
            ..SceneState::default()
        };
        scene.tasks.running = 0;
        scene.tasks.blank_runs = true;
        scene.flight_show_light(&video, &mut picture);
        assert_eq!(picture.main, SHOW_1);
        assert_eq!(picture.sub, SHOW_2 | SHOW_SPRITES);
        assert_eq!(picture.math_layers, SHOW_1 | SHOW_BACKDROP);
        assert!(!picture.math_subtract);
        scene.flight_show_scroll(&video, &mut picture, &view);
        assert_eq!(picture.layer[LAYER_2].scroll_y, 7);
        assert_eq!(picture.layer[LAYER_2].scroll_y_part, 128);

        scene.flight_light.point_x = 2;
        scene.flight_open_light(&mut picture, &view, &flight);
        assert_eq!(scene.flight_light.point_x, 0);
        assert_eq!(scene.flight_light.star, 0x84);
        assert_eq!(scene.sprites.drawn_count, FALLING_STAR_PARTS);
        assert_eq!(scene.flight_light.dust_y, 7.0);
        scene.sprites_clear();
        scene.flight_light.point_x = 0;
        scene.flight_light.right_upper = THROUGH;
        scene.flight_light.right_lower = THROUGH - 2;
        scene.flight_light.star = THROUGH - 2;
        scene.flight_light.left_lower = THROUGH - 2;
        scene.tasks.blank_runs = true;
        scene.flight_open_light(&mut picture, &view, &flight);
        assert_eq!(picture.window[0].left, 1);
        assert_eq!(picture.window[0].right, 0);

        scene.flight_draw_standing(&staff);
        assert!(scene.sprites.drawn_count >= LAST_WORDS_PARTS);
    }

    #[test]
    fn flight_is_over_follows_the_script_command() {
        let mut scene = SceneState {
            flight: crate::scene::FlightState {
                light_opens: true,
                ..crate::scene::FlightState::default()
            },
            ..SceneState::default()
        };
        scene.objects[VIEW_OBJECT].at = 0;
        let mut core = core();
        core.scene_scripts[0] = SceneCommand {
            does: SceneCommandKind::GoOnNextFrame as u8,
            to: 0,
            ..SceneCommand::default()
        };
        assert!(scene.flight_is_over(&core));
        core.scene_scripts[0].to = 1;
        assert!(!scene.flight_is_over(&core));
        scene.flight.light_opens = false;
        core.scene_scripts[0].to = 0;
        assert!(!scene.flight_is_over(&core));
    }
}
