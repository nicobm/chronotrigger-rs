//! `battle_sprite_list.c`: the sprites of a battle: all figures from front
//! to back, each with what belongs to it.

use crate::btlgfx::art::{
    COMMON_TILES, EFFECT_TILES, PALETTE_HANDS, PALETTE_MARKS, PALETTE_MARKS_2,
    PALETTE_OWN,
};
use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::figures::{
    EFFECT_SPRITES, FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureFront,
    FigureHiding, FigureMotionState, FigurePicture, ORDER_BEHIND, ORDER_BEFORE,
};
use crate::btlgfx::menus::{MENU_SPRITES, MenusState};
use crate::btlgfx::screen::BattleScreen;
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{MOVER_FIGURES, WaysState};
use crate::data::tables::battle_gfx::{
    EffectLayout, EffectPiece, LAYOUTS_IN_SET, MarkSprite, SINGLE_PIECES,
};
use crate::video::picture::{Picture, SPRITES, Sprite, TileSetId};

const TILE_SHADOW: u16 = COMMON_TILES as u16 + 2;
const STATE_MARK_PICTURES: u8 = 4;
const TURNS_MOST: usize = 2 * FIGHTERS;
const BEFORE_ALL: i16 = 0x7FFF;

/// The counters of the frame's sprite list (`sprite_count`, `front_place`,
/// `front_count` in the reference).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpriteListState {
    pub sprite_count: usize,
    pub front_place: usize,
    pub front_count: usize,
}

/// The state and tables that building the battle's sprite list needs.
pub struct SpriteListContext<'a> {
    pub picture: &'a mut Picture,
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub ways: &'a WaysState,
    pub menus: &'a MenusState,
    pub script: &'a ScriptState,
    pub screen: &'a BattleScreen,
    pub state_marks: &'a [[MarkSprite; 4]],
    pub effect_layouts: &'a [EffectLayout],
    pub effect_pieces: &'a [EffectPiece],
    pub sprite_list: &'a mut SpriteListState,
    pub field_slide_x: i16,
    pub field_slide_y: i16,
    pub battle_sprite_tiles: TileSetId,
}

/// A sprite whose place is one of the battle's, as the picture has it:
/// moved along with the ground.
fn on_ground(context: &SpriteListContext<'_>, sprite: &Sprite) -> Sprite {
    let mut moved = *sprite;
    moved.x = sprite.x.wrapping_add(context.field_slide_x);
    moved.y = sprite.y.wrapping_add(context.field_slide_y);
    moved.shown = true;
    moved
}

fn add_sprite(context: &mut SpriteListContext<'_>, sprite: &Sprite) {
    let index = context.sprite_list.sprite_count;
    if index < SPRITES {
        let moved = on_ground(context, sprite);
        if let Some(slot) = context.picture.sprites.get_mut(index) {
            *slot = moved;
        }
        context.sprite_list.sprite_count += 1;
    }
}

/// A large sprite of the battle's, at a place on the field.
#[allow(clippy::too_many_arguments)]
fn add(
    context: &mut SpriteListContext<'_>,
    x: i32,
    y: i32,
    tile: u16,
    palette: u8,
    priority: u8,
    hflip: bool,
    vflip: bool,
) {
    add_sprite(
        context,
        &Sprite {
            x: x as i16,
            y: y as i16,
            tile,
            palette,
            priority,
            hflip,
            vflip,
            large: true,
            ..Sprite::default()
        },
    );
}

/// A figure's turn. One that is to be before everybody has two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turn {
    y: i16,
    figure: u8,
    in_place: bool,
}

/// `list_turns`: sorts the present figures by how low they stand, with
/// figures in front before everybody.
fn list_turns(
    figures: &FigureMotionState,
    ways: &WaysState,
) -> Vec<Turn> {
    let mut turns = Vec::with_capacity(TURNS_MOST);
    for n in 0..FIGHTERS {
        if !figures.present[n] {
            continue;
        }
        let y = ways.figure_mover(n).map_or(0, |mover| mover.y);
        turns.push(Turn {
            y,
            figure: n as u8,
            in_place: true,
        });
        if figures.front[n] != FigureFront::Usual {
            turns.push(Turn {
                y: BEFORE_ALL,
                figure: n as u8,
                in_place: false,
            });
        }
    }
    let count = turns.len();
    for place in 0..count {
        for other in place + 1..count {
            if turns[place].y < turns[other].y {
                turns.swap(place, other);
            }
        }
    }
    turns
}

/// The line of colours a figure's sprites are drawn in.
#[must_use]
pub fn figure_palette(
    figure: usize,
    figures: &FigureMotionState,
    pictures: &[FigurePicture; FIGHTERS],
) -> u8 {
    let palette = pictures.get(figure).map_or(0, |picture| picture.palette);
    if (FIRST_ENEMY..FIGHTERS).contains(&figure)
        && figures.present.get(figure).copied().unwrap_or(false)
        && palette == 0
    {
        PALETTE_OWN + (figure - FIRST_ENEMY) as u8
    } else {
        palette
    }
}

/// `BattleGfxDrawFigure`: draws a figure's picture at a place.
fn draw_picture(context: &mut SpriteListContext<'_>, n: usize, x: i32, y: i32) {
    if context.figures.hiding[n] != FigureHiding::Seen {
        return;
    }
    let palette = figure_palette(n, context.figures, context.pictures);
    let priority = context.pictures[n].priority;
    let count = usize::from(context.pictures[n].sprite_count).min(context.pictures[n].sprites.len());
    for sprite in 0..count {
        let part = context.pictures[n].sprites[sprite];
        add(
            context,
            x + i32::from(part.x),
            y + i32::from(part.y),
            part.tile,
            palette,
            priority,
            part.hflip,
            part.vflip,
        );
    }
}

/// `BattleGfxDrawTrail`: draws the four copies that a fast figure leaves
/// behind it.
fn draw_trail(context: &mut SpriteListContext<'_>, n: usize) {
    let countdown = context.pictures[n].trail.countdown.wrapping_sub(1);
    context.pictures[n].trail.countdown = countdown;
    if countdown != 0 {
        return;
    }
    context.pictures[n].trail.countdown = context.pictures[n].trail.delay;
    let places = context.pictures[n].trail.places;
    for place in places {
        draw_picture(context, n, i32::from(place.x), i32::from(place.y));
    }
}

/// `BattleGfxDrawShadow`: draws the shadow under a figure that has one.
fn draw_shadow(context: &mut SpriteListContext<'_>, n: usize) {
    if !context.pictures[n].has_shadow || context.figures.hiding[n] != FigureHiding::Seen {
        return;
    }
    let Some(mover) = context.ways.figure_mover(n) else {
        return;
    };
    let priority = context.figures.sprite_priority;
    let x = i32::from(mover.x) - 8;
    let y = i32::from(mover.y) - 4;
    add(
        context,
        x,
        y,
        TILE_SHADOW,
        PALETTE_HANDS,
        priority,
        false,
        false,
    );
}

/// `BattleGfxDrawStateMark`: draws the small moving mark beside a figure
/// whose state has one.
fn draw_state_mark(context: &mut SpriteListContext<'_>, n: usize) {
    if !context.figures.mark[n].on {
        return;
    }
    let countdown = context.figures.mark[n].countdown.wrapping_sub(1);
    context.figures.mark[n].countdown = countdown;
    if countdown == 0 {
        context.figures.mark[n].countdown = context.figures.mark[n].delay;
        let picture = context.figures.mark[n].picture.wrapping_add(1);
        context.figures.mark[n].picture = if picture >= STATE_MARK_PICTURES {
            0
        } else {
            picture
        };
    }
    let kind = usize::from(context.figures.mark[n].kind);
    let picture = usize::from(context.figures.mark[n].picture);
    let Some(mark) = context
        .state_marks
        .get(kind)
        .and_then(|marks| marks.get(picture))
        .copied()
    else {
        return;
    };
    let Some(mover) = context.ways.figure_mover(n) else {
        return;
    };
    let palette = if mark.second_palette != 0 {
        PALETTE_MARKS_2
    } else {
        PALETTE_MARKS
    };
    let priority = context.figures.sprite_priority;
    add(
        context,
        i32::from(mover.x) + i32::from(mark.x),
        i32::from(mover.y) + i32::from(mark.y),
        COMMON_TILES as u16 + mark.tile,
        palette,
        priority,
        false,
        false,
    );
}

/// `BattleGfxDrawDamageNumber`: draws the number over a figure that has one.
fn draw_damage_number(context: &mut SpriteListContext<'_>, n: usize) {
    if !context.pictures[n].number.on {
        return;
    }
    for digit in 0..4 {
        let Some(sprite) = context.pictures[n].number.digits.get(digit).copied() else {
            break;
        };
        if sprite.shown {
            add_sprite(context, &sprite);
        }
    }
}

fn effect_layout(
    layouts: &[EffectLayout],
    set: usize,
    picture: usize,
) -> EffectLayout {
    let index = if picture >= LAYOUTS_IN_SET {
        picture - LAYOUTS_IN_SET
    } else {
        SINGLE_PIECES + set * LAYOUTS_IN_SET + picture
    };
    layouts.get(index).copied().unwrap_or_default()
}

/// `BattleGfxDrawEffect`: draws one effect sprite of the action.
fn draw_effect(context: &mut SpriteListContext<'_>, n: usize) {
    let effect = context.figures.effect_sprites[n];
    let layout = effect_layout(
        context.effect_layouts,
        usize::from(context.script.action_look.layouts),
        usize::from(effect.picture),
    );
    let Some(mover) = context.ways.movers.get(MOVER_FIGURES + n) else {
        return;
    };
    let x = i32::from(mover.x) + i32::from(effect.shift_x);
    let y = i32::from(mover.y) + i32::from(effect.shift_y);
    if effect.play.frames_left == 0 {
        return;
    }
    let first = usize::from(layout.first);
    let count = usize::from(layout.count);
    for at in first..first.saturating_add(count) {
        let Some(piece) = context.effect_pieces.get(at).copied() else {
            break;
        };
        add(
            context,
            x + i32::from(piece.x),
            y + i32::from(piece.y),
            EFFECT_TILES as u16 + piece.tile,
            piece.palette,
            effect.priority,
            piece.hflip,
            piece.vflip,
        );
    }
}

/// The effect sprites of the action that lie before a figure, or those
/// behind it.
fn draw_effects(context: &mut SpriteListContext<'_>, figure: usize, order: u8) {
    for n in 0..EFFECT_SPRITES {
        let shown = context.figures.effect_sprites[n].shown;
        let matches = context.figures.effect_sprites[n]
            .order
            .get(figure)
            .copied()
            .unwrap_or(0)
            == order;
        if matches && shown {
            draw_effect(context, n);
        }
    }
}

/// `BattleGfxDrawBefore`, `BattleGfxDrawBehind`: draws a figure with what
/// lies before and behind it.
fn draw_figure(context: &mut SpriteListContext<'_>, n: usize) {
    let playing = context.script.action_show.playing;
    let numbers = context.script.action_show.numbers_shown;
    let effects = playing && !numbers;
    if numbers {
        draw_damage_number(context, n);
    } else if !playing && !context.figures.battle_over {
        draw_state_mark(context, n);
    } else {
        draw_effects(context, n, ORDER_BEFORE);
    }
    let Some(mover) = context.ways.figure_mover(n) else {
        return;
    };
    let x = i32::from(mover.x) + i32::from(context.figures.shifts.x[n]);
    let y = i32::from(mover.y) + i32::from(context.figures.shifts.y[n]);
    draw_picture(context, n, x, y);
    if effects {
        draw_effects(context, n, ORDER_BEHIND);
    }
}

/// `BattleGfxClearSprites`: takes all sprites off the picture but the menus'.
pub fn battle_gfx_clear_sprites(picture: &mut Picture, menu_sprite_count: u8) {
    let first = usize::from(menu_sprite_count);
    for n in first..SPRITES {
        if let Some(sprite) = picture.sprites.get_mut(n) {
            sprite.shown = false;
        }
    }
}

/// `battle_sprites_in_front`: a list that is kept for several frames has
/// only one such picture, the last one asked for.
pub fn battle_sprites_in_front(context: &mut SpriteListContext<'_>, sprites: &[Sprite]) {
    let front_place = context.sprite_list.front_place.min(SPRITES);
    let room = SPRITES - front_place;
    let count = sprites.len().min(room);
    let front_count = context.sprite_list.front_count.min(room);
    let most = count.max(front_count);
    let move_len = room - most;
    if move_len != 0 && front_count != count
        && let Some(place) = context.picture.sprites.get_mut(front_place..front_place + room)
    {
        place.copy_within(front_count..front_count + move_len, count);
    }
    let moved: Vec<Sprite> = sprites
        .iter()
        .take(count)
        .map(|sprite| on_ground(context, sprite))
        .collect();
    if let Some(place) = context.picture.sprites.get_mut(front_place..front_place + room) {
        for (n, sprite) in moved.iter().enumerate() {
            place[n] = *sprite;
        }
    }
    context.sprite_list.sprite_count = context
        .sprite_list
        .sprite_count
        .saturating_sub(front_count)
        .saturating_add(count)
        .min(SPRITES);
    context.sprite_list.front_count = count;
}

/// `BattleGfxBuildSpriteList`: makes the whole list of a frame's sprites
/// anew.
pub fn battle_gfx_build_sprite_list(context: &mut SpriteListContext<'_>) {
    let turns = list_turns(context.figures, context.ways);
    context.picture.sprite_tiles = Some(context.battle_sprite_tiles);
    context.picture.side_sprites.clear();
    context.sprite_list.sprite_count = 0;
    let menu_count = usize::from(context.menus.menu_sprite_count).min(MENU_SPRITES);
    for n in 0..menu_count {
        let hand = context.menus.menu_sprites[n];
        let priority = context.figures.sprite_priority;
        add(
            context,
            i32::from(hand.x),
            i32::from(hand.y),
            hand.tile,
            hand.palette,
            priority,
            hand.hflip,
            hand.vflip,
        );
    }
    context.sprite_list.front_place = context.sprite_list.sprite_count;
    context.sprite_list.front_count = 0;
    for picture in context.pictures.iter_mut().take(FIGHTERS) {
        picture.room_listed = picture.room;
    }
    for turn in turns {
        let figure = usize::from(turn.figure);
        if figure >= FIGHTERS {
            continue;
        }
        let drawn_here = turn.in_place == (context.figures.front[figure] == FigureFront::Usual);
        if drawn_here && context.pictures[figure].sprite_count != 0 {
            draw_figure(context, figure);
        }
        if turn.in_place {
            draw_shadow(context, figure);
            if context.script.action_show.playing && context.pictures[figure].trail.on {
                draw_trail(context, figure);
            }
        }
    }
    if !context.screen.effect_keeps_sprites {
        let start = context.sprite_list.sprite_count.min(SPRITES);
        for n in start..SPRITES {
            if let Some(sprite) = context.picture.sprites.get_mut(n) {
                sprite.shown = false;
            }
        }
    }
}

/// Keep the order constants typed for callers that assemble sprite lists.
pub const SPRITE_ORDER_BEFORE: u8 = ORDER_BEFORE;
pub const SPRITE_ORDER_BEHIND: u8 = ORDER_BEHIND;
pub const SPRITE_FIGHTER_NONE: u8 = FIGHTER_NONE;
pub const SPRITE_NO_COLOUR: usize = SPRITE_COLOURS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::scripts::{ActionShow, ScriptState};
    use crate::btlgfx::ways::{Mover, WaysState};
    use crate::data::tables::battle_gfx::{EffectLayout, EffectPiece};
    use crate::video::picture::{Picture, Sprite};

    #[test]
    fn sprite_list_orders_figures_effects_shadows_and_clears() {
        let mut picture = Picture::new();
        let mut figures = FigureMotionState {
            sprite_priority: 2,
            ..FigureMotionState::default()
        };
        figures.present[0] = true;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].sprite_count = 1;
        pictures[0].priority = 1;
        pictures[0].has_shadow = true;
        pictures[0].sprites[0] = Sprite {
            x: 1,
            y: 2,
            tile: 3,
            shown: true,
            ..Sprite::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 20,
            y: 30,
            ..Mover::default()
        };
        ways.movers[MOVER_FIGURES] = Mover {
            x: 40,
            y: 50,
            ..Mover::default()
        };
        let menus = MenusState::default();
        let script = ScriptState::default();
        let screen = BattleScreen::default();
        let marks = vec![[MarkSprite::default(); 4]; 8];
        let layouts = vec![EffectLayout { first: 0, count: 1 }; SINGLE_PIECES + LAYOUTS_IN_SET];
        let pieces = vec![EffectPiece {
            x: 5,
            y: 6,
            tile: 7,
            palette: 2,
            priority: 0,
            hflip: true,
            vflip: false,
        }];
        let mut list = SpriteListState::default();
        let mut context = SpriteListContext {
            picture: &mut picture,
            figures: &mut figures,
            pictures: &mut pictures,
            ways: &ways,
            menus: &menus,
            script: &script,
            screen: &screen,
            state_marks: &marks,
            effect_layouts: &layouts,
            effect_pieces: &pieces,
            sprite_list: &mut list,
            field_slide_x: 0,
            field_slide_y: 0,
            battle_sprite_tiles: crate::btlgfx::art::BattleArt::new(&mut crate::video::picture::VideoResources::new()).sprite_tiles,
        };
        battle_gfx_build_sprite_list(&mut context);
        assert_eq!(context.sprite_list.sprite_count, 2);
        assert_eq!(context.picture.sprites[0].x, 21);
        assert_eq!(context.picture.sprites[0].y, 32);
        assert_eq!(context.picture.sprites[0].tile, 3);
        assert_eq!(context.picture.sprites[1].tile, 2);
        assert_eq!(context.picture.sprites[1].priority, 2);
        battle_gfx_clear_sprites(context.picture, 0);
        assert!(!context.picture.sprites[0].shown);
        let playing_script = ScriptState {
            action_show: ActionShow {
                playing: true,
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        context.script = &playing_script;
        context.figures.effect_sprites[0].shown = true;
        context.figures.effect_sprites[0].order[0] = ORDER_BEFORE;
        context.figures.effect_sprites[0].play.frames_left = 1;
        context.figures.effect_sprites[0].picture = 0;
        context.figures.effect_sprites[0].priority = 3;
        battle_gfx_build_sprite_list(&mut context);
        assert_eq!(context.picture.sprites[0].tile, EFFECT_TILES as u16 + 7);
        assert_eq!(context.picture.sprites[0].x, 45);
        assert_eq!(context.picture.sprites[0].y, 56);
        assert!(context.picture.sprites[0].hflip);
        assert_eq!(context.picture.sprites[1].tile, 3);
        let pending = [Sprite {
            x: 9,
            y: 10,
            tile: 11,
            shown: true,
            ..Sprite::default()
        }];
        context.sprite_list.front_place = 0;
        context.sprite_list.front_count = 0;
        context.sprite_list.sprite_count = 0;
        battle_sprites_in_front(&mut context, &pending);
        assert_eq!(context.picture.sprites[0].x, 9);
        assert_eq!(context.sprite_list.front_count, 1);
        let _ = (script.action_show.playing, menus.menu_sprite_count);
    }
}
