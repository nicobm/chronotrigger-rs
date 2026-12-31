//! `race_view.c`: the turned race view, horizon, land, city and bikes.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    RACE_BIKE_SIDE, RACE_CITY_BLOCKS, RACE_CITY_HIGH, RACE_CITY_WIDE, RACE_LAND_CELLS,
    RACE_PHASES, RACE_WAYS, SceneRaceTables,
};
use crate::input::pads::{BUTTON_A, BUTTON_L, BUTTON_R, BUTTON_X, Buttons};
use crate::scene::ground::{scene_ground_deep, scene_cosine_fine, scene_sine_fine};
use crate::scene::race::{
    PLACE_PARTS, RACE_BIKE_TILES_FIRST, ROAD_MIDDLE, RaceSteer,
};
use crate::scene::video::SceneVideo;
use crate::scene::{MOVING_OBJECT, SceneEye, SceneGround, SceneState, VIEW_OBJECT};
use crate::video::lines::{
    LINE_BLEND_LAYERS, LINE_FIXED, LINE_HALF, LINE_SUBTRACT, LINE_USE_FIXED, LineSet,
};
use crate::video::picture::{
    Figure, LAYER_2, LAYER_3, Picture, SCREEN_LINES, SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES,
    TileSetId, VideoResources,
};
use crate::video::view::View;

const MIDDLE_COLUMN: f32 = 0x7F as f32;
const CITY_FIGURES: usize =
    ((256 + 2 * MARGIN_MOST) / (RACE_CITY_WIDE * 8)) + 2;
const FIGURES: usize = CITY_FIGURES + 2;
const MARGIN_MOST: usize = 0x2000;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_ANGLE: usize = 5;
const VIEW_HORIZON: usize = 6;
const VIEW_NEARNESS: usize = 8;
const VIEW_ROAD_SPEED: usize = 9;
const VIEW_TURN_ADDED: usize = 12;
const ROAD_Y: usize = 2;

#[derive(Clone, Copy, Debug, Default)]
struct RaceView {
    eye: SceneEye,
    ground: SceneGround,
    reach: f32,
    horizon: f32,
    nearness: f32,
}

fn view_faces(angle: i32, more: i32) -> usize {
    let turn = crate::data::tables::scenes::TURN as i32;
    let faces =
        (((angle + turn / RACE_WAYS as i32 / 2) >> 7) + more).rem_euclid(RACE_WAYS as i32);
    faces as usize
}

fn swing(force: u8, held: bool) -> u8 {
    if held {
        if force < 12 { force + 1 } else { 12 }
    } else {
        force.saturating_sub(1)
    }
}

fn settle(number: &mut i16, part: &mut f32, goal: i16, frame: u16) {
    *part = 0.0;
    if *number == goal {
        return;
    }
    if frame & 1 != 0 {
        *number = number.wrapping_add(if *number < goal { 1 } else { -1 });
    } else {
        *part = if *number < goal { 0.5 } else { -0.5 };
    }
}

fn look(scene: &SceneState, picture: &Picture, view: &View) -> RaceView {
    let words = &scene.objects[VIEW_OBJECT].of.words;
    let road = &scene.objects[MOVING_OBJECT].of.words;
    let reach = f32::from(words[VIEW_SCROLL_Y]) + scene.race.reach_part;
    let horizon = (f32::from(words[VIEW_HORIZON]) + scene.race.horizon_part).max(1.0);
    let nearness = f32::from(words[VIEW_NEARNESS]);
    let first = horizon.ceil() as i16;
    let end = (picture.last_line(view) + 1) as i16;
    let angle = f32::from(words[VIEW_ANGLE])
        + f32::from(scene.race.quarters) / 4.0;
    let length = (i32::from(words[VIEW_SIZE]) & 0xFF) as f32 + scene.race.size_part;
    let mut ground = SceneGround {
        first,
        end,
        angle,
        length,
        nearness,
        step: 1.0,
    };
    ground.nearness = nearness + f32::from(ground.first) - horizon;
    let eye = SceneEye {
        centre_x: 0.0,
        centre_y: 0.0,
        scroll_x: f32::from(words[VIEW_SCROLL_X])
            + scene.race.road_part
            + reach * scene_sine_fine(ground.angle),
        scroll_y: f32::from(road[ROAD_Y]) + reach * scene_cosine_fine(ground.angle),
    };
    let eye = SceneEye {
        centre_x: eye.scroll_x + MIDDLE_COLUMN,
        centre_y: eye.scroll_y + SCREEN_LINES as f32,
        ..eye
    };
    RaceView {
        eye,
        ground,
        reach,
        horizon,
        nearness,
    }
}

fn bike_stands(
    now: &RaceView,
    along: f32,
    across: f32,
) -> Option<(f32, f32, f32)> {
    const MIDDLE: f32 = 128.0;
    let sine = scene_sine_fine(now.ground.angle);
    let cosine = scene_cosine_fine(now.ground.angle);
    let whole = sine * sine + cosine * cosine;
    let length = now.ground.length;
    let aside = (cosine * along - sine * across) / whole;
    let depth = (sine * along + cosine * across) / whole - now.reach;
    let above = now.horizon - now.nearness;
    if length <= 0.0 || depth >= length * 0.9 {
        return None;
    }
    let down = ((SCREEN_LINES as f32 - 1.0) - above) * length / (length - depth);
    let foot = above + down + 1.0;
    let size = down / length;
    let x = MIDDLE + aside * size;
    Some((x, foot, size))
}

fn bike(
    tiles: TileSetId,
    picture: u32,
    palette: u32,
    x: f32,
    foot: f32,
    size: f32,
) -> Figure {
    const A_ROW: u32 = 4;
    const BELOW_MIDDLE: f32 = 8.0;
    let tile = u32::from(RACE_BIKE_TILES_FIRST)
        + picture / A_ROW * RACE_BIKE_SIDE as u32 * 16
        + picture % A_ROW * RACE_BIKE_SIDE as u32;
    Picture::figure(
        tiles,
        tile,
        RACE_BIKE_SIDE as u32,
        RACE_BIKE_SIDE as u32,
        palette,
        x,
        foot - BELOW_MIDDLE * size,
        size,
        0.0,
    )
}

fn draw_bikes(
    scene: &mut SceneState,
    now: &RaceView,
    tiles: TileSetId,
    tables: &SceneRaceTables,
) -> Vec<Figure> {
    const PLAYER_PALETTE: u32 = 0;
    const RIVAL_PALETTE: u32 = 5;
    let race = &mut scene.race;
    let lead = (race.player.place - race.rival.place) as f32 / (2 * PLACE_PARTS) as f32;
    let kept = race.kept_lead as f32;
    let over = race.step != super::race::RaceStep::Runs as u8;
    let way = view_faces(
        i32::from(scene.objects[VIEW_OBJECT].of.words[VIEW_ANGLE]),
        i32::from(scene.objects[VIEW_OBJECT].of.words[VIEW_TURN_ADDED]),
    );
    let mut figures = Vec::with_capacity(2);
    let mut player_foot = 0.0f32;
    race.rival_nearer = false;
    let player_side = (ROAD_MIDDLE - race.player.side) as f32 / 256.0;
    if let Some((x, foot, size)) = bike_stands(now, if over { kept } else { lead }, player_side) {
        let index = (usize::from(race.steers) * RACE_PHASES + usize::from(race.phase))
            * RACE_WAYS
            + way;
        if let Some(picture) = tables.race_player_pictures.get(index).copied() {
            figures.push(bike(
                tiles,
                u32::from(picture),
                PLAYER_PALETTE,
                x,
                foot,
                size,
            ));
            player_foot = foot;
        }
    }
    let rival_along = -(if over && race.other_form { kept } else { lead });
    let rival_side = (ROAD_MIDDLE - race.rival.side) as f32 / 256.0;
    if !race.rival_gone
        && let Some((x, foot, size)) = bike_stands(now, rival_along, rival_side)
    {
        let index = (usize::from(race.phase ^ 1) * RACE_WAYS) + way;
        if let Some(picture) = tables.race_rival_pictures.get(index).copied() {
            figures.push(bike(
                tiles,
                u32::from(picture),
                RIVAL_PALETTE,
                x,
                foot,
                size,
            ));
            race.rival_nearer = foot > player_foot;
            if figures.len() == 2 && foot < player_foot {
                figures.swap(0, 1);
            }
        }
    }
    figures
}

fn draw_city(
    tiles: TileSetId,
    scroll: f32,
    horizon: f32,
    picture: &Picture,
    view: &View,
) -> Vec<Figure> {
    const WIDE: f32 = (RACE_CITY_WIDE * 8) as f32;
    const HIGH: f32 = (RACE_CITY_HIGH * 8) as f32;
    let first = ((picture.first_column(view) as f32 + scroll) / WIDE).floor() as i32;
    let last = ((picture.last_column(view) as f32 + scroll) / WIDE).floor() as i32;
    let mut figures = Vec::with_capacity(FIGURES);
    for piece in first..=last {
        if figures.len() >= CITY_FIGURES {
            break;
        }
        let tile = (piece.rem_euclid(RACE_CITY_BLOCKS as i32) as u32)
            * RACE_CITY_WIDE as u32
            * RACE_CITY_HIGH as u32;
        let mut figure = Picture::figure(
            tiles,
            tile,
            RACE_CITY_WIDE as u32,
            RACE_CITY_HIGH as u32,
            0,
            (piece as f32 * WIDE + WIDE / 2.0) - scroll,
            horizon - HIGH / 2.0,
            1.0,
            0.0,
        );
        figure.first_colour = 0;
        figures.push(figure);
    }
    figures
}

fn set_scroll(picture: &mut Picture, layer: usize, x: f32, y: f32) {
    let left = x.floor();
    let top = y.floor();
    if let Some(slot) = picture.layer.get_mut(layer) {
        slot.scroll_x = left as i32 as i16;
        slot.scroll_y = top as i32 as i16;
        slot.scroll_x_part = ((x - left) * 256.0) as u8;
        slot.scroll_y_part = ((y - top) * 256.0) as u8;
    }
}

fn split_lines(picture: &mut Picture, view: &View, horizon: i32) {
    const FOG_LINES: i32 = 30;
    const DARKEST: i32 = 14;
    for row in picture.first_line(view)..=picture.last_line(view) {
        let into = row - horizon;
        let sky = into < 0;
        let fog = !sky && into < FOG_LINES;
        let grey = if fog { DARKEST - into / 2 } else { 0 };
        let fixed = grey | (grey << 5) | (grey << 10);
        let main = SHOW_1 | SHOW_SPRITES | if sky { SHOW_2 | SHOW_3 } else { 0 };
        let sub = if sky { SHOW_3 } else { 0 };
        picture.lines_tall(LINE_FIXED).set(row, fixed);
        picture.lines_tall(LINE_SUBTRACT).set(row, i32::from(fog));
        picture.lines_tall(LINE_HALF).set(row, i32::from(sky));
        picture.lines_tall(LINE_USE_FIXED).set(row, i32::from(!sky));
        picture.lines_tall(LINE_BLEND_LAYERS).set(
            row,
            if sky {
                i32::from(SHOW_2)
            } else if fog {
                i32::from(SHOW_1 | SHOW_SPRITES)
            } else {
                0
            },
        );
        picture.line_set_tall(LineSet::Main, row, main);
        picture.line_set_tall(LineSet::Sub, row, sub);
    }
}

impl SceneState {
    /// `RaceSteerButton`: the button for a steering direction, by the view's
    /// facing.
    #[must_use]
    pub fn race_steer_button(
        &self,
        tables: &SceneRaceTables,
        steer: RaceSteer,
    ) -> Option<Buttons> {
        let angle = i32::from(self.objects[VIEW_OBJECT].of.words[VIEW_ANGLE]);
        let way = if self.race.view_moves {
            view_faces(angle, 0)
        } else {
            0
        };
        let index = (if steer == RaceSteer::Up { RACE_WAYS } else { 0 }) + way;
        tables.race_steer_buttons.get(index).copied()
    }

    /// `RaceViewStands`: the player has no more say in the view.
    pub fn race_view_stands(&mut self) {
        self.race.view_moves = false;
        self.race.size_part = 0.0;
        self.race.reach_part = 0.0;
        self.race.horizon_part = 0.0;
        self.remove_frame_task(SceneRoutine::RaceLookAround);
    }

    /// `SceneRaceLookAround`: turns and lifts the view by the buttons.
    pub fn race_look_around(&mut self) {
        const LONGEST: i16 = 0x7F;
        const SHORTEST: i16 = 0x60;
        const QUARTERS: i32 = 4;
        let buttons = self.buttons;
        self.race.view_moves = true;
        let mut step = 0i32;
        if self.race.other_form {
            let right = (buttons & BUTTON_R) != 0;
            let left = (buttons & BUTTON_L) != 0;
            self.race.swing_right = swing(self.race.swing_right, right);
            self.race.swing_left = swing(self.race.swing_left, left);
            let angle = i32::from(self.objects[VIEW_OBJECT].of.words[VIEW_ANGLE]);
            let turn = angle * QUARTERS
                + i32::from(self.race.quarters)
                + i32::from(self.race.swing_right)
                - i32::from(self.race.swing_left);
            self.race.quarters = (turn & (QUARTERS - 1)) as u8;
            self.objects[VIEW_OBJECT].of.words[VIEW_ANGLE] =
                ((turn - i32::from(self.race.quarters)) / QUARTERS) as i16;
        }
        let size = self.objects[VIEW_OBJECT].of.words[VIEW_SIZE];
        if buttons & BUTTON_X != 0 {
            step = i32::from(size < LONGEST);
        } else if buttons & BUTTON_A != 0 {
            step = -i32::from(size >= SHORTEST);
        }
        if self.frame & 1 != 0 {
            let words = &mut self.objects[VIEW_OBJECT].of.words;
            words[VIEW_SCROLL_Y] = words[VIEW_SCROLL_Y].wrapping_add(step as i16);
            words[VIEW_SIZE] = words[VIEW_SIZE].wrapping_add(step as i16);
            words[VIEW_HORIZON] = words[VIEW_HORIZON].wrapping_add(step as i16);
            step = 0;
        }
        let part = step as f32 / 2.0;
        self.race.size_part = part;
        self.race.reach_part = part;
        self.race.horizon_part = part;
    }

    /// `SceneRaceSettleView`: takes length, horizon and distance back to
    /// their usual values.
    pub fn race_settle_view(&mut self) {
        let frame = self.frame;
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        settle(&mut words[VIEW_SIZE], &mut self.race.size_part, 0xA0, frame);
        settle(
            &mut words[VIEW_HORIZON],
            &mut self.race.horizon_part,
            0x38,
            frame,
        );
        settle(
            &mut words[VIEW_SCROLL_Y],
            &mut self.race.reach_part,
            0x90,
            frame,
        );
    }

    /// `SceneRaceScrollRoad`: moves the road on under the view by itself.
    pub fn race_scroll_road(&mut self) {
        const ROUND: i32 = (RACE_LAND_CELLS * 8) as i32;
        let part = self.race.road_part + self.race.road_speed_part;
        let whole = part as i16;
        if self.race.watched || self.race.lost {
            self.race.road_part = part - f32::from(whole);
            let words = &mut self.objects[VIEW_OBJECT].of.words;
            let x = i32::from(words[VIEW_SCROLL_X])
                + i32::from(words[VIEW_ROAD_SPEED])
                + i32::from(whole);
            words[VIEW_SCROLL_X] = (x & (ROUND - 1)) as i16;
        }
        if self.race.lost {
            self.race.passed += f32::from(self.objects[VIEW_OBJECT].of.words[VIEW_ROAD_SPEED])
                + self.race.road_speed_part;
        }
    }

    /// `SceneRaceShowScroll`: shows the land, horizon, city and bikes.
    pub fn race_show_scroll(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        view: &View,
        tables: &SceneRaceTables,
    ) {
        const CITY_DOWN: f32 = 0x17 as f32;
        const MOUNTAINS_DOWN: f32 = CITY_DOWN - 2.0;
        let now = look(self, picture, view);
        let scroll = -now.ground.angle - self.race.passed / 2.0;
        let Some((land_tiles, land_map)) = self.race_land_for_window(video, view) else {
            return;
        };
        scene_ground_deep(land_tiles, land_map, &now.eye, &now.ground, picture);
        split_lines(picture, view, i32::from(now.ground.first));
        set_scroll(
            picture,
            LAYER_2,
            -now.ground.angle / 4.0 - self.race.passed / 8.0,
            0.0,
        );
        set_scroll(
            picture,
            LAYER_3,
            -now.ground.angle / 2.0 - self.race.passed * 3.0 / 16.0,
            MOUNTAINS_DOWN - now.horizon,
        );
        let Some(city_tiles) = self.race_show_horizon(video, picture, view) else {
            return;
        };
        let mut figures = draw_city(city_tiles, scroll, now.horizon, picture, view);
        let bikes = draw_bikes(self, &now, video.tiles, tables);
        figures.extend(bikes);
        picture.figures = figures;
        self.race_gauge_show(video, resources);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        RACE_BOOST_LOOKS, RACE_EQUAL_DIGITS, RACE_LARGE_PARTS, RACE_LAND_TILES, RACE_MARKS,
        RACE_SMALL_PARTS, RACE_STEERS, ScenePart,
    };
    use crate::scene::race::RaceState;
    use crate::scene::race_load::RaceVideo;
    use crate::scene::SceneState;
    use crate::video::picture::VideoResources;

    fn tables() -> SceneRaceTables {
        SceneRaceTables {
            race_colours: vec![0; 256],
            race_land_tiles: vec![Default::default(); RACE_LAND_TILES],
            race_land: vec![0; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_city_tiles: vec![Default::default(); 512],
            race_mountain_tiles: vec![Default::default(); 4],
            race_sky_tiles: vec![Default::default(); 4],
            race_bike_tiles: vec![Default::default(); 4],
            race_sprite_tiles: vec![Default::default(); 4],
            race_mountain_tile_count: 4,
            race_sky_tile_count: 4,
            race_bike_tile_count: 4,
            race_sprite_tile_count: 4,
            race_mountains: vec![Default::default(); 256 * 3],
            race_sky: vec![Default::default(); 256 * 12],
            race_wide_land_tiles: vec![Default::default(); 4],
            race_wide_land_tile_count: 4,
            race_wide_land: vec![0; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_wide_city_tiles: vec![Default::default(); 512],
            race_wide_mountain_tiles: vec![Default::default(); 4],
            race_wide_sky_tiles: vec![Default::default(); 4],
            race_wide_mountain_tile_count: 4,
            race_wide_sky_tile_count: 4,
            race_wide_mountains: vec![Default::default(); 256 * 3],
            race_wide_sky: vec![Default::default(); 256 * 12],
            race_player_pictures: vec![0; RACE_STEERS * RACE_PHASES * RACE_WAYS],
            race_rival_pictures: vec![0; RACE_PHASES * RACE_WAYS],
            race_large_parts: vec![ScenePart::default(); RACE_LARGE_PARTS],
            race_small_parts: vec![ScenePart::default(); RACE_SMALL_PARTS],
            race_boosts: vec![ScenePart::default(); RACE_BOOST_LOOKS],
            race_markers: vec![ScenePart::default(); RACE_MARKS],
            race_steer_buttons: vec![0; 2 * RACE_WAYS],
            race_equal_digits: vec![0; RACE_EQUAL_DIGITS],
        }
    }

    #[test]
    fn steering_swing_and_settle_use_the_view_words() {
        let tables = tables();
        let mut scene = SceneState {
            race: RaceState {
                other_form: true,
                view_moves: true,
                ..RaceState::default()
            },
            ..SceneState::default()
        };
        scene.objects[VIEW_OBJECT].of.words[VIEW_ANGLE] = 0;
        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x70;
        scene.objects[VIEW_OBJECT].of.words[VIEW_HORIZON] = 0x30;
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = 0x80;
        scene.buttons = BUTTON_R | BUTTON_A;
        scene.frame = 1;
        scene.race_look_around();
        assert_eq!(scene.race.swing_right, 1);
        assert_eq!(scene.race.quarters, 1);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE], 0x6F);
        scene.frame = 2;
        scene.buttons = 0;
        scene.race_look_around();
        assert_eq!(scene.race.swing_right, 0);
        assert_eq!(scene.race.size_part, 0.0);

        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x9F;
        scene.frame = 1;
        scene.race_settle_view();
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE], 0xA0);
        assert_eq!(scene.race.size_part, 0.0);
        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x9F;
        scene.frame = 2;
        scene.race_settle_view();
        assert_eq!(scene.race.size_part, 0.5);
        let _ = scene.race_steer_button(&tables, RaceSteer::Up);
    }

    #[test]
    fn scroll_road_moves_watched_and_lost_roads() {
        let mut scene = SceneState {
            race: RaceState {
                watched: true,
                road_part: 0.5,
                road_speed_part: 0.75,
                passed: 2.0,
                ..RaceState::default()
            },
            ..SceneState::default()
        };
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_X] = 0x10;
        scene.objects[VIEW_OBJECT].of.words[VIEW_ROAD_SPEED] = 0x30;
        scene.race_scroll_road();
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_X], 0x41);
        assert!((scene.race.road_part - 0.25).abs() < 1e-6);
        scene.race.lost = true;
        scene.race_scroll_road();
        assert!((scene.race.passed - 50.75).abs() < 1e-4);
        assert!((scene.race.road_part).abs() < 1e-6);
    }

    #[test]
    fn show_scroll_builds_ground_lines_city_and_bikes() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let rv = RaceVideo::new(&mut resources);
        let tables = tables();
        let view = View::default();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let mut scene = SceneState {
            race_video: Some(rv),
            race: RaceState {
                step: 0,
                player: crate::scene::race::RaceBike {
                    place: 0x10000,
                    side: 0x4000,
                    ..Default::default()
                },
                rival: crate::scene::race::RaceBike {
                    place: 0x20000,
                    side: 0x4000,
                    ..Default::default()
                },
                ..RaceState::default()
            },
            ..SceneState::default()
        };
        scene.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0xA0;
        scene.objects[VIEW_OBJECT].of.words[VIEW_HORIZON] = 0x38;
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = 0x90;
        scene.objects[VIEW_OBJECT].of.words[VIEW_NEARNESS] = 1;
        scene.race_show_scroll(&video, &mut resources, &mut picture, &view, &tables);
        assert!(picture.ground.on);
        assert!(picture.figures.len() >= 2);
        assert!(picture.figures.len() <= FIGURES);
        let first = (60 - crate::video::lines::LINES_FIRST) as usize;
        assert_eq!(picture.lines[LINE_USE_FIXED as usize].values[first], 1);
        assert_ne!(picture.lines[LINE_FIXED as usize].values[first], 0);
        assert_eq!(picture.lines[LINE_HALF as usize].values[first], 0);
    }
}
