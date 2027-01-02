//! `tech_known.c`: the list of a character's techniques: finding which are
//! known, writing their names, what they cost, and the lines at the foot of
//! the screen that explain them.

use crate::video::picture::VideoResources;
use crate::video::picture::Picture;
use crate::data::tables::items::{
    TechniqueGroup, TechniqueRecord, ACCESSORY_HALF_COST, ACCESSORY_QUARTER_COST,
    TECHNIQUES,
};
use crate::data::tables::text::{NAME_ROW, NAME_PICTURE};
use crate::data::tables::{CHARACTERS, MEMBERS};
use crate::menu::bag_items::menu_copy_chosen_member;
use crate::menu::text_codes::{menu_letter_write, menu_text_write, MenuTextState, TEXT_END};
use crate::menu::text_numbers::{menu_number_write, menu_tech_name_write};
use crate::menu::tech_lists::{
    first_tech_of, MenuTechState, FIRST_DOUBLE_TECH, HELP_TECHNIQUE_KINDS, TECH_DOUBLE,
    TECH_LINES_SCREEN, TECH_ROWS_IN_SIGHT, TECH_SINGLE, TECH_TRIPLE,
};
use crate::menu::{
    menu_at, menu_show, number_digits, MenuPart, MenuState, LETTER_BLANK, LOOK_FIRST_PALETTE,
    LOOK_IN_FRONT, MENU_ROW,
};
use crate::system::game::{Game, PARTY};

const HELP_ROW: usize = 21;
const LIST_TECH_MARKED: usize = 23;
const BLANKS_ROW: usize = 11;

/// What the technique screen asks of the help and window-command modules.
pub trait TechHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    #[allow(clippy::too_many_arguments)]
    fn menu_help_start(
        &mut self,
        state: &mut MenuState,
        text: &mut MenuTextState,
        resources: &mut VideoResources,
        number: u8,
        column: u8,
        row: u8,
        rows: u8,
        speed: u8,
    );
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_name_and_colour(&mut self, text: &mut MenuTextState);
    fn menu_characters_hide(&mut self, state: &mut MenuState);
    fn menu_figure_load(&mut self, state: &mut MenuState, picture: &mut Picture, game: &Game, slot: u8);
    fn menu_figures_task_start(&mut self, state: &mut MenuState);
    fn menu_figure_colours(&mut self, state: &mut MenuState, picture: &mut Picture, game: &Game);
    fn menu_mark_worn_accessories(&mut self, state: &MenuState, game: &mut Game);
    fn menu_start_scroll_bar(&mut self, state: &mut MenuState);
    fn menu_page_list(&mut self, state: &mut MenuState) -> bool;
}

/// `MenuTechPart`: a single technique is their own; of a pair's or a three's
/// each does an own one, which they pay for.
pub fn menu_tech_part(
    text: &MenuTextState,
    tech: &MenuTechState,
    technique: u8,
) -> u8 {
    let character = usize::from(text.member_copy.number % CHARACTERS as u8);
    if technique == 0
        || usize::from(technique) >= TECHNIQUES
        || usize::from(technique) < FIRST_DOUBLE_TECH
    {
        return if usize::from(technique) < TECHNIQUES {
            technique
        } else {
            0
        };
    }
    let need = tech
        .tech_needs
        .get(character)
        .and_then(|row| row.get(usize::from(technique)))
        .copied()
        .unwrap_or(0);
    if need == 0 {
        return 0;
    }
    first_tech_of(character as u8) + need - 1
}

/// `MenuTechCheaper`: lowers a cost for who wears one of the two accessories
/// that save magic points.
fn menu_tech_cheaper(text: &MenuTextState, mut cost: u8) -> u8 {
    if text.member_copy.accessory == ACCESSORY_QUARTER_COST {
        cost = cost.saturating_add(1) / 2;
    }
    if text.member_copy.accessory == ACCESSORY_HALF_COST
        || text.member_copy.accessory == ACCESSORY_QUARTER_COST
    {
        cost = cost.saturating_add(1) / 2;
    }
    cost
}

fn cost_of(
    text: &MenuTextState,
    tech: &MenuTechState,
    technique_records: &[TechniqueRecord],
    technique: u8,
) -> u8 {
    let part = menu_tech_part(text, tech, technique);
    if part == 0 {
        return 0;
    }
    technique_records
        .get(usize::from(part))
        .map_or(0, |record| menu_tech_cheaper(text, record.costs[0]))
}

/// `MenuTechCost`: finds what the technique under the hand costs the one in
/// the copy.
pub fn menu_tech_cost(
    text: &mut MenuTextState,
    tech: &MenuTechState,
    technique_records: &[TechniqueRecord],
) {
    text.text_cost = cost_of(text, tech, technique_records, tech.tech_chosen);
}

fn add_group(
    game: &Game,
    tech: &mut MenuTechState,
    group: u8,
    techniques: usize,
    technique_groups: &[TechniqueGroup],
) {
    let _ = game;
    for n in 0..techniques {
        let technique = first_tech_of(group).wrapping_add(n as u8);
        if tech
            .tech_known
            .get(usize::from(technique))
            .copied()
            .unwrap_or(false)
        {
            let at = usize::from(tech.techs_listed);
            if at < TECHNIQUES {
                tech.tech_list[at] = technique;
                tech.tech_list_groups[at] = group;
                tech.techs_listed += 1;
            }
        }
    }
    let _ = technique_groups;
}

fn takes_part(group: &TechniqueGroup, character: u8) -> bool {
    group.characters[0] == character
        || group.characters[1] == character
        || group.characters[2] == character
}

fn menu_tech_list_make(
    game: &Game,
    text: &MenuTextState,
    tech: &mut MenuTechState,
    technique_groups: &[TechniqueGroup],
) {
    let character = text.member_copy.number % CHARACTERS as u8;
    let first = if tech.tech_kind == TECH_TRIPLE {
        15usize
    } else {
        0usize
    };
    let end = if tech.tech_kind == TECH_TRIPLE {
        30usize
    } else {
        15usize
    };
    tech.tech_list.fill(0);
    tech.techs_listed = 0;
    if tech.tech_kind == TECH_SINGLE {
        add_group(game, tech, character, 8, technique_groups);
        return;
    }
    for n in first..end {
        let Some(group) = technique_groups.get(n) else {
            continue;
        };
        if takes_part(group, character) {
            add_group(
                game,
                tech,
                7 + n as u8,
                usize::from(group.count),
                technique_groups,
            );
        }
    }
}

/// `MenuTechListChoose`: makes and writes the list for the character and the
/// kind of technique that are chosen, unless it is there already.
pub fn menu_tech_list_choose(
    game: &Game,
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &mut MenuTechState,
    technique_groups: &[TechniqueGroup],
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
) {
    const KIND_BITS: u8 = 4;
    let chosen = (tech.tech_member_row() << KIND_BITS) | tech.tech_kind;
    if chosen == text.place_and_member_before {
        return;
    }
    text.place_and_member_before = chosen;
    tech.tech_list_scroll = 0;
    tech.tech_first_cursor = 0;
    text.member_row = tech.tech_member_row();
    let _ = menu_copy_chosen_member(game, text);
    menu_tech_list_make(game, text, tech, technique_groups);
    menu_tech_list_write(state, text, tech, technique_names, technique_records);
}

/// `MenuTechListWrite`: writes the eight techniques of the list that are
/// shown.
pub fn menu_tech_list_write(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
) {
    const COLUMN: usize = 18;
    const FIRST_ROW: usize = 8;
    const ROWS_APART: usize = 2;
    for n in 0..TECH_ROWS_IN_SIGHT {
        let row = usize::from(tech.tech_list_scroll) + n;
        let technique = if row < usize::from(tech.techs_listed) {
            tech.tech_list.get(row).copied().unwrap_or(0)
        } else {
            0
        };
        let at = menu_at(0, COLUMN, FIRST_ROW + n * ROWS_APART);
        menu_tech_write_row(state, text, tech, technique, technique_names, technique_records, at);
    }
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

/// `MenuTechWriteRow`, `MenuTechWriteName`: writes one row of the list.
pub fn menu_tech_write_row(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    technique: u8,
    technique_names: &[[u8; NAME_ROW]],
    technique_records: &[TechniqueRecord],
    mut at: u16,
) {
    const NEXT: u8 = 3 * LOOK_FIRST_PALETTE;
    const USABLE: u8 = 2 * LOOK_FIRST_PALETTE;
    text.letter_look = 0;
    if technique == 0 {
        for _ in 0..BLANKS_ROW {
            at = menu_letter_write(state, text, at, LETTER_BLANK, 0);
        }
        return;
    }
    let next = tech.tech_next.get(usize::from(technique)).copied().unwrap_or(false);
    let usable = tech.tech_for_menu.get(usize::from(technique)).copied().unwrap_or(false);
    let look = if next {
        NEXT
    } else if usable && !text.member_is_waiting {
        USABLE
    } else {
        0
    };
    text.letter_look = look;
    let after = menu_tech_name_write(state, text, at, technique, true, technique_names);
    if text.jp {
        let _ = after;
        let cost = cost_of(text, tech, technique_records, technique);
        let _ = menu_number_write(
            state,
            text,
            at.wrapping_add(1),
            u32::from(cost),
            number_digits(2),
        );
    }
    text.letter_look = 0;
}

/// `MenuTechShowMark`: shows how many points are still wanting when the one
/// under the hand is the next that will be learnt.
pub fn menu_tech_show_mark(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    host: &mut dyn TechHost,
) {
    if tech.tech_kind == TECH_SINGLE
        && tech
            .tech_next
            .get(usize::from(tech.tech_chosen))
            .copied()
            .unwrap_or(false)
    {
        host.menu_commands_run(state, text, LIST_TECH_MARKED);
    }
}

/// `MenuTechStartText`: starts the task that writes one of the texts about
/// techniques, unless it stands there already.
fn menu_tech_start_text(
    state: &mut MenuState,
    text: &mut MenuTextState,
    resources: &mut VideoResources,
    host: &mut dyn TechHost,
    number: u8,
    column: u8,
    speed: u8,
) -> bool {
    if !text.help_text_anew && number == text.help_text_shown {
        return false;
    }
    text.help_text_shown = number;
    text.help_text_anew = false;
    let usual_speed = text.help_speed;
    text.help_speed = speed;
    host.menu_help_start(
        state,
        text,
        resources,
        number,
        column,
        HELP_ROW as u8,
        4,
        text.help_speed,
    );
    text.help_speed = usual_speed;
    true
}

/// `MenuTechPartName`: writes the name of an own technique in the middle of
/// its eight places.
fn menu_tech_part_name(
    state: &mut MenuState,
    text: &mut MenuTextState,
    mut at: u16,
    technique: u8,
    technique_names: &[[u8; NAME_ROW]],
) -> u16 {
    const PLACES: usize = 8;
    let name = technique_names
        .get(usize::from(technique))
        .map_or(&[][..], <[u8; NAME_ROW]>::as_slice);
    let mut letters = PLACES;
    while letters != 0
        && name
            .get(letters - 1)
            .is_none_or(|&letter| letter == LETTER_BLANK || letter == TEXT_END)
    {
        letters -= 1;
    }
    let before = (PLACES - letters) / 2;
    for n in 0..PLACES {
        let inside = n >= before && n < before + letters;
        let letter = if inside {
            name.get(n - before).copied().unwrap_or(LETTER_BLANK)
        } else {
            LETTER_BLANK
        };
        at = menu_letter_write(state, text, at, letter, 0);
    }
    at
}

/// `MenuTechPartsOfTwo`, `MenuTechPartsOfThree`, `MenuTechPartWithSign`:
/// writes the names of the own techniques that a pair's or a three's is made
/// of, with a sign between them.
fn name_parts(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    technique_names: &[[u8; NAME_ROW]],
) {
    const ROW: usize = HELP_ROW + 3;
    const COLUMN_OF_TWO: usize = 6;
    const COLUMN_OF_THREE: usize = 3;
    const AND_SIGN: u8 = 0x33;
    let two = tech.tech_kind == TECH_DOUBLE;
    let mut at = menu_at(2, if two { COLUMN_OF_TWO } else { COLUMN_OF_THREE }, ROW);
    text.letter_look = LOOK_IN_FRONT;
    let count = if two { 2 } else { 3 };
    for n in 0..count {
        if n != 0 {
            if two {
                at = menu_letter_write(state, text, at, LETTER_BLANK, 0);
            }
            at = menu_letter_write(state, text, at, AND_SIGN, 0);
            if two {
                at = menu_letter_write(state, text, at, LETTER_BLANK, 0);
            }
        }
        let part = tech.tech_partner_techs.get(n).copied().unwrap_or(0);
        at = menu_tech_part_name(state, text, at, part, technique_names);
    }
    text.letter_look = 0;
}

/// `MenuTechExplain`, `MenuTechNameEffect`: shows what the technique under
/// the hand does, when the hand has come to another one.
pub fn menu_tech_explain(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    technique_names: &[[u8; NAME_ROW]],
    resources: &mut VideoResources,
    host: &mut dyn TechHost,
) {
    const COLUMN: u8 = 2;
    const SPEED: u8 = 1;
    if menu_tech_start_text(
        state,
        text,
        resources,
        host,
        tech.tech_chosen,
        COLUMN,
        SPEED,
    ) && text.jp
        && tech.tech_kind != TECH_SINGLE
    {
        name_parts(state, text, tech, technique_names);
    }
}

/// `MenuTechNameKind`: names at the foot of the screen the kind of technique
/// that the list is for: single, double or triple.
pub fn menu_tech_name_kind(
    state: &mut MenuState,
    text: &mut MenuTextState,
    tech: &MenuTechState,
    resources: &mut VideoResources,
    host: &mut dyn TechHost,
) {
    const SPEED: u8 = 10;
    state.lines_on = TECH_LINES_SCREEN;
    let number = HELP_TECHNIQUE_KINDS + tech.tech_kind;
    let column = if text.jp { 10 } else { 11 };
    let _ = menu_tech_start_text(state, text, resources, host, number, column, SPEED);
}

const _: () = {
    let _ = (
        menu_text_write,
        NAME_PICTURE,
        MEMBERS,
        PARTY,
        MENU_ROW,
    );
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::TechniqueRecord;
    use crate::menu::text_codes::MenuTextState;
    use crate::video::picture::VideoResources;

    struct Host {
        command_lists: Vec<usize>,
        help: Vec<(u8, u8, u8, u8, u8)>,
    }
    impl TechHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.command_lists.push(list);
        }
        fn menu_help_start(
            &mut self,
            _state: &mut MenuState,
            _text: &mut MenuTextState,
            _resources: &mut VideoResources,
            number: u8,
            column: u8,
            row: u8,
            rows: u8,
            speed: u8,
        ) {
            self.help.push((number, column, row, rows, speed));
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_name_and_colour(&mut self, _text: &mut MenuTextState) {}
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {}
        fn menu_mark_worn_accessories(&mut self, _state: &MenuState, _game: &mut Game) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool { false }
    }

    #[test]
    fn cost_row_list_choose_explain_and_kind_write_into_state() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState::default();
        let mut tech = MenuTechState::default();
        let technique_names = vec![[0x41; NAME_ROW]; TECHNIQUES];
        let mut records = vec![TechniqueRecord::default(); TECHNIQUES];
        records[1].costs[0] = 4;
        records[0x39].costs[0] = 8;
        text.member_copy.number = 0;
        text.member_copy.accessory = ACCESSORY_QUARTER_COST;
        tech.tech_needs[0][0x39] = 1;
        assert_eq!(menu_tech_part(&text, &tech, 0x39), 1);
        assert_eq!(cost_of(&text, &tech, &records, 0x39), 1);
        tech.tech_chosen = 0x39;
        menu_tech_cost(&mut text, &tech, &records);
        assert_eq!(text.text_cost, 1);
        tech.tech_known[0x39] = true;
        tech.tech_kind = TECH_DOUBLE;
        text.member_copy.number = 0;
        let groups = vec![TechniqueGroup::default(); 30];
        menu_tech_list_choose(
            &crate::system::game::Game::default(),
            &mut state,
            &mut text,
            &mut tech,
            &groups,
            &technique_names,
            &records,
        );
        assert_eq!(tech.techs_listed, 0);
        tech.tech_next[0x39] = true;
        tech.tech_for_menu[0x39] = true;
        tech.tech_kind = TECH_SINGLE;
        tech.tech_chosen = 0x39;
        let mut host = Host {
            command_lists: Vec::new(),
            help: Vec::new(),
        };
        menu_tech_show_mark(&mut state, &mut text, &tech, &mut host);
        assert_eq!(host.command_lists, vec![LIST_TECH_MARKED]);
        menu_tech_name_kind(&mut state, &mut text, &tech, &mut resources, &mut host);
        assert_eq!(state.lines_on, TECH_LINES_SCREEN);
        assert_eq!(host.help.len(), 1);
        text.help_text_anew = true;
        menu_tech_explain(&mut state, &mut text, &tech, &technique_names, &mut resources, &mut host);
        assert!(!host.help.is_empty());
    }
}
