//! `fighter_records.c`: small services on the records of fighters and items:
//! an item that was won, the four digits of a number, and the enemies that
//! are beaten.

use crate::btlgfx::art::PALETTE_ROUND;
use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::battle_sprite_list::figure_palette;
use crate::btlgfx::figures::{
    ENEMIES, FIGHTER_NONE, FIRST_ENEMY, FigureHiding,
};
use crate::btlgfx::menus::{BATTLE_ITEMS, LEVEL_ITEMS, BattleItem, MenusState};
use crate::battle::state::BattleState;
use crate::runtime::battle::BattleGfxState;
use std::ops::{Deref, DerefMut};
use crate::data::tables::field::FIGURE_COLOURS;
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::BattleRequest;

const MOST_OF_ITEM: u8 = 99;

/// What removing a fallen enemy asks of the dissolve flow.
pub trait FallenHost {
    #[allow(clippy::too_many_arguments)]
    fn dissolve_battler(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut BattleState,
        request: &BattleRequest,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        figure: usize,
        flow: &mut FlowChain,
    ) -> Flow;
}

/// The state that handing back won items and removing fallen enemies needs.
pub struct FighterRecordsContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut BattleState,
    pub request: &'a BattleRequest,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub more_colours: &'a mut [u16],
    pub host: &'a mut dyn FallenHost,
}

impl Deref for FighterRecordsContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for FighterRecordsContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleListWonItem`: puts the item that a member won into the battle's
/// list.
pub fn battle_list_won_item(fighters: &mut FightersState, menus: &mut MenusState, member: usize) {
    if member >= fighters.item_won_waits.len() || !fighters.item_won_waits[member] {
        return;
    }
    let won = fighters.items_won[member];
    if won.item == 0 {
        return;
    }
    let mut place: Option<usize> = None;
    for (entry_slot, entry) in menus.battle_items.iter().take(BATTLE_ITEMS).enumerate() {
        if entry.item == won.item {
            place = Some(entry_slot);
            break;
        }
        if place.is_none() && entry.item == 0 {
            place = Some(entry_slot);
        }
    }
    if let Some(index) = place {
        if menus.battle_items[index].item == 0 {
            menus.battle_items[index] = won;
        } else if menus.battle_items[index].count < MOST_OF_ITEM {
            menus.battle_items[index].count += 1;
        }
    }
    fighters.item_won_waits[member] = false;
    fighters.items_won[member] = BattleItem::default();
}

/// `BattleGfxHandItemBack`: puts the items that members have won in the
/// middle of the battle into the list of items.
pub fn battle_gfx_hand_item_back(fighters: &mut FightersState, menus: &mut MenusState) {
    for member in (0..crate::btlgfx::figures::MEMBERS).rev() {
        if !fighters.item_won_waits[member] {
            continue;
        }
        battle_list_won_item(fighters, menus, member);
        if menus.battle_menu.active != FIGHTER_NONE
            && menus.battle_menu.level == LEVEL_ITEMS
        {
            menus.battle_menu.item_window_redraw = true;
        }
    }
}

/// `BattleGfxNumberTiles`: gives the four digits of a number as tiles of the
/// sprites, thousands first, the noughts in front too.
pub fn battle_gfx_number_tiles(mut number: u32, tiles: &mut [u16; 4]) {
    const TEN: u32 = 10;
    const TILE_NOUGHT: u16 = 0x90;
    for place in (0..4).rev() {
        tiles[place] = TILE_NOUGHT + (number % TEN) as u16;
        number /= TEN;
    }
}

/// An enemy that dissolves fades in a line of colours of its own, so that
/// nobody else fades with it.
fn take_round_palette(context: &mut FighterRecordsContext<'_>, figure: usize) {
    const FIRST: usize = SPRITE_COLOURS + PALETTE_ROUND as usize * 16 + 1;
    const FIGURE_PALETTES: usize = 8;
    let palette = usize::from(figure_palette(figure, &context.gfx.figures, &context.gfx.pictures));
    let own: Vec<u16> = if palette < FIGURE_PALETTES {
        context
            .shown_colours
            .get(SPRITE_COLOURS + palette * 16 + 1..SPRITE_COLOURS + palette * 16 + 1 + FIGURE_COLOURS)
            .unwrap_or(&[])
            .to_vec()
    } else {
        let start = (palette - FIGURE_PALETTES) * 16 + 1;
        context
            .more_colours
            .get(start..start + FIGURE_COLOURS)
            .unwrap_or(&[])
            .to_vec()
    };
    for (n, value) in own.iter().take(FIGURE_COLOURS).enumerate() {
        if let Some(slot) = context.shown_colours.get_mut(FIRST + n) {
            *slot = *value;
        }
        if let Some(slot) = context.screen_colours.get_mut(FIRST + n) {
            *slot = *value;
        }
    }
    context.pictures[figure].palette = PALETTE_ROUND;
}

#[derive(Clone, Copy, Default)]
struct RemoveKeep {
    looked_at: u8,
}

/// `BattleGfxRemoveFallen`: takes the enemies that the rules have found
/// beaten out of the picture, the last one first.
pub fn battle_gfx_remove_fallen(
    context: &mut FighterRecordsContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const LOOK: u16 = 0;
    const DISSOLVES: u16 = 1;
    let (mut at, mut keep) = flow.enter::<RemoveKeep>();
    let result = loop {
        if usize::from(keep.looked_at) >= ENEMIES {
            break flow_done();
        }
        let enemy = ENEMIES - 1 - usize::from(keep.looked_at);
        let figure = FIRST_ENEMY + enemy;
        if at == LOOK && context.battle.fighters.enemy_falls[enemy] {
            context.battle.fighters.enemy_falls[enemy] = false;
            if context.figures.hiding[figure] == FigureHiding::Seen {
                context.figures.is_out[figure] = true;
                context.figures.enemy_motion[enemy].walks = false;
                if context.pictures[figure].priority != 0
                    && context.request.enemies[enemy].stays
                {
                    keep.looked_at += 1;
                    continue;
                }
                if context.pictures[figure].priority != 0 {
                    take_round_palette(context, figure);
                    at = DISSOLVES;
                }
            }
            if at == LOOK {
                context.figures.present[figure] = false;
            }
        }
        if at == DISSOLVES {
            if context.host.dissolve_battler(context.gfx, context.battle, context.request, context.screen_colours, context.shown_colours, figure, flow) == Flow::Waits {
                break Flow::Waits;
            }
            context.figures.present[figure] = false;
            at = LOOK;
        }
        keep.looked_at += 1;
    };
    flow.leave(at, keep, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{BattleItem, MenusState};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        dissolved: Vec<usize>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl FallenHost for SharedHost {
        fn dissolve_battler(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut BattleState,
            _request: &BattleRequest,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
            figure: usize,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().dissolved.push(figure);
            Flow::Done
        }
    }

    #[test]
    fn number_tiles_items_and_fallen_removal_work() {
        let mut tiles = [0u16; 4];
        battle_gfx_number_tiles(42, &mut tiles);
        assert_eq!(tiles, [0x90, 0x90, 0x94, 0x92]);
        battle_gfx_number_tiles(12345, &mut tiles);
        assert_eq!(tiles, [0x92, 0x93, 0x94, 0x95]);

        let mut fighters = crate::btlgfx::battle_state::FightersState::default();
        let mut menus = MenusState::default();
        menus.battle_menu.active = 0;
        menus.battle_menu.level = LEVEL_ITEMS;
        fighters.items_won[0] = BattleItem {
            item: 5,
            count: 1,
            ..BattleItem::default()
        };
        fighters.item_won_waits[0] = true;
        menus.battle_items[0] = BattleItem {
            item: 5,
            count: 1,
            ..BattleItem::default()
        };
        battle_gfx_hand_item_back(&mut fighters, &mut menus);
        assert_eq!(menus.battle_items[0].count, 2);
        assert!(menus.battle_menu.item_window_redraw);
        assert!(!fighters.item_won_waits[0]);

        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let mut battle = BattleState::default();
        gfx.figures.present[FIRST_ENEMY] = true;
        gfx.figures.present[FIRST_ENEMY + 1] = true;
        gfx.figures.hiding[FIRST_ENEMY + 1] = FigureHiding::Seen;
        gfx.pictures[FIRST_ENEMY].priority = 0;
        gfx.pictures[FIRST_ENEMY + 1].priority = 1;
        gfx.pictures[FIRST_ENEMY + 1].palette = 1;
        let request = BattleRequest::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        for n in 0..FIGURE_COLOURS {
            shown[SPRITE_COLOURS + 16 + 1 + n] = (n + 1) as u16;
        }
        let mut more = vec![0u16; 128];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        battle.fighters.enemy_falls[0] = true;
        battle.fighters.enemy_falls[1] = true;
        let mut context = FighterRecordsContext {
            gfx: &mut gfx,
            battle: &mut battle,
            request: &request,
            screen_colours: &mut screen,
            shown_colours: &mut shown,
            more_colours: &mut more,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        assert_eq!(
            battle_gfx_remove_fallen(&mut context, &mut flow),
            Flow::Done
        );
        assert!(!context.figures.present[FIRST_ENEMY]);
        assert!(!context.figures.present[FIRST_ENEMY + 1]);
        assert_eq!(shared.borrow().dissolved, vec![FIRST_ENEMY + 1]);
        assert_eq!(context.pictures[FIRST_ENEMY + 1].palette, PALETTE_ROUND);
        assert_eq!(
            context.shown_colours[SPRITE_COLOURS + 4 * 16 + 1],
            1
        );
        assert_eq!(
            context.screen_colours[SPRITE_COLOURS + 4 * 16 + 1],
            1
        );
    }
}
