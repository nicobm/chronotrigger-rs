//! `item_use.c`: using an item in the menus: on whom, what it does, and what
//! is left; and the facts of something to wear.

use crate::video::picture::VideoResources;
use crate::video::picture::Picture;
use crate::data::format::BlockSet;
use crate::data::tables::items::{
    FigureRaise, ItemFacts, ItemUse, FIRST_USED_ITEM, HEALS_ALL, HEALS_HP, HEALS_MP,
    REACH_KIND, REACH_OWN_SIDE, USE_BY_CHANCE, USE_GIVES_STATE, USE_HEALS, USE_SHELTER,
};
use crate::data::tables::text::NAME_ROW;
use crate::data::tables::{CHARACTERS, MEMBERS};
use crate::menu::bag_items::{
    menu_bag_take, menu_copy_chosen_member, menu_item_class, ItemClass,
};
use crate::menu::healing::{Healing, MenuHealState};
use crate::menu::item_list::{menu_item_list_redraw_row, item_usable_here};
use crate::menu::member_values::menu_update_member_values;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_at, menu_show, MenuPart, MenuState, FIGURE_ALONE, MENU_CANCEL, MENU_CONFIRM, PRESSED_UP,
    SHIFTS_THIRD,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, PARTY};
use crate::video::picture::{SHOW_1, SHOW_2};

const LINE_WINDOW: u8 = 1 << 2;
const LIST_ITEM_FACTS: usize = 30;
const LIST_ITEM_MEMBERS: usize = 31;
const WORK_NONE: u8 = 0;
const WORK_HEALS: u8 = 1;
const WORK_RAISES: u8 = 2;
const ITEM_RAISES_POWER: u8 = 0xCD;
const ITEM_RAISES_MAGIC: u8 = 0xCE;
const TEXT_ATTACK: u8 = 57;
const TEXT_DEFENCE: u8 = 58;

/// What using an item asks of the commands, help, figures and healing.
pub trait ItemUseHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_help_show(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &Game, resources: &mut VideoResources, item: u8);
    fn menu_characters_hide(&mut self, state: &mut MenuState);
    fn menu_figures_task_start(&mut self, state: &mut MenuState);
    fn menu_start_all_hands(&mut self, state: &mut MenuState);
    fn menu_task_stop(&mut self, slots: u16);
    fn menu_draw_member_window(&mut self, state: &mut MenuState, text: &mut MenuTextState, at: u16);
    fn menu_sound_one(&mut self, state: &mut MenuState);
    fn menu_heal_and_show(
        &mut self,
        chain: &mut FlowChain,
        state: &mut MenuState,
        text: &mut MenuTextState,
        game: &mut Game,
        picture: &mut Picture,
    ) -> Flow;
    fn menu_show_rise(&mut self, chain: &mut FlowChain, state: &mut MenuState, picture: &mut Picture) -> Flow;
}

fn first_member_place(text: &MenuTextState) -> u8 {
    if text.jp { 23 } else { 12 }
}

fn window_on_left(text: &MenuTextState) -> bool {
    text.jp && (text.bag_cursor & 1) != 0
}

/// `MenuItemWindowPlace`: shifts the columns so that the small window stands
/// where it does not hide the item.
pub fn menu_item_window_place(state: &mut MenuState, text: &MenuTextState) {
    const LEFT: u8 = 2;
    const RIGHT: u8 = 16;
    const COLUMNS: u8 = 14;
    const ACROSS: i16 = 0x90;
    const DOWN: i16 = 0xAF;
    const HAND_LEFT_X: u8 = 8;
    const HAND_RIGHT_X: u8 = 0x78;
    let handle = state;
    crate::menu::picture_transfers::menu_shifts_off(handle, SHIFTS_THIRD, false);
    crate::menu::picture_transfers::menu_shifts_off(handle, SHIFTS_THIRD, true);
    if window_on_left(text) {
        menu_shift_columns(
            handle,
            SHIFTS_THIRD,
            false,
            LEFT,
            COLUMNS,
            SHOW_1 | SHOW_2,
            DOWN,
        );
    } else {
        menu_shift_columns(
            handle,
            SHIFTS_THIRD,
            true,
            RIGHT,
            COLUMNS,
            SHOW_1 | SHOW_2,
            ACROSS,
        );
        menu_shift_columns(
            handle,
            SHIFTS_THIRD,
            false,
            RIGHT,
            COLUMNS,
            SHOW_1 | SHOW_2,
            DOWN,
        );
    }
    if text.jp {
        let first = first_member_place(text);
        let x = if window_on_left(text) {
            HAND_LEFT_X
        } else {
            HAND_RIGHT_X
        };
        for n in 0..PARTY {
            let place = usize::from(first + n as u8) % crate::menu::MENU_HANDS;
            if let Some(slot) = handle.hand_places.get_mut(place) {
                slot.x = x;
            }
        }
    }
}

/// `MenuItemWearers`: lists the names of those who can wear the item, of all
/// who have joined.
pub fn menu_item_wearers(text: &mut MenuTextState, game: &Game, item_facts: &[ItemFacts]) {
    const FIRST_CHARACTER: u8 = 0x80;
    let wearers = item_facts
        .get(usize::from(text.item_chosen))
        .map_or(0, |facts| facts.wearers)
        & game.joined;
    text.text_names = [[0; crate::system::game::NAME_LETTERS]; CHARACTERS];
    let mut names = 0;
    for character in 0..CHARACTERS {
        if wearers & (FIRST_CHARACTER >> character) != 0 {
            if let Some(slot) = text.text_names.get_mut(names) {
                *slot = game.names.get(character).copied().unwrap_or([0; crate::system::game::NAME_LETTERS]);
            }
            names += 1;
        }
    }
}

/// `MenuItemStrength`: gets the item's strength ready for the window, and the
/// word for what it is the strength of.
pub fn menu_item_strength(
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    menu_texts: &BlockSet<'_>,
) {
    const TEXT_END: u8 = 0;
    const WORD_WIDTH: u8 = 11;
    const SHORT_WIDTH: u8 = 9;
    const BLANKS: [u8; 7] = [8, WORD_WIDTH, 1, 1, 8, WORD_WIDTH, TEXT_END];
    const BLANKS_JAPANESE: [u8; 3] = [8, SHORT_WIDTH, TEXT_END];
    let item = text.item_chosen;
    let word: &[u8] = match menu_item_class(item) {
        ItemClass::Weapon => menu_texts.get(usize::from(TEXT_ATTACK)).unwrap_or(&[]),
        ItemClass::Armour | ItemClass::Helmet => {
            menu_texts.get(usize::from(TEXT_DEFENCE)).unwrap_or(&[])
        }
        _ => {
            if text.jp {
                &BLANKS_JAPANESE
            } else {
                &BLANKS
            }
        }
    };
    text.text_count = item_facts
        .get(usize::from(item))
        .map_or(0, |facts| facts.strength);
    text.work_text.fill(TEXT_END);
    let copy = word.len().min(text.work_text.len() - 1);
    text.work_text[..copy].copy_from_slice(&word[..copy]);
}

/// `MenuItemFacts`: opens the window with the facts of something to wear.
pub fn menu_item_facts(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item_facts: &[ItemFacts],
    menu_texts: &BlockSet<'_>,
    host: &mut dyn ItemUseHost,
) {
    menu_item_window_place(state, text);
    menu_item_wearers(text, game, item_facts);
    menu_item_strength(text, item_facts, menu_texts);
    host.menu_commands_run(state, text, LIST_ITEM_FACTS);
    state.lines_on |= LINE_WINDOW;
    menu_show(state, MenuPart::Layer1Lower, text.jp);
}

/// `MenuItemDrawMembers`: draws the characters of the active party in the
/// small window, each with their figure.
pub fn menu_item_draw_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ItemUseHost,
) {
    const FIRST_ROW: usize = 30;
    const ROWS_APART: usize = 5;
    const FIRST_LINE: i16 = 120;
    const LINES_APART: i16 = 40;
    const RIGHT: i16 = 228;
    const LEFT: i16 = 116;
    for row in 0..PARTY.min(usize::from(text.party_count)) {
        text.member_row = row as u8;
        if menu_copy_chosen_member(game, text) {
            let at = menu_at(0, 0, FIRST_ROW + row * ROWS_APART);
            host.menu_draw_member_window(state, text, at);
            let x = if window_on_left(text) { LEFT } else { RIGHT };
            let y = FIRST_LINE + row as i16 * LINES_APART;
            crate::menu::tech_target::menu_target_figure(state, text, x, y);
        }
    }
    menu_show(state, MenuPart::Layer1Lower, text.jp);
}

/// `MenuItemOpenMembers`: opens the window with the characters an item can be
/// used on.
pub fn menu_item_open_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn ItemUseHost,
) {
    let first = first_member_place(text);
    state.cursor.menu_cursor = first;
    state.second_hand.second_hand_row = first;
    state.heal.target_first_row = first;
    state.second_hand.scroll_bar_off = true;
    host.menu_commands_run(state, text, LIST_ITEM_MEMBERS);
    host.menu_characters_hide(state);
    if let Some(figure) = state.figures.get_mut(FIGURE_ALONE) {
        figure.hidden = true;
    }
    menu_item_window_place(state, text);
    menu_item_draw_members(state, text, game, host);
    host.menu_figures_task_start(state);
    state.heal.target_row = 0;
    state.heal.target_can_use = false;
    state.lines_on |= LINE_WINDOW;
}

/// `MenuItemCloseMembers`: closes the window with the characters.
pub fn menu_item_close_members(state: &mut MenuState, text: &MenuTextState, host: &mut dyn ItemUseHost) {
    host.menu_cursor_sound(state);
    state.cursor.menu_cursor = text.bag_cursor;
    state.lines_on &= !LINE_WINDOW;
    state.second_hand.scroll_bar_off = false;
    host.menu_characters_hide(state);
    host.menu_task_stop(1u16 << crate::menu::SLOT_SECOND_HAND);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuDrawEffect`: draws one of four effects by chance.
pub fn menu_draw_effect(state: &mut MenuState, random_numbers: &[u8], frame_count: u8) {
    const HUNDRED: u32 = 100;
    const WHOLE: u32 = 256;
    const CHANCE_LIMITS: [u32; 4] = [5, 20, 50, HUNDRED];
    const EFFECTS: [Healing; 4] = [
        Healing {
            hp: true, mp: true, for_all: false, everything: true, always_the_same: true,
            strength: 0, times: 0,
        },
        Healing {
            hp: true, mp: false, for_all: false, everything: true, always_the_same: true,
            strength: 0, times: 0,
        },
        Healing {
            hp: false, mp: true, for_all: false, everything: false, always_the_same: true,
            strength: 10, times: 3,
        },
        Healing {
            hp: true, mp: false, for_all: false, everything: false, always_the_same: false,
            strength: 50, times: 1,
        },
    ];
    let chance = u32::from(random_numbers.get(usize::from(frame_count)).copied().unwrap_or(0))
        * HUNDRED
        / WHOLE;
    let mut effect = 0;
    while effect < CHANCE_LIMITS.len() - 1 && chance >= CHANCE_LIMITS[effect] {
        effect += 1;
    }
    state.heal.healing = EFFECTS[effect];
}

fn work_of(
    state: &mut MenuState,
    item: u8,
    item_uses: &[ItemUse],
    random_numbers: &[u8],
    frame_count: u8,
) -> u8 {
    let Some(use_) = item_uses.get(
        usize::from(item).saturating_sub(FIRST_USED_ITEM),
    ) else {
        return WORK_NONE;
    };
    let all = (use_.reach & REACH_KIND) == REACH_OWN_SIDE;
    state.heal.healing = Healing::default();
    if use_.kind & USE_HEALS != 0 {
        state.heal.healing = Healing {
            hp: use_.heals & HEALS_HP != 0,
            mp: use_.heals & HEALS_MP != 0,
            for_all: all,
            everything: use_.amount == HEALS_ALL,
            always_the_same: true,
            strength: use_.strength,
            times: use_.amount,
        };
        return WORK_HEALS;
    }
    if use_.kind & USE_GIVES_STATE != 0 {
        return WORK_NONE;
    }
    if use_.kind & USE_BY_CHANCE != 0 {
        menu_draw_effect(state, random_numbers, frame_count);
        return WORK_HEALS;
    }
    if use_.kind & USE_SHELTER != 0 {
        state.heal.healing = Healing {
            hp: true,
            mp: true,
            for_all: true,
            everything: use_.amount == HEALS_ALL,
            always_the_same: true,
            strength: use_.strength,
            times: use_.amount,
        };
        return WORK_HEALS;
    }
    WORK_RAISES
}

fn raised_field(item: u8, abilities: &mut crate::system::game::Abilities) -> &mut u8 {
    if item == ITEM_RAISES_POWER {
        &mut abilities.power
    } else if item == ITEM_RAISES_MAGIC {
        &mut abilities.magic
    } else {
        &mut abilities.speed
    }
}

fn item_target_keep_hand(
    state: &mut MenuState,
    text: &MenuTextState,
    host: &mut dyn ItemUseHost,
) {
    let before = state.heal.target_row;
    let first = u16::from(state.heal.target_first_row);
    let count = u16::from(text.party_count);
    if u16::from(state.cursor.menu_cursor) < first
        || u16::from(state.cursor.menu_cursor) >= first + count
    {
        state.cursor.menu_cursor = if state.cursor.pressed_directions & PRESSED_UP != 0 {
            first.saturating_add(count).saturating_sub(1) as u8
        } else {
            first as u8
        };
    }
    state.heal.target_row = state.cursor.menu_cursor.wrapping_sub(first as u8);
    if state.heal.target_row != before {
        host.menu_cursor_sound(state);
    }
}

fn would_heal(who: &crate::system::game::Character, state: &MenuState) -> bool {
    (state.heal.healing.hp && who.hp < who.hp_most_with_gear)
        || (state.heal.healing.mp && who.mp < who.mp_most)
}

fn item_target_move(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    host: &mut dyn ItemUseHost,
) {
    if !state.heal.healing.for_all {
        item_target_keep_hand(state, text, host);
        let row = usize::from(state.heal.target_row) % PARTY;
        let character = usize::from(
            text.member_list.get(row).copied().unwrap_or(0) % CHARACTERS as u8,
        );
        state.heal.target_can_use = game
            .characters
            .get(character)
            .is_some_and(|who| would_heal(who, state));
        return;
    }
    state.cursor.menu_cursor = state.heal.target_first_row;
    state.heal.target_row = 0;
    state.heal.target_can_use = false;
    for row in 0..usize::from(text.party_count).min(PARTY) {
        let character = usize::from(
            text.member_list.get(row).copied().unwrap_or(0) % CHARACTERS as u8,
        );
        let heals = game
            .characters
            .get(character)
            .is_some_and(|who| would_heal(who, state));
        state.heal.target_can_use = state.heal.target_can_use || heals;
    }
}

fn item_move_member(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    item: u8,
    host: &mut dyn ItemUseHost,
) {
    const MOST: u8 = 99;
    const MOST_SPEED: u8 = 16;
    let most = if item == ITEM_RAISES_POWER || item == ITEM_RAISES_MAGIC {
        MOST
    } else {
        MOST_SPEED
    };
    item_target_keep_hand(state, text, host);
    text.member_row = state.heal.target_row;
    let copied = menu_copy_chosen_member(game, text);
    let value = if item == ITEM_RAISES_POWER {
        text.member_copy.abilities.power
    } else if item == ITEM_RAISES_MAGIC {
        text.member_copy.abilities.magic
    } else {
        text.member_copy.abilities.speed
    };
    state.heal.target_can_use = copied && value < most;
}

fn item_ability_rise(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    item: u8,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    const MOST_GAINED: u8 = 99;
    let row = usize::from(state.heal.target_row);
    let character = usize::from(
        text.member_list.get(row).copied().unwrap_or(0) % CHARACTERS as u8,
    );
    let Some(of) = game.characters.get_mut(character) else {
        return;
    };
    let raised = raised_field(item, &mut of.raised);
    if *raised < MOST_GAINED {
        *raised += 1;
    }
    let ability = raised_field(item, &mut of.abilities);
    *ability = ability.wrapping_add(1);
    text.member_row = state.heal.target_row;
    let _ = menu_copy_chosen_member(game, text);
    menu_update_member_values(game, text, item_facts, figure_raises, bare_hand_attack);
}

#[allow(clippy::too_many_arguments)]
fn item_used(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    resources: &mut VideoResources,
    item: u8,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    random_numbers: &[u8],
    frame_count: u8,
    host: &mut dyn ItemUseHost,
) -> bool {
    let kind = item_uses
        .get(usize::from(item).saturating_sub(FIRST_USED_ITEM))
        .map_or(0, |use_| use_.kind);
    if kind & (USE_HEALS | USE_GIVES_STATE | USE_BY_CHANCE) == USE_BY_CHANCE {
        menu_draw_effect(state, random_numbers, frame_count);
    }
    menu_bag_take(game, item, 1);
    menu_item_list_redraw_row(
        state,
        text,
        game,
        item_facts,
        item_uses,
        item_names,
        item_kinds,
    );
    let left = game
        .bag_counts
        .get(usize::from(text.item_place))
        .copied()
        .unwrap_or(0)
        != 0;
    if !left {
        state.heal.healing = Healing::default();
    }
    let help_item = game
        .bag_items
        .get(usize::from(text.item_place))
        .copied()
        .unwrap_or(0);
    host.menu_help_show(state, text, game, resources, help_item);
    menu_item_draw_members(state, text, game, host);
    left
}

#[derive(Clone, Copy, Debug, Default)]
struct ItemUseKeep {
    item: u8,
    work: u8,
    none_left: bool,
}

/// `MenuItemUse`, `MenuItemHealMembers`, `MenuItemRaiseAbility`: uses the
/// item in item_chosen: the player chooses on whom, again and again, until
/// they have done with it.
#[allow(clippy::too_many_arguments)]
pub fn menu_item_use(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    item_facts: &[ItemFacts],
    item_uses: &[ItemUse],
    item_names: &[[u8; NAME_ROW]],
    item_kinds: &BlockSet<'_>,
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
    random_numbers: &[u8],
    frame_count: u8,
    host: &mut dyn ItemUseHost,
) -> Flow {
    const OPEN: u16 = 0;
    const CHOOSING: u16 = 1;
    const HEALING: u16 = 2;
    const RAISING: u16 = 3;
    let (mut at, mut keep) = chain.enter::<ItemUseKeep>();
    if at == OPEN {
        keep.item = text.item_chosen;
        keep.work = work_of(
            state,
            keep.item,
            item_uses,
            random_numbers,
            frame_count,
        );
        if keep.work == WORK_NONE {
            return chain.leave(at, keep, flow_done());
        }
        menu_item_open_members(state, text, game, host);
        if state.heal.healing.for_all {
            host.menu_start_all_hands(state);
        }
        at = CHOOSING;
        return chain.leave(at, keep, flow_wait());
    }
    if at == CHOOSING {
        host.menu_read_buttons(state);
        if keep.work == WORK_HEALS {
            item_target_move(state, text, game, host);
        } else {
            item_move_member(state, text, game, keep.item, host);
        }
        if state.cursor.menu_buttons & MENU_CANCEL != 0 {
            menu_item_close_members(state, text, host);
            return chain.leave(at, keep, flow_done());
        }
        if state.cursor.menu_buttons & MENU_CONFIRM == 0 {
            return chain.leave(at, keep, flow_wait());
        }
        if !state.heal.target_can_use || keep.none_left {
            host.menu_sound_one(state);
            return chain.leave(at, keep, flow_wait());
        }
        at = if keep.work == WORK_HEALS {
            HEALING
        } else {
            RAISING
        };
    }
    if at == HEALING {
        if host.menu_heal_and_show(chain, state, text, game, picture) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
    } else if at == RAISING {
        if host.menu_show_rise(chain, state, picture) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        let item = keep.item;
        item_ability_rise(
            state,
            text,
            game,
            item,
            item_facts,
            figure_raises,
            bare_hand_attack,
        );
    } else {
        return chain.leave(at, keep, flow_done());
    }
    keep.none_left = !item_used(
        state,
        text,
        game,
        resources,
        keep.item,
        item_facts,
        item_uses,
        item_names,
        item_kinds,
        random_numbers,
        frame_count,
        host,
    );
    at = CHOOSING;
    chain.leave(at, keep, flow_wait())
}

const _: () = {
    let _ = (MEMBERS, MenuHealState::default, item_usable_here);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::ITEMS;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        buttons: u8,
    }
    impl ItemUseHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = self.buttons;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, _item: u8) {}
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_start_all_hands(&mut self, _state: &mut MenuState) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_draw_member_window(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _at: u16) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_heal_and_show(
            &mut self,
            _chain: &mut FlowChain,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _game: &mut Game,
            _picture: &mut Picture,
        ) -> Flow {
            flow_done()
        }
        fn menu_show_rise(&mut self, _chain: &mut FlowChain, _state: &mut MenuState, _picture: &mut Picture) -> Flow {
            flow_done()
        }
    }

    #[test]
    fn item_use_opens_members_chooses_and_closes() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        let mut picture = Picture::new();
        let mut text = MenuTextState {
            item_chosen: FIRST_USED_ITEM as u8,
            party_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        let item_facts = vec![ItemFacts::default(); ITEMS];
        let mut item_uses = vec![ItemUse::default(); ITEMS];
        item_uses[0].kind = USE_HEALS;
        item_uses[0].heals = HEALS_HP;
        item_uses[0].amount = 1;
        item_uses[0].strength = 10;
        let names = vec![[0u8; NAME_ROW]; ITEMS];
        let kinds = BlockSet::from_parts(vec![0, 0], &[]);
        let raises = vec![FigureRaise::default(); 2];
        let bare = vec![10u16; 100];
        let random = vec![128u8; 256];
        let mut host = Host {
            commands: Vec::new(),
            buttons: 0,
        };
        let mut chain = FlowChain::new();
        let flow = menu_item_use(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut resources,
            &item_facts,
            &item_uses,
            &names,
            &kinds,
            &raises,
            &bare,
            &random,
            0,
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert!(host.commands.contains(&LIST_ITEM_MEMBERS));
        host.buttons = MENU_CANCEL;
        let flow = menu_item_use(
            &mut chain,
            &mut state,
            &mut text,
            &mut game,
            &mut picture,
            &mut resources,
            &item_facts,
            &item_uses,
            &names,
            &kinds,
            &raises,
            &bare,
            &random,
            0,
            &mut host,
        );
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.lines_on & LINE_WINDOW, 0);
    }
}
