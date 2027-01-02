//! `last_battle_scene.c`: the living background of the last battle: its
//! pictures, and colours that run through it and change with how much life
//! the first enemy has left.

use crate::btlgfx::battle_palettes::{
    BATTLE_MOVES, MOVING_COLOURS, PLACE_COLOUR_RECORDS,
};
use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::figures::FIRST_ENEMY;
use crate::btlgfx::screen::{EffectState, LivingScene};
use crate::data::cursor::parse_records;
use crate::data::format::BlockSet;
use crate::data::tables::battle_gfx::{
    LastBattleMap, SCENE_AROUND, SCENE_FIRST_TILE, SCENE_MAP_CELLS, SCENE_PICTURES,
    SCENE_SHEETS, SCENE_SHEET_TILES, SCENE_WIDE_CELLS, SceneWideMap,
};
use crate::system::flow::{Flow, flow_done};
use crate::video::lines::{Cell, Tile};
use crate::video::picture::{TileSetId, VideoResources};

const RUNNING_PALETTE: usize = 5;
const RUNNING_PALETTES: usize = 3;
const PALETTE_COLOURS: usize = 16;
const SCENE_SIDE_TILES: u32 = 1024 + 4096;
const SCENE_SET_COLOURS: usize = 14;
const SCENE_FIRST_PALETTE: usize = 2;
const NO_SHEET: u8 = 0xFF;
const FIELD_MAP_CELLS: usize = 128;
const CHANGE_STEPS: u8 = 32;
const GIVEN: u8 = 0x80;

/// Where loading the last battle's scene writes layer 2's map.
pub trait LastBattleSceneHost {
    fn layer2_put(&mut self, column: usize, row: usize, cell: Cell);
    fn layer2_changed(&mut self);
    fn put_ground_tiles(&mut self, set: TileSetId, first: u32, source: &[u8], most: usize);
}

/// The state and tables that running and loading the last battle's scene
/// needs.
pub struct LastBattleSceneContext<'a> {
    pub living_scene: &'a mut LivingScene,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub scene_colour_sets: &'a [[u16; SCENE_SET_COLOURS]],
    pub scene_starts: &'a [[u8; SCENE_SET_COLOURS]],
    pub moving_colours: &'a [crate::btlgfx::battle_palettes::MovingColours; MOVING_COLOURS],
    pub effect: &'a EffectState,
    pub fighters: &'a FightersState,
}

/// `BattleGfxFindSceneStep`: finds how far the running colours have come
/// when the battle begins.
pub fn battle_gfx_find_scene_step(
    living_scene: &mut LivingScene,
    screen_colours: &[u16; 256],
    scene_colour_sets: &[[u16; SCENE_SET_COLOURS]],
) {
    let first = RUNNING_PALETTE * PALETTE_COLOURS + 1;
    let wanted = scene_colour_sets
        .first()
        .and_then(|set| set.first())
        .copied()
        .unwrap_or(0);
    living_scene.count = 0;
    for step in 0..SCENE_SET_COLOURS {
        if screen_colours.get(first + step).copied() == Some(wanted) {
            living_scene.count = step as u8;
            return;
        }
    }
}

/// Brings a colour a step nearer to the one that is wanted.
#[must_use]
pub fn last_scene_nearer(colour: u16, wanted: u16) -> u16 {
    const PART_BITS: u32 = 5;
    const PARTS: u32 = 3;
    const PART: u16 = 31;
    let mut colour = colour;
    for step in 0..PARTS {
        let shift = step * PART_BITS;
        let now = (colour >> shift) & PART;
        let goal = (wanted >> shift) & PART;
        if now < goal {
            colour = colour.wrapping_add(1 << shift);
        } else if now > goal {
            colour = colour.wrapping_sub(1 << shift);
        }
    }
    colour
}

/// `BattleGfxPutSceneColours`: puts the colours that run now into one of
/// the three palettes, by where they have come to.
fn battle_gfx_put_scene_colours(
    living_scene: &mut LivingScene,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    scene_starts: &[[u8; SCENE_SET_COLOURS]],
    signal: bool,
    palette: usize,
) {
    let first = (RUNNING_PALETTE + palette) * PALETTE_COLOURS + 1;
    let start = scene_starts
        .get(palette)
        .and_then(|starts| starts.get(usize::from(living_scene.count)))
        .copied()
        .unwrap_or(0) as usize;
    let start = if signal {
        start
    } else {
        SCENE_SET_COLOURS - start
    };
    for n in 0..SCENE_SET_COLOURS {
        let colour = living_scene.set[(start + n) % SCENE_SET_COLOURS];
        if let Some(slot) = screen_colours.get_mut(first + n) {
            *slot = colour;
        }
        if let Some(slot) = shown_colours.get_mut(first + n) {
            *slot = colour;
        }
    }
}

/// A step of the change to another set.
fn change_set(context: &mut LastBattleSceneContext<'_>) {
    let wanted = context
        .scene_colour_sets
        .get(usize::from(context.living_scene.step))
        .copied()
        .unwrap_or_default();
    for n in 0..SCENE_SET_COLOURS {
        context.living_scene.set[n] =
            last_scene_nearer(context.living_scene.set[n], wanted[n]);
    }
    context.living_scene.frames = context.living_scene.frames.wrapping_sub(1);
    if context.living_scene.frames == 0 {
        context.living_scene.moving = false;
    }
    for palette in 0..RUNNING_PALETTES {
        battle_gfx_put_scene_colours(
            context.living_scene,
            context.screen_colours,
            context.shown_colours,
            context.scene_starts,
            context.effect.signal,
            palette,
        );
    }
}

/// In which eighth of the life it can have the first enemy is, 1 to 8.
fn life_in_eighths(context: &LastBattleSceneContext<'_>) -> u8 {
    const EIGHTHS: u8 = 8;
    let Some(enemy) = context.fighters.fighters.get(FIRST_ENEMY) else {
        return 1;
    };
    let share = enemy.hp_most / u16::from(EIGHTHS);
    let mut eighth: u8 = 1;
    while eighth < EIGHTHS && enemy.hp >= share * u16::from(eighth) {
        eighth += 1;
    }
    eighth
}

/// Whether an effect or one of the battle's changes of colours has the
/// colours now.
fn colours_are_busy(context: &LastBattleSceneContext<'_>) -> bool {
    for moving in context.moving_colours.iter().skip(BATTLE_MOVES) {
        if moving.kind != 0 {
            return true;
        }
    }
    context.effect.running
}

/// `BattleGfxRunSceneColours`: lets the background change its colours as the
/// first enemy's life goes down.
pub fn battle_gfx_run_scene_colours(context: &mut LastBattleSceneContext<'_>) {
    if colours_are_busy(context) {
        return;
    }
    if context.living_scene.moving {
        change_set(context);
        return;
    }
    let given = context.living_scene.order & GIVEN != 0;
    let wanted = if given {
        context.living_scene.order & !GIVEN
    } else {
        life_in_eighths(context)
    };
    if wanted == context.living_scene.shown {
        return;
    }
    let source = context
        .scene_colour_sets
        .get(usize::from(context.living_scene.shown))
        .copied()
        .unwrap_or_default();
    context.living_scene.set = source;
    if given {
        context.living_scene.shown = wanted;
    } else if wanted > context.living_scene.shown {
        context.living_scene.shown += 1;
    } else {
        context.living_scene.shown = context.living_scene.shown.saturating_sub(1);
    }
    context.living_scene.step = context.living_scene.shown;
    context.living_scene.moving = true;
    context.living_scene.frames = CHANGE_STEPS;
}

/// The tables that loading one of the background's pictures needs.
pub struct LastBattleSceneTables<'a> {
    pub ground_sheets: &'a BlockSet<'a>,
    pub scene_pictures: &'a [[u8; SCENE_SHEETS]],
    pub scene_colours: &'a [[[u16; PALETTE_COLOURS]; 3]],
    pub scene_side_art: &'a BlockSet<'a>,
    pub last_battle_maps: &'a [LastBattleMap],
    pub scene_wide_maps: &'a [SceneWideMap],
}

/// The destination resources and map for loading a background picture.
pub struct LastBattleSceneLoad<'a> {
    pub field_ground_tiles: TileSetId,
    pub margin: i32,
    pub host: &'a mut dyn LastBattleSceneHost,
}

/// Writes a block of scene tiles into a tileset.
pub fn battle_gfx_write_scene_tiles(
    resources: &mut VideoResources,
    set: TileSetId,
    first: u32,
    source: &[u8],
    most: usize,
) -> usize {
    let Ok(tiles) = parse_records::<Tile>(source) else {
        return 0;
    };
    let count = tiles.len().min(most);
    for (offset, tile) in tiles.iter().take(count).enumerate() {
        if let Some(slot) = resources.tile_at(set, first + offset as u32) {
            *slot = *tile;
        }
    }
    if count != 0 {
        resources.tiles_changed(set, first, count as u32);
    }
    count
}

fn load_sheets(
    load: &mut LastBattleSceneLoad<'_>,
    tables: &LastBattleSceneTables<'_>,
    sheets: &[u8; SCENE_SHEETS],
) {
    for (n, &sheet) in sheets.iter().enumerate().take(SCENE_SHEETS) {
        if sheet == NO_SHEET {
            continue;
        }
        let Some(block) = tables.ground_sheets.get(usize::from(sheet)) else {
            continue;
        };
        let first = u32::from(SCENE_FIRST_TILE) + n as u32 * SCENE_SHEET_TILES as u32;
        load.host.put_ground_tiles(
            load.field_ground_tiles,
            first,
            block,
            SCENE_SHEET_TILES,
        );
    }
}

/// What a cell of layer 2 shows.
fn scene_cell(
    load: &LastBattleSceneLoad<'_>,
    tables: &LastBattleSceneTables<'_>,
    picture_number: usize,
    column: usize,
    row: usize,
) -> Cell {
    let across = (column + SCENE_AROUND) % FIELD_MAP_CELLS;
    if load.margin > 0
        && across < SCENE_WIDE_CELLS
        && let Some(cell) = tables
            .scene_wide_maps
            .get(picture_number)
            .and_then(|map| map.get(row % SCENE_MAP_CELLS))
            .and_then(|line| line.get(across))
    {
        return *cell;
    }
    tables
        .last_battle_maps
        .get(picture_number)
        .and_then(|map| map.get(row % SCENE_MAP_CELLS))
        .and_then(|line| line.get(column % SCENE_MAP_CELLS))
        .copied()
        .unwrap_or_default()
}

/// `BattleGfxLoadScene`: loads one of the background's pictures.
pub fn battle_gfx_load_scene(
    context: &mut LastBattleSceneContext<'_>,
    load: &mut LastBattleSceneLoad<'_>,
    tables: &LastBattleSceneTables<'_>,
    picture_number: u8,
) -> Flow {
    context.living_scene.loads = true;
    context.living_scene.picture = picture_number;
    let picture = usize::from(picture_number).min(SCENE_PICTURES - 1);
    let sheets = tables
        .scene_pictures
        .get(picture)
        .copied()
        .unwrap_or([NO_SHEET; SCENE_SHEETS]);
    load_sheets(load, tables, &sheets);
    let colours = tables
        .scene_colours
        .get(picture)
        .copied()
        .unwrap_or([[0; PALETTE_COLOURS]; 3]);
    let first = SCENE_FIRST_PALETTE * PALETTE_COLOURS;
    for (palette, colours_for_palette) in colours.iter().enumerate() {
        for (colour, &value) in colours_for_palette.iter().enumerate() {
            if let Some(slot) = context
                .screen_colours
                .get_mut(first + palette * PALETTE_COLOURS + colour)
            {
                *slot = value;
            }
        }
    }
    if load.margin > 0
        && let Some(block) = tables.scene_side_art.get(picture)
    {
        load.host.put_ground_tiles(
            load.field_ground_tiles,
            SCENE_SIDE_TILES,
            block,
            usize::MAX,
        );
    }
    for row in 0..FIELD_MAP_CELLS {
        for column in 0..FIELD_MAP_CELLS {
            let cell = scene_cell(load, tables, picture, column, row % SCENE_MAP_CELLS);
            load.host.layer2_put(column, row, cell);
        }
    }
    load.host.layer2_changed();
    context.living_scene.loads = false;
    flow_done()
}

/// Keep the place colour record count visible to callers.
pub const PLACE_MOVES: usize = PLACE_COLOUR_RECORDS;
pub const SCENE_PICTURE_COUNT: usize = SCENE_PICTURES;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_palettes::MovingColours;
    use crate::data::format::BlockSet;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        cells: usize,
        changed: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl LastBattleSceneHost for SharedHost {
        fn layer2_put(&mut self, _column: usize, _row: usize, _cell: Cell) {
            self.0.borrow_mut().cells += 1;
        }
        fn layer2_changed(&mut self) {
            self.0.borrow_mut().changed += 1;
        }
        fn put_ground_tiles(&mut self, _set: TileSetId, _first: u32, _source: &[u8], _most: usize) {}
    }

    #[test]
    fn colours_step_and_scene_loads_tiles_palettes_and_map() {
        let mut living = LivingScene::default();
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let sets = vec![[0x0123u16; SCENE_SET_COLOURS]; 9];
        let starts = vec![[0u8; SCENE_SET_COLOURS]; 3];
        let moving = [MovingColours::default(); MOVING_COLOURS];
        let effect = EffectState::default();
        let mut fighters = FightersState::default();
        fighters.fighters[FIRST_ENEMY].hp_most = 80;
        fighters.fighters[FIRST_ENEMY].hp = 35;
        screen_colours[5 * 16 + 1 + 4] = 0x0123;
        battle_gfx_find_scene_step(&mut living, &screen_colours, &sets);
        assert_eq!(living.count, 4);
        let mut context = LastBattleSceneContext {
            living_scene: &mut living,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            scene_colour_sets: &sets,
            scene_starts: &starts,
            moving_colours: &moving,
            effect: &effect,
            fighters: &fighters,
        };
        context.living_scene.shown = 1;
        context.living_scene.count = 0;
        battle_gfx_run_scene_colours(&mut context);
        assert!(context.living_scene.moving);
        assert_eq!(context.living_scene.shown, 2);
        assert_eq!(context.living_scene.frames, 32);
        battle_gfx_run_scene_colours(&mut context);
        assert_eq!(context.living_scene.frames, 31);
        assert!(context.screen_colours[5 * 16 + 1] == 0x0123);

        let mut resources = VideoResources::new();
        let tiles = resources.add_tile_set(16, 8192);
        let sheet = vec![0u8; Tile::SIZE];
        let blocks = BlockSet::from_parts(vec![0, sheet.len() as u32], &sheet);
        let side = BlockSet::from_parts(vec![0, 0], &[]);
        let pictures = vec![[0u8, 0xFF, 0xFF, 0xFF]; SCENE_PICTURES];
        let colours = vec![[[7u16; 16]; 3]; SCENE_PICTURES];
        let last = vec![[[Cell::default(); 32]; 32]; SCENE_PICTURES];
        let wide = vec![[[Cell::default(); SCENE_WIDE_CELLS]; 32]; SCENE_PICTURES];
        let tables = LastBattleSceneTables {
            ground_sheets: &blocks,
            scene_pictures: &pictures,
            scene_colours: &colours,
            scene_side_art: &side,
            last_battle_maps: &last,
            scene_wide_maps: &wide,
        };
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut load = LastBattleSceneLoad {
            field_ground_tiles: tiles,
            margin: 0,
            host: &mut host,
        };
        let mut picture_context = LastBattleSceneContext {
            living_scene: &mut living,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            scene_colour_sets: &sets,
            scene_starts: &starts,
            moving_colours: &moving,
            effect: &effect,
            fighters: &fighters,
        };
        assert_eq!(
            battle_gfx_load_scene(&mut picture_context, &mut load, &tables, 0),
            Flow::Done
        );
        assert_eq!(shared.borrow().cells, 128 * 128);
        assert_eq!(shared.borrow().changed, 1);
        assert_eq!(picture_context.living_scene.picture, 0);
        assert!(!picture_context.living_scene.loads);
        assert_eq!(picture_context.screen_colours[2 * 16], 7);
        assert_eq!(last_scene_nearer(0, 7), 1);
        assert_eq!(PLACE_MOVES, PLACE_COLOUR_RECORDS);
        assert_eq!(SCENE_PICTURE_COUNT, SCENE_PICTURES);
    }
}
