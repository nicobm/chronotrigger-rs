//! `flight_view.c`: the ending flight's land, island, moon, planet and
//! horizon colours.

use crate::data::tables::scenes::{
    FLIGHT_DAY_CELLS, FLIGHT_DAY_COLOURS, SceneFlightTables,
};
use crate::scene::ground::{scene_cosine_fine, scene_ground_edge_straight, scene_ground_turned, scene_sine_fine};
use crate::scene::video::SceneVideo;
use crate::scene::{
    ColourGoal, FlightBox, FlightPlane, SceneEye, SceneGround, SceneState, VIEW_OBJECT,
};
use crate::video::lines::{
    LINE_BLEND_LAYERS, LINE_FIXED, LINE_SUBTRACT, LineSet, LINES_FIRST, LINES_LAST,
};
use crate::video::picture::{
    GROUND_ENDS, GROUND_REPEATS, GROUND_TILE_0, LAYER_1, LAYER_2, Picture, SHOW_1, SHOW_2,
    SHOW_SPRITES, TileMapId, VideoResources, WindowEdge, WindowRow,
};
use crate::video::view::View;

const BOX_WINDOW: usize = 0;
const HALF_SCREEN: i32 = 0x80;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_CENTRE_X: usize = 3;
const VIEW_CENTRE_Y: usize = 4;
const VIEW_ANGLE: usize = 5;
const VIEW_HORIZON: usize = 6;
const VIEW_BACKDROP: usize = 7;
const VIEW_NEARNESS: usize = 8;
const MOVING_FLYER_REACH: usize = 6;
const MOVING_FLYER_RADIUS: usize = 8;
const FLIGHT_FOG: u8 = 0x40;

/// The flight's own land map and whether its day cells are laid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlightVideoState {
    pub land_map: Option<TileMapId>,
    pub land_is_laid: bool,
}

fn line_index(row: i32) -> Option<usize> {
    usize::try_from(row - LINES_FIRST).ok()
}

/// `FlightAcross`: places on the console's screen, on the window's.
#[must_use]
pub fn flight_across(x: f32, picture: &Picture, view: &View) -> f32 {
    let middle = crate::video::picture::SCREEN_WIDTH as f32 / 2.0;
    middle
        + (x - middle)
            * (picture.last_column(view) + 1 - picture.first_column(view)) as f32
            / crate::video::picture::SCREEN_WIDTH as f32
}

/// `FlightDown`: places on the console's screen, on the window's.
#[must_use]
pub fn flight_down(y: f32, picture: &Picture, view: &View) -> f32 {
    let first = picture.first_line(view) as f32;
    let end = (picture.last_line(view) + 1) as f32;
    first + y * (end - first) / crate::video::picture::SCREEN_LINES as f32
}

fn show_box(picture: &mut Picture, flight_box: FlightBox, box_shows: bool, sky_end: i32) {
    let rows = picture.window_rows(BOX_WINDOW);
    let inside = WindowEdge {
        left: flight_box.x.floor(),
        right: (flight_box.x + flight_box.wide).ceil(),
    };
    let first = flight_box.y.floor() as i32;
    let end = (flight_box.y + flight_box.high).ceil() as i32;
    for line in LINES_FIRST..=LINES_LAST {
        let edge = if line < sky_end {
            WindowEdge {
                left: crate::video::picture::PICTURE_LEFT as f32,
                right: crate::video::picture::PICTURE_RIGHT as f32,
            }
        } else if box_shows && line >= first && line < end {
            inside
        } else {
            WindowEdge::default()
        };
        if let Some(index) = line_index(line)
            && let Some(row) = rows.get_mut(index)
        {
            *row = WindowRow {
                upper: edge,
                lower: edge,
            };
        }
    }
}

fn show_fog(lines: u8, large: bool, picture: &mut Picture, view: &View, horizon: i32) {
    const FOG_LINES: i32 = 30;
    const DARKEST: i32 = 14;
    const FOG: u8 = SHOW_1 | SHOW_SPRITES;
    if lines & FLIGHT_FOG == 0 || large {
        picture.lines_off(LINE_FIXED);
        picture.lines_off(LINE_SUBTRACT);
        picture.lines_off(LINE_BLEND_LAYERS);
        return;
    }
    for line in picture.first_line(view)..=picture.last_line(view) {
        let into = line - horizon;
        let fog = (0..FOG_LINES).contains(&into);
        let grey = if fog { DARKEST - into / 2 } else { 0 };
        let fixed = grey | (grey << 5) | (grey << 10);
        picture.lines_tall(LINE_FIXED).set(line, fixed);
        picture.lines_tall(LINE_SUBTRACT).set(line, i32::from(fog));
        picture
            .lines_tall(LINE_BLEND_LAYERS)
            .set(line, i32::from(if fog { FOG } else { SHOW_1 }));
    }
}

impl SceneState {
    /// `FlightViewOff`: nothing is left of a part's ground, lines and window.
    pub fn flight_view_off(&mut self, picture: &mut Picture) {
        picture.ground_off();
        picture.lines_off_all();
        picture.window_edges_off(BOX_WINDOW);
        picture.at_head = false;
        picture.figures.clear();
        picture.window_main = 0;
        picture.window_sub = 0;
        self.flight.box_shows = false;
        self.flight.flyer_shows = false;
    }

    fn flight_lay_land(
        &mut self,
        resources: &mut VideoResources,
        tables: &SceneFlightTables,
    ) -> TileMapId {
        let map = if let Some(map) = self.flight_video.land_map {
            map
        } else {
            let map = resources.add_tile_map(FLIGHT_DAY_CELLS as u16, FLIGHT_DAY_CELLS as u16);
            self.flight_video.land_map = Some(map);
            map
        };
        if !self.flight_video.land_is_laid {
            for row in 0..FLIGHT_DAY_CELLS {
                for column in 0..FLIGHT_DAY_CELLS {
                    let at = row * FLIGHT_DAY_CELLS + column;
                    let tile = u16::from(tables.flight_day_map.get(at).copied().unwrap_or(0));
                    if let Some(slot) = resources.map_at(map, column as u32, row as u32) {
                        *slot = crate::video::picture::Cell {
                            tile,
                            ..crate::video::picture::Cell::default()
                        };
                    }
                }
                resources.map_changed(map, row as u32, 1);
            }
            self.flight_video.land_is_laid = true;
        }
        map
    }

    /// `SceneFlightShowView`: shows the ground as it is seen now, and the
    /// flyer drawn before it.
    pub fn flight_show_view(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        tables: &SceneFlightTables,
        view: &View,
    ) {
        let map = if self.flight.plane == FlightPlane::Day {
            self.flight_lay_land(resources, tables)
        } else {
            video.plane_map
        };
        picture.ground.outside = if self.flight.plane == FlightPlane::Day {
            GROUND_REPEATS
        } else {
            GROUND_TILE_0
        };
        picture.ground.layer = LAYER_1 as u8;
        if self.flight.flyer_shows {
            picture.figures.truncate(1);
        } else {
            picture.figures.clear();
        }
        self.flight.flyer_shows = false;
        let words = self.objects[VIEW_OBJECT].of.words;
        if self.flight.large {
            let eye = SceneEye {
                centre_x: f32::from(words[VIEW_SCROLL_X]) + HALF_SCREEN as f32,
                centre_y: f32::from(words[VIEW_SCROLL_Y]) + HALF_SCREEN as f32,
                scroll_x: f32::from(words[VIEW_SCROLL_X]),
                scroll_y: f32::from(words[VIEW_SCROLL_Y]),
            };
            picture.at_head = false;
            scene_ground_turned(
                video.plane_tiles,
                map,
                &eye,
                f32::from(words[VIEW_ANGLE]),
                words[VIEW_SIZE] as u16 as f32,
                picture,
                view,
            );
        } else {
            let flyer = &self.objects[crate::scene::MOVING_OBJECT].of.words;
            let angle = f32::from(words[VIEW_ANGLE]);
            let reach = f32::from(flyer[MOVING_FLYER_REACH]);
            let eye = SceneEye {
                centre_x: 0.0,
                centre_y: 0.0,
                scroll_x: f32::from(words[VIEW_SCROLL_X]) + reach * scene_sine_fine(angle),
                scroll_y: f32::from(words[VIEW_SCROLL_Y]) + reach * scene_cosine_fine(angle),
            };
            let eye = SceneEye {
                centre_x: eye.scroll_x + HALF_SCREEN as f32,
                centre_y: eye.scroll_y + crate::video::picture::SCREEN_LINES as f32,
                ..eye
            };
            let ground = SceneGround {
                first: words[VIEW_HORIZON],
                end: (picture.last_line(view) + 1) as i16,
                angle,
                length: (i32::from(words[VIEW_SIZE]) & 0xFF) as f32,
                nearness: f32::from(words[VIEW_NEARNESS]) + 1.0,
                step: 1.0,
            };
            picture.at_head = true;
            crate::scene::ground::scene_ground_deep(video.plane_tiles, map, &eye, &ground, picture);
            let is_land = self.flight.plane == FlightPlane::Day;
            if is_land {
                self.flight_lamps_show(
                    &eye,
                    &ground,
                    video,
                    resources,
                    picture,
                    view,
                    &tables.flight_day_map,
                );
            }
        }
        let box_ = self.flight.box_;
        let box_shows = self.flight.box_shows;
        let sky_end = if self.flight.large {
            LINES_FIRST
        } else {
            i32::from(words[VIEW_HORIZON])
        };
        show_box(picture, box_, box_shows, sky_end);
        self.flight.box_shows = false;
        show_fog(
            self.flight.lines,
            self.flight.large,
            picture,
            view,
            i32::from(words[VIEW_HORIZON]),
        );
    }

    /// `SceneFlightFlyOn`: moves the ground on under the flight.
    pub fn flight_fly_on(&mut self) {
        const ROUND: i32 = (FLIGHT_DAY_CELLS * 8) as i32;
        let radius = i32::from(self.objects[crate::scene::MOVING_OBJECT].of.words[MOVING_FLYER_RADIUS]);
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_SCROLL_Y] = ((i32::from(words[VIEW_SCROLL_Y]) + radius) & (ROUND - 1)) as i16;
    }

    /// `SceneFlightShowGround`: shows the moon or the planet, near or far.
    pub fn flight_show_ground(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        let words = self.objects[VIEW_OBJECT].of.words;
        let eye = SceneEye {
            centre_x: f32::from(words[VIEW_CENTRE_X]),
            centre_y: f32::from(words[VIEW_CENTRE_Y]),
            scroll_x: f32::from(words[VIEW_SCROLL_X]),
            scroll_y: f32::from(words[VIEW_SCROLL_Y]),
        };
        let planet = self.flight.plane == FlightPlane::Planet;
        let first = picture.first_line(view);
        let end = picture.last_line(view) + 1;
        let tiles = if planet {
            video.fine_tiles
        } else {
            video.plane_tiles
        };
        let map = if planet {
            video.maps[LAYER_1]
        } else {
            video.plane_map
        };
        let size = (words[VIEW_SIZE] as u16 as f32) / 256.0;
        picture.ground.outside = GROUND_ENDS;
        let edges = picture.ground(tiles, map, first, end);
        for row in first..=end {
            let edge = scene_ground_edge_straight(&eye, row, size);
            if let Some(index) = line_index(row)
                && let Some(slot) = edges.get_mut(index)
            {
                *slot = edge;
            }
        }
        if !planet {
            let box_ = self.flight.box_;
            let box_shows = self.flight.box_shows;
            show_box(picture, box_, box_shows, LINES_FIRST);
            self.flight.box_shows = false;
        }
    }

    /// `SceneFlightShowGroundAndSky`: the moon above the clouds.
    pub fn flight_show_ground_and_sky(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        const MOON_X: f32 = -176.0;
        const MOON_Y: i32 = 0x80;
        const CLOUDS_DOWN: i32 = 0x31;
        const FAR_CLOUDS_UP: i16 = 0x20;
        let words = self.objects[VIEW_OBJECT].of.words;
        let lowered = picture.rows_below(view);
        let angle = i32::from(words[VIEW_ANGLE]);
        let line = angle.min(crate::video::picture::SCREEN_LINES as i32) + lowered;
        let first = picture.first_line(view);
        let eye = SceneEye {
            centre_x: f32::from(words[VIEW_CENTRE_X]),
            centre_y: f32::from(words[VIEW_CENTRE_Y]),
            scroll_x: MOON_X,
            scroll_y: (MOON_Y - angle - lowered) as f32,
        };
        let size = (words[VIEW_SIZE] as u16 as f32) / 256.0;
        picture.ground.outside = GROUND_ENDS;
        let edges = picture.ground(video.plane_tiles, video.plane_map, first, line);
        for row in first..=line {
            let edge = scene_ground_edge_straight(&eye, row, size);
            if let Some(index) = line_index(row)
                && let Some(slot) = edges.get_mut(index)
            {
                *slot = edge;
            }
        }
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            layer.scroll_x = words[VIEW_SCROLL_X];
            layer.scroll_y = -(angle + lowered + CLOUDS_DOWN) as i16;
        }
        let cloud_scroll_y = picture.layer[LAYER_1].scroll_y;
        if let Some(layer) = picture.layer.get_mut(LAYER_2) {
            layer.scroll_x = words[VIEW_BACKDROP];
            layer.scroll_y = cloud_scroll_y.wrapping_add(FAR_CLOUDS_UP);
        }
        for row in first..=picture.last_line(view) {
            let layers = if row < line {
                SHOW_1 | SHOW_SPRITES
            } else {
                SHOW_1 | SHOW_2 | SHOW_SPRITES
            };
            picture.line_set_tall(LineSet::Main, row, layers);
        }
    }

    /// `SceneFlightTakeColors`: shows the first set of land colours at once.
    pub fn flight_take_colours(
        &mut self,
        shown: &mut [u16; 256],
        tables: &SceneFlightTables,
    ) {
        if let Some(day) = tables.flight_day_colours.first() {
            for (index, slot) in shown.iter_mut().enumerate().take(FLIGHT_DAY_COLOURS) {
                *slot = day.get(index).copied().unwrap_or(0);
            }
        }
    }

    /// `SceneFlightFadeToColorsOne`: toward the first land colour set.
    pub fn flight_fade_to_colours_one(&mut self) {
        self.colours_change(ColourGoal::Land);
    }

    /// `SceneFlightFadeToColorsTwo`: toward the second land colour set.
    pub fn flight_fade_to_colours_two(&mut self) {
        self.colours_change_to(ColourGoal::Land as u8 + 1);
    }

    /// `SceneFlightFadeToColorsThree`: toward the third land colour set.
    pub fn flight_fade_to_colours_three(&mut self) {
        self.colours_change_to(ColourGoal::Land as u8 + 2);
    }

    /// `SceneFlightGlitter`: swaps four pairs of colours every eighth
    /// frame.
    pub fn flight_glitter(&mut self, screen: &mut [u16; 256], shown: &mut [u16; 256]) {
        const PAIRS: [[usize; 2]; 4] = [[20, 21], [17, 18], [13, 45], [14, 46]];
        if !self.frame.is_multiple_of(8) {
            return;
        }
        for [a, b] in PAIRS {
            shown.swap(a, b);
            screen.swap(a, b);
        }
    }

    /// `SceneFlightTurnGlitter`: turns the view a step and glitters.
    pub fn flight_turn_glitter(&mut self, screen: &mut [u16; 256], shown: &mut [u16; 256]) {
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_ANGLE] = words[VIEW_ANGLE].wrapping_sub(1);
        self.flight_glitter(screen, shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        CLOUD_COLOURS, CLOUD_COLUMNS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS,
        FALLING_STAR_PARTS, FIREWORK_LAST, FIREWORK_TILES, FLIGHT_DAY_LIGHTS,
        FLIGHT_LAND_TILES, FLIGHT_MORE_COLOURS, FLIGHT_NIGHT_CELLS, FLIGHT_NIGHT_COLOURS,
        FLIGHT_NIGHT_ROWS, FLIGHT_SPRITE_COLOURS, FLYER_COLOURS, FLYER_TILES, MOON_CELLS,
        READY_PICTURES, STAR_DUST_CELLS, ScenePart,
    };
    use crate::scene::FlightState;
    use crate::video::picture::{Cell, Tile};

    fn tables() -> SceneFlightTables {
        SceneFlightTables {
            flight_land_tiles: vec![Tile::default(); FLIGHT_LAND_TILES],
            flight_night_map: vec![0; FLIGHT_NIGHT_CELLS * FLIGHT_NIGHT_ROWS],
            flight_day_map: vec![0; FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS],
            flight_night_colours: vec![0; FLIGHT_NIGHT_COLOURS],
            flight_day_colours: vec![[0x1234; FLIGHT_DAY_COLOURS]; FLIGHT_DAY_LIGHTS],
            flight_sprite_colours: vec![0; FLIGHT_SPRITE_COLOURS],
            flight_more_colours: vec![0; FLIGHT_MORE_COLOURS],
            firework_tiles: vec![Tile::default(); FIREWORK_TILES],
            firework_steps: Vec::new(),
            firework_motions: vec![0; FIREWORK_LAST + 2],
            firework_parts: Vec::new(),
            firework_parts_starts: Vec::new(),
            ready_tiles: Vec::new(),
            ready_tile_starts: Vec::new(),
            ready_sizes: vec![Default::default(); READY_PICTURES],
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
            star_dust_colours: vec![0; 16],
            falling_star_colours: vec![0; 16],
            falling_star: vec![ScenePart::default(); FALLING_STAR_PARTS],
            flight_names: Vec::new(),
            flight_names_size: 0,
        }
    }

    #[test]
    fn across_and_down_map_to_the_window() {
        let mut picture = Picture::new();
        let view = View::default();
        assert!((flight_across(128.0, &picture, &view) - 128.0).abs() < 1e-6);
        assert!((flight_down(112.0, &picture, &view) - 112.0).abs() < 1e-6);
        picture.wide = true;
        picture.tall = true;
        let wide = View {
            margin: 64,
            ..View::default()
        };
        assert!((flight_across(0.0, &picture, &wide) + 64.0).abs() < 1e-6);
        let tall = View {
            margin_rows: 16,
            ..View::default()
        };
        assert!((flight_down(0.0, &picture, &tall) + 16.0).abs() < 1e-6);
        assert!((flight_down(112.0, &picture, &tall) - 112.0).abs() < 1e-6);
    }

    #[test]
    fn view_off_clears_ground_lines_and_figures() {
        let mut scene = SceneState {
            flight: FlightState {
                box_shows: true,
                flyer_shows: true,
                ..FlightState::default()
            },
            ..SceneState::default()
        };
        let mut picture = Picture::new();
        picture.ground.on = true;
        picture.figures.push(Default::default());
        scene.flight_view_off(&mut picture);
        assert!(!picture.ground.on);
        assert!(picture.figures.is_empty());
        assert!(!scene.flight.box_shows);
        assert!(!scene.flight.flyer_shows);
    }

    #[test]
    fn show_ground_and_sky_places_edges_layers_and_lines() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let view = View::default();
        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x100;
        scene.objects[VIEW_OBJECT].of.words[VIEW_ANGLE] = 0x30;
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_X] = 0x10;
        scene.objects[VIEW_OBJECT].of.words[VIEW_BACKDROP] = 0x20;
        scene.flight_show_ground_and_sky(&video, &mut picture, &view);
        assert!(picture.ground.on);
        assert_eq!(picture.ground.outside, GROUND_ENDS);
        assert_eq!(picture.layer[LAYER_1].scroll_x, 0x10);
        assert_eq!(picture.layer[LAYER_2].scroll_x, 0x20);
        assert!(!picture.lines.is_empty());
    }

    #[test]
    fn show_view_lays_day_land_and_takes_land_colours() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let view = View::default();
        let mut scene = SceneState {
            flight: FlightState {
                plane: FlightPlane::Day,
                ..FlightState::default()
            },
            ..SceneState::default()
        };
        let mut picture = Picture::new();
        scene.flight_show_view(&video, &mut resources, &mut picture, &tables, &view);
        assert!(scene.flight_video.land_is_laid);
        let map = scene.flight_video.land_map.expect("land map");
        assert_eq!(
            resources.map_cell(map, 0, 0).map(|cell| cell.tile),
            Some(0)
        );
        assert!(picture.ground.on);
        assert_eq!(picture.ground.outside, GROUND_REPEATS);
        let mut shown = [0u16; 256];
        scene.flight_take_colours(&mut shown, &tables);
        assert_eq!(shown[0], 0x1234);
        scene.flight_fade_to_colours_one();
        assert_eq!(scene.change_goal, ColourGoal::Land as u8);
        scene.flight_fade_to_colours_two();
        assert_eq!(scene.change_goal, ColourGoal::Land as u8 + 1);
        scene.flight_fade_to_colours_three();
        assert_eq!(scene.change_goal, ColourGoal::Land as u8 + 2);
    }

    #[test]
    fn glitter_swaps_colour_pairs_every_eighth_frame() {
        let mut scene = SceneState {
            frame: 8,
            ..SceneState::default()
        };
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        screen[20] = 1;
        screen[21] = 2;
        shown[20] = 3;
        shown[21] = 4;
        scene.flight_glitter(&mut screen, &mut shown);
        assert_eq!(screen[20], 2);
        assert_eq!(screen[21], 1);
        assert_eq!(shown[20], 4);
        assert_eq!(shown[21], 3);
        scene.frame = 9;
        scene.flight_glitter(&mut screen, &mut shown);
        assert_eq!(screen[20], 2);
    }

}
