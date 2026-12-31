//! `race_sprites.c`: the bike race's gauges: markers, signs, numbers and boost bar.

use crate::data::tables::scenes::{
    RACE_BOOST_READY, RACE_BOOST_WAITS, RACE_LARGE_PARTS, RACE_MARK_PLAYER, RACE_MARK_RIVAL,
    RACE_PART_GAUGE, RACE_PART_START, RACE_PART_TITLE, RACE_SMALL_PARTS, SceneCoreTables,
    SceneRaceTables,
};
use crate::scene::race::{COURSE_END, RaceBike, RaceStep, SIDE_PARTS};
use crate::scene::video::SceneVideo;
use crate::scene::{MOVING_OBJECT, SceneState};
use crate::video::picture::{Picture, Sprite, VideoResources};
use crate::video::view::View;

const COURSE_RIGHT: i32 = 0xB8;
const COURSE_RIGHT_OTHER: i32 = 0xD8;
const COURSE_LEFT: i32 = 0x21;
const RIGHT_OF_END: i32 = 5;
const FIRST_LINE: i32 = 0xC0;
const ROAD_BIKES_WHEEL: usize = 13;
const WHEEL_FRAMES: u8 = 4;

fn foot(picture: &Picture, view: &View) -> i32 {
    picture.rows_below(view)
}

impl SceneState {
    fn draw_marker(
        &mut self,
        tables: &SceneRaceTables,
        view: &View,
        picture: &Picture,
        which: usize,
        of: RaceBike,
    ) {
        let other_form = self.race.other_form;
        let end = if other_form {
            COURSE_RIGHT_OTHER
        } else {
            COURSE_RIGHT
        };
        let x = f32::from((end + RIGHT_OF_END) as i16)
            - f32::from((end - COURSE_LEFT) as i16) * of.place as f32 / COURSE_END as f32;
        let y = f32::from((FIRST_LINE + foot(picture, view)) as i16)
            + of.side as f32 / (SIDE_PARTS * 8) as f32;
        let Some(part) = tables.race_markers.get(which).copied() else {
            return;
        };
        let x_i = x as i16;
        let y_i = y as i16;
        self.sprite_add(Sprite {
            x: x_i,
            y: y_i,
            x_part: ((x - f32::from(x_i)) * 256.0) as u8,
            y_part: ((y - f32::from(y_i)) * 256.0) as u8,
            tile: part.tile,
            palette: part.palette,
            priority: part.priority,
            hflip: part.hflip,
            vflip: part.vflip,
            ..Sprite::default()
        });
    }

    fn draw_race_signs(
        &mut self,
        tables: &SceneRaceTables,
        view: &View,
        picture: &Picture,
    ) {
        const MOVED: i32 = COURSE_RIGHT_OTHER - COURSE_RIGHT;
        let other_form = self.race.other_form;
        let foot = foot(picture, view);
        for index in 0..RACE_LARGE_PARTS {
            let Some(part) = tables.race_large_parts.get(index).copied() else {
                continue;
            };
            let start = (RACE_PART_START..RACE_PART_TITLE).contains(&index);
            if index != RACE_PART_GAUGE || !other_form {
                let x = if start && other_form { MOVED } else { 0 };
                let y = if index == RACE_PART_TITLE { 0 } else { foot };
                self.draw_part(&part, x, y);
            }
        }
        if !other_form {
            let parts = tables
                .race_small_parts
                .get(..RACE_SMALL_PARTS)
                .unwrap_or(&tables.race_small_parts);
            self.draw_parts(parts, 0, foot);
        }
    }

    fn draw_race_numbers(
        &mut self,
        tables: &SceneRaceTables,
        core: &SceneCoreTables,
        view: &View,
        picture: &Picture,
    ) {
        const BOOST_X: i32 = 0xEA;
        const BOOST_Y: i32 = 0xD0;
        const BOOST_WIDE: i32 = 8;
        const NUMBERS_X: i32 = 0x10;
        const WAY_Y: i32 = 0x0E;
        const POINTS_Y: i32 = 0x18;
        const MOST_SHOWN: i32 = 1000;
        let foot = foot(picture, view);
        let boosts = self.race.boosts;
        let boost_wait = self.race.boost_wait;
        for left in (1..=boosts).rev() {
            let ready = left == 1 && boost_wait == 0;
            let index = if ready {
                RACE_BOOST_READY
            } else {
                RACE_BOOST_WAITS
            };
            if let Some(part) = tables.race_boosts.get(index).copied() {
                self.draw_part(
                    &part,
                    BOOST_X - BOOST_WIDE * i32::from(boosts - left),
                    BOOST_Y + foot,
                );
            }
        }
        self.draw_race_signs(tables, view, picture);
        let mut way = 0i32;
        if self.race.step == RaceStep::Runs as u8 {
            way = ((COURSE_END - self.race.player.place) >> 9) - i32::from(self.race.way_less);
        }
        let shown = if (0..=MOST_SHOWN).contains(&way) { way } else { 0 };
        self.draw_number(shown as u16, NUMBERS_X, WAY_Y, &core.scene_digits);
        self.draw_number((self.race.points / 2) as u16, NUMBERS_X, POINTS_Y, &core.scene_digits);
    }

    /// `SceneRaceDraw`: turns the bikes' wheels and draws the gauges.
    pub fn race_draw(
        &mut self,
        picture: &Picture,
        tables: &SceneRaceTables,
        core: &SceneCoreTables,
        view: &View,
    ) {
        if self.objects[MOVING_OBJECT].of.words[ROAD_BIKES_WHEEL] == 0 {
            self.race.phase = 1;
            self.race.phase_frames = 0;
        } else {
            self.race.phase_frames = self.race.phase_frames.wrapping_add(1);
            if self.race.phase_frames >= WHEEL_FRAMES {
                self.race.phase ^= 1;
                self.race.phase_frames = 0;
            }
        }
        if self.race.watched {
            return;
        }
        if self.race.step == RaceStep::Runs as u8 && !self.race.lost {
            let player_near = !self.race.rival_nearer;
            let player = self.race.player;
            let rival = self.race.rival;
            if player_near {
                self.draw_marker(tables, view, picture, RACE_MARK_PLAYER, player);
                self.draw_marker(tables, view, picture, RACE_MARK_RIVAL, rival);
            } else {
                self.draw_marker(tables, view, picture, RACE_MARK_RIVAL, player);
                self.draw_marker(tables, view, picture, RACE_MARK_PLAYER, rival);
            }
        }
        self.draw_race_numbers(tables, core, view, picture);
    }

    /// `RaceGaugeShow`: draws the boost bar into its two tiles.
    pub fn race_gauge_show(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
    ) {
        const TILES: usize = 2;
        const FIRST_TILE: u32 = 0x118;
        const BAR_LINES: usize = 2;
        const BAR_COLOUR: u8 = 8;
        if self.race.gauge == self.race.gauge_drawn {
            return;
        }
        self.race.gauge_drawn = self.race.gauge;
        let gauge = usize::from(self.race.gauge);
        let Some(set) = resources.tile_set_mut(video.sprite_tiles) else {
            return;
        };
        for line in 0..BAR_LINES {
            for column in 0..TILES * 8 {
                let tile_index = FIRST_TILE as usize + column / 8;
                if let Some(tile) = set.tiles.get_mut(tile_index) {
                    tile.dots[line][column % 8] = if column < gauge { BAR_COLOUR } else { 0 };
                }
            }
        }
        resources.tiles_changed(video.sprite_tiles, FIRST_TILE, TILES as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        RACE_BOOST_LOOKS, RACE_EQUAL_DIGITS, RACE_MARKS, RACE_PHASES, RACE_STEERS, RACE_WAYS,
        SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::scene::race::RaceState;
    use crate::scene::SceneState;
    use crate::video::picture::VideoResources;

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
        let marker = ScenePart {
            tile: 0x44,
            ..ScenePart::default()
        };
        let boost = ScenePart {
            tile: 0x55,
            ..ScenePart::default()
        };
        SceneRaceTables {
            race_colours: vec![0; 256],
            race_land_tiles: vec![Default::default(); 128],
            race_land: vec![0; 512 * 512],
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
            race_wide_land: vec![0; 512 * 512],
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
            race_boosts: vec![boost; RACE_BOOST_LOOKS],
            race_markers: vec![marker; RACE_MARKS],
            race_steer_buttons: vec![0; 2 * RACE_WAYS],
            race_equal_digits: vec![0; RACE_EQUAL_DIGITS],
        }
    }

    #[test]
    fn race_draw_marks_bikes_and_draws_numbers() {
        let core = core();
        let tables = tables();
        let view = View::default();
        let picture = Picture::new();
        let mut scene = SceneState {
            race: RaceState {
                step: RaceStep::Runs as u8,
                player: RaceBike {
                    place: 0x10000,
                    side: 0x2000,
                    ..RaceBike::default()
                },
                boosts: 2,
                boost_wait: 1,
                points: 42,
                way_less: 24,
                ..RaceState::default()
            },
            ..SceneState::default()
        };
        scene.race_draw(&picture, &tables, &core, &view);
        assert_eq!(scene.race.phase, 1);
        assert_eq!(scene.sprites.drawn_count, 18);
        assert!(scene.sprites.lists[0].iter().any(|sprite| sprite.tile == 0x44));
        assert!(scene.sprites.lists[0].iter().any(|sprite| sprite.tile == 0x55));
    }

    #[test]
    fn gauge_bar_updates_its_two_tiles() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut scene = SceneState::default();
        scene.race.gauge = 10;
        scene.race.gauge_drawn = 0;
        scene.race_gauge_show(&video, &mut resources);
        assert_eq!(scene.race.gauge_drawn, 10);
        let set = resources.tile_set(video.sprite_tiles).expect("sprite tiles");
        assert_eq!(set.tiles[0x118].dots[0][0], 8);
        assert_eq!(set.tiles[0x119].dots[0][1], 8);
        assert_eq!(set.tiles[0x119].dots[0][2], 0);
        scene.race_gauge_show(&video, &mut resources);
        assert_eq!(scene.race.gauge_drawn, 10);
    }
}
