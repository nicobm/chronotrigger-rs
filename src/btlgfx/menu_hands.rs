//! `menu_hands.c`: what points at somebody in a battle: the marker over the
//! member who chooses, and the hands at the targets and at those who take
//! part in a combined technique. They are the first sprites of the picture.
//! The hand in the list of the items and its arrows are letters of that
//! window.

use crate::btlgfx::command_window::is_member;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, FIRST_ENEMY};
use crate::btlgfx::menu_draw::technique_at_hand;
use crate::btlgfx::menus::{
    HAND_COLUMN, HELP_NONE, ITEMS_APART, LAST_ITEM_TOP, LETTER_ARROW, LETTER_BLANK,
    LEVEL_COMMANDS, LEVEL_ITEMS, LEVEL_TECHNIQUES, MENU_SPRITES, PAGE_ITEMS,
    PAGE_TECHNIQUES, TEXT_WHITE, WINDOW_NONE, MenusState,
};
use crate::btlgfx::tech_list::battle_gfx_clear_tech_hand;
use crate::btlgfx::ways::{Point, WaysState, mover_place};
use crate::btlgfx::art::PALETTE_HANDS;
use crate::btlgfx::screen::BattleScreen;
use crate::data::tables::items::FIRST_PAIR_TECHNIQUE;
use crate::runtime::battle::BattleGfxState;
use crate::system::game::Game;
use crate::video::picture::Sprite;
use std::ops::{Deref, DerefMut};

/// The messages that the menu can ask the band to show.
pub trait MenuHandsHost {
    fn help_message_with_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &crate::battle::state::BattleState,
        game: &Game,
        subject: u8,
    );
    fn help_message_without_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &crate::battle::state::BattleState,
        game: &Game,
        subject: u8,
    );
    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize);
}

/// The state and tables that placing the menu's hands needs.
pub struct MenuHandsContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a crate::battle::state::BattleState,
    pub game: &'a Game,
    pub enemy_names_hidden: &'a [u8],
    pub japanese: bool,
    pub host: &'a mut dyn MenuHandsHost,
}

impl Deref for MenuHandsContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for MenuHandsContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn figure_place(ways: &WaysState, figure: usize) -> Point {
    ways.figure_mover(figure)
        .map_or(Point::default(), mover_place)
}

fn add_sprite(context: &mut MenuHandsContext<'_>, x: i32, y: i32, tile: u16, hflip: bool, vflip: bool) {
    let count = usize::from(context.gfx.menus.menu_sprite_count);
    if count < MENU_SPRITES
        && let Some(slot) = context.gfx.menus.menu_sprites.get_mut(count)
    {
        *slot = Sprite {
            x: x as i16,
            y: y as i16,
            tile,
            palette: PALETTE_HANDS,
            hflip,
            vflip,
            large: true,
            shown: true,
            ..Sprite::default()
        };
        context.gfx.menus.menu_sprite_count += 1;
    }
}

fn hand_sprite(context: &mut MenuHandsContext<'_>, fighter: u8, slot: usize) {
    const HAND: u16 = 0;
    const LEFT_OF_BODY: i32 = 16;
    let fighter_usize = usize::from(fighter);
    if fighter_usize >= FIGHTERS || slot >= MENU_SPRITES {
        return;
    }
    let place = figure_place(&context.gfx.ways, fighter_usize);
    let body_x = i32::from(context.pictures[fighter_usize].body_x);
    let body_y = i32::from(context.pictures[fighter_usize].body_y);
    if let Some(own) = context.gfx.menus.menu_sprites.get_mut(slot) {
        *own = Sprite {
            x: (i32::from(place.x) + body_x - LEFT_OF_BODY) as i16,
            y: (i32::from(place.y) + body_y) as i16,
            tile: HAND,
            palette: PALETTE_HANDS,
            hflip: false,
            vflip: false,
            large: true,
            shown: true,
            ..Sprite::default()
        };
    }
    let needed = slot as u8 + 1;
    if context.gfx.menus.menu_sprite_count < needed {
        context.gfx.menus.menu_sprite_count = needed;
    }
}

/// A hand stands so far to the left of the middle of a body.
fn point_at(context: &mut MenuHandsContext<'_>, fighter: u8) {
    let slot = usize::from(context.gfx.menus.menu_sprite_count);
    hand_sprite(context, fighter, slot);
}

/// `BattleGfxMarkActiveMember`: puts the marker over the member whose
/// window is active: a corner four times.
pub fn battle_gfx_mark_active_member(context: &mut MenuHandsContext<'_>) {
    const CORNER: u16 = 6;
    const LEFT: i32 = -12;
    const RIGHT: i32 = -4;
    const UPPER: i32 = -36;
    const LOWER: i32 = -12;
    context.gfx.menus.menu_sprite_count = 0;
    let active = context.gfx.menus.battle_menu.active;
    if !is_member(active) {
        return;
    }
    let place = figure_place(&context.gfx.ways, usize::from(active));
    let x = i32::from(place.x);
    let y = i32::from(place.y);
    add_sprite(context, x + LEFT, y + UPPER, CORNER, false, false);
    add_sprite(context, x + RIGHT, y + UPPER, CORNER, true, false);
    add_sprite(context, x + LEFT, y + LOWER, CORNER, false, true);
    add_sprite(context, x + RIGHT, y + LOWER, CORNER, true, true);
}

/// With a combined technique at the hand, hands point at all who take part
/// in it.
fn technique_hands(context: &mut MenuHandsContext<'_>) {
    let technique = technique_at_hand(&context.gfx.menus);
    if technique.is_none_or(|technique| {
        usize::from(technique.number) < FIRST_PAIR_TECHNIQUE
            || technique.number == crate::btlgfx::menus::TECHNIQUE_NONE
            || technique.partners[0] == FIGHTER_NONE
    }) {
        battle_gfx_mark_active_member(context);
        return;
    }
    context.gfx.menus.menu_sprite_count = 0;
    let active = context.gfx.menus.battle_menu.active;
    point_at(context, active);
    if let Some(technique) = technique {
        for partner in technique.partners {
            point_at(context, partner);
        }
    }
}

/// `put_arrows`: the arrows say that the list goes on above and below.
fn put_arrows(menus: &mut MenusState) {
    const COLUMN: usize = 30;
    const UPPER_ROW: usize = 1;
    const LOWER_ROW: usize = 5;
    let top = menus.battle_menu.item_hand.top;
    menus.put_letter(
        PAGE_ITEMS,
        UPPER_ROW,
        COLUMN,
        if top == 0 { LETTER_BLANK } else { LETTER_ARROW },
        TEXT_WHITE,
    );
    menus.put_letter(
        PAGE_ITEMS,
        LOWER_ROW,
        COLUMN,
        if top >= LAST_ITEM_TOP {
            LETTER_BLANK
        } else {
            LETTER_ARROW
        },
        TEXT_WHITE,
    );
    if let Some(cell) = menus
        .window_text
        .get_mut(PAGE_ITEMS)
        .and_then(|page| page.get_mut(LOWER_ROW))
        .and_then(|row| row.get_mut(COLUMN))
    {
        cell.vflip = 1;
    }
}

fn item_hand(context: &mut MenuHandsContext<'_>) {
    let hand = context.gfx.menus.battle_menu.item_hand;
    let drawn = context.gfx.menus.battle_menu.item_hand_drawn;
    let columns = MenusState::list_columns(context.japanese);
    if hand.row == drawn.row && hand.top == drawn.top {
        return;
    }
    for row in 0..MenusState::list_rows_in_view(context.japanese) {
        context.menus.window_hand_away(
            PAGE_ITEMS,
            row / columns,
            HAND_COLUMN + row % columns * ITEMS_APART,
        );
    }
    let row = usize::from(hand.row);
    context.menus.window_hand(
        PAGE_ITEMS,
        row / columns,
        HAND_COLUMN + row % columns * ITEMS_APART,
    );
    put_arrows(&mut context.gfx.menus);
    context.gfx.menus.battle_menu.item_hand_drawn = hand;
    context.host.show_window_text(context.gfx, PAGE_ITEMS);
}

/// `name_enemy`: the band names the enemy pointed at, with its hit points
/// if a member can see them.
fn name_enemy(context: &mut MenuHandsContext<'_>, fighter: u8) {
    let fighter_usize = usize::from(fighter);
    if is_member(fighter) || fighter_usize >= FIGHTERS {
        return;
    }
    let enemy = fighter_usize - FIRST_ENEMY;
    let kind = context.figures.enemy_motion[enemy].kind;
    let subject = if context
        .enemy_names_hidden
        .get(usize::from(kind))
        .copied()
        .unwrap_or(0)
        != 0
    {
        HELP_NONE
    } else {
        fighter
    };
    if context.battle.fighters.enemy_life_shown
        && context.battle.fighters.enemy_life_known.get(enemy).copied().unwrap_or(false)
    {
        context.host.help_message_with_life(context.gfx, context.battle, context.game, subject);
    } else {
        context.host.help_message_without_life(context.gfx, context.battle, context.game, subject);
    }
}

/// When the hand has gone to somebody near the head or the foot, the
/// windows make way to the other end.
fn windows_make_way(screen: &mut BattleScreen, hand_line: i32) {
    const NEAR_HEAD: i32 = 0x2D;
    const NEAR_FOOT: i32 = 0x9C;
    if !screen.windows_low_wanted && hand_line < NEAR_HEAD {
        screen.windows_low_wanted = true;
    } else if screen.windows_low_wanted && hand_line >= NEAR_FOOT {
        screen.windows_low_wanted = false;
    }
}

fn one_target(context: &mut MenuHandsContext<'_>, target: u8) {
    context.gfx.menus.battle_targets.named = target;
    point_at(context, target);
    if context.gfx.menus.battle_menu.level == LEVEL_COMMANDS {
        name_enemy(context, target);
    }
    if context.gfx.menus.battle_targets.changed {
        context.gfx.menus.battle_targets.changed = false;
        if context.gfx.menus.battle_targets.one_only {
            let target_usize = usize::from(target);
            let place = figure_place(&context.gfx.ways, target_usize);
            let body_y = context
                .pictures
                .get(target_usize)
                .map_or(0, |picture| i32::from(picture.body_y));
            windows_make_way(&mut context.gfx.screen, i32::from(place.y) + body_y);
        }
    }
}

/// `many_targets`: four hands, of which the last three went through the
/// list three targets a frame.
fn many_targets(context: &mut MenuHandsContext<'_>) {
    const GROUP: usize = 3;
    let shown = context.gfx.menus.battle_targets.shown;
    let first = shown[0];
    if first != FIGHTER_NONE {
        hand_sprite(context, first, 0);
    }
    let mut index = usize::from(context.gfx.menus.battle_targets.target_hands_turn);
    let mut hand = 1usize;
    let mut place;
    loop {
        let target = shown.get(index).copied().unwrap_or(FIGHTER_NONE);
        if target != FIGHTER_NONE {
            hand_sprite(context, target, hand);
        }
        index += 1;
        place = index;
        if place == GROUP || place == 2 * GROUP {
            break;
        }
        hand += 1;
        if hand == 4 {
            break;
        }
    }
    if place == 2 * GROUP {
        place = 0;
    }
    context.gfx.menus.battle_targets.target_hands_turn = place as u8;
}

fn target_hands(context: &mut MenuHandsContext<'_>) {
    if context.gfx.menus.battle_targets.nobody {
        return;
    }
    if context.gfx.menus.battle_menu.level == LEVEL_TECHNIQUES {
        battle_gfx_clear_tech_hand(&mut context.gfx.menus, context.japanese);
        context.host.show_window_text(context.gfx, PAGE_TECHNIQUES);
    }
    context.gfx.menus.menu_sprite_count = 0;
    if context.gfx.menus.battle_targets.shown[1] == FIGHTER_NONE {
        let first = context.gfx.menus.battle_targets.shown[0];
        if usize::from(first) < FIGHTERS {
            one_target(context, first);
        }
        return;
    }
    many_targets(context);
}

/// `BattleGfxMenuHands`: puts the hands of the battle's menu where they
/// belong now, and forgets the buttons.
pub fn battle_gfx_menu_hands(context: &mut MenuHandsContext<'_>) {
    let active = context.gfx.menus.battle_menu.active;
    if !is_member(active) {
        context.gfx.menus.menu_sprite_count = 0;
    } else if context.gfx.menus.battle_targets.picking {
        target_hands(context);
    } else if context.gfx.menus.battle_menu.level == LEVEL_TECHNIQUES {
        technique_hands(context);
    } else {
        battle_gfx_mark_active_member(context);
        if context.gfx.menus.battle_menu.level == LEVEL_ITEMS {
            item_hand(context);
        }
    }
    context.gfx.menus.battle_buttons.presses = 0;
}

/// Kind sentinel used when the enemy table is empty.
pub const NO_ENEMY: u8 = FIGHTER_NONE;

/// Window sentinel for item hand drawing.
pub const NO_HAND_PLACE: u8 = WINDOW_NONE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::menus::{LISTED_KINDS, TECHNIQUE_ENTRIES};
    use crate::btlgfx::ways::Mover;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        with_life: Vec<u8>,
        without_life: Vec<u8>,
        texts: Vec<usize>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuHandsHost for SharedHost {
        fn help_message_with_life(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &crate::battle::state::BattleState,
            _game: &Game,
            subject: u8,
        ) {
            self.0.borrow_mut().with_life.push(subject);
        }
        fn help_message_without_life(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &crate::battle::state::BattleState,
            _game: &Game,
            subject: u8,
        ) {
            self.0.borrow_mut().without_life.push(subject);
        }
        fn show_window_text(&mut self, _gfx: &mut BattleGfxState, page: usize) {
            self.0.borrow_mut().texts.push(page);
        }
    }

    #[test]
    fn marker_items_and_target_hands_are_placed() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.menus.battle_menu.active = 0;
        gfx.menus.battle_menu.level = LEVEL_COMMANDS;
        gfx.menus.battle_menu.window_open[0] = true;
        gfx.menus.battle_menu.windows_open = 1;
        gfx.menus.battle_buttons.presses = 0xFF;
        gfx.menus.battle_menu.item_hand_drawn.row = WINDOW_NONE;
        gfx.menus.battle_menu.item_hand_drawn.top = WINDOW_NONE;
        gfx.ways.movers[0] = Mover {
            x: 40,
            y: 60,
            ..Mover::default()
        };
        gfx.ways.movers[3] = Mover {
            x: 90,
            y: 200,
            ..Mover::default()
        };
        gfx.screen.windows_low_wanted = true;
        let battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        let hidden = vec![0u8; 256];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = MenuHandsContext {
            gfx: &mut gfx,
            battle: &battle,
            game: &game,
            enemy_names_hidden: &hidden,
            japanese: false,
            host: &mut host,
        };
        battle_gfx_menu_hands(&mut context);
        assert_eq!(context.gfx.menus.menu_sprite_count, 4);
        assert_eq!(context.gfx.menus.menu_sprites[0].x, 40 - 12);
        assert_eq!(context.gfx.menus.menu_sprites[0].y, 60 - 36);
        assert_eq!(context.gfx.menus.battle_buttons.presses, 0);
        context.gfx.menus.battle_menu.level = LEVEL_ITEMS;
        context.gfx.menus.battle_menu.item_hand.row = 0;
        context.gfx.menus.battle_menu.item_hand.top = 0;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(shared.borrow().texts, vec![PAGE_ITEMS]);
        assert_eq!(
            context.gfx.menus.window_text[PAGE_ITEMS][1][30].tile,
            crate::btlgfx::menus::FIELD_OVER_LETTERS + u16::from(LETTER_BLANK)
        );
        context.gfx.menus.battle_menu.level = LEVEL_COMMANDS;
        context.gfx.menus.battle_targets.picking = true;
        context.gfx.menus.battle_targets.shown[0] = 3;
        context.gfx.menus.battle_targets.changed = true;
        context.gfx.menus.battle_targets.one_only = true;
        context.gfx.menus.battle_targets.shown[1] = FIGHTER_NONE;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(shared.borrow().without_life, vec![3]);
        assert!(!context.gfx.screen.windows_low_wanted);
        assert_eq!(context.gfx.menus.menu_sprite_count, 1);
        // A group of targets has four hands that go through the list three
        // at a time in the original.
        context.gfx.menus.battle_targets.shown =
            [3, 4, 5, 6, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE,
             FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE];
        context.gfx.ways.movers[4] = Mover {
            x: 60,
            y: 60,
            ..Mover::default()
        };
        context.gfx.ways.movers[5] = Mover {
            x: 70,
            y: 70,
            ..Mover::default()
        };
        context.gfx.menus.battle_targets.target_hands_turn = 0;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(context.gfx.menus.menu_sprite_count, 4);
        assert_eq!(context.gfx.menus.battle_targets.target_hands_turn, 3);
        context.gfx.menus.battle_targets.picking = false;
        context.gfx.menus.battle_menu.level = LEVEL_TECHNIQUES;
        context.gfx.menus.technique_menu[0][0].number = FIRST_PAIR_TECHNIQUE as u8;
        context.gfx.menus.technique_menu[0][0].partners = [4, FIGHTER_NONE];
        context.gfx.menus.battle_menu.technique = 0;
        context.gfx.menus.battle_targets.picking = false;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(context.gfx.menus.menu_sprite_count, 2);
        let _ = (LISTED_KINDS, TECHNIQUE_ENTRIES, NO_ENEMY, NO_HAND_PLACE, Point::default());
    }
}
