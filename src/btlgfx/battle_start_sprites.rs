//! `battle_start_sprites.c`: the battle's sprites as it starts: their tiles
//! and the palettes that are the battle's own.

use crate::btlgfx::art::{
    BattleArt, PALETTE_GAIN, PALETTE_HANDS, PALETTE_LOSS, PALETTE_MARKS,
    PALETTE_MARKS_2, BATTLE_MORE_COLOURS,
};
use crate::btlgfx::battle_start_vram::{
    StartVramTables, battle_gfx_start_vram,
};
use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::figures::{MEMBERS, FigureMotionState};
use crate::btlgfx::menus::MenusState;
use crate::video::picture::{Picture, TileSetId, VideoResources};

const LAST_THREE: usize = 13;
const SIGHT_SCOPE: u8 = 0xA4;
const RELIC: u8 = 0xB8;

/// The state and tables that starting the battle's sprites needs.
pub struct StartSpritesContext<'a> {
    pub resources: &'a mut VideoResources,
    pub art: BattleArt,
    pub field_over_tiles: TileSetId,
    pub tables: &'a StartVramTables<'a>,
    pub picture: &'a mut Picture,
    pub menus: &'a mut MenusState,
    pub figures: &'a FigureMotionState,
    pub fighters: &'a mut FightersState,
    pub panel_colours: &'a [u16],
    pub number_colours: &'a [[u16; 4]],
    pub mark_colours: &'a [[u16; 3]],
}

fn palette_mut(more: &mut [u16], palette: u8) -> Option<&mut [u16]> {
    let start = usize::from(palette.checked_sub(8)?) * 16;
    more.get_mut(start..start + 16)
}

/// The palettes that no effect touches: the hands', the digits', the marks'.
fn make_own_palettes(context: &mut StartSpritesContext<'_>) {
    for slot in context
        .picture
        .more_colours
        .iter_mut()
        .take(BATTLE_MORE_COLOURS)
    {
        *slot = 0;
    }
    if let Some(hands) = palette_mut(&mut context.picture.more_colours, PALETTE_HANDS) {
        for (n, &colour) in context.panel_colours.iter().take(3).enumerate() {
            hands[LAST_THREE + n] = colour;
        }
    }
    if let Some(loss) = palette_mut(&mut context.picture.more_colours, PALETTE_LOSS)
        && let Some(colours) = context.number_colours.first()
    {
        loss[..4].copy_from_slice(colours);
    }
    if let Some(gain) = palette_mut(&mut context.picture.more_colours, PALETTE_GAIN)
        && let Some(colours) = context.number_colours.get(1)
    {
        gain[..4].copy_from_slice(colours);
    }
    if let Some(marks) = palette_mut(&mut context.picture.more_colours, PALETTE_MARKS)
        && let Some(colours) = context.mark_colours.first()
    {
        marks[LAST_THREE..LAST_THREE + 3].copy_from_slice(colours);
    }
    if let Some(marks) = palette_mut(&mut context.picture.more_colours, PALETTE_MARKS_2)
        && let Some(colours) = context.mark_colours.get(1)
    {
        marks[LAST_THREE..LAST_THREE + 3].copy_from_slice(colours);
    }
}

/// Whoever wears one of these makes the enemies' hit points visible to the
/// party.
fn shows_enemy_life(accessory: u8) -> bool {
    accessory == SIGHT_SCOPE || accessory == RELIC
}

/// `BattleGfxStartSprites`: prepares the sprites of the battle.
pub fn battle_gfx_start_sprites(context: &mut StartSpritesContext<'_>) {
    battle_gfx_start_vram(
        context.resources,
        context.art,
        context.field_over_tiles,
        context.tables,
    );
    make_own_palettes(context);
    context.menus.menu_sprite_count = 0;
    context.fighters.enemy_life_shown = false;
    for member in 0..MEMBERS {
        if context.figures.present[member]
            && context
                .fighters
                .fighters
                .get(member)
                .is_some_and(|fighter| shows_enemy_life(fighter.accessory))
        {
            context.fighters.enemy_life_shown = true;
        }
    }
    context.picture.sprite_tiles = Some(context.art.sprite_tiles);
    context.picture.sprite_small = 8;
    context.picture.sprite_large = 16;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::battle_gfx::MESSAGE_COLUMNS;
    use crate::video::lines::Cell;

    #[test]
    fn own_palettes_and_enemy_life_are_prepared() {
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let field_over = resources.add_tile_set(4, 1024);
        let font = vec![crate::video::lines::Tile::default(); 256];
        let common = vec![crate::video::lines::Tile::default(); 512];
        let frames = vec![[[Cell::default(); 32]; 6]; 3];
        let message = [[Cell::default(); MESSAGE_COLUMNS]; 3];
        let tables = StartVramTables {
            battle_font: &font,
            battle_common_tiles: &common,
            window_frames: &frames,
            message_frame: &message,
        };
        let mut picture = Picture::new();
        let mut menus = MenusState::default();
        let mut figures = FigureMotionState::default();
        figures.present[0] = true;
        let mut fighters = FightersState::default();
        fighters.fighters[0].accessory = 0xA4;
        let panel = [1u16, 2, 3];
        let numbers = [[4u16; 4], [5u16; 4]];
        let marks = [[6u16; 3], [7u16; 3]];
        let mut context = StartSpritesContext {
            resources: &mut resources,
            art,
            field_over_tiles: field_over,
            tables: &tables,
            picture: &mut picture,
            menus: &mut menus,
            figures: &figures,
            fighters: &mut fighters,
            panel_colours: &panel,
            number_colours: &numbers,
            mark_colours: &marks,
        };
        battle_gfx_start_sprites(&mut context);
        assert!(context.fighters.enemy_life_shown);
        assert_eq!(context.picture.sprite_tiles, Some(art.sprite_tiles));
        assert_eq!(context.picture.sprite_small, 8);
        assert_eq!(context.picture.sprite_large, 16);
        let hands = (usize::from(PALETTE_HANDS) - 8) * 16;
        assert_eq!(context.picture.more_colours[hands + 13], 1);
        assert_eq!(context.picture.more_colours[hands + 15], 3);
        let loss = (usize::from(PALETTE_LOSS) - 8) * 16;
        assert_eq!(context.picture.more_colours[loss], 4);
    }
}
