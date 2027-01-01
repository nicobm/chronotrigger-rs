//! `member_values.c`: what a character is worth with what he wears: attack,
//! defence, hit points and the seven abilities; who can wear a thing; and the
//! hidden bag.

use crate::data::tables::items::{
    FigureRaise, ItemFacts, ACCESSORY_HALF_MORE_LIFE, ACCESSORY_QUARTER_MORE_LIFE,
    ITEMS, RAISE_ACCURACY, RAISE_EVASION, RAISE_MAGIC, RAISE_MAGIC_DEFENCE, RAISE_POWER,
    RAISE_SPEED, RAISE_STAMINA,
};
use crate::data::tables::menus::LEVELS;
use crate::menu::text_codes::MenuTextState;
use crate::system::game::{Abilities, Game};

const MARLE: u8 = 1;
const LUCCA: u8 = 2;
const AYLA: u8 = 5;
const DOUBLES_EVASION: u8 = 0xA8;

/// What the four things that are worn add up to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Worn {
    attack: u32,
    defence: u32,
    more: More,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct More {
    power: u32,
    stamina: u32,
    speed: u32,
    magic: u32,
    accuracy: u32,
    evasion: u32,
    magic_defence: u32,
}

fn at_most(value: u32, most: u32) -> u32 {
    if value < most { value } else { most }
}

/// `MenuHideBag`: shows an empty bag for as long as the story keeps the
/// party's things from them.
pub fn menu_hide_bag(game: &mut Game, text: &mut MenuTextState) {
    if !text.bag_hidden || text.bag_put_by {
        return;
    }
    text.items_put_by = game.bag_items;
    text.counts_put_by = game.bag_counts;
    game.bag_items = [0; crate::system::game::BAG_PLACES];
    game.bag_counts = [0; crate::system::game::BAG_PLACES];
    text.bag_put_by = true;
}

/// `MenuShowBagAgain`: puts the real bag back after an empty one was shown.
pub fn menu_show_bag_again(game: &mut Game, text: &mut MenuTextState) {
    if !text.bag_put_by {
        return;
    }
    game.bag_items = text.items_put_by;
    game.bag_counts = text.counts_put_by;
    text.bag_put_by = false;
}

/// `MenuAddToAbilities`: counts in what a thing worn adds to the abilities.
fn menu_add_to_abilities(
    worn: &mut Worn,
    item: u8,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
) {
    let Some(facts) = item_facts.get(usize::from(item)) else {
        return;
    };
    if facts.extras == 0 {
        return;
    }
    let Some(raise) = figure_raises.get(usize::from(facts.extras)) else {
        return;
    };
    let amount = u32::from(raise.amount);
    if raise.figures & RAISE_POWER != 0 {
        worn.more.power += amount;
    }
    if raise.figures & RAISE_STAMINA != 0 {
        worn.more.stamina += amount;
    }
    if raise.figures & RAISE_SPEED != 0 {
        worn.more.speed += amount;
    }
    if raise.figures & RAISE_MAGIC != 0 {
        worn.more.magic += amount;
    }
    if raise.figures & RAISE_ACCURACY != 0 {
        worn.more.accuracy += amount;
    }
    if raise.figures & RAISE_EVASION != 0 {
        worn.more.evasion += amount;
    }
    if raise.figures & RAISE_MAGIC_DEFENCE != 0 {
        worn.more.magic_defence += amount;
    }
}

/// `MenuAddWeapon`: counts in the weapon.
fn menu_add_weapon(
    worn: &mut Worn,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
) {
    let weapon = text.member_copy.weapon;
    worn.attack = item_facts
        .get(usize::from(weapon))
        .map_or(0, |facts| u32::from(facts.strength));
    menu_add_to_abilities(worn, weapon, item_facts, figure_raises);
}

/// `MenuAddProtection`: counts in the armour, or the helmet.
fn menu_add_protection(
    worn: &mut Worn,
    item: u8,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
) {
    worn.defence += item_facts
        .get(usize::from(item))
        .map_or(0, |facts| u32::from(facts.strength));
    menu_add_to_abilities(worn, item, item_facts, figure_raises);
}

/// `MenuAddAccessory`: counts in the accessory: two of them give a quarter
/// or a half more hit points, at most 999.
fn menu_add_accessory(
    worn: &mut Worn,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
) {
    const MOST_HIT_POINTS: u32 = 999;
    let accessory = text.member_copy.accessory;
    let mut most = u32::from(text.member_copy.hp_most);
    if accessory == ACCESSORY_HALF_MORE_LIFE {
        most += u32::from(text.member_copy.hp_most) / 2;
    } else if accessory == ACCESSORY_QUARTER_MORE_LIFE {
        most += u32::from(text.member_copy.hp_most) / 4;
    }
    text.new_most_hit_points = at_most(most, MOST_HIT_POINTS) as u16;
    text.member_copy.hp = at_most(u32::from(text.member_copy.hp), u32::from(text.new_most_hit_points)) as u16;
    menu_add_to_abilities(worn, accessory, item_facts, figure_raises);
}

/// `MenuAttackByPower`, `MenuAttackByAim`, `MenuAttackByLevel`: works out the
/// attack.
fn attack_of(text: &MenuTextState, weapon: u32, bare_hand_attack: &[u16]) -> u32 {
    let level = usize::from(text.member_copy.level.min((LEVELS - 1) as u8));
    let bare = bare_hand_attack.get(level).copied().map_or(0, u32::from);
    match text.member_copy.number {
        MARLE | LUCCA => (weapon + u32::from(text.new_abilities.accuracy)) * 2 / 3,
        AYLA => (u32::from(text.new_abilities.power) * 16 + bare) / 9,
        _ => (weapon * 5 + u32::from(text.new_abilities.power) * 12) / 9,
    }
}

/// `MenuWorkOutValues`, `MenuAddWornThing`: works out what the character in
/// the copy is worth with what he wears.
pub fn menu_work_out_values(
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    const MOST: u32 = 99;
    const MOST_SPEED: u32 = 16;
    const MOST_VALUE: u32 = 255;
    let own = text.member_copy.abilities;
    let mut worn = Worn::default();
    menu_add_accessory(&mut worn, text, item_facts, figure_raises);
    let helmet = text.member_copy.helmet;
    menu_add_protection(&mut worn, helmet, item_facts, figure_raises);
    let armour = text.member_copy.armour;
    menu_add_protection(&mut worn, armour, item_facts, figure_raises);
    menu_add_weapon(&mut worn, text, item_facts, figure_raises);

    text.new_abilities = Abilities {
        power: at_most(u32::from(own.power) + worn.more.power, MOST) as u8,
        stamina: at_most(u32::from(own.stamina) + worn.more.stamina, MOST) as u8,
        speed: at_most(u32::from(own.speed) + worn.more.speed, MOST_SPEED) as u8,
        magic: at_most(u32::from(own.magic) + worn.more.magic, MOST) as u8,
        accuracy: at_most(u32::from(own.accuracy) + worn.more.accuracy, MOST) as u8,
        evasion: at_most(u32::from(own.evasion) + worn.more.evasion, MOST) as u8,
        magic_defence: at_most(
            u32::from(own.magic_defence) + worn.more.magic_defence,
            MOST,
        ) as u8,
    };
    text.new_attack = at_most(attack_of(text, worn.attack, bare_hand_attack), MOST_VALUE) as u8;
    text.new_defence = at_most(
        u32::from(text.new_abilities.stamina) + worn.defence,
        MOST_VALUE,
    ) as u8;
}

/// `MenuDoubleEvasion`: one accessory doubles the evasion, whatever its most
/// is.
pub fn menu_double_evasion(text: &mut MenuTextState) {
    if text.member_copy.accessory == DOUBLES_EVASION {
        text.new_abilities.evasion = text.new_abilities.evasion.wrapping_mul(2);
    }
}

/// `MenuUpdateMemberValues`: works a character's values out again and writes
/// them into his record and into the copy.
pub fn menu_update_member_values(
    game: &mut Game,
    text: &mut MenuTextState,
    item_facts: &[ItemFacts],
    figure_raises: &[FigureRaise],
    bare_hand_attack: &[u16],
) {
    menu_work_out_values(text, item_facts, figure_raises, bare_hand_attack);
    menu_double_evasion(text);
    let shown = usize::from(text.member_shown);
    let copy_abilities = text.new_abilities;
    let copy_attack = text.new_attack;
    let copy_defence = text.new_defence;
    let copy_hp_most = text.new_most_hit_points;
    let copy_hp = text.member_copy.hp;
    text.member_copy.with_gear = copy_abilities;
    text.member_copy.attack = copy_attack;
    text.member_copy.defence = copy_defence;
    text.member_copy.hp_most_with_gear = copy_hp_most;
    if let Some(record) = game.characters.get_mut(shown) {
        record.hp = copy_hp;
        record.with_gear = copy_abilities;
        record.attack = copy_attack;
        record.defence = copy_defence;
        record.hp_most_with_gear = copy_hp_most;
    }
}

/// `MenuCanWear`: tells whether the character in the copy can wear an item.
pub fn menu_can_wear(text: &MenuTextState, item_facts: &[ItemFacts], item: u8) -> bool {
    const FIRST_CHARACTER: u8 = 0x80;
    if usize::from(item) >= ITEMS || text.member_copy.number >= 8 {
        return false;
    }
    item_facts.get(usize::from(item)).is_some_and(|facts| {
        facts.wearers & (FIRST_CHARACTER >> text.member_copy.number) != 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::Character;

    fn facts() -> Vec<ItemFacts> {
        let mut facts = vec![ItemFacts::default(); ITEMS];
        facts[1] = ItemFacts {
            wearers: 0x80,
            strength: 10,
            ..ItemFacts::default()
        };
        facts[0x5A] = ItemFacts {
            strength: 20,
            extras: 1,
            ..ItemFacts::default()
        };
        facts[0x7B] = ItemFacts {
            wearers: 0x80,
            strength: 5,
            ..ItemFacts::default()
        };
        facts[0xA1] = ItemFacts {
            wearers: 0x80,
            extras: 2,
            ..ItemFacts::default()
        };
        facts
    }

    #[test]
    fn hide_bag_and_values_with_gear_work() {
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        game.bag_items[0] = 5;
        game.bag_counts[0] = 3;
        text.bag_hidden = true;
        menu_hide_bag(&mut game, &mut text);
        assert_eq!(game.bag_items[0], 0);
        assert_eq!(text.items_put_by[0], 5);
        menu_show_bag_again(&mut game, &mut text);
        assert_eq!(game.bag_items[0], 5);
        assert_eq!(game.bag_counts[0], 3);

        let facts = facts();
        let raises = vec![
            FigureRaise::default(),
            FigureRaise {
                figures: RAISE_POWER | RAISE_SPEED,
                amount: 3,
            },
            FigureRaise {
                figures: RAISE_STAMINA,
                amount: 4,
            },
        ];
        let bare = vec![10u16; LEVELS];
        text.member_copy = Character {
            number: 0,
            hp: 500,
            hp_most: 300,
            attack: 0,
            defence: 0,
            level: 5,
            abilities: Abilities {
                power: 10,
                stamina: 12,
                speed: 14,
                magic: 8,
                accuracy: 9,
                evasion: 7,
                magic_defence: 6,
            },
            weapon: 0x5A,
            armour: 0x5A,
            helmet: 0x7B,
            accessory: 0xA1,
            ..Character::default()
        };
        text.member_shown = 2;
        game.characters[2] = text.member_copy.clone();
        menu_update_member_values(&mut game, &mut text, &facts, &raises, &bare);
        assert_eq!(text.new_most_hit_points, 450);
        assert_eq!(text.member_copy.hp, 450);
        assert_eq!(text.new_abilities.power, 10 + 3 + 3);
        assert_eq!(text.new_abilities.stamina, 16);
        assert_eq!(text.new_abilities.speed, 16);
        assert_eq!(u32::from(text.new_attack), (20u32 * 5 + 16 * 12) / 9);
        assert_eq!(text.new_defence, 16 + 20 + 5);
        assert_eq!(game.characters[2].hp, 450);
        assert_eq!(game.characters[2].attack, text.new_attack);
        assert!(menu_can_wear(&text, &facts, 0x7B));
        assert!(!menu_can_wear(&text, &facts, 0x5A));
        text.member_copy.accessory = 0xA8;
        menu_double_evasion(&mut text);
        assert_eq!(text.new_abilities.evasion, 14);
    }
}
