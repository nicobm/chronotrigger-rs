//! `figure_slots.c`: the little figures that stand and walk in the menus: the
//! party's members, the shop's people and the sign beside the order. Each has
//! tiles, sprites and colours of its own.

use crate::data::cursor::DataRecord;
use crate::data::format::BlockSet;
use crate::data::tables::field::{
    FigureAnimations, FigureLook, PoseSprite, ANIMATION_POSE_END, ANIMATION_STEPS,
    FIGURE_COLOURS, LOOK_SPRITES_MOST, POSE_TILE, POSE_TILE_FLIPPED,
};
use crate::data::tables::CHARACTERS;
use crate::data::tables::menus::LOADED_SPRITE_TILES;
use crate::menu::{
    half_as_bright, MenuFigure, MenuState, MenuTaskStartHost, FIGURES_CHARACTERS,
    FIGURE_ALONE, FIGURE_PALETTE, FIGURE_SHOP, FIGURE_SPRITES, FIGURE_TILES, MENU_FIGURES,
    SLOT_FIGURES, SPRITES_FIGURES, TASK_FIGURES,
};
use crate::system::flow::{flow_wait, Flow};
use crate::system::game::Game;
use crate::video::lines::Tile;
use crate::video::picture::{Picture, Sprite, TileSetId, VideoResources};

const NO_MOVEMENT: u8 = 0xFF;
const NO_POSE: u8 = ANIMATION_POSE_END;
const TO_PLAYER: u8 = 1;
const FIRST_OWN_COLOUR: usize = 1;
const WEAPON_COLOURS: usize = 3;
const FIRST_WEAPON_COLOUR: usize = FIRST_OWN_COLOUR + FIGURE_COLOURS;
const PALETTE_COLOURS: usize = 16;
const SPRITES_A_ROW: usize = 8;
const TILES_A_ROW: usize = 16;
const BEHIND_LETTERS: u8 = 2;

/// The field-figure tables the menu figures read.
pub struct FigureTables<'a> {
    pub figure_tiles: &'a BlockSet<'a>,
    pub figure_poses: &'a BlockSet<'a>,
    pub figure_animations: &'a [FigureAnimations],
    pub figure_animation_poses: &'a [u8],
    pub figure_animation_times: &'a [u8],
    pub figure_colours: &'a [[u16; FIGURE_COLOURS]],
    pub character_looks: &'a [FigureLook],
    pub person_looks: &'a [FigureLook],
    pub weapon_colours: &'a [[u16; 3]],
}

fn look_of(figure: &MenuFigure, tables: &FigureTables<'_>) -> Option<FigureLook> {
    if figure.list == FIGURES_CHARACTERS {
        tables
            .character_looks
            .get(usize::from(figure.number) % tables.character_looks.len().max(1))
            .copied()
    } else {
        tables
            .person_looks
            .get(usize::from(figure.number))
            .copied()
    }
}

fn figure_pose(
    tables: &FigureTables<'_>,
    look: &FigureLook,
    pose: usize,
) -> Option<Vec<PoseSprite>> {
    let block = tables.figure_poses.get(usize::from(look.poses))?;
    let count = crate::data::tables::field::look_sprites(look.size);
    let byte_start = pose.checked_mul(count)?.checked_mul(PoseSprite::SIZE)?;
    let byte_end = byte_start.checked_add(count * PoseSprite::SIZE)?;
    let slice = block.get(byte_start..byte_end)?;
    crate::data::cursor::parse_records(slice).ok()
}

/// `MenuFigureLight`, `ShopFigureColours`, `MenuWeaponColours`,
/// `MenuOrderDarken`: gives a figure its colours, with those of the weapon a
/// character has in hand, as they are or half as bright.
pub fn menu_figure_light(
    picture: &mut Picture,
    state: &MenuState,
    game: &Game,
    tables: &FigureTables<'_>,
    slot: u8,
    dark: bool,
) {
    let Some(figure) = state.figures.get(usize::from(slot)) else {
        return;
    };
    let Some(look) = look_of(figure, tables) else {
        return;
    };
    let own = tables
        .figure_colours
        .get(usize::from(look.colours))
        .copied()
        .unwrap_or([0; FIGURE_COLOURS]);
    let weapon = tables
        .weapon_colours
        .get(usize::from(
            game.characters
                .get(usize::from(figure.number % CHARACTERS as u8))
                .map_or(0, |character| character.weapon),
        ))
        .copied()
        .unwrap_or([0; 3]);
    let base = usize::from(slot) * PALETTE_COLOURS;
    for (n, &colour) in own.iter().enumerate().take(FIGURE_COLOURS) {
        if let Some(slot) = picture.more_colours.get_mut(base + FIRST_OWN_COLOUR + n) {
            *slot = colour;
        }
    }
    for (n, &colour) in weapon.iter().enumerate().take(WEAPON_COLOURS) {
        if let Some(slot) = picture.more_colours.get_mut(base + FIRST_WEAPON_COLOUR + n) {
            *slot = if figure.list == FIGURES_CHARACTERS {
                colour
            } else {
                0
            };
        }
    }
    if dark {
        for n in FIRST_OWN_COLOUR..PALETTE_COLOURS {
            if let Some(slot) = picture.more_colours.get_mut(base + n) {
                *slot = half_as_bright(*slot);
            }
        }
    }
}

/// `MenuFigureColours`: loads the seven characters' colours, and those of
/// the weapons in their hands.
pub fn menu_figure_colours(
    picture: &mut Picture,
    state: &MenuState,
    game: &Game,
    tables: &FigureTables<'_>,
) {
    for slot in 0..CHARACTERS as u8 {
        menu_figure_light(picture, state, game, tables, slot, false);
    }
}

/// `MenuFigureLoad`: makes a slot's figure another one: its tiles and its
/// colours. It is there and seen, and begins its movement anew.
pub fn menu_figure_load(
    picture: &mut Picture,
    state: &mut MenuState,
    game: &Game,
    tables: &FigureTables<'_>,
    slot: u8,
) {
    if let Some(figure) = state.figures.get_mut(usize::from(slot)) {
        figure.there = true;
        figure.hidden = false;
        figure.still = false;
        figure.movement_shown = NO_MOVEMENT;
        figure.pose_shown = NO_POSE;
    }
    menu_figure_light(picture, state, game, tables, slot, false);
}

/// `MenuFiguresStart`: sets up the figures of the seven characters, standing
/// and turned to the player, and leaves the two slots behind them empty.
pub fn menu_figures_start(
    picture: &mut Picture,
    state: &mut MenuState,
    game: &Game,
    tables: &FigureTables<'_>,
) {
    for slot in 0..MENU_FIGURES {
        let character = slot < CHARACTERS;
        state.figures[slot] = MenuFigure {
            list: FIGURES_CHARACTERS,
            number: if character { slot as u8 } else { 0 },
            facing: TO_PLAYER,
            palette: FIGURE_PALETTE + slot as u8,
            movement_shown: NO_MOVEMENT,
            pose_shown: NO_POSE,
            ..MenuFigure::default()
        };
        if character {
            menu_figure_load(picture, state, game, tables, slot as u8);
        }
    }
}

fn stand(figure: &mut MenuFigure) {
    figure.movement = 0;
    figure.once = false;
    figure.still = false;
}

/// `MenuCharactersHide`: makes the seven characters stand and hides them.
pub fn menu_characters_hide(state: &mut MenuState) {
    for slot in 0..CHARACTERS {
        if let Some(figure) = state.figures.get_mut(slot) {
            stand(figure);
            figure.there = true;
            figure.hidden = true;
        }
    }
}

/// `MenuFiguresClear`: empties the slots of the seven characters and of the
/// shop's figure.
pub fn menu_figures_clear(state: &mut MenuState) {
    for slot in 0..=FIGURE_SHOP {
        if let Some(figure) = state.figures.get_mut(slot) {
            stand(figure);
            figure.there = false;
            figure.hidden = false;
        }
    }
}

/// `MenuFigureStep`, `MenuFigureMovementEnd`: begins the present step of a
/// figure's movement.
fn begin_step(figure: &mut MenuFigure, tables: &FigureTables<'_>) {
    let Some(look) = look_of(figure, tables) else {
        figure.frames_left = 0;
        return;
    };
    let Some(all) = tables.figure_animations.get(usize::from(look.animation)) else {
        figure.frames_left = 0;
        return;
    };
    for _ in 0..2 {
        let step = usize::from(figure.movement) * ANIMATION_STEPS + usize::from(figure.step);
        let frames = if step < usize::from(all.steps) {
            tables
                .figure_animation_times
                .get(usize::from(all.time_first) + step)
                .copied()
                .unwrap_or(0)
        } else {
            0
        };
        if frames != 0 {
            figure.frames_left = frames - 1;
            return;
        }
        figure.step = if figure.once { figure.step_after } else { 0 };
    }
    figure.frames_left = 0;
}

/// `MenuFigureNextStep`, `MenuFigureMovement`: moves a figure on by a frame.
fn move_on(figure: &mut MenuFigure, tables: &FigureTables<'_>) {
    if figure.movement != figure.movement_shown {
        figure.movement_shown = figure.movement;
        figure.step = 0;
        begin_step(figure, tables);
    } else if figure.movement != 0 || figure.once {
        if figure.frames_left != 0 {
            figure.frames_left -= 1;
            return;
        }
        figure.step = figure.step.wrapping_add(1);
        begin_step(figure, tables);
    }
}

/// The pose of the present step, by the way the figure looks.
fn present_pose(figure: &MenuFigure, tables: &FigureTables<'_>) -> u8 {
    let Some(look) = look_of(figure, tables) else {
        return NO_POSE;
    };
    let Some(all) = tables.figure_animations.get(usize::from(look.animation)) else {
        return NO_POSE;
    };
    let step = usize::from(figure.movement) * ANIMATION_STEPS + usize::from(figure.step);
    let at = usize::from(all.pose_first)
        + usize::from(figure.facing) * usize::from(all.steps)
        + step;
    tables
        .figure_animation_poses
        .get(at)
        .copied()
        .unwrap_or(NO_POSE)
}

fn put_tile(to: &mut Tile, tiles: &[u8], tile: u16) {
    if tile == 0 {
        *to = Tile::default();
        return;
    }
    let index = usize::from(tile & POSE_TILE) * Tile::SIZE;
    let Some(from) = tiles.get(index..index + Tile::SIZE) else {
        *to = Tile::default();
        return;
    };
    let flipped = tile & POSE_TILE_FLIPPED != 0;
    for (row, dots) in to.dots.iter_mut().enumerate() {
        for (column, dot) in dots.iter_mut().enumerate() {
            let source = if flipped { 7 - column } else { column };
            *dot = from[row * 8 + source];
        }
    }
}

fn sprite_tile(slot: usize, sprite: usize) -> u16 {
    (LOADED_SPRITE_TILES
        + slot * FIGURE_TILES
        + sprite / SPRITES_A_ROW * 2 * TILES_A_ROW
        + sprite % SPRITES_A_ROW * 2) as u16
}

/// `MenuFigureTilesSend`: puts the tiles of a pose together in the figure's
/// own block.
fn menu_figure_tiles_send(
    resources: &mut VideoResources,
    sprite_tiles: TileSetId,
    tables: &FigureTables<'_>,
    slot: usize,
    look: &FigureLook,
    pose: &[PoseSprite],
) {
    const PLACES: [usize; 4] = [0, 1, TILES_A_ROW, TILES_A_ROW + 1];
    let Some(tiles) = tables.figure_tiles.get(usize::from(look.figure)) else {
        return;
    };
    let count = crate::data::tables::field::look_sprites(look.size).min(pose.len());
    for sprite in 0..count {
        let Some(sprite_pose) = pose.get(sprite) else {
            break;
        };
        for (part, &place) in PLACES.iter().enumerate() {
            let tile_index = sprite_tile(slot, sprite) + place as u16;
            if let Some(target) = resources.tile_at(sprite_tiles, u32::from(tile_index)) {
                put_tile(target, tiles, sprite_pose.tiles[part]);
            }
        }
    }
    resources.tiles_changed(
        sprite_tiles,
        LOADED_SPRITE_TILES as u32 + slot as u32 * FIGURE_TILES as u32,
        FIGURE_TILES as u32,
    );
    let _ = LOOK_SPRITES_MOST;
}

/// `MenuFigureDraw`: shows a figure's sprites, each where its pose has it from
/// the spot the figure stands on.
pub fn menu_figure_draw(
    picture: &mut Picture,
    resources: &mut VideoResources,
    sprite_tiles: TileSetId,
    state: &mut MenuState,
    tables: &FigureTables<'_>,
    slot: usize,
) {
    let Some(figure) = state.figures.get_mut(slot).copied() else {
        return;
    };
    let Some(look) = look_of(&figure, tables) else {
        return;
    };
    let number = present_pose(&figure, tables);
    if number == NO_POSE {
        return;
    }
    let Some(pose) = figure_pose(tables, &look, usize::from(number)) else {
        return;
    };
    if number != figure.pose_shown {
        if let Some(slot_figure) = state.figures.get_mut(slot) {
            slot_figure.pose_shown = number;
        }
        menu_figure_tiles_send(resources, sprite_tiles, tables, slot, &look, &pose);
    }
    let count = crate::data::tables::field::look_sprites(look.size).min(pose.len());
    for sprite in 0..count {
        let Some(pose_sprite) = pose.get(sprite) else {
            break;
        };
        let index = usize::from(SPRITES_FIGURES) + slot * FIGURE_SPRITES + sprite;
        if let Some(target) = picture.sprites.get_mut(index) {
            *target = Sprite {
                x: figure.x.wrapping_add(i16::from(pose_sprite.dx)),
                y: figure.y.wrapping_add(i16::from(pose_sprite.dy)),
                tile: sprite_tile(slot, sprite),
                palette: figure.palette,
                priority: BEHIND_LETTERS,
                large: true,
                shown: true,
                ..Sprite::default()
            };
        }
    }
    let _ = FIGURE_ALONE;
}

/// `MenuFiguresTaskStart`: starts the task that moves and shows the figures.
pub fn menu_figures_task_start(host: &mut dyn MenuTaskStartHost) {
    host.menu_task_start(SLOT_FIGURES, TASK_FIGURES);
}

/// `MenuFiguresTask`: task: moves the figures on and shows them, frame after
/// frame.
pub fn menu_figures_task(
    picture: &mut Picture,
    resources: &mut VideoResources,
    sprite_tiles: TileSetId,
    state: &mut MenuState,
    tables: &FigureTables<'_>,
) -> Flow {
    for slot in 0..MENU_FIGURES {
        let Some(figure) = state.figures.get(slot).copied() else {
            continue;
        };
        if !figure.there {
            continue;
        }
        if !figure.still
            && let Some(slot_figure) = state.figures.get_mut(slot)
        {
            move_on(slot_figure, tables);
        }
        let hidden = state.figures.get(slot).is_some_and(|figure| figure.hidden);
        if !hidden {
            menu_figure_draw(picture, resources, sprite_tiles, state, tables, slot);
        }
    }
    flow_wait()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{look_sprites, FigureAnimations, FigureLook};
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        started: Vec<(u8, u8)>,
    }
    impl MenuTaskStartHost for Host {
        fn menu_task_start(&mut self, slot: u8, task: u8) {
            self.started.push((slot, task));
        }
    }

    fn pose_bytes(pose: &[PoseSprite]) -> Vec<u8> {
        let mut out = Vec::new();
        for sprite in pose {
            out.push(sprite.dx as u8);
            out.push(sprite.dy as u8);
            for tile in sprite.tiles {
                out.extend_from_slice(&tile.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn figures_start_colour_move_and_draw() {
        let mut resources = VideoResources::new();
        let sprite_tiles = resources.add_tile_set(16, 512 + 9 * 256);
        let mut picture = Picture::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        game.characters[0].weapon = 0;
        let looks = vec![FigureLook {
            figure: 0,
            colours: 0,
            poses: 0,
            animation: 0,
            size: 0,
            marks: 0,
        }];
        let animations = vec![FigureAnimations {
            pose_first: 0,
            steps: 4,
            time_first: 0,
        }];
        let poses = vec![0u8; 4 * 8];
        let times = vec![2u8; 4];
        let colours = vec![[0x1111u16; 12]; 2];
        let weapons = vec![[0x2222u16; 3]];
        let tile_block = vec![7u8; 64 * 8];
        let pose = vec![
            PoseSprite {
                dx: 1,
                dy: 2,
                tiles: [1, 2, 3, 4],
            },
            PoseSprite {
                dx: 0,
                dy: 0,
                tiles: [1, 2, 3, 4],
            },
        ];
        let mut pose_data = Vec::new();
        for p in 0..8 {
            pose_data.extend_from_slice(&pose_bytes(if p == 0 { &pose } else { &pose[..1] }));
        }
        let tile_blocks = BlockSet::from_parts(vec![0, 64 * 8], &tile_block);
        let pose_blocks = BlockSet::from_parts(vec![0, pose_data.len() as u32], &pose_data);
        let tables = FigureTables {
            figure_tiles: &tile_blocks,
            figure_poses: &pose_blocks,
            figure_animations: &animations,
            figure_animation_poses: &poses,
            figure_animation_times: &times,
            figure_colours: &colours,
            character_looks: &looks,
            person_looks: &looks,
            weapon_colours: &weapons,
        };
        menu_figures_start(&mut picture, &mut state, &game, &tables);
        assert!(state.figures[0].there);
        assert_eq!(picture.more_colours[1], 0x1111);
        assert_eq!(picture.more_colours[13], 0x2222);
        assert_eq!(look_sprites(0), 4);
        menu_figure_draw(
            &mut picture,
            &mut resources,
            sprite_tiles,
            &mut state,
            &tables,
            0,
        );
        assert!(picture.sprites[usize::from(SPRITES_FIGURES)].shown);
        assert_eq!(picture.sprites[usize::from(SPRITES_FIGURES)].x, 1);
        let flow = menu_figures_task(&mut picture, &mut resources, sprite_tiles, &mut state, &tables);
        assert_eq!(flow, Flow::Waits);
        let mut host = Host { started: Vec::new() };
        menu_figures_task_start(&mut host);
        assert_eq!(host.started, vec![(SLOT_FIGURES, TASK_FIGURES)]);
        menu_characters_hide(&mut state);
        assert!(state.figures[0].hidden);
        menu_figures_clear(&mut state);
        assert!(!state.figures[0].there);
    }
}
