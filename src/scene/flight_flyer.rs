//! `flight_flyer.c`: the flyer, its four ready pictures and the fireworks
//! of the ending flight.

use crate::data::tables::scenes::{
    FIREWORK_CHOICE, FIREWORK_LAST, FLYER_HIGH, FLYER_LARGE_SIDE, FLYER_TURNS,
    FLYER_TURNS_FIRST, FLYER_WIDE, READY_FIRST_TILE, READY_PICTURES, SceneCoreTables,
    SceneFlightTables, ScenePart, TURN,
};
use crate::scene::flight_view::{flight_across, flight_down};
use crate::scene::ground::{scene_cosine_fine, scene_sine_fine};
use crate::scene::numbers::{scene_cosine, scene_sine};
use crate::scene::video::SceneVideo;
use crate::scene::{
    FLIGHT_BOX, FLIGHT_FLYER_TILE, FLIGHT_READY_TILE, FlightBox, FlightState, MOVING_OBJECT,
    SceneState, VIEW_OBJECT,
};
use crate::system::game::PlayTime;
use crate::system::window_wipe::{RandomState, system_random};
use crate::video::picture::{LAYER_1, Picture, Sprite};
use crate::video::view::View;

const FIREWORKS: usize = 2;
const FLYER_WORDS_DISTANCE: usize = 0;
const FLYER_WORDS_X: usize = 1;
const FLYER_WORDS_Y: usize = 2;
const FLYER_WORDS_ANGLE: usize = 5;
const FLYER_WORDS_RADIUS: usize = 8;
const STAR_WORDS_DEPTH: usize = 0;
const STAR_WORDS_DOWN: usize = 2;
const STAR_WORDS_ANGLE: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Firework {
    pub x: u8,
    pub y: u8,
    pub frames_left: u8,
    pub at: u16,
    pub end: u16,
    pub shows: u16,
}

/// The flight's two fireworks.
#[derive(Clone, Debug, Default)]
pub struct FlightFlyerState {
    pub fireworks: [Firework; FIREWORKS],
}

fn turn_to(flight: &mut FlightState, angle: i32) {
    let angle_step = TURN as u32 / FLYER_TURNS as u32;
    flight.turn = ((angle as u32 / angle_step) % FLYER_TURNS as u32) as u8;
}

fn place_of(number: f32) -> f32 {
    const ROUND: f32 = 256.0;
    let place = (-number) % ROUND;
    if place < 0.0 { place + ROUND } else { place }
}

fn draw_flyer_part(scene: &mut SceneState, part: &ScenePart, tile: u32, x: f32, y: f32) {
    const PARTS: f32 = 256.0;
    let whole_x = x.floor();
    let whole_y = y.floor();
    scene.sprite_add(Sprite {
        x: (whole_x + f32::from(part.x)) as i16,
        y: (whole_y + f32::from(part.y)) as i16,
        tile: tile as u16,
        x_part: ((x - whole_x) * PARTS) as u8,
        y_part: ((y - whole_y) * PARTS) as u8,
        palette: part.palette,
        priority: part.priority,
        hflip: part.hflip,
        vflip: part.vflip,
        large: part.large,
        ..Sprite::default()
    });
}

fn flight_part_list<'a>(
    all: &'a [ScenePart],
    starts: &[u16],
    list: usize,
) -> Option<&'a [ScenePart]> {
    let first = usize::from(*starts.get(list)?);
    let end = usize::from(*starts.get(list + 1)?);
    all.get(first..end)
}

fn next_motion(
    flight: &FlightState,
    firework: &mut Firework,
    tables: &SceneFlightTables,
    random: &mut RandomState,
    time: &PlayTime,
) {
    let motion = if flight.fireworks_end {
        FIREWORK_LAST
    } else {
        usize::from(system_random(random, time)) % FIREWORK_CHOICE
    };
    if let (Some(&at), Some(&end)) = (
        tables.firework_motions.get(motion),
        tables.firework_motions.get(motion + 1),
    ) {
        firework.at = at;
        firework.end = end;
    }
    firework.frames_left = 1;
}

impl SceneState {
    /// `SceneFlyerPickPicture`: picks the flyer picture fitting the view's
    /// angle.
    pub fn flyer_pick_picture(&mut self) {
        const HALF_A_STEP: i32 = TURN as i32 / FLYER_TURNS as i32 / 2;
        let angle = i32::from(self.objects[VIEW_OBJECT].of.words[5]) + HALF_A_STEP;
        turn_to(&mut self.flight, angle);
    }

    /// `SceneFlyerCircle`: lets the flyer go round in a flat oval.
    pub fn flyer_circle(&mut self) {
        const MIDDLE_X: f32 = 0x80 as f32;
        const MIDDLE_Y: f32 = 0x70 as f32;
        const QUARTERS_ON: i32 = 0x301;
        let words = &mut self.objects[MOVING_OBJECT].of.words;
        let radius = f32::from(words[FLYER_WORDS_RADIUS]);
        let angle = f32::from(words[FLYER_WORDS_ANGLE]);
        let x = MIDDLE_X + radius * scene_sine_fine(angle) / 16.0;
        let y = MIDDLE_Y + radius * scene_cosine_fine(angle) / 32.0;
        let whole_x = x.floor() as i16;
        let whole_y = y.floor() as i16;
        words[FLYER_WORDS_X] = whole_x;
        words[FLYER_WORDS_Y] = whole_y;
        self.flight.x_part = x - f32::from(whole_x);
        self.flight.y_part = y - f32::from(whole_y);
        turn_to(
            &mut self.flight,
            -i32::from(words[FLYER_WORDS_ANGLE]) - QUARTERS_ON,
        );
    }

    /// `SceneFlyerDraw`: draws the scaled flyer.
    pub fn flyer_draw(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        const DISTANCES: i32 = 0x1FF;
        const AS_IT_IS: f32 = 0x80 as f32;
        const A_ROW: u32 = 4;
        const ROW_TILES: u32 = 2 * 16;
        const HALF: u8 = FLYER_TURNS as u8 / 2;
        let words = self.objects[MOVING_OBJECT].of.words;
        let distance = i32::from(words[FLYER_WORDS_DISTANCE]) & DISTANCES;
        let size = AS_IT_IS / if distance > 0 { distance as f32 } else { 1.0 };
        let x = flight_across(
            f32::from(words[FLYER_WORDS_X]) + self.flight.x_part,
            picture,
            view,
        );
        let y = flight_down(
            f32::from(words[FLYER_WORDS_Y]) + self.flight.y_part,
            picture,
            view,
        );
        let figure = if self.flight.large {
            const LOWER: f32 = 16.0;
            Picture::figure(
                video.sprite_tiles,
                u32::from(FLIGHT_FLYER_TILE),
                FLYER_LARGE_SIDE as u32,
                FLYER_LARGE_SIDE as u32,
                0,
                x,
                y + LOWER * size,
                size,
                0.0,
            )
        } else {
            let mirrored = self.flight.turn > HALF;
            let picture_number = if mirrored {
                u32::from(FLYER_TURNS as u8 - self.flight.turn)
            } else {
                u32::from(self.flight.turn)
            };
            let tile = u32::from(FLIGHT_FLYER_TILE)
                + FLYER_TURNS_FIRST as u32
                + picture_number / A_ROW * ROW_TILES
                + picture_number % A_ROW * FLYER_WIDE as u32;
            let mut figure = Picture::figure(
                video.sprite_tiles,
                tile,
                FLYER_WIDE as u32,
                FLYER_HIGH as u32,
                0,
                x,
                y,
                size,
                0.0,
            );
            if mirrored {
                Picture::flip_figure(&mut figure, true, false);
            }
            figure
        };
        let mut figure = figure;
        figure.layer = LAYER_1 as u8;
        picture.figures = vec![figure];
        self.flight.flyer_shows = true;
    }

    /// `SceneFlyerSway`: lets the flyer sway across and up and down.
    pub fn flyer_sway(&mut self) {
        const ACROSS: i32 = 4;
        const DOWN: i32 = 2;
        let frame = i32::from(self.frame);
        let sway = f32::from(self.flight.sway);
        self.flight.sway_x = sway * scene_sine_fine(((ACROSS * frame) % TURN as i32) as f32);
        self.flight.sway_y = sway * scene_cosine_fine(((DOWN * frame) % TURN as i32) as f32);
    }

    /// `SceneFlyerDrawPicture`: draws one of the four ready pictures and
    /// advances its moving part.
    pub fn flyer_draw_picture(
        &mut self,
        picture: &mut Picture,
        view: &View,
        tables: &SceneFlightTables,
    ) {
        const FRAMES: u8 = 4;
        const STEPS: u8 = 3;
        const STEP_TILES: u32 = 4;
        const MOVING_PARTS: usize = 2;
        const APART: u32 = 256;
        const BALLOONS: u8 = 0;
        let number = self.flight.ready % READY_PICTURES as u8;
        let Some(size) = tables.ready_sizes.get(usize::from(number)).copied() else {
            return;
        };
        let Some(list) = flight_part_list(
            &tables.ready_parts,
            &tables.ready_parts_starts,
            usize::from(number),
        ) else {
            return;
        };
        let words = self.objects[MOVING_OBJECT].of.words;
        let half_wide = f32::from(size.wide) / 2.0;
        let half_high = f32::from(size.high) / 2.0;
        let x = flight_across(
            place_of(f32::from(words[FLYER_WORDS_X]) + self.flight.sway_x) + half_wide,
            picture,
            view,
        ) - half_wide;
        let y = flight_down(
            place_of(f32::from(words[FLYER_WORDS_Y]) + self.flight.sway_y) + half_high,
            picture,
            view,
        ) - half_high;
        self.flight.ready_frames = self.flight.ready_frames.wrapping_add(1);
        if self.flight.ready_frames == FRAMES {
            self.flight.ready_frames = 0;
            self.flight.ready_step = (self.flight.ready_step + 1) % STEPS;
        }
        for (index, part) in list.iter().enumerate() {
            let mut tile = u32::from(part.tile)
                .wrapping_sub(READY_FIRST_TILE as u32)
                + u32::from(FLIGHT_READY_TILE)
                + APART * u32::from(number);
            if number == BALLOONS && index + MOVING_PARTS >= list.len() {
                tile += STEP_TILES * u32::from(self.flight.ready_step);
            }
            draw_flyer_part(self, part, tile, x, y);
        }
        self.flight.box_ = FlightBox {
            x,
            y,
            wide: f32::from(size.wide),
            high: f32::from(size.high),
        };
        self.flight.box_shows = self.flight.lines & FLIGHT_BOX != 0;
    }

    /// `FlightFireworksStart`: gives the two fireworks their first motions.
    pub fn flight_fireworks_start(
        &mut self,
        tables: &SceneFlightTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        self.flight_flyer.fireworks[0] = Firework {
            x: 0x80,
            y: 0x70,
            ..Firework::default()
        };
        self.flight_flyer.fireworks[1] = Firework {
            x: 0xA0,
            y: 0x60,
            ..Firework::default()
        };
        for index in 0..FIREWORKS {
            let mut firework = self.flight_flyer.fireworks[index];
            next_motion(&self.flight, &mut firework, tables, random, time);
            self.flight_flyer.fireworks[index] = firework;
        }
    }

    /// `SceneCompanionDraw`: takes the two fireworks on and draws them.
    pub fn companion_draw(
        &mut self,
        tables: &SceneFlightTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        for index in 0..FIREWORKS {
            let mut firework = self.flight_flyer.fireworks[index];
            firework.frames_left = firework.frames_left.wrapping_sub(1);
            if firework.frames_left == 0 {
                if firework.at == firework.end {
                    next_motion(&self.flight, &mut firework, tables, random, time);
                }
                if let Some(step) = tables.firework_steps.get(usize::from(firework.at)) {
                    firework.frames_left = step[0];
                    firework.shows = u16::from(step[1]);
                }
                firework.at = firework.at.wrapping_add(1);
            }
            if let Some(parts) = flight_part_list(
                &tables.firework_parts,
                &tables.firework_parts_starts,
                usize::from(firework.shows),
            ) {
                self.draw_parts(parts, i32::from(firework.x), i32::from(firework.y));
            }
            self.flight_flyer.fireworks[index] = firework;
        }
    }

    /// `SceneFlightStarCourse`: turns the stars' angle into their speeds.
    pub fn flight_star_course(&mut self, core: &SceneCoreTables) {
        let words = &mut self.objects[MOVING_OBJECT].of.words;
        let angle = i32::from(words[STAR_WORDS_ANGLE]);
        words[STAR_WORDS_DOWN] = scene_sine(&core.scene_sines, angle) >> 6;
        words[STAR_WORDS_DEPTH] = scene_cosine(&core.scene_sines, angle) >> 6;
    }

    /// `SceneFlightMoveStars`: moves the stars and draws them behind the
    /// names that are there already.
    pub fn flight_move_stars(
        &mut self,
        view: &View,
        picture: &Picture,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        self.stars_move(view, picture, random, time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        CLOUD_COLOURS, CLOUD_COLUMNS, CLOUD_FAR_ROWS, CLOUD_ROWS, CLOUD_WIDE_COLUMNS,
        FALLING_STAR_PARTS, FIREWORK_TILES, FLIGHT_DAY_CELLS, FLIGHT_DAY_COLOURS,
        FLIGHT_DAY_LIGHTS, FLIGHT_LAND_TILES, FLIGHT_MORE_COLOURS, FLIGHT_NIGHT_CELLS,
        FLIGHT_NIGHT_COLOURS, FLIGHT_NIGHT_ROWS, FLIGHT_SPRITE_COLOURS, FLYER_COLOURS, FLYER_TILES,
        MOON_CELLS, ReadySize, SCENE_DIGITS, SCENE_SCRIPTS, STAR_DUST_CELLS, ScenePart,
    };
    use crate::video::picture::{Cell, Tile, VideoResources};

    fn tables() -> SceneFlightTables {
        let motions = vec![0u16; FIREWORK_LAST + 2];
        SceneFlightTables {
            flight_land_tiles: vec![Tile::default(); FLIGHT_LAND_TILES],
            flight_night_map: vec![0; FLIGHT_NIGHT_CELLS * FLIGHT_NIGHT_ROWS],
            flight_day_map: vec![0; FLIGHT_DAY_CELLS * FLIGHT_DAY_CELLS],
            flight_night_colours: vec![0; FLIGHT_NIGHT_COLOURS],
            flight_day_colours: vec![[0; FLIGHT_DAY_COLOURS]; FLIGHT_DAY_LIGHTS],
            flight_sprite_colours: vec![0; FLIGHT_SPRITE_COLOURS],
            flight_more_colours: vec![0; FLIGHT_MORE_COLOURS],
            firework_tiles: vec![Tile::default(); FIREWORK_TILES],
            firework_steps: vec![[2, 0], [1, 1]],
            firework_motions: motions,
            firework_parts: vec![ScenePart::default(); 2],
            firework_parts_starts: vec![0, 1, 2],
            ready_tiles: Vec::new(),
            ready_tile_starts: vec![0; READY_PICTURES + 1],
            ready_sizes: vec![
                ReadySize {
                    wide: 8,
                    high: 4
                };
                READY_PICTURES
            ],
            ready_parts: vec![
                ScenePart {
                    tile: READY_FIRST_TILE as u16 + 1,
                    ..ScenePart::default()
                };
                3
            ],
            ready_parts_starts: vec![0, 3, 3, 3, 3],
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

    #[test]
    fn flyer_circle_draw_and_sway_update_words_and_figures() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState {
            flight_video: crate::scene::flight_view::FlightVideoState::default(),
            ..SceneState::default()
        };
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_RADIUS] = 0x100;
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_ANGLE] = 0;
        scene.flyer_circle();
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_X], 128);
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_Y], 104);
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_DISTANCE] = 0x80;
        scene.flight.turn = 3;
        let mut picture = Picture::new();
        let view = View::default();
        scene.flyer_draw(&video, &mut picture, &view);
        assert!(scene.flight.flyer_shows);
        assert_eq!(picture.figures.len(), 1);
        assert_eq!(picture.figures[0].layer, LAYER_1 as u8);
        scene.frame = 0;
        scene.flight.sway = 4;
        scene.flyer_sway();
        assert_eq!(scene.flight.sway_x, 0.0);
        assert!(scene.flight.sway_y < 0.0);
        scene.flyer_pick_picture();
    }

    #[test]
    fn ready_picture_draws_parts_and_sets_box() {
        let tables = tables();
        let mut resources = VideoResources::new();
        let _video = SceneVideo::new(&mut resources);
        let mut picture = Picture::new();
        let view = View::default();
        let mut scene = SceneState::default();
        scene.flight.ready = 0;
        scene.flight.lines = FLIGHT_BOX;
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_X] = 0x80;
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_Y] = 0x70;
        scene.objects[MOVING_OBJECT].of.words[FLYER_WORDS_ANGLE] = 0;
        scene.flyer_draw_picture(&mut picture, &view, &tables);
        assert_eq!(scene.sprites.drawn_count, 3);
        assert_eq!(scene.flight.ready_frames, 1);
        assert!(scene.flight.box_shows);
        assert_eq!(scene.flight.box_.wide, 8.0);
        assert_eq!(scene.sprites.lists[0][0].tile, FLIGHT_READY_TILE + 1);
        scene.sprites_clear();
        for _ in 0..3 {
            scene.flyer_draw_picture(&mut picture, &view, &tables);
            scene.sprites_clear();
        }
        scene.flyer_draw_picture(&mut picture, &view, &tables);
        assert_eq!(scene.flight.ready_step, 1);
        assert_eq!(scene.sprites.lists[0][0].tile, FLIGHT_READY_TILE + 1);
        assert_eq!(
            scene.sprites.lists[0][1].tile,
            FLIGHT_READY_TILE + 1 + 4
        );
    }

    #[test]
    fn fireworks_and_star_course_step() {
        let tables = tables();
        let core = core();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut scene = SceneState::default();
        scene.flight_fireworks_start(&tables, &mut random, &time);
        assert_eq!(scene.flight_flyer.fireworks[0].x, 0x80);
        assert_eq!(scene.flight_flyer.fireworks[1].x, 0xA0);
        assert_eq!(scene.flight_flyer.fireworks[0].frames_left, 1);
        scene.companion_draw(&tables, &mut random, &time);
        assert_eq!(scene.sprites.drawn_count, 2);
        assert_eq!(scene.flight_flyer.fireworks[0].frames_left, 2);
        assert_eq!(scene.flight_flyer.fireworks[0].shows, 0);
        scene.objects[MOVING_OBJECT].of.words[STAR_WORDS_ANGLE] = 128;
        scene.flight_star_course(&core);
        assert!(scene.objects[MOVING_OBJECT].of.words[STAR_WORDS_DEPTH] != 0);
        assert!(scene.objects[MOVING_OBJECT].of.words[STAR_WORDS_DOWN] != 0);
    }
}
