//! `warp.c`: the way through time seen from the craft: the bent first layer,
//! its waves and colours, and the short form's ragged wipe.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{SceneCoreTables, SceneScript};
use crate::scene::video::{FIELD_MAP_CELLS, SCENE_MAP_WIDTH, SceneVideo};
use crate::scene::{
    ColourFade, ColourFadeKind, ColourFadeParts, MOVING_OBJECT, SCENE_SHORT, SceneHost,
    SceneState, VIEW_OBJECT,
};
use crate::system::game::PlayTime;
use crate::system::window_wipe::{
    RandomState, WipeState, WipeWay, window_wipe_draw, window_wipe_step,
};
use crate::video::lines::LINE_SCROLL_Y;
use crate::video::picture::{
    Cell, Figure, LAYERS, LAYER_1, LAYER_2, Picture, SHOW_1, SHOW_2, SHOW_SPRITES, TileMapId,
    TileSetId, VideoResources, WINDOW_WIN2,
};
use crate::video::view::View;

const CELLS: i32 = 32;
const DOTS: i32 = 8;
const SIDE: i32 = CELLS * DOTS;
const ROUND: i32 = FIELD_MAP_CELLS as i32;
const ROUND_DOTS: i32 = ROUND * DOTS;
const EMPTY_ROWS: i32 = 10;
const EMPTY_TILE: usize = 0x100;
const UPPER_LINES: i32 = 70;
const SHEET_TILES: u32 = 16;
const STRIP_TILES: u32 = 2;
const STRIPS_A_ROW: u32 = SHEET_TILES / STRIP_TILES;
const SHEET_ROWS: u32 = (ROUND as u32 / STRIPS_A_ROW) * CELLS as u32;
const BENDS: f32 = SIDE as f32 / 2.0;
const SLOPES: u32 = 8;
const COPIES: usize = 3;
const COLUMNS_MOST: usize = 1024;
const WIPE_WINDOW: usize = 1;
const WARP_SLOPE: usize = 0;
const WARP_FRAMES_LEFT: usize = 2;

/// The field layers a warp takes over. The field module supplies them; the
/// warp never changes the place's own maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpField {
    pub ground_tiles: TileSetId,
    pub maps: [TileMapId; LAYERS],
}

/// The warp's bent art, colours and wave.
#[derive(Clone, Debug, Default)]
pub struct WarpState {
    pub art: Vec<u8>,
    pub bent_tiles: Option<TileSetId>,
    pub is_pattern: bool,
    pub has_sides: bool,
    pub travelled: u16,
    pub slope: u8,
}

fn place_column(column: i32, has_sides: bool) -> u32 {
    (column as u32) % if has_sides { ROUND as u32 } else { CELLS as u32 }
}

fn layer_is_pattern(
    resources: &VideoResources,
    field: WarpField,
) -> bool {
    let first = resources
        .map_cell(field.maps[LAYER_1], 0, 0)
        .unwrap_or_default();
    for n in 0..CELLS * CELLS {
        let cell = resources
            .map_cell(
                field.maps[LAYER_1],
                (n % CELLS) as u32,
                (n / CELLS) as u32,
            )
            .unwrap_or_default();
        if cell.tile != first.tile || cell.palette != first.palette {
            return false;
        }
    }
    true
}

fn take_bent_layer(
    state: &mut WarpState,
    video: &SceneVideo,
    resources: &VideoResources,
    field: WarpField,
    view: &View,
) {
    let empty = if state.has_sides && view.margin > 0 {
        UPPER_LINES
    } else {
        EMPTY_ROWS * DOTS
    };
    let empty_tile = resources
        .tile_set(field.ground_tiles)
        .and_then(|set| set.tiles.get(EMPTY_TILE))
        .copied()
        .unwrap_or_default();
    let mut art = vec![0u8; (SIDE * ROUND_DOTS) as usize];
    for y in 0..SIDE {
        for column in 0..ROUND_DOTS {
            let x = place_column(column / DOTS, state.has_sides) as i32 * DOTS + column % DOTS;
            let dot = if y < empty {
                empty_tile.dots[(y % DOTS) as usize][(x % DOTS) as usize]
            } else {
                video.dot_of(
                    resources,
                    field.ground_tiles,
                    field.maps[LAYER_1],
                    x,
                    y,
                )
            };
            art[(y * ROUND_DOTS + column) as usize] = dot;
        }
    }
    state.art = art;
}

fn take_flat_layer(
    state: &WarpState,
    video: &SceneVideo,
    resources: &mut VideoResources,
    field: WarpField,
) {
    let map = video.maps[LAYER_2];
    for row in 0..2 * CELLS {
        let layer = if row < CELLS { LAYER_2 } else { LAYER_1 };
        for column in -(SCENE_MAP_WIDTH as i32) / 2..SCENE_MAP_WIDTH as i32 / 2 {
            let inside = (0..CELLS).contains(&column);
            let from = if inside || state.has_sides {
                place_column(column, state.has_sides)
            } else {
                (column as u32) & 1
            };
            let cell = if inside || state.is_pattern || state.has_sides {
                resources
                    .map_cell(
                        field.maps[layer],
                        from,
                        (row as u32) % CELLS as u32,
                    )
                    .unwrap_or_default()
            } else {
                Cell::default()
            };
            if let Some(slot) = resources.map_at(map, column as u32, row as u32) {
                *slot = cell;
            }
        }
    }
    resources.map_changed(map, 0, (2 * CELLS) as u32);
}

fn strip_tile(column: u32) -> u32 {
    column / STRIPS_A_ROW * CELLS as u32 * SHEET_TILES
        + column % STRIPS_A_ROW * STRIP_TILES
}

fn column_of(dot: f32, slope: u8, travelled: u16) -> f32 {
    let height = f32::from(slope) * SLOPES as f32;
    let at = dot + f32::from(travelled);
    let round = ((at + height) / SIDE as f32).floor() * SIDE as f32;
    let inside = at - round;
    let inside = if inside < BENDS + height {
        (inside + height) / (1.0 + f32::from(slope) / SLOPES as f32)
    } else {
        BENDS + (inside - BENDS - height) / (1.0 - f32::from(slope) / SLOPES as f32)
    };
    inside + round - f32::from(travelled)
}

fn colour_effects(
    state: &mut SceneState,
    kind: ColourFadeKind,
    speed: u8,
    from: u8,
    to: u8,
) {
    const FIRSTS: [u8; 2] = [32, 80];
    for (index, first) in FIRSTS.into_iter().enumerate() {
        if let Some(fade) = state.colour_fades.get_mut(index) {
            *fade = ColourFade {
                kind,
                first,
                count: 32,
                step: speed,
                clock: 0,
                frames: 1,
                parts: ColourFadeParts::All,
                level: from,
                end: to,
            };
        }
    }
}

fn make_sheets(
    state: &mut WarpState,
    resources: &mut VideoResources,
    frame: u16,
) {
    let tiles = if let Some(tiles) = state.bent_tiles {
        tiles
    } else {
        let tiles = resources.add_tile_set(256, SHEET_TILES * SHEET_ROWS);
        state.bent_tiles = Some(tiles);
        tiles
    };
    let slope = state.slope;
    let Some(set) = resources.tile_set_mut(tiles) else {
        return;
    };
    for y in 0..SIDE {
        let aside = if ((y ^ i32::from(frame)) & 1) != 0 {
            i32::from(slope)
        } else {
            0
        };
        for column in 0..ROUND {
            let first = strip_tile(column as u32) + (y / DOTS) as u32 * SHEET_TILES;
            for dot in 0..DOTS + 2 {
                let tile_index = first + (dot / DOTS) as u32;
                let source = (column * DOTS + dot - 1 + aside).rem_euclid(ROUND_DOTS);
                let value = state
                    .art
                    .get((y * ROUND_DOTS + source) as usize)
                    .copied()
                    .unwrap_or(0);
                if let Some(tile) = set.tiles.get_mut(tile_index as usize) {
                    tile.dots[(y % DOTS) as usize][(dot % DOTS) as usize] = value;
                }
            }
        }
    }
    let count = SHEET_TILES * SHEET_ROWS;
    resources.tiles_changed(tiles, 0, count);
}

fn lay_strips(
    state: &WarpState,
    picture: &Picture,
    view: &View,
) -> Vec<Figure> {
    let Some(tiles) = state.bent_tiles else {
        return Vec::new();
    };
    let slope = state.slope;
    let travelled = state.travelled;
    let first = ((picture.first_column(view) - i32::from(slope) * SLOPES as i32) as f32
        / DOTS as f32)
        .floor() as i32
        - 1;
    let top = if picture.tall && picture.rows_above(view) > 0 {
        -1
    } else {
        0
    };
    let end = if picture.tall && picture.rows_below(view) > 0 {
        2
    } else {
        1
    };
    let max = COPIES * COLUMNS_MOST;
    let mut strips = Vec::new();
    let mut column = first;
    while strips.len() + COPIES <= max {
        let left = column_of((column * DOTS) as f32, slope, travelled);
        let right = column_of(((column + 1) * DOTS) as f32, slope, travelled);
        let dot = (right - left) / DOTS as f32;
        if left > (picture.last_column(view) + 1) as f32 {
            break;
        }
        if right <= picture.first_column(view) as f32 {
            column += 1;
            continue;
        }
        let left = left - dot;
        let right = left + STRIP_TILES as f32 * DOTS as f32 * dot;
        for copy in top..end {
            let top_y = (copy * SIDE) as f32;
            let bottom_y = ((copy + 1) * SIDE) as f32;
            strips.push(Figure {
                tiles: Some(tiles),
                tile: strip_tile((column as u32) % ROUND as u32) as u16,
                wide: STRIP_TILES as u8,
                high: CELLS as u8,
                first_colour: 0,
                layer: LAYER_1 as u8,
                corner: [
                    [left, top_y],
                    [right, top_y],
                    [left, bottom_y],
                    [right, bottom_y],
                ],
            });
        }
        column += 1;
    }
    strips
}

impl SceneState {
    fn warp_short_form(&self) -> bool {
        self.number & SCENE_SHORT != 0
    }

    fn warp_fade_done(&self) -> bool {
        self.colour_fades
            .first()
            .is_some_and(|fade| fade.kind == ColourFadeKind::None)
    }

    /// `SceneWarpSetUp`: takes over the place's layers as they stand and sets
    /// up the warp's scripts, layers and colour runs.
    #[allow(clippy::too_many_arguments)]
    pub fn warp_setup(
        &mut self,
        video: &SceneVideo,
        resources: &mut VideoResources,
        picture: &mut Picture,
        screen: &mut [u16; 256],
        shown: &mut [u16; 256],
        field: WarpField,
        field_has_sides: bool,
        core: &SceneCoreTables,
        view: &View,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        let is_pattern = layer_is_pattern(resources, field);
        let has_sides = !is_pattern && field_has_sides;
        self.warp.is_pattern = is_pattern;
        self.warp.has_sides = has_sides;
        take_bent_layer(&mut self.warp, video, resources, field, view);
        take_flat_layer(&self.warp, video, resources, field);
        self.warp.travelled = 0;
        self.warp.slope = 0;
        let short = self.warp_short_form();
        let view_script = if short {
            SceneScript::WarpShort
        } else {
            SceneScript::Warp
        };
        let moving_script = if short {
            SceneScript::WarpGroundShort
        } else {
            SceneScript::WarpGround
        };
        self.script_start(VIEW_OBJECT, view_script, &core.scene_script_starts);
        self.script_start(MOVING_OBJECT, moving_script, &core.scene_script_starts);
        self.script_run(
            VIEW_OBJECT,
            &core.scene_scripts,
            picture,
            host,
            without_sound,
        );

        picture.mode = 1;
        video.layer_shows(picture, LAYER_2, field.ground_tiles);
        picture.sprite_tiles = Some(video.sprite_tiles);
        picture.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
        picture.sub = SHOW_2 | SHOW_SPRITES;
        picture.math_with_sub = true;
        picture.math_layers = SHOW_1;
        picture.wide = is_pattern || has_sides;
        picture.tall = is_pattern;
        if short {
            picture.window_main = SHOW_1 | SHOW_2;
            if let Some(slot) = picture.window_use.get_mut(LAYER_1) {
                *slot = WINDOW_WIN2;
            }
            if let Some(slot) = picture.window_use.get_mut(LAYER_2) {
                *slot = WINDOW_WIN2;
            }
        }
        self.no_colour_fades();
        *screen = *shown;
        colour_effects(self, ColourFadeKind::Dark, 1, 0, 0);
        self.run_sound_system(screen, shown);
        self.wipe_out = WipeWay::Covers;
    }

    /// `SceneWarpWindow`: one step and one draw of the short form's wipe.
    pub fn warp_window(
        &mut self,
        picture: &mut Picture,
        view: &View,
        wipe: &mut WipeState,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        let _ = window_wipe_step(wipe, random, time);
        window_wipe_draw(picture, view, wipe, WIPE_WINDOW);
    }

    /// `SceneWarpColumns`: the wave runs on and the way left grows less.
    pub fn warp_columns(&mut self) {
        let slope = (self.objects[MOVING_OBJECT].of.words[WARP_SLOPE] as u8) & (SLOPES as u8 - 1);
        self.warp.slope = slope;
        self.objects[MOVING_OBJECT].of.words[WARP_SLOPE] = i16::from(slope);
        self.warp.travelled =
            ((i32::from(self.warp.travelled) + i32::from(slope)) % SIDE) as u16;
        let frames = &mut self.objects[MOVING_OBJECT].of.words[WARP_FRAMES_LEFT];
        *frames = frames.wrapping_sub(1);
    }

    /// `SceneWarpSendColumns`: shows the bent layer and the one behind.
    pub fn warp_send_columns(
        &mut self,
        resources: &mut VideoResources,
        picture: &mut Picture,
        view: &View,
    ) {
        make_sheets(&mut self.warp, resources, self.frame);
        picture.figures = lay_strips(&self.warp, picture, view);
        let lower = self.objects[MOVING_OBJECT].of.words[WARP_FRAMES_LEFT] >> 2;
        let first = picture.first_line(view);
        let last = picture.last_line(view);
        let mut scroll = picture.lines_tall(LINE_SCROLL_Y + LAYER_2 as u32);
        for line in first..=last {
            let row = if line < UPPER_LINES {
                SIDE + ((line + 1) & (SIDE - 1))
            } else {
                (i32::from(lower) + line + 1) & (SIDE - 1)
            };
            scroll.set(line, row - line - 1);
        }
    }

    /// `SceneWarpColoursOut`: the colours come up out of the dark.
    pub fn warp_colours_out(&mut self) {
        if self.warp_fade_done() {
            let speed = if self.warp_short_form() { 6 } else { 1 };
            colour_effects(self, ColourFadeKind::Dark, speed, 0, 0xFF);
            self.replace_task(Some(SceneRoutine::WarpColoursBack));
        }
    }

    /// `SceneWarpColoursBack`: the colours go on to white.
    pub fn warp_colours_back(&mut self) {
        if self.warp_fade_done() {
            let speed = if self.warp_short_form() { 8 } else { 4 };
            colour_effects(self, ColourFadeKind::Light, speed, 0, 0xFF);
            self.replace_task(Some(SceneRoutine::WarpColoursLast));
        }
    }

    /// `SceneWarpColoursLast`: all is white, the layers stop adding and the
    /// colours come back.
    pub fn warp_colours_last(&mut self, picture: &mut Picture) {
        if self.warp_fade_done() {
            picture.sub = 0;
            let speed = if self.warp_short_form() { 8 } else { 3 };
            colour_effects(self, ColourFadeKind::Light, speed, 0xFF, 0);
            self.end_task();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        SCENE_DIGITS, SCENE_SCRIPTS, ScenePart, TURN,
    };
    use crate::video::lines::LINES_FIRST;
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

    fn field(resources: &mut VideoResources) -> WarpField {
        let ground_tiles = resources.add_tile_set(16, 512);
        let mut tile = Tile::default();
        tile.dots[0][0] = 7;
        resources.tiles_write(ground_tiles, 0, &[tile, tile]);
        resources.tiles_write(ground_tiles, 0x100, &[tile]);
        let mut maps = [resources.add_tile_map(128, 128); LAYERS];
        for (index, map) in maps.iter_mut().enumerate() {
            *map = resources.add_tile_map(128, 128);
            resources.map_fill(
                *map,
                0,
                0,
                128,
                128,
                Cell {
                    tile: index as u16 + 1,
                    ..Cell::default()
                },
            );
        }
        WarpField { ground_tiles, maps }
    }

    #[test]
    fn warp_setup_takes_layers_and_configures_the_picture() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let field = field(&mut resources);
        let core = core();
        let view = View::default();
        let mut scene = SceneState {
            number: SCENE_SHORT,
            ..SceneState::default()
        };
        let mut picture = Picture::new();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut host = Host;
        scene.warp_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            field,
            false,
            &core,
            &view,
            &mut host,
            false,
        );
        assert!(scene.warp.is_pattern);
        assert!(!scene.warp.has_sides);
        assert_eq!(scene.warp.art.len(), (SIDE * ROUND_DOTS) as usize);
        assert_eq!(scene.warp.art[0], 7);
        assert_eq!(scene.warp.art[(80 * ROUND_DOTS) as usize], 7);
        assert_eq!(picture.mode, 1);
        assert_eq!(picture.main, SHOW_1 | SHOW_2 | SHOW_SPRITES);
        assert_eq!(picture.sub, SHOW_2 | SHOW_SPRITES);
        assert_eq!(picture.window_main, SHOW_1 | SHOW_2);
        assert_eq!(picture.window_use[LAYER_1], WINDOW_WIN2);
        assert_eq!(picture.window_use[LAYER_2], WINDOW_WIN2);
        assert!(picture.wide);
        assert!(picture.tall);
        assert_eq!(scene.wipe_out, WipeWay::Covers);
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::None);
        assert_eq!(scene.colour_fades[0].first, 32);
        assert_eq!(scene.colour_fades[1].first, 80);
        assert_eq!(screen[0], 0);
        assert_eq!(shown[0], 0);
        assert_eq!(
            resources
                .map_cell(video.maps[LAYER_2], 0, 0)
                .map(|cell| cell.tile),
            Some(2)
        );
    }

    #[test]
    fn warp_columns_sheets_and_strips_draw() {
        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let field = field(&mut resources);
        let core = core();
        let view = View::default();
        let mut scene = SceneState {
            number: SCENE_SHORT,
            ..SceneState::default()
        };
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut host = Host;
        scene.warp_setup(
            &video,
            &mut resources,
            &mut picture,
            &mut screen,
            &mut shown,
            field,
            false,
            &core,
            &view,
            &mut host,
            false,
        );
        scene.objects[MOVING_OBJECT].of.words[WARP_SLOPE] = 3;
        scene.objects[MOVING_OBJECT].of.words[WARP_FRAMES_LEFT] = 8;
        scene.warp_columns();
        assert_eq!(scene.warp.slope, 3);
        assert_eq!(scene.warp.travelled, 3);
        assert_eq!(scene.objects[MOVING_OBJECT].of.words[WARP_FRAMES_LEFT], 7);
        scene.warp_send_columns(&mut resources, &mut picture, &view);
        assert!(!picture.figures.is_empty());
        let tiles = scene.warp.bent_tiles.expect("bent tiles");
        let set = resources.tile_set(tiles).expect("bent set");
        assert_eq!(set.tiles.len(), (SHEET_TILES * SHEET_ROWS) as usize);
        assert!(set.changed.iter().any(|&word| word != 0));
        let lines = picture.lines_tall(LINE_SCROLL_Y + LAYER_2 as u32);
        assert!(lines.get(0).is_some());
        let _ = LINES_FIRST;
    }

    #[test]
    fn warp_colours_chain_and_window_wipe() {
        let mut scene = SceneState {
            number: SCENE_SHORT,
            ..SceneState::default()
        };
        scene.colour_fades = [ColourFade::default(); crate::scene::COLOUR_FADES];
        scene.tasks.running = 0;
        scene.tasks.frame[0] = Some(SceneRoutine::WarpColoursOut);
        scene.warp_colours_out();
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Dark);
        assert_eq!(scene.colour_fades[0].step, 6);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::WarpColoursBack));
        scene.warp_colours_out();
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::WarpColoursBack));
        scene.colour_fades[0].kind = ColourFadeKind::None;
        scene.tasks.frame[0] = Some(SceneRoutine::WarpColoursBack);
        scene.warp_colours_back();
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Light);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::WarpColoursLast));
        scene.colour_fades[0].kind = ColourFadeKind::None;
        let mut picture = Picture::new();
        picture.sub = SHOW_2;
        scene.tasks.frame[0] = Some(SceneRoutine::WarpColoursLast);
        scene.warp_colours_last(&mut picture);
        assert_eq!(picture.sub, 0);
        assert_eq!(scene.colour_fades[0].end, 0);
        assert_eq!(scene.tasks.frame[0], None);

        let mut resources = VideoResources::new();
        let video = SceneVideo::new(&mut resources);
        let mut wipe = WipeState::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let view = View::default();
        let mut p = Picture::new();
        scene.warp_window(&mut p, &view, &mut wipe, &mut random, &time);
        assert!(p.lines.iter().any(|line| line.on));
        let _ = video;
    }
}
