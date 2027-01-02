//! `race_course.c`: the bike race's speeds, steering, boosts, bumps, points
//! and ending.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    RACE_EQUAL_DIGITS, RACE_LAND_CELLS, SceneCoreTables, SceneRaceTables, SceneScript,
};
use crate::input::pads::{BUTTON_A, BUTTON_B, Buttons};
use crate::scene::race::{
    COURSE_END, PLACE_PARTS, ROAD_EDGE, ROAD_MIDDLE, RaceBike, RaceState, RaceStep, RaceSteer,
    SIDE_PARTS,
};
use crate::scene::{MOVING_OBJECT, SceneHost, SceneState, VIEW_OBJECT};
use crate::sound::{
    SOUND_EFFECT_LOWER, SOUND_EFFECT_PITCH, SOUND_MIDDLE, sound_song_plays,
};
use crate::state::SceneResult;

const RESULT_WON: u8 = 1;
const RESULT_LOST: u8 = 2;
const SLOWING: i32 = 0x80;
const GAUGE_FULL: u8 = 16;
const FRAMES_A_DOT: u16 = 8;
const PLAYER_AHEAD: u32 = 0x01;
const PLAYER_BEHIND: u32 = 0x02;
const PLAYER_LOW: u32 = 0x10;
const PLAYER_HIGH: u32 = 0x20;
const PLAYER_LONG: i32 = 0x100;
const RIVAL_LONG: i32 = 0xC0;
const BIKE_WIDE: i32 = 0x1000;
const ROAD_BIKES_WHEEL: usize = 13;
const VIEW_SCROLL_X: usize = 1;
const VIEW_ROAD_SPEED: usize = 9;

fn between(number: i32, least: i32, most: i32) -> i32 {
    if number < least {
        least
    } else if number > most {
        most
    } else {
        number
    }
}

fn add_points(race: &mut RaceState, points: i32) {
    let sum = race.points + points;
    race.points = if sum > 0 { sum } else { 0 };
}

fn speed_up(bike: &mut RaceBike, gain: i32, drives: bool) {
    bike.speed = if bike.speed > SLOWING {
        bike.speed - SLOWING
    } else {
        0
    };
    if drives {
        bike.speed += bike.gain;
    }
    bike.gain = if bike.speed > bike.limit { 0 } else { gain };
}

fn boost(race: &mut RaceState, held: Buttons) {
    const WAIT: u16 = 0x80;
    const BOOST: i32 = 0x1700;
    const TOP_SPEED: i32 = 0x7FFF;
    if race.boost_wait != 0 {
        if race.boosts != 0
            && race.boost_wait.is_multiple_of(FRAMES_A_DOT)
            && race.gauge < GAUGE_FULL
        {
            race.gauge += 1;
        }
        race.boost_wait -= 1;
        return;
    }
    if held & BUTTON_B == 0 {
        race.boost_held = false;
        return;
    }
    if race.boost_held {
        return;
    }
    race.boost_held = true;
    if race.boosts != 0 {
        race.boosts -= 1;
        race.boost_wait = WAIT;
        race.gauge = 0;
        race.player.speed = between(race.player.speed + BOOST, 0, TOP_SPEED);
    }
}

fn rival_steers(race: &mut RaceState) -> RaceSteer {
    const CLEAR: i32 = 0x20;
    const FAR_SIDE: i32 = 0x40;
    let player = race.player.side;
    let rival = race.rival.side;
    let column = player / SIDE_PARTS;
    race.rival_drives = race.step == RaceStep::Runs as u8;
    if !race.rival_drives {
        return RaceSteer::On;
    }
    if race.lead > 0 {
        add_points(race, 2);
        if (column - rival / SIDE_PARTS).abs() >= CLEAR {
            return RaceSteer::On;
        }
        return if column < FAR_SIDE {
            RaceSteer::Up
        } else {
            RaceSteer::Down
        };
    }
    add_points(race, -1);
    if player < rival {
        RaceSteer::Down
    } else {
        RaceSteer::Up
    }
}

fn push(bike: &mut RaceBike, up: bool, down: bool, growth: i32) {
    const STRONGEST: i32 = 0x210;
    const DYING: i32 = 0x10;
    bike.push_up = between(
        between(bike.push_up + if up { growth } else { 0 }, 0, STRONGEST) - DYING,
        0,
        STRONGEST,
    );
    bike.push_down = between(
        between(bike.push_down + if down { growth } else { 0 }, 0, STRONGEST) - DYING,
        0,
        STRONGEST,
    );
}

fn go_on(bike: &mut RaceBike) {
    bike.place += bike.speed >> 6;
    bike.side = between(bike.side + bike.push_up, 0, ROAD_EDGE);
    bike.side = between(bike.side - bike.push_down, 0, ROAD_EDGE);
}

fn how_they_lie(race: &RaceState) -> u32 {
    const ROOM_BEFORE: i32 = 0x200;
    const ROOM_BEHIND: i32 = 0x180;
    let player = race.player.place + PLAYER_LONG;
    let rival = race.rival.place + RIVAL_LONG;
    let mut lie = 0u32;
    if rival + ROOM_BEFORE < player {
        lie = PLAYER_AHEAD;
    } else if rival - ROOM_BEHIND >= player {
        lie = PLAYER_BEHIND;
    }
    if race.rival.side - BIKE_WIDE >= race.player.side {
        lie |= PLAYER_LOW;
    } else if race.rival.side + BIKE_WIDE < race.player.side {
        lie |= PLAYER_HIGH;
    }
    lie
}

fn add16c(a: u16, b: u16, carry: &mut bool) -> u16 {
    let total = u32::from(a) + u32::from(b) + u32::from(*carry);
    *carry = total > 0xFFFF;
    total as u16
}

fn sub16c(a: u16, b: u16, carry: &mut bool) -> u16 {
    add16c(a, !b, carry)
}

fn split_place(place: i32) -> (u16, u16) {
    (place as u32 as u16, (place as u32 >> 16) as u16)
}

fn join_place(low: u16, high: u16) -> i32 {
    ((u32::from(high) << 16) | u32::from(low)) as i32
}

/// The original lengthways bump. The bike thrown back loses only the high
/// word of the overlap from both of its words, so it hardly moves.
fn bump_lengthways(front: &mut RaceBike, front_long: i32, behind: &mut RaceBike, behind_long: i32) {
    let (mut front_low, mut front_high) = split_place(front.place);
    let (mut behind_low, mut behind_high) = split_place(behind.place);
    let mut carry = true;
    let front_low_start = sub16c(front_low, front_long as u16, &mut carry);
    let front_high_start = sub16c(front_high, 0, &mut carry);
    carry = false;
    let mut behind_low_start = add16c(behind_low, behind_long as u16, &mut carry);
    let mut behind_high_start = add16c(behind_high, 0, &mut carry);
    carry = true;
    behind_low_start = sub16c(behind_low_start, front_low_start, &mut carry);
    behind_high_start = sub16c(behind_high_start, front_high_start, &mut carry);
    front_low = add16c(front_low, behind_low_start, &mut carry);
    front_high = add16c(front_high, behind_high_start, &mut carry);
    behind_low = sub16c(behind_low, behind_high_start, &mut carry);
    behind_high = sub16c(behind_high, behind_high_start, &mut carry);
    front.place = join_place(front_low, front_high);
    behind.place = join_place(behind_low, behind_high);
    std::mem::swap(&mut front.speed, &mut behind.speed);
}

fn bump_sideways(low: &mut RaceBike, high: &mut RaceBike) {
    let overlap = low.side + BIKE_WIDE - high.side;
    low.side -= overlap;
    high.side += overlap;
    std::mem::swap(&mut low.push_up, &mut high.push_up);
    std::mem::swap(&mut low.push_down, &mut high.push_down);
}

fn bump(race: &mut RaceState) {
    const FOR_THE_FRONT: i32 = 20;
    const FOR_THE_BACK: i32 = -10;
    let before = race.apart_before;
    let mut player = race.player;
    let mut rival = race.rival;
    if before & PLAYER_AHEAD as u8 != 0 {
        bump_lengthways(&mut player, PLAYER_LONG, &mut rival, RIVAL_LONG);
    } else if before & PLAYER_BEHIND as u8 != 0 {
        bump_lengthways(&mut rival, RIVAL_LONG, &mut player, PLAYER_LONG);
    }
    if before & PLAYER_LOW as u8 != 0 {
        bump_sideways(&mut player, &mut rival);
    } else if before & PLAYER_HIGH as u8 != 0 {
        bump_sideways(&mut rival, &mut player);
    }
    race.player = player;
    race.rival = rival;
    if u32::from(before) == PLAYER_AHEAD {
        add_points(race, FOR_THE_FRONT);
    } else if u32::from(before) == PLAYER_BEHIND {
        add_points(race, FOR_THE_BACK);
    }
}

fn glide_to(bike: &mut RaceBike, goal: i32) {
    const STEP: i32 = 0x80;
    bike.side += between(goal - bike.side, -STEP, STEP);
}

fn marks_of(points: u16, equal_digits: &[u16]) -> u8 {
    const MARK_EQUAL_DIGITS: u8 = 1;
    const MARK_SEVENS: u8 = 2;
    const MARK_IN_ORDER: u8 = 3;
    const MARK_THOUSANDS: u8 = 4;
    const REACHED: [(u16, u8); 3] = [(1300, 0x20), (1500, 0x40), (2000, 0x80)];
    let mut marks = 0u8;
    if points == 777 {
        marks = MARK_SEVENS;
    } else if points == 123 || points == 1234 {
        marks = MARK_IN_ORDER;
    } else if points == 1000 || points == 2000 || points == 3000 {
        marks = MARK_THOUSANDS;
    } else {
        for value in equal_digits.iter().take(RACE_EQUAL_DIGITS) {
            if points == *value {
                marks = MARK_EQUAL_DIGITS;
            }
        }
    }
    for (reached, mark) in REACHED {
        if points >= reached {
            marks |= mark;
        }
    }
    marks
}

impl SceneState {
    fn look_after_line(&mut self) {
        const NEAR: i32 = 2048 * PLACE_PARTS;
        let middle = (self.race.player.place + self.race.rival.place) / 2;
        let near = middle < NEAR || (middle - COURSE_END).abs() < NEAR;
        if self.race.line_lies != near {
            self.race.line_lies = near;
            self.add_blank_task(if near {
                SceneRoutine::RaceStripBlank
            } else {
                SceneRoutine::RaceStripRestore
            });
        }
    }

    fn ride(
        &mut self,
        tables: &SceneRaceTables,
        held: Buttons,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const PLAYER_GAIN: i32 = 0x100;
        const RIVAL_GAIN: i32 = 0xF8;
        const PLAYER_PUSH: i32 = 0x28;
        const RIVAL_PUSH: i32 = 0x18;
        const VIEW_BEFORE: i32 = 139;
        const HALVES: i32 = 2 * PLACE_PARTS;
        const LAND: i32 = (RACE_LAND_CELLS * 8) as i32;
        let steer_up = self.race_steer_button(tables, RaceSteer::Up).unwrap_or(0);
        let steer_down = self.race_steer_button(tables, RaceSteer::Down).unwrap_or(0);
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        let race = &mut self.race;
        speed_up(&mut race.player, PLAYER_GAIN, true);
        speed_up(&mut race.rival, RIVAL_GAIN, race.rival_drives);
        if race.step == RaceStep::Runs as u8 {
            boost(race, held);
        }
        race.player.limit = if race.lead < 0 {
            race.player.limit_behind
        } else {
            race.player.limit_ahead
        };
        race.rival.limit = if race.lead < 0 {
            race.rival.limit_ahead
        } else {
            race.rival.limit_behind
        };
        let rival_turns = rival_steers(race);
        let up = held & steer_up != 0;
        let down = held & steer_down != 0;
        race.steers = if down {
            RaceSteer::Down as u8
        } else if up {
            RaceSteer::Up as u8
        } else {
            RaceSteer::On as u8
        };
        push(&mut race.player, up, down, PLAYER_PUSH);
        push(
            &mut race.rival,
            rival_turns == RaceSteer::Up,
            rival_turns == RaceSteer::Down,
            RIVAL_PUSH,
        );
        if race.step == RaceStep::Runs as u8 {
            let lie = how_they_lie(race);
            if lie == 0 {
                bump(race);
                if !without_sound {
                    host.sound_request(SOUND_EFFECT_LOWER, 0x98, SOUND_MIDDLE, 0);
                }
            } else {
                race.apart_before = lie as u8;
            }
            if !without_sound {
                host.sound_send_direct(SOUND_EFFECT_PITCH, (race.player.speed >> 8) as u8, 0, 0);
            }
        }
        go_on(&mut race.player);
        go_on(&mut race.rival);
        race.lead = (race.player.place - race.rival.place) / HALVES;
        let middle = race.player.place + race.rival.place + LAND * HALVES;
        words[VIEW_SCROLL_X] = ((middle / HALVES - VIEW_BEFORE) & (LAND - 1)) as i16;
        race.road_part = (middle % HALVES) as f32 / HALVES as f32;
    }

    fn won(
        &mut self,
        tables: &SceneRaceTables,
        result: &mut SceneResult,
    ) {
        const FADE_FRAMES: u8 = 5;
        const WINNERS_MUSIC: u8 = 0x1B;
        const WHEELS_TURN: i16 = 0x0FFF;
        const LOW_GOAL: i32 = 0x2000;
        const HIGH_GOAL: i32 = 0x6000;
        let high = self.race.player.side >= self.race.rival.side;
        result.race = RESULT_WON;
        result.points = (self.race.points / 2) as u16;
        result.marks = marks_of(result.points, &tables.race_equal_digits);
        self.race.kept_lead = self.race.lead;
        if self.race.other_form {
            self.race.rival.limit_ahead = 0x4000;
            self.race.rival.limit_behind = 0x4000;
        } else {
            self.race.player.limit_ahead = 0x7000;
            self.race.player.limit_behind = 0x7000;
        }
        self.objects[MOVING_OBJECT].of.words[ROAD_BIKES_WHEEL] = WHEELS_TURN;
        self.fade_frames = FADE_FRAMES;
        self.fade_left = FADE_FRAMES;
        self.music = WINNERS_MUSIC;
        self.can_pause = false;
        self.race_view_stands();
        self.add_frame_task(SceneRoutine::RaceWaitForMusic);
        self.race.step = RaceStep::Won as u8;
        self.race.player.push_up = 0;
        self.race.player.push_down = 0;
        self.race.player_goal = if high { HIGH_GOAL } else { LOW_GOAL };
        self.race.rival_goal = if high { LOW_GOAL } else { HIGH_GOAL };
        self.replace_task(Some(SceneRoutine::RaceAfterWin));
    }

    fn lost(&mut self, core: &SceneCoreTables, result: &mut SceneResult) {
        const SPEED_PARTS: i32 = 64 * PLACE_PARTS;
        let speed =
            (self.race.player.speed + self.race.rival.speed) as f32 / (2 * SPEED_PARTS) as f32;
        result.race = RESULT_LOST;
        self.race.lost = true;
        self.race_view_stands();
        let whole = speed as i16;
        self.objects[VIEW_OBJECT].of.words[VIEW_ROAD_SPEED] = whole;
        self.race.road_speed_part = speed - f32::from(whole);
        self.add_frame_task(SceneRoutine::RaceDrainPoints);
        self.script_start(
            VIEW_OBJECT,
            SceneScript::RaceLost,
            &core.scene_script_starts,
        );
        self.end_task();
    }

    /// `SceneRaceRun`: the frame task of the running race.
    pub fn race_run(
        &mut self,
        tables: &SceneRaceTables,
        core: &SceneCoreTables,
        host: &mut dyn SceneHost,
        result: &mut SceneResult,
        without_sound: bool,
    ) {
        const FRAMES_A_STEP: u16 = 64;
        self.race.frames = self.race.frames.wrapping_add(1);
        if self.race.player.place >= COURSE_END {
            self.won(tables, result);
            return;
        }
        if self.race.rival.place >= COURSE_END {
            self.lost(core, result);
            return;
        }
        if self.race.way_less != 0
            && (self.race.frames.wrapping_add(1)).is_multiple_of(FRAMES_A_STEP)
        {
            self.race.way_less -= 1;
        }
        self.look_after_line();
        let held = self.buttons;
        self.ride(tables, held, host, without_sound);
    }

    /// `SceneRaceAfterWin`: the bikes ride on by themselves, and A ends the
    /// scene.
    pub fn race_after_win(
        &mut self,
        tables: &SceneRaceTables,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        const LEFT_BEHIND: i32 = 1024;
        if !self.race.leaves && self.buttons & BUTTON_A != 0 {
            self.race.leaves = true;
            self.add_frame_task(SceneRoutine::FadeOutAndEnd);
        }
        self.look_after_line();
        if self.race.step == RaceStep::Won as u8 {
            self.race.rival_drives = self.race.other_form;
            if !without_sound {
                if self.race.other_form {
                    let player_goal = self.race.player_goal;
                    let rival_goal = self.race.rival_goal;
                    glide_to(&mut self.race.player, player_goal);
                    glide_to(&mut self.race.rival, rival_goal);
                } else {
                    glide_to(&mut self.race.player, ROAD_MIDDLE);
                }
                if self.race.kept_lead != 0 {
                    let lead = self.race.kept_lead;
                    self.race.kept_lead -= lead / 128 + if lead > 0 { 1 } else { -1 };
                }
                if self.race.kept_lead == 0
                    && !self.race.other_form
                    && self.race.lead >= LEFT_BEHIND
                    && self.race.player.side == ROAD_MIDDLE
                {
                    self.race.player.push_up = 0;
                    self.race.player.push_down = 0;
                    self.race.step = RaceStep::RidesOn as u8;
                    self.race.rival_gone = true;
                }
            }
        }
        self.ride(tables, 0, host, without_sound);
    }

    /// `SceneRaceWaitForMusic`: once the winner's music plays, the closing
    /// look round begins.
    pub fn race_wait_for_music(&mut self, core: &SceneCoreTables, without_sound: bool) {
        if without_sound || !sound_song_plays() {
            return;
        }
        self.frame = 0;
        self.script_start(VIEW_OBJECT, SceneScript::RaceWon, &core.scene_script_starts);
        self.replace_task(Some(SceneRoutine::RaceSettleView));
    }

    /// `SceneRaceDrainPoints`: counts the player's points down to nothing.
    pub fn race_drain_points(&mut self) {
        const PARTS: [i32; 4] = [2000, 200, 20, 2];
        if !self.frame.is_multiple_of(4) {
            return;
        }
        for part in PARTS {
            if self.race.points >= part {
                self.race.points -= part;
                return;
            }
        }
        self.race.points = 0;
        self.end_task();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        RACE_BOOST_LOOKS, RACE_LARGE_PARTS, RACE_LAND_TILES, RACE_MARKS, RACE_PHASES,
        RACE_SMALL_PARTS, RACE_STEERS, RACE_WAYS, SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::video::picture::{Cell, Tile};

    struct Host {
        sent: Vec<(u8, u8, u8, u8)>,
        direct: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.sent.push((c, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, c: u8, v1: u8, v2: u8, v3: u8) {
            self.direct.push((c, v1, v2, v3));
        }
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
        let mut steer = vec![0u16; 2 * RACE_WAYS];
        for (index, slot) in steer.iter_mut().enumerate() {
            *slot = if index < RACE_WAYS {
                0x0800
            } else {
                0x0400
            };
        }
        SceneRaceTables {
            race_colours: vec![0; 256],
            race_land_tiles: vec![Tile::default(); RACE_LAND_TILES],
            race_land: vec![0; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_city_tiles: vec![Tile::default(); 512],
            race_mountain_tiles: vec![Tile::default(); 4],
            race_sky_tiles: vec![Tile::default(); 4],
            race_bike_tiles: vec![Tile::default(); 4],
            race_sprite_tiles: vec![Tile::default(); 4],
            race_mountain_tile_count: 4,
            race_sky_tile_count: 4,
            race_bike_tile_count: 4,
            race_sprite_tile_count: 4,
            race_mountains: vec![Cell::default(); 256 * 3],
            race_sky: vec![Cell::default(); 256 * 12],
            race_wide_land_tiles: vec![Tile::default(); 4],
            race_wide_land_tile_count: 4,
            race_wide_land: vec![0; RACE_LAND_CELLS * RACE_LAND_CELLS],
            race_wide_city_tiles: vec![Tile::default(); 512],
            race_wide_mountain_tiles: vec![Tile::default(); 4],
            race_wide_sky_tiles: vec![Tile::default(); 4],
            race_wide_mountain_tile_count: 4,
            race_wide_sky_tile_count: 4,
            race_wide_mountains: vec![Cell::default(); 256 * 3],
            race_wide_sky: vec![Cell::default(); 256 * 12],
            race_player_pictures: vec![0; RACE_STEERS * RACE_PHASES * RACE_WAYS],
            race_rival_pictures: vec![0; RACE_PHASES * RACE_WAYS],
            race_large_parts: vec![ScenePart::default(); RACE_LARGE_PARTS],
            race_small_parts: vec![ScenePart::default(); RACE_SMALL_PARTS],
            race_boosts: vec![ScenePart::default(); RACE_BOOST_LOOKS],
            race_markers: vec![ScenePart::default(); RACE_MARKS],
            race_steer_buttons: steer,
            race_equal_digits: vec![111, 222, 333, 444, 555, 666, 888, 999, 1111, 2222, 3333],
        }
    }

    #[test]
    fn run_rides_both_bikes_and_uses_buttons() {
        let tables = tables();
        let core = core();
        let mut host = Host {
            sent: Vec::new(),
            direct: Vec::new(),
        };
        let mut result = SceneResult::default();
        let mut scene = SceneState {
            race: RaceState {
                player: RaceBike {
                    gain: 0x100,
                    limit_ahead: 0x4000,
                    limit_behind: 0x4000,
                    place: 0x1000,
                    side: 0x4000,
                    ..RaceBike::default()
                },
                rival: RaceBike {
                    gain: 0xF8,
                    limit_ahead: 0x3000,
                    limit_behind: 0x5000,
                    place: 0xF00,
                    side: 0x3000,
                    ..RaceBike::default()
                },
                boost_held: true,
                rival_drives: true,
                ..RaceState::default()
            },
            ..SceneState::default()
        };
        scene.race.frames = 0;
        scene.buttons = BUTTON_B;
        scene.race_run(&tables, &core, &mut host, &mut result, false);
        assert_eq!(scene.race.frames, 1);
        assert!(scene.race.player.place > 0x1000);
        assert!(scene.race.rival.place > 0xF00);
        assert!(!host.direct.is_empty());
        assert!(!host.sent.is_empty());
        assert_eq!(result.race, 0);
    }

    #[test]
    fn lengthways_bump_throws_the_back_bike_only_by_the_overlap_high_word() {
        let mut front = RaceBike {
            place: 0x0002_0000,
            speed: 0x1000,
            ..RaceBike::default()
        };
        let mut behind = RaceBike {
            place: 0x0002_FE40,
            speed: 0x2000,
            ..RaceBike::default()
        };
        bump_lengthways(&mut front, PLAYER_LONG, &mut behind, RIVAL_LONG);
        assert_eq!(front.place, 0x0003_0001);
        assert_eq!(behind.place, 0x0001_FE3E);
        assert_eq!(front.speed, 0x2000);
        assert_eq!(behind.speed, 0x1000);
    }

    #[test]
    fn win_sets_result_marks_and_after_win_flow() {
        let tables = tables();
        let core = core();
        let mut host = Host {
            sent: Vec::new(),
            direct: Vec::new(),
        };
        let mut result = SceneResult::default();
        let mut scene = SceneState {
            race: RaceState {
                player: RaceBike {
                    place: COURSE_END,
                    side: 0x5000,
                    ..RaceBike::default()
                },
                rival: RaceBike {
                    side: 0x3000,
                    ..RaceBike::default()
                },
                points: 2468,
                ..RaceState::default()
            },
            tasks: crate::scene::SceneTasks {
                frame: {
                    let mut frame = [None; crate::scene::FRAME_TASKS];
                    frame[0] = Some(SceneRoutine::RaceRun);
                    frame
                },
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.race_run(&tables, &core, &mut host, &mut result, false);
        assert_eq!(result.race, RESULT_WON);
        assert_eq!(result.points, 1234);
        assert_eq!(result.marks, 3);
        assert_eq!(scene.race.step, RaceStep::Won as u8);
        assert_eq!(scene.music, 0x1B);
        assert_eq!(scene.fade_frames, 5);
        assert!(!scene.can_pause);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::RaceAfterWin));
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::RaceWaitForMusic));
        assert_eq!(scene.race.player_goal, 0x6000);
        assert_eq!(scene.race.rival_goal, 0x2000);
        scene.buttons = BUTTON_A;
        scene.tasks.running = 0;
        scene.race_after_win(&tables, &mut host, false);
        assert!(scene.race.leaves);
        assert_eq!(scene.tasks.frame[2], Some(SceneRoutine::FadeOutAndEnd));
    }

    #[test]
    fn loss_sets_result_speed_and_drains_points() {
        let tables = tables();
        let core = core();
        let mut host = Host {
            sent: Vec::new(),
            direct: Vec::new(),
        };
        let mut result = SceneResult::default();
        let mut scene = SceneState {
            race: RaceState {
                player: RaceBike {
                    place: 0x1000,
                    speed: 0x8000,
                    ..RaceBike::default()
                },
                rival: RaceBike {
                    place: COURSE_END,
                    speed: 0x4000,
                    ..RaceBike::default()
                },
                points: 2001,
                ..RaceState::default()
            },
            tasks: crate::scene::SceneTasks {
                frame: {
                    let mut frame = [None; crate::scene::FRAME_TASKS];
                    frame[0] = Some(SceneRoutine::RaceRun);
                    frame
                },
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.race_run(&tables, &core, &mut host, &mut result, false);
        assert_eq!(result.race, RESULT_LOST);
        assert!(scene.race.lost);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::RaceDrainPoints));
        assert!(scene.race.road_speed_part.abs() < 1e-6 || scene.race.road_speed_part > 0.0);
        scene.frame = 4;
        scene.tasks.running = 1;
        scene.race_drain_points();
        assert_eq!(scene.race.points, 1);
        scene.race_drain_points();
        assert_eq!(scene.race.points, 0);
        assert_eq!(scene.tasks.frame[1], None);
    }
}

