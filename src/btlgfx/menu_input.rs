//! `menu_input.c`: what the buttons do in a battle's menu: a command is
//! chosen, a technique, an item and a target, and the order is given to the
//! battle's rules.

use crate::btlgfx::battle_state::{
    MemberOrder, MENU_ANSWERED, MENU_OPEN, MENU_WAITS, ORDER_ATTACK, ORDER_ITEM,
    ORDER_TECHNIQUE,
};
use crate::btlgfx::command_window::is_member;
use crate::btlgfx::effect_waits::SoundHost;
use crate::btlgfx::figures::{FIGHTERS, FIGHTER_NONE, MEMBERS};
use crate::btlgfx::item_list::{
    ItemListContext, battle_gfx_draw_item_list, battle_gfx_item_list_down,
    battle_gfx_item_list_up,
};
use crate::btlgfx::menu_draw::technique_at_hand;
use crate::btlgfx::menus::{
    BATTLE_ITEMS, FRAME_ITEMS, HELP_NONE, LAST_ITEM_TOP, LEVEL_COMMANDS, LEVEL_ITEMS,
    LEVEL_TECHNIQUES, ListPlace, MenusState, PAGE_ITEMS, TECHNIQUE_NONE,
    WINDOW_DRAW_AGAIN, WINDOW_NONE,
};
use crate::runtime::battle::BattleGfxState;
use crate::system::game::Game;
use std::ops::{Deref, DerefMut};
use crate::btlgfx::target_groups::{TargetGroupsContext, battle_gfx_find_targets};
use crate::btlgfx::tech_list::technique_line_stops_hand;
use crate::btlgfx::ways::WaysData;
use crate::data::tables::battle_gfx::{SpecialEnemyWish, WISH_NO_ESCAPE, WindowFrameCells};
use crate::data::tables::items::{FIRST_PAIR_TECHNIQUE, REACH_ONE_ENEMY};
use crate::data::tables::text::NAME_ROW;
use crate::input::{
    BUTTON_A, BUTTON_B, BUTTON_DOWN, BUTTON_L, BUTTON_LEFT, BUTTON_R, BUTTON_RIGHT,
    BUTTON_UP, BUTTON_X,
};
use crate::sound::{SOUND_EFFECT_LOWER, SOUND_MIDDLE};

/// What the menu input asks of other parts of the battle.
pub trait MenuInputHost {
    fn hand_item_back(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
    );
    fn show_window_text(&mut self, gfx: &mut BattleGfxState, page: usize);
    fn help_message_with_life(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        game: &Game,
        subject: u8,
    );
}

/// The state and tables that the battle menu's input needs.
pub struct MenuInputContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub game: &'a Game,
    pub data: &'a WaysData<'a>,
    pub window_frames: &'a [WindowFrameCells],
    pub item_names: &'a [[u8; NAME_ROW]],
    pub command_words: &'a [[[u8; 7]; 6]],
    pub special_enemies: &'a [SpecialEnemyWish],
    pub enemies_there: &'a [bool; 8],
    pub enemy_kinds: &'a [u8; 8],
    pub japanese: bool,
    pub sound: &'a mut dyn SoundHost,
    pub host: &'a mut dyn MenuInputHost,
}

impl Deref for MenuInputContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for MenuInputContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

fn pressed(context: &MenuInputContext<'_>, buttons: u16) -> bool {
    context.menus.battle_buttons.presses & buttons != 0
}

fn hand_sound(context: &mut MenuInputContext<'_>) {
    context
        .sound
        .request(SOUND_EFFECT_LOWER, 0, SOUND_MIDDLE, 0);
}

fn draw_items(context: &mut MenuInputContext<'_>) {
    let mut item_context = ItemListContext {
        menus: &mut context.gfx.menus,
        item_names: context.item_names,
        command_words: context.command_words,
        japanese: context.japanese,
    };
    battle_gfx_draw_item_list(&mut item_context);
}

fn items_up(context: &mut MenuInputContext<'_>) {
    let mut item_context = ItemListContext {
        menus: &mut context.gfx.menus,
        item_names: context.item_names,
        command_words: context.command_words,
        japanese: context.japanese,
    };
    battle_gfx_item_list_up(&mut item_context);
}

fn items_down(context: &mut MenuInputContext<'_>) {
    let mut item_context = ItemListContext {
        menus: &mut context.gfx.menus,
        item_names: context.item_names,
        command_words: context.command_words,
        japanese: context.japanese,
    };
    battle_gfx_item_list_down(&mut item_context);
}

fn find_targets(context: &mut MenuInputContext<'_>, reach: u8) {
    let member = context.menus.battle_menu.active;
    let mut target_context = TargetGroupsContext {
        figures: &context.gfx.figures,
        ways: &context.gfx.ways,
        data: context.data,
        menus: &mut context.gfx.menus,
        fighters: &mut context.battle.fighters,
        search_area: &mut context.battle.search_area,
        window_frames: context.window_frames,
        sound: &mut *context.sound,
    };
    battle_gfx_find_targets(&mut target_context, member, reach);
}

/// The list's frame is put up again, and its hand and arrows are drawn anew.
fn show_list(context: &mut MenuInputContext<'_>) {
    let level = context.menus.battle_menu.level;
    if level == LEVEL_TECHNIQUES {
        context.menus.battle_menu.frame_wanted = true;
    } else if level == LEVEL_ITEMS {
        context
            .gfx
            .menus
            .window_frame_put(context.window_frames, FRAME_ITEMS);
        context.menus.battle_menu.item_hand_drawn = ListPlace {
            row: WINDOW_NONE,
            top: WINDOW_NONE,
        };
    }
}

/// A list that has made way for the choice of a target comes back.
fn bring_list_back(context: &mut MenuInputContext<'_>) {
    if context.menus.battle_menu.put_aside {
        context.menus.battle_menu.level = context.menus.battle_menu.level_kept;
        context.menus.battle_menu.put_aside = false;
        context.menus.battle_menu.panel_held = false;
        context.menus.battle_menu.item_window_redraw =
            context.menus.battle_menu.level == LEVEL_ITEMS;
        show_list(context);
    }
}

/// Looks for those that what was picked can be aimed at, and goes on to the
/// choice if there are any.
fn look_for_targets(context: &mut MenuInputContext<'_>, reach: u8) {
    context.menus.battle_targets.kind = reach;
    find_targets(context, reach);
    if context.menus.battle_targets.nobody {
        // The original only put the target hand back and did not bring the
        // list back from behind the panel.
        context.menus.battle_targets.hand = 0;
        return;
    }
    context.menus.battle_targets.changed = true;
    context.menus.battle_targets.picking = true;
}

fn go_to_window(context: &mut MenuInputContext<'_>, way: i32) {
    let before = context.menus.battle_menu.active;
    let mut member = before;
    if context.menus.battle_menu.windows_open != 1 {
        hand_sound(context);
    }
    loop {
        let next = (i32::from(member) + MEMBERS as i32 + way)
            .rem_euclid(MEMBERS as i32) as u8;
        member = next;
        if member == before
            || context
                .menus
                .battle_menu
                .window_open
                .get(usize::from(member))
                .copied()
                .unwrap_or(false)
        {
            break;
        }
    }
    let before_usize = usize::from(before);
    let member_usize = usize::from(member);
    if context.menus.battle_menu.keeps_command {
        if let Some(value) = context
            .menus
            .battle_menu
            .command_kept
            .get(before_usize)
            .copied()
        {
            context.menus.battle_menu.command_hand[before_usize] = value;
        }
    } else if let Some(value) = context
        .menus
        .battle_menu
        .command_hand
        .get(before_usize)
        .copied()
    {
        context.menus.battle_menu.command_hand[member_usize] = value;
    }
    context.menus.battle_menu.active = member;
}

fn go_to_command(context: &mut MenuInputContext<'_>, way: i32) {
    hand_sound(context);
    let active = usize::from(context.menus.battle_menu.active);
    if let Some(hand) = context.menus.battle_menu.command_hand.get_mut(active) {
        *hand = (i32::from(*hand) + 3 + way).rem_euclid(3) as u8;
    }
    context.menus.battle_menu.command_hand_redraw = true;
}

fn begin_attack(context: &mut MenuInputContext<'_>) {
    context.host.help_message_with_life(context.gfx, context.battle, context.game, HELP_NONE);
    context.menus.battle_menu.command_hand_redraw = true;
    context.menus.battle_targets.order = ORDER_ATTACK;
    context.menus.battle_targets.kind = REACH_ONE_ENEMY;
    find_targets(context, REACH_ONE_ENEMY);
    context.menus.battle_targets.changed = true;
    context.menus.battle_targets.picking = true;
}

/// An enemy that lets nobody go does not let anybody use a technique either.
fn techniques_are_barred(context: &MenuInputContext<'_>) -> bool {
    for enemy in 0..8 {
        if !context.enemies_there.get(enemy).copied().unwrap_or(false) {
            continue;
        }
        let kind = u16::from(context.enemy_kinds.get(enemy).copied().unwrap_or(0));
        for wish in context.special_enemies {
            if wish.kind == kind && wish.wish == WISH_NO_ESCAPE {
                return true;
            }
        }
    }
    false
}

fn open_techniques(context: &mut MenuInputContext<'_>) {
    if techniques_are_barred(context) {
        return;
    }
    context.menus.battle_menu.panel_held = false;
    context.menus.battle_menu.techniques_checked = false;
    context.menus.battle_menu.technique = TECHNIQUE_NONE;
    context.menus.battle_targets.order = ORDER_TECHNIQUE;
    context.menus.battle_menu.level = LEVEL_TECHNIQUES;
    context.menus.battle_menu.frame_wanted = true;
}

/// Nor are there any items where nobody can run.
fn open_items(context: &mut MenuInputContext<'_>) {
    if context.menus.no_escape {
        return;
    }
    context.menus.battle_menu.panel_held = false;
    context.menus.battle_targets.order = ORDER_ITEM;
    context.menus.battle_menu.level = LEVEL_ITEMS;
    draw_items(context);
    context.host.show_window_text(context.gfx, PAGE_ITEMS);
    show_list(context);
}

fn pick_command(context: &mut MenuInputContext<'_>) {
    context.menus.battle_targets.framed = FIGHTER_NONE;
    let active = usize::from(context.menus.battle_menu.active);
    let command = context
        .menus
        .battle_menu
        .command_hand
        .get(active)
        .copied()
        .unwrap_or(0);
    match command {
        0 => begin_attack(context),
        1 => open_techniques(context),
        _ => open_items(context),
    }
}

fn command_buttons(context: &mut MenuInputContext<'_>) {
    context.menus.battle_menu.panel_held = false;
    context.battle.fighters.battle_waits = false;
    if context.menus.battle_menu.keeps_command && pressed(context, BUTTON_X) {
        context.menus.battle_menu.quick_attack = true;
        let active = usize::from(context.menus.battle_menu.active);
        if let Some(slot) = context.menus.battle_menu.command_hand.get_mut(active) {
            *slot = 0;
        }
        pick_command(context);
    } else if pressed(context, BUTTON_LEFT) {
        go_to_window(context, -1);
    } else if pressed(context, BUTTON_UP) {
        go_to_command(context, -1);
    } else if pressed(context, BUTTON_DOWN) {
        go_to_command(context, 1);
    } else if pressed(context, BUTTON_RIGHT) {
        go_to_window(context, 1);
    } else if pressed(context, BUTTON_A) {
        hand_sound(context);
        pick_command(context);
    }
}

/// From a list back to the commands.
fn leave_list(context: &mut MenuInputContext<'_>) {
    context.gfx.menus.clear_window_layer(context.window_frames);
    context.menus.battle_menu.level = LEVEL_COMMANDS;
    context.menus.battle_menu.drawn = WINDOW_NONE;
}

/// The hand goes back in the list, `step` entries at a time.
fn technique_back(context: &mut MenuInputContext<'_>, step: i32) {
    let columns = MenusState::list_columns(context.japanese) as i32;
    let active = usize::from(context.menus.battle_menu.active);
    let Some(hand) = context.menus.battle_menu.technique_hand.get(active).copied() else {
        return;
    };
    let from = i32::from(hand.top) * columns + i32::from(hand.row);
    let mut line = from;
    loop {
        line -= step;
        if line < 0 {
            return;
        }
        if technique_line_stops_hand(&context.gfx.menus, active as u8, line as usize, context.japanese) {
            break;
        }
    }
    let mut row = i32::from(hand.row) - (from - line);
    if row < 0 && hand.top == 0 {
        return;
    }
    let mut top = hand.top;
    while row < 0 {
        row += columns;
        top = top.saturating_sub(1);
    }
    if let Some(slot) = context.menus.battle_menu.technique_hand.get_mut(active) {
        slot.row = row as u8;
        slot.top = top;
    }
}

fn technique_on(context: &mut MenuInputContext<'_>, step: i32) {
    let columns = MenusState::list_columns(context.japanese) as i32;
    let in_view = MenusState::list_rows_in_view(context.japanese) as i32;
    let active = usize::from(context.menus.battle_menu.active);
    let Some(hand) = context.menus.battle_menu.technique_hand.get(active).copied() else {
        return;
    };
    let from = i32::from(hand.top) * columns + i32::from(hand.row);
    let mut line = from;
    let length = i32::from(
        context
            .menus
            .technique_list_length
            .get(active)
            .copied()
            .unwrap_or(0),
    );
    loop {
        line += step;
        if line >= length {
            return;
        }
        if technique_line_stops_hand(&context.gfx.menus, active as u8, line as usize, context.japanese) {
            break;
        }
    }
    let mut row = i32::from(hand.row) + (line - from);
    let mut top = hand.top;
    while row >= in_view {
        row -= columns;
        top = top.saturating_add(1);
    }
    if let Some(slot) = context.menus.battle_menu.technique_hand.get_mut(active) {
        slot.row = row as u8;
        slot.top = top;
    }
}

fn pick_technique(context: &mut MenuInputContext<'_>) {
    let technique = technique_at_hand(&context.gfx.menus);
    if context.menus.battle_menu.techniques_checked
        && let Some(technique) = technique
        && !technique.unusable
    {
        look_for_targets(context, technique.reach);
    }
}

fn technique_buttons(context: &mut MenuInputContext<'_>) {
    let line = MenusState::list_columns(context.japanese) as i32;
    if pressed(context, BUTTON_A) {
        hand_sound(context);
        pick_technique(context);
    } else if pressed(context, BUTTON_B) {
        hand_sound(context);
        leave_list(context);
        let active = usize::from(context.menus.battle_menu.active);
        if let Some(place) = context
            .menus
            .battle_menu
            .technique_place_kept
            .get(active)
            .copied()
            && let Some(slot) = context.menus.battle_menu.technique_hand.get_mut(active)
        {
            *slot = place;
        }
    } else if pressed(context, BUTTON_UP) {
        hand_sound(context);
        technique_back(context, line);
    } else if pressed(context, BUTTON_DOWN)
        && (context.japanese || !pressed(context, BUTTON_LEFT))
    {
        hand_sound(context);
        technique_on(context, line);
    } else if pressed(context, BUTTON_LEFT) {
        hand_sound(context);
        technique_back(context, 1);
    } else if pressed(context, BUTTON_RIGHT) {
        hand_sound(context);
        technique_on(context, 1);
    }
}

fn pick_item(context: &mut MenuInputContext<'_>) {
    let place = usize::from(context.menus.battle_menu.item_hand.top)
        + usize::from(context.menus.battle_menu.item_hand.row);
    if place >= BATTLE_ITEMS {
        return;
    }
    let item = context.menus.battle_items[place];
    if !item.unusable && item.count != 0 {
        context.menus.battle_menu.item = place as u8;
        look_for_targets(context, item.reach);
    }
}

fn item_line_up(context: &mut MenuInputContext<'_>) {
    let step = MenusState::list_columns(context.japanese) as u8;
    if context.menus.battle_menu.item_hand.row < step {
        items_up(context);
    } else {
        context.menus.battle_menu.item_hand.row -= step;
    }
}

fn item_line_down(context: &mut MenuInputContext<'_>) {
    let step = MenusState::list_columns(context.japanese) as u8;
    if context.menus.battle_menu.item_hand.row.saturating_add(step)
        >= MenusState::list_rows_in_view(context.japanese) as u8
    {
        items_down(context);
    } else {
        context.menus.battle_menu.item_hand.row += step;
    }
}

/// Japanese: one item back, over the line's end if need be.
fn item_back(context: &mut MenuInputContext<'_>) {
    if context.menus.battle_menu.item_hand.row != 0 {
        context.menus.battle_menu.item_hand.row -= 1;
    } else if context.menus.battle_menu.item_hand.top != 0 {
        context.menus.battle_menu.item_hand.row = 1;
        items_up(context);
    }
}

fn item_on(context: &mut MenuInputContext<'_>) {
    let rows = MenusState::list_rows_in_view(context.japanese) as u8;
    if context.menus.battle_menu.item_hand.row + 1 < rows {
        context.menus.battle_menu.item_hand.row += 1;
    } else if context.menus.battle_menu.item_hand.top < LAST_ITEM_TOP {
        context.menus.battle_menu.item_hand.row = context.menus.battle_menu.item_hand.row.saturating_sub(1);
        items_down(context);
    }
}

/// A window's height at once. L and R together are held to run away, and
/// turn no page.
fn item_pages(context: &mut MenuInputContext<'_>) {
    let in_view = MenusState::list_rows_in_view(context.japanese);
    let top = usize::from(context.menus.battle_menu.item_hand.top);
    let held = context.menus.battle_buttons.held;
    let runs = held & (BUTTON_L | BUTTON_R) == (BUTTON_L | BUTTON_R);
    if runs || !pressed(context, BUTTON_L | BUTTON_R) {
        return;
    }
    hand_sound(context);
    let top = if pressed(context, BUTTON_L) {
        if top + in_view < usize::from(LAST_ITEM_TOP) {
            top + in_view
        } else {
            usize::from(LAST_ITEM_TOP)
        }
    } else {
        top.saturating_sub(in_view)
    };
    context.menus.battle_menu.item_hand.top = top as u8;
    draw_items(context);
}

fn item_buttons(context: &mut MenuInputContext<'_>) {
    if context.menus.battle_menu.item_window_redraw {
        context.menus.battle_menu.item_window_redraw = false;
        draw_items(context);
    }
    if pressed(context, BUTTON_A) {
        hand_sound(context);
        pick_item(context);
    } else if pressed(context, BUTTON_B) {
        hand_sound(context);
        leave_list(context);
        context.menus.battle_menu.item_hand_drawn = ListPlace {
            row: WINDOW_NONE,
            top: WINDOW_NONE,
        };
    } else if pressed(context, BUTTON_UP) || (!context.japanese && pressed(context, BUTTON_LEFT)) {
        hand_sound(context);
        item_line_up(context);
    } else if pressed(context, BUTTON_DOWN)
        || (!context.japanese && pressed(context, BUTTON_RIGHT))
    {
        hand_sound(context);
        item_line_down(context);
    } else if pressed(context, BUTTON_LEFT) {
        hand_sound(context);
        item_back(context);
    } else if pressed(context, BUTTON_RIGHT) {
        hand_sound(context);
        item_on(context);
    } else {
        item_pages(context);
    }
}

/// The choice is given up: back to where it began.
fn leave_targets(context: &mut MenuInputContext<'_>) {
    context.menus.battle_targets.hand = 0;
    context.menus.battle_targets.picking = false;
    // The original did not clear the quick-attack mark when the target
    // choice was given up, so the next order did not keep its command.
    bring_list_back(context);
    if context.menus.battle_menu.level == LEVEL_COMMANDS {
        context.menus.battle_menu.command_hand_redraw = true;
    }
    context.menus.menu_sprite_count = 0;
}

/// `BattleGfxNextTarget`, `BattleGfxPreviousTarget`: points at the next
/// target that can be chosen, or at the one before.
pub fn battle_gfx_next_target(context: &mut MenuInputContext<'_>, way: i32) {
    let mut place = i32::from(context.menus.battle_targets.hand);
    context.menus.battle_targets.changed = true;
    hand_sound(context);
    for _ in 0..FIGHTERS {
        place = (place + FIGHTERS as i32 + way).rem_euclid(FIGHTERS as i32);
        let place_usize = place as usize;
        let found = context
            .menus
            .battle_targets
            .found
            .get(place_usize)
            .copied()
            .unwrap_or(FIGHTER_NONE);
        if found != FIGHTER_NONE {
            context.menus.battle_targets.hand = place as u8;
            context.menus.battle_targets.shown[0] = found;
            return;
        }
    }
}

/// `BattleGfxTakeHelper`: takes a member who helps with a combined
/// technique out of the menu.
pub fn battle_gfx_take_helper(context: &mut MenuInputContext<'_>, member: u8) {
    if !is_member(member) {
        return;
    }
    let member_usize = usize::from(member);
    if context.menus.battle_menu.window_open[member_usize] {
        context.menus.battle_menu.window_open[member_usize] = false;
        context.menus.battle_menu.windows_open =
            context.menus.battle_menu.windows_open.saturating_sub(1);
    }
    if let Some(order) = context.battle.fighters.member_orders.get_mut(member_usize)
        && order.menu == MENU_OPEN
    {
        order.menu = MENU_WAITS;
    }
}

fn order_technique(context: &mut MenuInputContext<'_>, order: &mut MemberOrder) {
    let Some(technique) = technique_at_hand(&context.gfx.menus) else {
        return;
    };
    order.number = technique.number;
    for n in 0..2 {
        order.partners[n] = technique.partners[n];
        battle_gfx_take_helper(context, technique.partners[n]);
    }
    if context.menus.battle_menu.keeps_lists {
        let active = usize::from(context.menus.battle_menu.active);
        if active < MEMBERS {
            context.menus.battle_menu.technique_place_kept[active] =
                context.menus.battle_menu.technique_hand[active];
            context.menus.battle_menu.technique_kept[active] = technique.number;
        }
    }
}

/// An item is taken at once.
fn order_item(context: &mut MenuInputContext<'_>, order: &mut MemberOrder) {
    let index = usize::from(context.menus.battle_menu.item);
    if let Some(item) = context.menus.battle_items.get_mut(index) {
        order.number = item.item;
        item.count = item.count.wrapping_sub(1);
    }
    context.menus.battle_menu.item_hand_drawn = ListPlace {
        row: WINDOW_NONE,
        top: WINDOW_NONE,
    };
    if !context.menus.battle_menu.keeps_lists {
        context.menus.battle_menu.item_hand = ListPlace { row: 0, top: 0 };
    }
}

/// The command stays for the member's next turn, or all hands go back to the
/// first one.
fn keep_command(context: &mut MenuInputContext<'_>) {
    let active = usize::from(context.menus.battle_menu.active);
    if active < MEMBERS {
        context.menus.battle_menu.command_kept[active] =
            context.menus.battle_menu.command_hand[active];
    }
    if !context.menus.battle_menu.keeps_command {
        for member in 0..MEMBERS {
            context.menus.battle_menu.command_hand[member] = 0;
            context.menus.battle_menu.command_kept[member] = 0;
        }
    }
}

/// `BattleGfxGiveOrder`: the target is taken: writes the member's order down
/// for the battle's rules and closes the window.
pub fn battle_gfx_give_order(context: &mut MenuInputContext<'_>) {
    let member = context.menus.battle_menu.active;
    let mut order = MemberOrder {
        menu: MENU_ANSWERED,
        kind: context.menus.battle_targets.order,
        target: context.menus.battle_targets.shown[0],
        partners: [FIGHTER_NONE; 2],
        number: 0,
    };
    context.menus.battle_menu.put_aside = false;
    context.menus.battle_menu.panel_held = false;
    context.menus.battle_targets.picking = false;
    context.menus.battle_targets.hand = 0;
    if order.kind == ORDER_TECHNIQUE {
        order_technique(context, &mut order);
    } else if order.kind == ORDER_ITEM {
        order_item(context, &mut order);
    }
    if !context.menus.battle_menu.quick_attack {
        keep_command(context);
    }
    context.menus.battle_menu.quick_attack = false;
    let member_usize = usize::from(member);
    if member_usize < MEMBERS {
        context.battle.fighters.member_orders[member_usize] = order;
        let length = usize::from(context.battle.fighters.command_queue_length);
        if length < MEMBERS {
            context.battle.fighters.command_queue[length] = member;
            context.battle.fighters.command_queue_length += 1;
            let next = usize::from(context.battle.fighters.command_queue_length);
            if let Some(slot) = context.battle.fighters.command_queue.get_mut(next) {
                *slot = FIGHTER_NONE;
            }
        }
        context.menus.battle_menu.window_open[member_usize] = false;
        context.menus.battle_menu.windows_open =
            context.menus.battle_menu.windows_open.saturating_sub(1);
    }
    context.menus.battle_menu.level = LEVEL_COMMANDS;
    context.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    context.menus.battle_menu.active = context.menus.first_open_window();
    context.battle.fighters.battle_waits = false;
}

/// `BattleGfxTargetButtons`: does what the buttons ask for while a target
/// is picked.
fn target_buttons(context: &mut MenuInputContext<'_>) {
    find_targets(context, context.menus.battle_targets.kind);
    if context.menus.battle_targets.nobody {
        leave_targets(context);
    } else if pressed(context, BUTTON_B) {
        hand_sound(context);
        leave_targets(context);
    } else if pressed(context, BUTTON_A | BUTTON_X) {
        hand_sound(context);
        battle_gfx_give_order(context);
    } else if !context.menus.battle_targets.whole_group
        && pressed(context, BUTTON_DOWN | BUTTON_RIGHT)
    {
        battle_gfx_next_target(context, 1);
    } else if !context.menus.battle_targets.whole_group
        && pressed(context, BUTTON_UP | BUTTON_LEFT)
    {
        battle_gfx_next_target(context, -1);
    }
}

/// `BattleGfxMenuButtons`: does what the buttons ask for in the battle's
/// menu.
pub fn battle_gfx_menu_buttons(context: &mut MenuInputContext<'_>) {
    context.host.hand_item_back(context.gfx, context.battle);
    if !is_member(context.menus.battle_menu.active) {
        context.menus.battle_buttons.presses = 0;
        return;
    }
    if context.menus.battle_targets.picking {
        target_buttons(context);
        return;
    }
    if context.menus.battle_menu.level == LEVEL_COMMANDS {
        command_buttons(context);
        return;
    }
    context.battle.fighters.battle_waits = context.menus.battle_menu.waits_in_lists;
    if context.menus.battle_menu.level == LEVEL_TECHNIQUES {
        technique_buttons(context);
    } else {
        item_buttons(context);
    }
}

/// Keep the pair technique base visible to callers that validate reach.
pub const PAIR_TECHNIQUE_FIRST: usize = FIRST_PAIR_TECHNIQUE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigurePicture;
    use crate::btlgfx::menus::{BattleItem, TechniqueEntry};
    use crate::btlgfx::ways::{Mover, WaysData};
    use crate::data::tables::field::QUARTER_STEPS;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        hands_back: usize,
        texts: Vec<usize>,
        helps: Vec<u8>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuInputHost for SharedHost {
        fn hand_item_back(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
        ) {
            self.0.borrow_mut().hands_back += 1;
        }
        fn show_window_text(&mut self, _gfx: &mut BattleGfxState, page: usize) {
            self.0.borrow_mut().texts.push(page);
        }
        fn help_message_with_life(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _game: &Game,
            subject: u8,
        ) {
            self.0.borrow_mut().helps.push(subject);
        }
    }

    #[derive(Default)]
    struct Sound {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    struct SharedSound(Rc<RefCell<Sound>>);

    impl SoundHost for SharedSound {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.0
                .borrow_mut()
                .requests
                .push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn commands_lists_targets_and_orders_work() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.menus.battle_menu.active = 0;
        gfx.menus.battle_menu.window_open[0] = true;
        gfx.menus.battle_menu.windows_open = 1;
        gfx.menus.battle_menu.command_hand[0] = 0;
        gfx.menus.battle_menu.item_hand.top = 0;
        gfx.menus.battle_items[0] = BattleItem {
            item: 1,
            reach: 0x07,
            unusable: false,
            count: 2,
            users: 0,
        };
        let mut battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        gfx.figures.present[3] = true;
        gfx.ways.movers[3] = Mover {
            x: 100,
            y: 100,
            ..Mover::default()
        };
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let frames = vec![[[crate::video::picture::Cell::default(); 32]; 6]; 3];
        let names = vec![[0u8; NAME_ROW]; 2];
        let words = vec![[[0u8; 7]; 6]; 2];
        let special = Vec::new();
        let there = [false; 8];
        let kinds = [0u8; 8];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let shared_sound = Rc::new(RefCell::new(Sound::default()));
        let mut sound = SharedSound(Rc::clone(&shared_sound));
        let mut context = MenuInputContext {
            gfx: &mut gfx,
            battle: &mut battle,
            game: &game,
            data: &data,
            window_frames: &frames,
            item_names: &names,
            command_words: &words,
            special_enemies: &special,
            enemies_there: &there,
            enemy_kinds: &kinds,
            japanese: false,
            sound: &mut sound,
            host: &mut host,
        };
        context.menus.battle_buttons.presses = BUTTON_DOWN;
        battle_gfx_menu_buttons(&mut context);
        assert_eq!(context.menus.battle_menu.command_hand[0], 1);
        context.menus.battle_buttons.presses = BUTTON_A;
        battle_gfx_menu_buttons(&mut context);
        assert_eq!(context.menus.battle_menu.level, LEVEL_TECHNIQUES);
        assert!(context.menus.battle_menu.frame_wanted);
        context.menus.battle_buttons.presses = BUTTON_B;
        battle_gfx_menu_buttons(&mut context);
        assert_eq!(context.menus.battle_menu.level, LEVEL_COMMANDS);
        context.menus.battle_menu.command_hand[0] = 0;
        context.menus.battle_buttons.presses = BUTTON_A;
        battle_gfx_menu_buttons(&mut context);
        assert!(context.menus.battle_targets.picking);
        assert_eq!(context.menus.battle_targets.shown[0], 3);
        context.menus.battle_buttons.presses = BUTTON_A;
        battle_gfx_menu_buttons(&mut context);
        assert!(!context.menus.battle_targets.picking);
        assert_eq!(context.battle.fighters.member_orders[0].kind, ORDER_ATTACK);
        assert_eq!(context.battle.fighters.member_orders[0].target, 3);
        assert_eq!(context.battle.fighters.command_queue_length, 1);
        assert_eq!(context.battle.fighters.command_queue[0], 0);
        assert_eq!(shared.borrow().hands_back, 5);
        assert_eq!(shared.borrow().helps, vec![HELP_NONE]);
        // With commands kept and only one window open, left and right still
        // put the kept command into the hand in the original.
        context.menus.battle_menu.keeps_command = true;
        context.menus.battle_menu.command_hand[0] = 2;
        context.menus.battle_menu.command_kept[0] = 1;
        context.menus.battle_menu.window_open = [true, false, false];
        context.menus.battle_menu.windows_open = 1;
        context.menus.battle_menu.active = 0;
        context.menus.battle_menu.level = LEVEL_COMMANDS;
        context.menus.battle_targets.picking = false;
        context.menus.battle_buttons.presses = BUTTON_LEFT;
        battle_gfx_menu_buttons(&mut context);
        assert_eq!(context.menus.battle_menu.command_hand[0], 1);
        // An attack by its own button that is given up leaves its mark.
        context.menus.battle_menu.command_hand[0] = 1;
        context.menus.battle_buttons.presses = BUTTON_X;
        battle_gfx_menu_buttons(&mut context);
        assert!(context.menus.battle_menu.quick_attack);
        assert!(context.menus.battle_targets.picking);
        context.menus.battle_buttons.presses = BUTTON_B;
        battle_gfx_menu_buttons(&mut context);
        assert!(!context.menus.battle_targets.picking);
        assert!(context.menus.battle_menu.quick_attack);
        let _ = (shared_sound, TechniqueEntry::default(), FigurePicture::default(), PAIR_TECHNIQUE_FIRST);
    }
}
