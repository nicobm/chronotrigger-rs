//! `menu_hands.c`: what points at somebody in a battle: the marker over the
//! member who chooses, and the hands at the targets and at those who take
//! part in a combined technique. They are the first sprites of the picture.
//! The hand in the list of the items and its arrows are letters of that
//! window.

use crate::btlgfx::battle_state::FightersState;
use crate::btlgfx::command_window::is_member;
use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, FigureMotionState, FigurePicture,
};
use crate::btlgfx::menu_draw::technique_at_hand;
use crate::btlgfx::menus::{
    HAND_COLUMN, HELP_NONE, ITEMS_APART, LAST_ITEM_TOP, LETTER_ARROW, LETTER_BLANK,
    LEVEL_COMMANDS, LEVEL_ITEMS, LEVEL_TECHNIQUES, MENU_SPRITES, PAGE_ITEMS,
    PAGE_TECHNIQUES, TEXT_WHITE, WINDOW_NONE, MenusState,
};
use crate::btlgfx::screen::BattleScreen;
use crate::btlgfx::tech_list::battle_gfx_clear_tech_hand;
use crate::btlgfx::ways::{Point, WaysState, mover_place};
use crate::btlgfx::art::PALETTE_HANDS;
use crate::data::tables::items::FIRST_PAIR_TECHNIQUE;
use crate::video::picture::Sprite;

/// The messages that the menu can ask the band to show.
pub trait MenuHandsHost {
    fn help_message_with_life(&mut self, subject: u8);
    fn help_message_without_life(&mut self, subject: u8);
    fn show_window_text(&mut self, page: usize);
}

/// The state and tables that placing the menu's hands needs.
pub struct MenuHandsContext<'a> {
    pub menus: &'a mut MenusState,
    pub figures: &'a FigureMotionState,
    pub pictures: &'a [FigurePicture; FIGHTERS],
    pub fighters: &'a FightersState,
    pub ways: &'a WaysState,
    pub screen: &'a mut BattleScreen,
    pub enemy_names_hidden: &'a [u8],
    pub japanese: bool,
    pub host: &'a mut dyn MenuHandsHost,
}

fn figure_place(ways: &WaysState, figure: usize) -> Point {
    ways.figure_mover(figure)
        .map_or(Point::default(), mover_place)
}

fn add_sprite(context: &mut MenuHandsContext<'_>, x: i32, y: i32, tile: u16, hflip: bool, vflip: bool) {
    let count = usize::from(context.menus.menu_sprite_count);
    if count < MENU_SPRITES
        && let Some(slot) = context.menus.menu_sprites.get_mut(count)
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
        context.menus.menu_sprite_count += 1;
    }
}

/// A hand stands so far to the left of the middle of a body.
fn point_at(context: &mut MenuHandsContext<'_>, fighter: u8) {
    const HAND: u16 = 0;
    const LEFT_OF_BODY: i32 = 16;
    let fighter_usize = usize::from(fighter);
    if fighter_usize < FIGHTERS {
        let place = figure_place(context.ways, fighter_usize);
        let body_x = i32::from(context.pictures[fighter_usize].body_x);
        let body_y = i32::from(context.pictures[fighter_usize].body_y);
        add_sprite(
            context,
            i32::from(place.x) + body_x - LEFT_OF_BODY,
            i32::from(place.y) + body_y,
            HAND,
            false,
            false,
        );
    }
}

/// `BattleGfxMarkActiveMember`: puts the marker over the member whose
/// window is active: a corner four times.
pub fn battle_gfx_mark_active_member(context: &mut MenuHandsContext<'_>) {
    const CORNER: u16 = 6;
    const LEFT: i32 = -12;
    const RIGHT: i32 = -4;
    const UPPER: i32 = -36;
    const LOWER: i32 = -12;
    context.menus.menu_sprite_count = 0;
    let active = context.menus.battle_menu.active;
    if !is_member(active) {
        return;
    }
    let place = figure_place(context.ways, usize::from(active));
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
    let technique = technique_at_hand(context.menus);
    if technique.is_none_or(|technique| {
        usize::from(technique.number) < FIRST_PAIR_TECHNIQUE
            || technique.number == crate::btlgfx::menus::TECHNIQUE_NONE
            || technique.partners[0] == FIGHTER_NONE
    }) {
        battle_gfx_mark_active_member(context);
        return;
    }
    context.menus.menu_sprite_count = 0;
    let active = context.menus.battle_menu.active;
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
    let hand = context.menus.battle_menu.item_hand;
    let drawn = context.menus.battle_menu.item_hand_drawn;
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
    put_arrows(context.menus);
    context.menus.battle_menu.item_hand_drawn = hand;
    context.host.show_window_text(PAGE_ITEMS);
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
    if context.fighters.enemy_life_shown
        && context.fighters.enemy_life_known.get(enemy).copied().unwrap_or(false)
    {
        context.host.help_message_with_life(subject);
    } else {
        context.host.help_message_without_life(subject);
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
    context.menus.battle_targets.named = target;
    point_at(context, target);
    if context.menus.battle_menu.level == LEVEL_COMMANDS {
        name_enemy(context, target);
    }
    if context.menus.battle_targets.changed {
        context.menus.battle_targets.changed = false;
        if context.menus.battle_targets.one_only {
            let target_usize = usize::from(target);
            let place = figure_place(context.ways, target_usize);
            let body_y = context
                .pictures
                .get(target_usize)
                .map_or(0, |picture| i32::from(picture.body_y));
            windows_make_way(context.screen, i32::from(place.y) + body_y);
        }
    }
}

fn target_hands(context: &mut MenuHandsContext<'_>) {
    if context.menus.battle_targets.nobody {
        return;
    }
    if context.menus.battle_menu.level == LEVEL_TECHNIQUES {
        battle_gfx_clear_tech_hand(context.menus, context.japanese);
        context.host.show_window_text(PAGE_TECHNIQUES);
    }
    context.menus.menu_sprite_count = 0;
    if context.menus.battle_targets.shown[1] == FIGHTER_NONE {
        let first = context.menus.battle_targets.shown[0];
        if usize::from(first) < FIGHTERS {
            one_target(context, first);
        }
        return;
    }
    for n in 0..FIGHTERS {
        point_at(context, context.menus.battle_targets.shown[n]);
    }
}

/// `BattleGfxMenuHands`: puts the hands of the battle's menu where they
/// belong now, and forgets the buttons.
pub fn battle_gfx_menu_hands(context: &mut MenuHandsContext<'_>) {
    let active = context.menus.battle_menu.active;
    if !is_member(active) {
        context.menus.menu_sprite_count = 0;
    } else if context.menus.battle_targets.picking {
        target_hands(context);
    } else if context.menus.battle_menu.level == LEVEL_TECHNIQUES {
        technique_hands(context);
    } else {
        battle_gfx_mark_active_member(context);
        if context.menus.battle_menu.level == LEVEL_ITEMS {
            item_hand(context);
        }
    }
    context.menus.battle_buttons.presses = 0;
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
        fn help_message_with_life(&mut self, subject: u8) {
            self.0.borrow_mut().with_life.push(subject);
        }
        fn help_message_without_life(&mut self, subject: u8) {
            self.0.borrow_mut().without_life.push(subject);
        }
        fn show_window_text(&mut self, page: usize) {
            self.0.borrow_mut().texts.push(page);
        }
    }

    #[test]
    fn marker_items_and_target_hands_are_placed() {
        let mut menus = MenusState::default();
        menus.battle_menu.active = 0;
        menus.battle_menu.level = LEVEL_COMMANDS;
        menus.battle_menu.window_open[0] = true;
        menus.battle_menu.windows_open = 1;
        menus.battle_buttons.presses = 0xFF;
        menus.battle_menu.item_hand_drawn.row = WINDOW_NONE;
        menus.battle_menu.item_hand_drawn.top = WINDOW_NONE;
        let figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let fighters = FightersState::default();
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 40,
            y: 60,
            ..Mover::default()
        };
        ways.movers[3] = Mover {
            x: 90,
            y: 200,
            ..Mover::default()
        };
        let mut screen = BattleScreen {
            windows_low_wanted: true,
            ..BattleScreen::default()
        };
        let hidden = vec![0u8; 256];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = MenuHandsContext {
            menus: &mut menus,
            figures: &figures,
            pictures: &pictures,
            fighters: &fighters,
            ways: &ways,
            screen: &mut screen,
            enemy_names_hidden: &hidden,
            japanese: false,
            host: &mut host,
        };
        battle_gfx_menu_hands(&mut context);
        assert_eq!(context.menus.menu_sprite_count, 4);
        assert_eq!(context.menus.menu_sprites[0].x, 40 - 12);
        assert_eq!(context.menus.menu_sprites[0].y, 60 - 36);
        assert_eq!(context.menus.battle_buttons.presses, 0);
        context.menus.battle_menu.level = LEVEL_ITEMS;
        context.menus.battle_menu.item_hand.row = 0;
        context.menus.battle_menu.item_hand.top = 0;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(shared.borrow().texts, vec![PAGE_ITEMS]);
        assert_eq!(
            context.menus.window_text[PAGE_ITEMS][1][30].tile,
            crate::btlgfx::menus::FIELD_OVER_LETTERS + u16::from(LETTER_BLANK)
        );
        context.menus.battle_menu.level = LEVEL_COMMANDS;
        context.menus.battle_targets.picking = true;
        context.menus.battle_targets.shown[0] = 3;
        context.menus.battle_targets.changed = true;
        context.menus.battle_targets.one_only = true;
        context.menus.battle_targets.shown[1] = FIGHTER_NONE;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(shared.borrow().without_life, vec![3]);
        assert!(!context.screen.windows_low_wanted);
        assert_eq!(context.menus.menu_sprite_count, 1);
        context.menus.battle_menu.level = LEVEL_TECHNIQUES;
        context.menus.technique_menu[0][0].number = FIRST_PAIR_TECHNIQUE as u8;
        context.menus.technique_menu[0][0].partners = [4, FIGHTER_NONE];
        context.menus.battle_menu.technique = 0;
        context.menus.battle_targets.picking = false;
        battle_gfx_menu_hands(&mut context);
        assert_eq!(context.menus.menu_sprite_count, 2);
        let _ = (LISTED_KINDS, TECHNIQUE_ENTRIES, NO_ENEMY, NO_HAND_PLACE, Point::default());
    }
}
