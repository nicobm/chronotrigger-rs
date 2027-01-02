//! `craft_flight.c`: the flight under the ground, from the cabin and from
//! outside the craft.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    CRAFT_CABIN_COLUMNS, CRAFT_CABIN_FIRST, CRAFT_CABIN_ROWS, CRAFT_COLOURS, CRAFT_GLOWS,
    CRAFT_MOTION_STEP, CRAFT_PART_ABOVE, CRAFT_PART_BELOW, CRAFT_PART_SPARKS, CRAFT_ROCK_CELLS,
    CRAFT_ROCK_FIRST, CRAFT_ROCK_TILES, CRAFT_SIDE_HIGH, CRAFT_SIDE_WIDE, CRAFT_SPARKS,
    CRAFT_TURNS_FIRST, SceneCoreTables, SceneCraftTables, ScenePart, SceneScript,
};
use crate::scene::colours::copy_colours;
use crate::scene::ground::{scene_ground_edge, scene_ground_rows, scene_sine_fine};
use crate::scene::video::{SCENE_MAP_WIDTH, SCENE_PLANE_CELLS, SceneVideo};
use crate::scene::{
    ColourFade, ColourFadeKind, ColourFadeParts, CraftState, MOVING_OBJECT, SceneEye, SceneGround,
    SceneHost, SceneState, VIEW_OBJECT,
};
use crate::system::game::PlayTime;
use crate::system::window_wipe::{RandomState, system_random};
use crate::video::lines::{
    LINE_BLEND_LAYERS, LINE_FIXED, LINE_SUBTRACT, LINE_USE_FIXED, LineSet, LINES_FIRST, LINES_LAST,
};
use crate::video::picture::{
    Cell, GROUND_REPEATS, LAYER_1, LAYER_2, LAYER_SPRITES, Picture, SCREEN_WIDTH, SHOW_1, SHOW_2,
    SHOW_BACKDROP, SHOW_SPRITES, VideoResources, WINDOW_WIN1, WindowEdge,
};
use crate::video::view::View;

const CABIN_LINE: i16 = 0xA8;
const PLANE_SIDE: i32 = 1024;
const FULL_GLOW: i32 = 31;
const BEAM_WINDOW: usize = 0;
const VIEW_SIZE: usize = 0;
const VIEW_SCROLL_X: usize = 1;
const VIEW_SCROLL_Y: usize = 2;
const VIEW_CENTRE_X: usize = 3;
const VIEW_CENTRE_Y: usize = 4;
const VIEW_ANGLE: usize = 5;
const VIEW_NEARNESS: usize = 8;
const CRAFT_DISTANCE: usize = 0;
const CRAFT_X: usize = 1;
const CRAFT_Y: usize = 2;
const CRAFT_WINDOW: usize = 6;

fn grey(level: i32) -> i32 {
    level | (level << 5) | (level << 10)
}

fn lowered(picture: &Picture, view: &View) -> i32 {
    if picture.tall {
        picture.rows_below(view)
    } else {
        0
    }
}

fn across(x: f32, view: &View) -> f32 {
    let middle = SCREEN_WIDTH as f32 / 2.0;
    middle
        + (x - middle) * (SCREEN_WIDTH as f32 + 2.0 * f32::from(view.margin))
            / SCREEN_WIDTH as f32
}

fn line_index(line: i32) -> Option<usize> {
    usize::try_from(line - LINES_FIRST).ok()
}

fn part_list<'a>(
    all: &'a [ScenePart],
    starts: &[u16],
    list: usize,
) -> Option<&'a [ScenePart]> {
    let first = usize::from(*starts.get(list)?);
    let end = usize::from(*starts.get(list + 1)?);
    all.get(first..end)
}

fn craft_eye(words: &[i16; 16]) -> SceneEye {
    SceneEye {
        centre_x: f32::from(words[VIEW_CENTRE_X]),
        centre_y: f32::from(words[VIEW_CENTRE_Y]),
        scroll_x: f32::from(words[VIEW_SCROLL_X]),
        scroll_y: f32::from(words[VIEW_SCROLL_Y]),
    }
}

fn lrintf(value: f32) -> i32 {
    value.round_ties_even() as i32
}

fn lay_cabin(
    video: &SceneVideo,
    resources: &mut VideoResources,
    tables: &SceneCraftTables,
) {
    let map = video.maps[LAYER_1];
    let ledge = tables.craft_cabin_map.first().copied().unwrap_or_default();
    let dark = tables
        .craft_cabin_map
        .get((CRAFT_CABIN_ROWS - 1) * CRAFT_CABIN_COLUMNS)
        .copied()
        .unwrap_or_default();
    for column in 0..SCENE_MAP_WIDTH as u32 {
        for row in 0..CRAFT_CABIN_ROWS as u32 {
            let cell = if (column as usize) < CRAFT_CABIN_COLUMNS {
                tables
                    .craft_cabin_map
                    .get(row as usize * CRAFT_CABIN_COLUMNS + column as usize)
                    .copied()
                    .unwrap_or_default()
            } else if row == 0 {
                ledge
            } else {
                dark
            };
            if let Some(slot) = resources.map_at(map, column, row) {
                *slot = cell;
            }
        }
    }
    resources.map_changed(map, 0, CRAFT_CABIN_ROWS as u32);
}

impl SceneState {
    /// `SceneCraftStart`: sets up the craft's art, maps, colours and scripts.
    #[allow(clippy::too_many_arguments)]
    pub fn craft_start(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        tables: &SceneCraftTables,
        core: &SceneCoreTables,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        resources.tiles_write(
            video.plane_tiles,
            CRAFT_ROCK_FIRST as u32,
            tables
                .craft_rock_tiles
                .get(..CRAFT_ROCK_TILES)
                .unwrap_or(&tables.craft_rock_tiles),
        );
        for row in 0..SCENE_PLANE_CELLS as u32 {
            for column in 0..SCENE_PLANE_CELLS as u32 {
                let at = (row as usize % CRAFT_ROCK_CELLS) * CRAFT_ROCK_CELLS
                    + column as usize % CRAFT_ROCK_CELLS;
                let tile = u16::from(tables.craft_rock_map.get(at).copied().unwrap_or(0));
                if let Some(slot) = resources.map_at(video.plane_map, column, row) {
                    *slot = Cell {
                        tile,
                        ..Cell::default()
                    };
                }
            }
            resources.map_changed(video.plane_map, row, 1);
        }
        let cabin_count = usize::try_from(tables.craft_cabin_tile_count).unwrap_or(usize::MAX);
        let cabin_tiles = &tables.craft_cabin_tiles[..cabin_count.min(tables.craft_cabin_tiles.len())];
        resources.tiles_write(video.tiles, CRAFT_CABIN_FIRST as u32, cabin_tiles);
        resources.tiles_write(video.sprite_tiles, CRAFT_CABIN_FIRST as u32, cabin_tiles);
        for row in 0..CRAFT_SIDE_HIGH {
            let first = row * CRAFT_SIDE_WIDE;
            let Some(tiles) = tables.craft_side_tiles.get(first..first + CRAFT_SIDE_WIDE) else {
                continue;
            };
            resources.tiles_write(video.sprite_tiles, (16 * row) as u32, tiles);
        }
        resources.tiles_write(
            video.sprite_tiles,
            CRAFT_TURNS_FIRST as u32,
            &tables.craft_turn_tiles[..usize::try_from(tables.craft_turn_tile_count)
                .unwrap_or(usize::MAX)
                .min(tables.craft_turn_tiles.len())],
        );
        lay_cabin(video, resources, tables);
        for (index, slot) in screen.iter_mut().enumerate().take(CRAFT_COLOURS.min(256)) {
            *slot = tables.craft_colours.get(index).copied().unwrap_or(0);
        }
        copy_colours(screen, shown);
        self.craft = CraftState {
            row: CABIN_LINE,
            motion_frames: 1,
            motion: tables.craft_motion_steps.wrapping_sub(1) as u8,
            ..CraftState::default()
        };
        self.script_start(VIEW_OBJECT, SceneScript::CraftView, &core.scene_script_starts);
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );
        self.script_start(MOVING_OBJECT, SceneScript::Craft, &core.scene_script_starts);
        video.layer_shows(picture, LAYER_1, video.tiles);
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.wide = true;
        picture.tall = true;
    }

    /// `SceneCraftShowGround`: from now on the craft is seen from outside.
    pub fn craft_show_ground(&mut self) {
        self.craft.outside = true;
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_SIZE] = 0xFF;
        words[VIEW_SCROLL_Y] = 0;
        words[VIEW_CENTRE_Y] = 0x70;
        self.end_task();
    }

    /// `SceneCraftShowSky`: from now on the rock is seen from the cabin.
    pub fn craft_show_sky(&mut self, picture: &mut Picture) {
        self.craft.outside = false;
        self.objects[VIEW_OBJECT].of.words[VIEW_SIZE] = 0x80;
        picture.mode = 1;
        picture.main = SHOW_1 | SHOW_SPRITES;
        picture.sub = 0;
        picture.window_main = 0;
        self.end_task();
    }

    /// `SceneCraftTasksGround`: the frame's tasks for the outside picture.
    pub fn craft_tasks_ground(&mut self) {
        self.frame_tasks(&[
            SceneRoutine::ObjectA,
            SceneRoutine::ObjectB,
            SceneRoutine::CraftScrollAcross,
            SceneRoutine::CraftDrawScaled,
        ]);
    }

    /// `SceneCraftTasksSky`: the frame's tasks for the cabin picture.
    pub fn craft_tasks_sky(&mut self) {
        self.frame_tasks(&[
            SceneRoutine::CraftDrawShaking,
            SceneRoutine::ObjectA,
            SceneRoutine::ObjectB,
            SceneRoutine::CraftScrollDown,
        ]);
    }

    /// The original wrapping of a ground scroll: when it comes in from below
    /// the carry from the comparison adds one dot too many.
    fn scroll_on(place: u16, nearness: u16) -> u16 {
        let moved = place.wrapping_add(nearness);
        let over = moved.wrapping_sub(PLANE_SIDE as u16);
        if over & 0x8000 == 0 {
            return over;
        }
        if moved & 0x8000 != 0 {
            return moved
                .wrapping_add(PLANE_SIDE as u16)
                .wrapping_add(1);
        }
        moved
    }

    /// `SceneCraftScrollAcross`: the wall goes by across.
    pub fn craft_scroll_across(&mut self) {
        let words = &self.objects[VIEW_OBJECT].of.words;
        let scroll = Self::scroll_on(
            words[VIEW_SCROLL_X] as u16,
            words[VIEW_NEARNESS] as u16,
        );
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_SCROLL_X] = scroll as i16;
        words[VIEW_CENTRE_X] = scroll
            .wrapping_add(SCREEN_WIDTH as u16 / 2) as i16;
    }

    /// `SceneCraftScrollDown`: ceiling and floor come nearer.
    pub fn craft_scroll_down(&mut self) {
        const EYE_BEHIND: u16 = 0x81;
        let words = &self.objects[VIEW_OBJECT].of.words;
        let scroll = Self::scroll_on(
            words[VIEW_SCROLL_Y] as u16,
            words[VIEW_NEARNESS] as u16,
        );
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_SCROLL_Y] = scroll as i16;
        words[VIEW_CENTRE_Y] = scroll.wrapping_sub(EYE_BEHIND) as i16;
    }

    /// `SceneCraftDriftScroll`: the wall sinks three dots a frame.
    pub fn craft_drift_scroll(&mut self) {
        let words = &mut self.objects[VIEW_OBJECT].of.words;
        words[VIEW_SCROLL_Y] = words[VIEW_SCROLL_Y].wrapping_add(3);
    }

    fn craft_side_size(&self) -> f32 {
        const AS_IT_IS: f32 = 0x80 as f32;
        let distance = self.objects[MOVING_OBJECT].of.words[CRAFT_DISTANCE];
        AS_IT_IS / if distance > 0 { f32::from(distance) } else { 1.0 }
    }

    fn craft_show_tunnel(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        const FAR: i16 = 120;
        const CEILING_NEAR: i32 = 0xFF;
        const FLOOR_FROM: i32 = 0x80;
        const FLOOR_NEAR: i32 = 0x20;
        const STEP: i32 = 2;
        let words = self.objects[VIEW_OBJECT].of.words;
        let from = craft_eye(&words);
        let first = picture.first_line(view);
        let end = i32::from(self.craft.row) + lowered(picture, view);
        let edges = picture.ground(video.plane_tiles, video.plane_map, first, end);
        let mut rock = SceneGround {
            angle: f32::from(words[VIEW_ANGLE]),
            length: (i32::from(words[VIEW_SIZE]) & 0xFF) as f32,
            ..SceneGround::default()
        };
        rock.first = FAR;
        rock.end = end as i16;
        rock.nearness = (FLOOR_NEAR - STEP * (FLOOR_FROM - i32::from(FAR))) as f32;
        rock.step = STEP as f32;
        scene_ground_rows(edges, &from, &rock);
        rock.first = first as i16;
        rock.end = FAR;
        rock.nearness = (CEILING_NEAR - STEP * first) as f32;
        rock.step = -STEP as f32;
        scene_ground_rows(edges, &from, &rock);
        for line in first..=picture.last_line(view) {
            const LIGHT_FROM: i32 = 112;
            const LIGHT_TO: i32 = 128;
            const SINKS: i32 = 39;
            let opening = i32::from(self.craft.opening);
            let above = LIGHT_FROM - 2 * opening - 1 - line;
            let below = line - LIGHT_TO - opening.min(SINKS);
            let mut level = FULL_GLOW;
            if above > 0 {
                level = if above < FULL_GLOW { FULL_GLOW - above } else { 0 };
            } else if below > 0 {
                level = if below < FULL_GLOW {
                    FULL_GLOW + 1 - below
                } else {
                    1
                };
            }
            let glow = if line < end { grey(level) } else { 0 };
            picture.lines_tall(LINE_FIXED).set(line, glow);
            picture.line_set_tall(
                LineSet::Main,
                line,
                if line < end {
                    SHOW_2 | SHOW_SPRITES
                } else {
                    SHOW_1 | SHOW_SPRITES
                },
            );
        }
        picture.ground.layer = LAYER_2 as u8;
        picture.math_subtract = false;
        picture.math_with_sub = false;
        picture.math_layers = SHOW_2;
    }

    fn craft_show_wall(&mut self, video: &SceneVideo, picture: &mut Picture, view: &View) {
        const WALL_FIRST: i32 = 26;
        const WALL_END: i32 = 198;
        const BRIGHT: i32 = WALL_FIRST + 32;
        const BRIGHT_END: i32 = 166;
        const NEAREST: f32 = 0xFF as f32;
        const SINES: i32 = 3;
        let words = self.objects[VIEW_OBJECT].of.words;
        let from = craft_eye(&words);
        let first = picture.first_line(view);
        let end = picture.last_line(view) + 1;
        let edges = picture.ground(video.plane_tiles, video.plane_map, first, end);
        for line in first..=end {
            let inside = if line < WALL_FIRST {
                0
            } else if line > WALL_END {
                WALL_END - WALL_FIRST
            } else {
                line - WALL_FIRST
            };
            let nearness = NEAREST + scene_sine_fine((inside * SINES) as f32) * NEAREST / 2.0;
            let size = (i32::from(words[VIEW_SIZE]) & 0xFF) as f32 / nearness;
            let edge = scene_ground_edge(&from, line, f32::from(words[VIEW_ANGLE]), size);
            if let Some(index) = line_index(line)
                && let Some(slot) = edges.get_mut(index)
            {
                *slot = edge;
            }
        }
        for line in first..end {
            let beam = line >= i32::from(self.craft.beam_first)
                && line < i32::from(self.craft.beam_end);
            let level = if line < BRIGHT {
                BRIGHT - line
            } else if line >= BRIGHT_END {
                line - BRIGHT_END
            } else {
                0
            };
            picture
                .lines_tall(LINE_FIXED)
                .set(line, grey(level.min(FULL_GLOW)));
            picture.lines_tall(LINE_SUBTRACT).set(line, i32::from(!beam));
            picture.lines_tall(LINE_USE_FIXED).set(line, i32::from(!beam));
            picture
                .lines_tall(LINE_BLEND_LAYERS)
                .set(line, i32::from(if beam { SHOW_BACKDROP } else { SHOW_1 }));
        }
    }

    /// `SceneCraftShowScroll`: shows the rock as it is seen now, and the
    /// craft before it.
    pub fn craft_show_scroll(
        &mut self,
        video: &SceneVideo,
        picture: &mut Picture,
        view: &View,
    ) {
        picture.ground_off();
        picture.lines_off(LINE_SUBTRACT);
        picture.lines_off(LINE_USE_FIXED);
        picture.lines_off(LINE_BLEND_LAYERS);
        picture.line_sets_off(LineSet::Main);
        picture.ground.layer = LAYER_1 as u8;
        picture.ground.outside = GROUND_REPEATS;
        if self.craft.outside {
            self.craft_show_wall(video, picture, view);
        } else {
            self.craft_show_tunnel(video, picture, view);
        }
        if self.craft.outside && self.craft.side_shows {
            picture.figures = vec![self.craft_side_view];
        } else {
            picture.figures.clear();
        }
        self.craft.side_shows = false;
        self.craft.beam_first = 0;
        self.craft.beam_end = 0;
    }

    /// `SceneCraftOpenLines`: opens the light between ceiling and floor.
    pub fn craft_open_lines(&mut self, picture: &Picture, view: &View) {
        const LIGHT_FROM: i32 = 112;
        if LIGHT_FROM - 2 * i32::from(self.craft.opening) > picture.first_line(view) {
            self.craft.opening = self.craft.opening.wrapping_add(1);
        }
    }

    /// `SceneCraftSetBand`: puts the cabin's front where its sprites are.
    pub fn craft_set_band(&mut self, picture: &mut Picture, view: &View) {
        const BAND_TOP_LINE: i16 = 0xA7;
        let x = self.objects[MOVING_OBJECT].of.words[CRAFT_X];
        let low = lowered(picture, view);
        let aside = i32::from(self.craft.row < BAND_TOP_LINE);
        if let Some(layer) = picture.layer.get_mut(LAYER_1) {
            layer.scroll_x = x.wrapping_neg().wrapping_sub(aside as i16);
            layer.scroll_y = -(i32::from(self.craft.row) + low + 1) as i16;
        }
    }

    /// `SceneCraftDrawShaking`: draws the cabin's front, shaking up and down.
    pub fn craft_draw_shaking(
        &mut self,
        picture: &Picture,
        view: &View,
        tables: &SceneCraftTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        const ABOVE: i32 = -0x28;
        const BELOW: i32 = 0x12;
        let x = i32::from(self.objects[MOVING_OBJECT].of.words[CRAFT_X]) + SCREEN_WIDTH as i32 / 2;
        let mask = i32::from(self.craft.sway);
        self.craft.row =
            ((i32::from(system_random(random, time)) & mask) + i32::from(CABIN_LINE)) as i16;
        let y = i32::from(self.craft.row) + lowered(picture, view);
        if self.craft.sparks_change {
            let sparks = self.craft.sparks;
            self.draw_parts(&sparks, x, y + ABOVE);
        } else if let Some(parts) = part_list(
            &tables.craft_parts,
            &tables.craft_parts_starts,
            CRAFT_PART_SPARKS,
        ) {
            self.draw_parts(parts, x, y + ABOVE);
        }
        if let Some(parts) = part_list(
            &tables.craft_parts,
            &tables.craft_parts_starts,
            CRAFT_PART_BELOW,
        ) {
            self.draw_parts(
                parts,
                x,
                y + BELOW + i32::from(system_random(random, time) & 1),
            );
        }
        if let Some(parts) = part_list(
            &tables.craft_parts,
            &tables.craft_parts_starts,
            CRAFT_PART_ABOVE,
        ) {
            self.draw_parts(parts, x, y + ABOVE);
        }
    }

    fn craft_glow_at(
        &self,
        place: &ScenePart,
        tables: &SceneCraftTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) -> ScenePart {
        let choice = usize::from(system_random(random, time)) % CRAFT_GLOWS;
        let mut glow = tables
            .craft_glows
            .get(choice)
            .copied()
            .unwrap_or_default();
        glow.x = place.x;
        glow.y = place.y;
        glow
    }

    /// `SceneCraftFlicker`: the glows and sparks at the cabin's front flicker.
    pub fn craft_flicker(
        &mut self,
        tables: &SceneCraftTables,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        const SIDES: [i16; 2] = [0x38, -0x40];
        let Some(list) = part_list(
            &tables.craft_parts,
            &tables.craft_parts_starts,
            CRAFT_PART_SPARKS,
        ) else {
            return;
        };
        let (Some(place0), Some(place1)) = (list.first().copied(), list.get(1).copied()) else {
            return;
        };
        let mut count = 0usize;
        let glow0 = self.craft_glow_at(&place0, tables, random, time);
        let glow1 = self.craft_glow_at(&place1, tables, random, time);
        if let Some(slot) = self.craft.sparks.get_mut(count) {
            *slot = glow0;
            count += 1;
        }
        if let Some(slot) = self.craft.sparks.get_mut(count) {
            *slot = glow1;
            count += 1;
        }
        for side in SIDES {
            let pair = usize::from(system_random(random, time)) % (CRAFT_SPARKS / 2);
            for one in 0..2 {
                let index = 2 * pair + one;
                let Some(mut spark) = tables.craft_sparks.get(index).copied() else {
                    continue;
                };
                spark.x = spark.x.wrapping_add(side);
                if let Some(slot) = self.craft.sparks.get_mut(count) {
                    *slot = spark;
                    count += 1;
                }
            }
        }
        self.craft.sparks_change = true;
    }

    /// `SceneCraftDrawScaled`: draws the craft from its side, scaled by its
    /// distance.
    pub fn craft_draw_scaled(&mut self, video: &SceneVideo, view: &View) {
        const SHOWN_PALETTE: u32 = 1;
        const RIGHT: i16 = 5;
        const HALF_WIDE: i16 = CRAFT_SIDE_WIDE as i16 * 4;
        let size = self.craft_side_size();
        let words = self.objects[MOVING_OBJECT].of.words;
        let x = across(
            f32::from(words[CRAFT_X]) + f32::from(RIGHT) + f32::from(HALF_WIDE) * size,
            view,
        );
        let y = f32::from(words[CRAFT_Y]);
        let mut figure = Picture::figure(
            video.sprite_tiles,
            0,
            CRAFT_SIDE_WIDE as u32,
            CRAFT_SIDE_HIGH as u32,
            SHOWN_PALETTE,
            x,
            y,
            size,
            0.0,
        );
        figure.layer = LAYER_1 as u8;
        self.craft_side_view = figure;
        self.craft.side_shows = true;
    }

    /// `SceneCraftTakeSize`: makes the round window as large as the craft.
    pub fn craft_take_size(&mut self) {
        const ROUND_IT: f32 = 3.0;
        const HALF_HIGH: f32 = (CRAFT_SIDE_HIGH * 4) as f32;
        let window = (HALF_HIGH * self.craft_side_size() + ROUND_IT) as i16;
        self.objects[MOVING_OBJECT].of.words[CRAFT_WINDOW] = window;
    }

    /// `SceneCraftRoundWindow`: the round beam that draws the craft on.
    pub fn craft_round_window(&mut self, picture: &mut Picture, view: &View) {
        let words = self.objects[MOVING_OBJECT].of.words;
        let radius = f32::from(words[CRAFT_WINDOW]);
        let middle = across(f32::from(words[CRAFT_X]) + radius, view);
        let y = i32::from(words[CRAFT_Y]);
        let last = (picture.last_column(view) + 1) as f32;
        let edges = picture.window_edges(BEAM_WINDOW);
        for edge in LINES_FIRST..=LINES_LAST + 1 {
            let away = (edge - y) as f32;
            let value = if away.abs() < radius {
                let left = middle - (radius * radius - away * away).sqrt();
                WindowEdge { left, right: last }
            } else {
                WindowEdge::default()
            };
            if let Some(index) = line_index(edge)
                && let Some(slot) = edges.get_mut(index)
            {
                *slot = value;
            }
        }
        if let Some(slot) = picture.window_use.get_mut(LAYER_1) {
            *slot = WINDOW_WIN1;
        }
        if let Some(slot) = picture.window_use.get_mut(LAYER_SPRITES) {
            *slot = WINDOW_WIN1;
        }
        let window = i32::from(words[CRAFT_WINDOW]);
        self.craft.beam_first = (y - window) as i16;
        self.craft.beam_end = (y + window) as i16;
    }

    /// `SceneCraftDrawParts`: draws the craft as it banks to and fro.
    pub fn craft_draw_parts(
        &mut self,
        view: &View,
        tables: &SceneCraftTables,
    ) {
        self.craft.motion_frames = self.craft.motion_frames.wrapping_sub(1);
        if self.craft.motion_frames == 0 {
            let steps = tables.craft_motion_steps;
            if steps != 0 {
                self.craft.motion = ((u32::from(self.craft.motion) + 1) % steps) as u8;
                let at = CRAFT_MOTION_STEP * usize::from(self.craft.motion);
                self.craft.motion_frames = tables.craft_motion.get(at).copied().unwrap_or(1);
            }
        }
        let at = CRAFT_MOTION_STEP * usize::from(self.craft.motion);
        let Some(&list_index) = tables.craft_motion.get(at + 1) else {
            return;
        };
        let Some(parts) = part_list(
            &tables.craft_turns,
            &tables.craft_turns_starts,
            usize::from(list_index),
        ) else {
            return;
        };
        let words = self.objects[MOVING_OBJECT].of.words;
        let x = lrintf(across(f32::from(words[CRAFT_X]), view));
        self.draw_parts(parts, x, i32::from(words[CRAFT_Y]));
    }

    /// `SceneCraftStartFade`: the rock's glowing colours come out of white.
    pub fn craft_start_fade(&mut self, screen: &[u16; 256], shown: &mut [u16; 256]) {
        if let Some(fade) = self.colour_fades.first_mut() {
            *fade = ColourFade {
                kind: ColourFadeKind::Light,
                first: 0x20,
                count: 0x20,
                step: 1,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::All,
                level: 0xFF,
                end: 0,
            };
        }
        self.run_sound_system(screen, shown);
    }

    /// `SceneCraftStartTwoFades`: cabin and what is on it go to white.
    pub fn craft_start_two_fades(&mut self, screen: &[u16; 256], shown: &mut [u16; 256]) {
        if let Some(fade) = self.colour_fades.first_mut() {
            *fade = ColourFade {
                kind: ColourFadeKind::Light,
                first: 0x80,
                count: 0x40,
                step: 8,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::All,
                level: 0,
                end: 0xFF,
            };
        }
        if let Some(fade) = self.colour_fades.get_mut(1) {
            *fade = ColourFade {
                kind: ColourFadeKind::Light,
                first: 0x50,
                count: 0x30,
                step: 8,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::All,
                level: 0,
                end: 0xFF,
            };
        }
        self.run_sound_system(screen, shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN};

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

    fn tables() -> SceneCraftTables {
        let mut rock = vec![0u8; CRAFT_ROCK_CELLS * CRAFT_ROCK_CELLS];
        rock[0] = 3;
        let mut motion = vec![0u8; CRAFT_MOTION_STEP * 3];
        motion[0] = 1;
        motion[1] = 0;
        motion[2] = 2;
        motion[3] = 1;
        motion[4] = 3;
        motion[5] = 2;
        SceneCraftTables {
            craft_rock_tiles: vec![Default::default(); CRAFT_ROCK_TILES],
            craft_rock_map: rock,
            craft_colours: vec![0x1234; CRAFT_COLOURS],
            craft_cabin_tiles: vec![Default::default(); 4],
            craft_cabin_tile_count: 4,
            craft_cabin_map: vec![Cell::default(); CRAFT_CABIN_COLUMNS * CRAFT_CABIN_ROWS],
            craft_side_tiles: vec![Default::default(); CRAFT_SIDE_WIDE * CRAFT_SIDE_HIGH],
            craft_turn_tiles: vec![Default::default(); 4],
            craft_turn_tile_count: 4,
            craft_glows: vec![ScenePart::default(); CRAFT_GLOWS],
            craft_sparks: vec![ScenePart::default(); CRAFT_SPARKS],
            craft_parts: vec![ScenePart::default(); 6],
            craft_parts_starts: vec![0, 2, 4, 6],
            craft_motion: motion,
            craft_motion_steps: 3,
            craft_turns: vec![ScenePart::default(); 3],
            craft_turns_starts: vec![0, 1, 2, 3],
        }
    }

    #[test]
    fn craft_start_lays_rock_cabin_colours_and_scripts() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let core = core();
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut host = Host;
        scene.craft_start(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            &tables,
            &core,
            &mut host,
            false,
        );
        assert_eq!(scene.craft.row, CABIN_LINE);
        assert_eq!(scene.craft.motion_frames, 1);
        assert_eq!(scene.craft.motion, 2);
        assert_eq!(screen[0], 0x1234);
        assert_eq!(shown[0], 0x1234);
        assert_eq!(picture.layer[LAYER_1].tiles, Some(video.tiles));
        assert_eq!(picture.sprite_tiles, Some(video.sprite_tiles));
        assert!(picture.wide && picture.tall);
        assert_eq!(
            resources
                .map_cell(video.plane_map, 0, 0)
                .map(|cell| cell.tile),
            Some(3)
        );
        let set = resources.tile_set(video.sprite_tiles).expect("sprites");
        assert_eq!(
            set.tiles[CRAFT_CABIN_FIRST].dots,
            crate::video::picture::Tile::default().dots
        );
    }

    #[test]
    fn craft_motion_and_views_update_the_picture() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let view = View::default();
        let mut scene = SceneState::default();
        scene.craft.outside = true;
        scene.objects[MOVING_OBJECT].of.words[CRAFT_X] = 0x100;
        scene.objects[MOVING_OBJECT].of.words[CRAFT_Y] = 0x80;
        scene.objects[MOVING_OBJECT].of.words[CRAFT_DISTANCE] = 0x80;
        scene.craft_tasks_ground();
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::ObjectA));
        assert_eq!(scene.tasks.frame[2], Some(SceneRoutine::CraftScrollAcross));
        scene.craft_scroll_across();
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_CENTRE_X], 0x80);
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_Y] = 0;
        scene.craft_scroll_down();
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_CENTRE_Y], -0x81);
        scene.craft_draw_scaled(&video, &view);
        assert!(scene.craft.side_shows);
        assert_eq!(scene.craft_side_view.layer, LAYER_1 as u8);
        scene.craft_take_size();
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[CRAFT_WINDOW], 11);
        scene.craft_round_window(&mut picture, &view);
        assert_eq!(picture.window_use[LAYER_1], WINDOW_WIN1);
        assert_eq!(picture.window_use[LAYER_SPRITES], WINDOW_WIN1);
        assert_eq!(scene.craft.beam_first, 0x80 - 11);
        assert_eq!(scene.craft.beam_end, 0x80 + 11);
        scene.craft_show_scroll(&video, &mut picture, &view);
        assert_eq!(picture.figures.len(), 1);
        assert!(!scene.craft.side_shows);
        assert!(picture.ground.on);
        assert_eq!(picture.ground.layer, LAYER_1 as u8);
        scene.craft_draw_parts(&view, &tables);
        assert!(scene.sprites.drawn_count > 0);
    }

    #[test]
    fn craft_flicker_shaking_fades_and_cabin_lines_work() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let tables = tables();
        let mut picture = Picture::new();
        let view = View::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let mut scene = SceneState {
            craft: CraftState {
                row: CABIN_LINE,
                opening: 4,
                sway: 3,
                ..CraftState::default()
            },
            ..SceneState::default()
        };
        scene.craft_flicker(&tables, &mut random, &time);
        assert!(scene.craft.sparks_change);
        assert_eq!(scene.sprites.drawn_count, 0);
        scene.craft_draw_shaking(&picture, &view, &tables, &mut random, &time);
        assert!(scene.sprites.drawn_count >= 6);
        scene.sprites_clear();
        scene.craft.sparks_change = false;
        scene.craft_draw_shaking(&picture, &view, &tables, &mut random, &time);
        assert!(scene.sprites.drawn_count >= 4);
        scene.craft_show_scroll(&video, &mut picture, &view);
        assert!(picture.ground.on);
        assert_eq!(picture.ground.layer, LAYER_2 as u8);
        assert_eq!(picture.math_layers, SHOW_2);
        scene.craft.opening = 4;
        let before = scene.craft.opening;
        scene.craft_open_lines(&picture, &view);
        assert!(scene.craft.opening >= before);
        let screen = [0u16; 256];
        let mut shown = [0xFFFFu16; 256];
        scene.craft_start_fade(&screen, &mut shown);
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Light);
        assert_eq!(scene.colour_fades[0].first, 0x20);
        scene.craft_start_two_fades(&screen, &mut shown);
        assert_eq!(scene.colour_fades[1].first, 0x50);
        assert_eq!(scene.colour_fades[1].count, 0x30);
        let mut scene2 = SceneState::default();
        scene2.tasks.blank_runs = true;
        scene2.tasks.running = 0;
        scene2.craft_show_ground();
        assert!(scene2.craft.outside);
        assert_eq!(scene2.objects[VIEW_OBJECT].of.words[VIEW_CENTRE_Y], 0x70);
        scene2.craft_show_sky(&mut picture);
        assert!(!scene2.craft.outside);
        assert_eq!(picture.mode, 1);
        scene2.tasks.blank_runs = true;
        scene2.tasks.running = 0;
        scene2.craft_set_band(&mut picture, &view);
        scene2.craft_draw_parts(&view, &tables);
        assert!(scene2.sprites.drawn_count > 0);
    }

    #[test]
    fn craft_scroll_wrap_and_high_band_keep_original_extra_dot() {
        let mut scene = SceneState::default();
        scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_X] = 0;
        scene.objects[VIEW_OBJECT].of.words[VIEW_NEARNESS] = -1;
        scene.craft_scroll_across();
        // The original arrives at 1024 instead of 1023 when it wraps from
        // below.
        assert_eq!(scene.objects[VIEW_OBJECT].of.words[VIEW_SCROLL_X], 1024);
        assert_eq!(
            scene.objects[VIEW_OBJECT].of.words[VIEW_CENTRE_X],
            1024 + SCREEN_WIDTH as i16 / 2
        );
        let mut picture = Picture::new();
        let view = View::default();
        scene.objects[MOVING_OBJECT].of.words[CRAFT_X] = 10;
        scene.craft.row = 0xA0;
        scene.craft_set_band(&mut picture, &view);
        assert_eq!(picture.layer[LAYER_1].scroll_x, -11);
        scene.craft.row = 0xB0;
        scene.craft_set_band(&mut picture, &view);
        assert_eq!(picture.layer[LAYER_1].scroll_x, -10);
    }
}
