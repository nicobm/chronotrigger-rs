//! `bag_items.c`: the bag and the items in it: putting things in and taking
//! them out, their classes, who wears them, the list of what somebody could
//! wear, and the character that the screens work on.

use crate::data::tables::items::{
    ItemFacts, FIRST_ACCESSORY, FIRST_ARMOUR, FIRST_HELMET, FIRST_USED_ITEM, ITEMS,
};
use crate::menu::member_values::menu_can_wear;
use crate::menu::text_codes::MenuTextState;
use crate::system::game::{Character, Game, BAG_PLACES, CHARACTERS, MARCHERS, NAME_LETTERS, NAMES};

pub const NOT_IN_BAG: i32 = -1;
pub const MOST_OF_ONE: u8 = 99;
pub const LIST_END_OF_MEMBERS: u8 = 0xFF;

/// The classes of things (`ItemClass`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ItemClass {
    #[default]
    Weapon = 0,
    Armour = 1,
    Helmet = 2,
    Accessory = 3,
    Other = 4,
}

pub const WORN_PLACES: u8 = 4;

impl ItemClass {
    #[must_use]
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Weapon,
            1 => Self::Armour,
            2 => Self::Helmet,
            3 => Self::Accessory,
            _ => Self::Other,
        }
    }
}

/// `nothing_worn`: the number of a class for a place that is empty: the
/// first of its class.
#[must_use]
pub const fn nothing_worn(class: ItemClass) -> u8 {
    match class {
        ItemClass::Weapon => 0,
        ItemClass::Armour => FIRST_ARMOUR as u8,
        ItemClass::Helmet => FIRST_HELMET as u8,
        ItemClass::Accessory => FIRST_ACCESSORY as u8,
        ItemClass::Other => 0,
    }
}

/// What somebody wears in a place.
pub fn worn_item_mut(who: &mut Character, class: ItemClass) -> Option<&mut u8> {
    match class {
        ItemClass::Weapon => Some(&mut who.weapon),
        ItemClass::Armour => Some(&mut who.armour),
        ItemClass::Helmet => Some(&mut who.helmet),
        ItemClass::Accessory => Some(&mut who.accessory),
        ItemClass::Other => None,
    }
}

#[must_use]
pub fn worn_item(who: &Character, class: ItemClass) -> u8 {
    match class {
        ItemClass::Weapon => who.weapon,
        ItemClass::Armour => who.armour,
        ItemClass::Helmet => who.helmet,
        ItemClass::Accessory => who.accessory,
        ItemClass::Other => 0,
    }
}

fn stands_for_nothing(item: u8) -> bool {
    [
        ItemClass::Weapon,
        ItemClass::Armour,
        ItemClass::Helmet,
        ItemClass::Accessory,
    ]
    .into_iter()
    .any(|class| item == nothing_worn(class))
}

/// `MenuBagFind`: finds an item in the bag. A place without a count does not
/// count; after such a place the original reads `item_chosen` again, which
/// can be another number than the one looked for.
#[must_use]
pub fn menu_bag_find(game: &Game, item: u8) -> i32 {
    menu_bag_find_chosen(game, item, item)
}

/// `MenuBagFind` with the selected item explicitly: the original reloads
/// `item_chosen` after a place whose item matches but whose count is 0.
#[must_use]
pub fn menu_bag_find_chosen(game: &Game, item: u8, item_chosen: u8) -> i32 {
    let mut wanted = item;
    for place in 0..BAG_PLACES {
        if game.bag_items[place] == wanted {
            if game.bag_counts[place] != 0 {
                return place as i32;
            }
            wanted = item_chosen;
        }
    }
    NOT_IN_BAG
}

/// `MenuBagAdd`, `MenuBagSetCount`: puts things of one kind into the bag.
pub fn menu_bag_add(game: &mut Game, item: u8, pieces: u8) {
    if stands_for_nothing(item) || pieces == 0 {
        return;
    }
    let mut place = menu_bag_find(game, item);
    if place == NOT_IN_BAG {
        let Some(at) = game.bag_items.iter().position(|&in_bag| in_bag == 0) else {
            return;
        };
        game.bag_items[at] = item;
        game.bag_counts[at] = 0;
        place = at as i32;
    }
    if let Some(index) = usize::try_from(place).ok()
        && let Some(count) = game.bag_counts.get_mut(index)
    {
        let sum = u32::from(*count) + u32::from(pieces);
        *count = if sum < u32::from(MOST_OF_ONE) {
            sum as u8
        } else {
            MOST_OF_ONE
        };
    }
}

/// `MenuBagTake`: takes things of one kind out of the bag.
pub fn menu_bag_take(game: &mut Game, item: u8, pieces: u8) {
    let place = if item != 0 {
        menu_bag_find(game, item)
    } else {
        NOT_IN_BAG
    };
    let Ok(index) = usize::try_from(place) else {
        return;
    };
    if index >= BAG_PLACES || game.bag_counts[index] < pieces {
        return;
    }
    game.bag_counts[index] -= pieces;
    if game.bag_counts[index] == 0 {
        game.bag_items[index] = 0;
    }
}

/// `MenuPutOn`: something worn goes on, and what was there goes back into the
/// bag.
pub fn menu_put_on(game: &mut Game, who: &mut Character, place: ItemClass, item: u8) {
    let Some(worn) = worn_item_mut(who, place) else {
        return;
    };
    let before = *worn;
    menu_bag_add(game, before, 1);
    *worn = item;
    menu_bag_take(game, item, 1);
}

/// `MenuItemClass`: tells what class an item belongs to.
#[must_use]
pub fn menu_item_class(item: u8) -> ItemClass {
    let item = usize::from(item);
    if item < FIRST_ARMOUR {
        ItemClass::Weapon
    } else if item < FIRST_HELMET {
        ItemClass::Armour
    } else if item < FIRST_ACCESSORY {
        ItemClass::Helmet
    } else if item < FIRST_USED_ITEM {
        ItemClass::Accessory
    } else {
        ItemClass::Other
    }
}

/// `MenuCountWearers`: counts for the shop how many of the characters that it
/// shows wear an item, and marks them in shop_member_wears.
pub fn menu_count_wearers(
    game: &Game,
    text: &mut MenuTextState,
    item: u8,
) -> u8 {
    let class = menu_item_class(item);
    let mut wearers = 0u8;
    for n in 0..CHARACTERS {
        let wears = n < usize::from(text.shop_member_count)
            && item != 0
            && (class as u8) < WORN_PLACES
            && text
                .shop_members
                .get(n)
                .and_then(|&member| game.characters.get(usize::from(member)))
                .is_some_and(|who| worn_item(who, class) == item);
        if let Some(slot) = text.shop_member_wears.get_mut(n) {
            *slot = wears;
        }
        wearers = wearers.wrapping_add(u8::from(wears));
    }
    wearers
}

/// The original sorter, with its sentinel and its early stop at a strength of
/// 0. A thing without strength ends the inner search, so whatever stands
/// behind it in the list is not sorted past it.
fn sort_by_strength(text: &mut MenuTextState, item_facts: &[ItemFacts]) {
    let strength_of = |item: u8| -> u8 {
        item_facts
            .get(usize::from(item))
            .map_or(0, |facts| facts.strength)
    };
    let mut first = 0usize;
    loop {
        let best = text.wearable_items.get(first).copied().unwrap_or(0);
        if best == 0 {
            return;
        }
        let mut best_strength = strength_of(best);
        let mut at = first;
        loop {
            at += 1;
            let item = text.wearable_items.get(at).copied().unwrap_or(0);
            let strength = strength_of(item);
            if strength == 0 {
                break;
            }
            if strength < best_strength {
                continue;
            }
            best_strength = strength;
            if first < BAG_PLACES && at < BAG_PLACES {
                text.wearable_items.swap(first, at);
                text.wearable_counts.swap(first, at);
            }
        }
        first += 1;
    }
}

/// `MenuListEquipment`: lists what of the bag the character in the copy could
/// wear in the chosen place, the strongest first.
pub fn menu_list_equipment(game: &Game, text: &mut MenuTextState, item_facts: &[ItemFacts]) {
    text.wearable_items = [0; BAG_PLACES];
    text.wearable_counts = [0; BAG_PLACES];
    text.wearable_count = 0;
    let place = ItemClass::from_u8(text.equipment_place);
    for place_in_bag in 0..ITEMS {
        let item = game.bag_items[place_in_bag];
        if item != 0 && menu_item_class(item) == place && menu_can_wear(text, item_facts, item) {
            let at = usize::from(text.wearable_count);
            if at < BAG_PLACES {
                text.wearable_items[at] = item;
                text.wearable_counts[at] = game.bag_counts[place_in_bag];
                text.wearable_count += 1;
            }
        }
    }
    sort_by_strength(text, item_facts);
}

/// `MenuCopyMember`, `MenuCopyRecord`: copies a character's record and name to
/// where the menus work on them.
pub fn menu_copy_member(game: &Game, text: &mut MenuTextState, character: u8) {
    if usize::from(character) >= CHARACTERS {
        return;
    }
    text.member_shown = character;
    text.member_copy = game.characters[usize::from(character)].clone();
    let name_index = usize::from(text.member_copy.number) % NAMES;
    text.member_name = game.names.get(name_index).copied().unwrap_or([0; NAME_LETTERS]);
}

/// `MenuCopyChosenMember`: copies the record of the one in row member_row of
/// the list of members, and notes whether that is one of those who wait.
pub fn menu_copy_chosen_member(game: &Game, text: &mut MenuTextState) -> bool {
    let character = if usize::from(text.member_row) < MARCHERS {
        text.member_list
            .get(usize::from(text.member_row))
            .copied()
            .unwrap_or(LIST_END_OF_MEMBERS)
    } else {
        LIST_END_OF_MEMBERS
    };
    text.member_is_waiting = text.member_row >= text.party_count;
    if usize::from(character) >= CHARACTERS {
        return false;
    }
    menu_copy_member(game, text, character);
    true
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::{ACCESSORY_HALF_MORE_LIFE, ITEMS};
    use crate::system::game::Character;

    #[test]
    fn bag_add_take_put_on_and_classes_work() {
        let mut game = Game::default();
        menu_bag_add(&mut game, 5, 3);
        assert_eq!(menu_bag_find(&game, 5), 0);
        assert_eq!(game.bag_counts[0], 3);
        menu_bag_add(&mut game, 5, 200);
        assert_eq!(game.bag_counts[0], 99);
        menu_bag_take(&mut game, 5, 2);
        assert_eq!(game.bag_counts[0], 97);
        menu_bag_take(&mut game, 5, 200);
        assert_eq!(game.bag_counts[0], 97);
        menu_bag_add(&mut game, FIRST_ARMOUR as u8, 1);
        assert_eq!(menu_bag_find(&game, FIRST_ARMOUR as u8), NOT_IN_BAG);
        let armor = FIRST_ARMOUR as u8;
        assert_eq!(menu_item_class(0), ItemClass::Weapon);
        assert_eq!(menu_item_class(FIRST_ARMOUR as u8), ItemClass::Armour);
        assert_eq!(menu_item_class(FIRST_HELMET as u8), ItemClass::Helmet);
        assert_eq!(menu_item_class(FIRST_ACCESSORY as u8), ItemClass::Accessory);
        assert_eq!(menu_item_class(FIRST_USED_ITEM as u8), ItemClass::Other);

        let mut who = Character {
            weapon: 1,
            ..Character::default()
        };
        game.bag_items[1] = 2;
        game.bag_counts[1] = 1;
        game.characters[0] = who.clone();
        menu_put_on(&mut game, &mut who, ItemClass::Weapon, 2);
        assert_eq!(who.weapon, 2);
        assert_eq!(menu_bag_find(&game, 1), 2);
        assert_eq!(game.bag_items[2], 1);
        assert_eq!(game.bag_counts[1], 0);
        assert_eq!(game.bag_items[1], 0);
        let _ = (ITEMS, ACCESSORY_HALF_MORE_LIFE, armor);
    }

    #[test]
    fn original_bag_find_scan_and_sort_quirks() {
        let mut game = Game::default();
        game.bag_items[0] = 5;
        game.bag_counts[0] = 0;
        game.bag_items[1] = 0;
        game.bag_counts[1] = 3;
        game.bag_items[2] = 5;
        game.bag_counts[2] = 7;
        // The original reloads item_chosen after a place of count 0, so a
        // different selected item makes it look for that one instead.
        assert_eq!(menu_bag_find_chosen(&game, 5, 0), 1);
        assert_eq!(menu_bag_find(&game, 5), 2);

        let mut facts = vec![ItemFacts::default(); ITEMS];
        for (item, strength) in [(1u8, 5u8), (2, 0), (3, 9), (4, 7)] {
            facts[usize::from(item)] = ItemFacts {
                wearers: 0x80,
                strength,
                ..ItemFacts::default()
            };
        }
        let mut game = Game::default();
        for (at, item) in [(0usize, 1u8), (1, 2), (2, 3), (3, 4)] {
            game.bag_items[at] = item;
            game.bag_counts[at] = 1;
        }
        let mut text = MenuTextState {
            equipment_place: ItemClass::Weapon as u8,
            ..MenuTextState::default()
        };
        menu_list_equipment(&game, &mut text, &facts);
        assert_eq!(text.wearable_count, 4);
        assert_eq!(&text.wearable_items[..4], &[1, 3, 4, 2]);

        let mut game = Game::default();
        game.bag_items[241] = 1;
        game.bag_counts[241] = 1;
        game.bag_items[242] = 3;
        game.bag_counts[242] = 1;
        let mut text = MenuTextState {
            equipment_place: ItemClass::Weapon as u8,
            ..MenuTextState::default()
        };
        menu_list_equipment(&game, &mut text, &facts);
        // Only the first 242 bag places are looked through.
        assert_eq!(text.wearable_count, 1);
        assert_eq!(text.wearable_items[0], 1);
    }

    #[test]
    fn wearers_equipment_list_and_member_copy_work() {
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let mut item_facts = vec![ItemFacts::default(); ITEMS];
        item_facts[1] = ItemFacts {
            wearers: 0x80,
            strength: 5,
            ..ItemFacts::default()
        };
        item_facts[2] = ItemFacts {
            wearers: 0x80,
            strength: 9,
            ..ItemFacts::default()
        };
        game.bag_items[0] = 1;
        game.bag_counts[0] = 1;
        game.bag_items[1] = 2;
        game.bag_counts[1] = 2;
        game.characters[0].weapon = 1;
        game.characters[0].number = 0;
        text.member_copy = game.characters[0].clone();
        text.equipment_place = ItemClass::Weapon as u8;
        menu_list_equipment(&game, &mut text, &item_facts);
        assert_eq!(text.wearable_count, 2);
        assert_eq!(text.wearable_items[0], 2);
        assert_eq!(text.wearable_counts[0], 2);
        assert_eq!(text.wearable_items[1], 1);
        text.shop_member_count = 1;
        text.shop_members[0] = 0;
        assert_eq!(menu_count_wearers(&game, &mut text, 1), 1);
        assert!(text.shop_member_wears[0]);
        game.names[0] = [1, 2, 3, 4, 5, 0];
        game.characters[0].number = 0;
        text.member_list = [LIST_END_OF_MEMBERS; MARCHERS + 1];
        text.member_list[0] = 0;
        text.party_count = 1;
        text.member_row = 0;
        assert!(menu_copy_chosen_member(&game, &mut text));
        assert_eq!(text.member_copy.number, 0);
        assert_eq!(text.member_name[0], 1);
        assert!(!text.member_is_waiting);
        text.member_row = 8;
        assert!(!menu_copy_chosen_member(&game, &mut text));
    }
}
