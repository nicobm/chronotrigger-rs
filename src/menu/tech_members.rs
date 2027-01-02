//! `tech_members.c`: the left side of the technique screen: the characters with
//! their points, gliding through them, and the panels that show who takes part
//! in a technique.

use crate::data::tables::items::{
    TechniqueGroup, TechniqueRecord, CHARACTER_NONE, TECHNIQUES, TECHNIQUE_GROUPS,
};
use crate::data::tables::CHARACTERS;
use crate::menu::bag_items::{menu_copy_chosen_member, menu_copy_member};
use crate::menu::pad_cursor::menu_list_size;
use crate::menu::picture_transfers::{menu_shift_columns, menu_shifts_off};
use crate::menu::tech_known::{
    menu_tech_cost, menu_tech_part, TechHost,
};
use crate::menu::tech_lists::{
    GROUPS_DOUBLE, TECH_DOUBLE, TECH_ROWS_IN_SIGHT, TECH_TRIPLE,
};
use crate::menu::text_codes::{menu_letter_write, MenuTextState};
use crate::menu::text_numbers::menu_number_write;
use crate::menu::tile_blocks::{menu_copy, menu_fill_box};
use crate::menu::tech_lists::{TECH_LINES_GLIDE, TECH_LINES_SCREEN};
use crate::menu::{
    menu_at, MenuState, FIGURE_ALONE, FIGURE_PALETTE, FIGURES_CHARACTERS,
    LOOK_FIRST_PALETTE, MENU_ROW, PRESSED_DOWN, PRESSED_UP, SHIFTS_SECOND, SHIFTS_THIRD,
};
use crate::system::game::NOBODY;
use crate::video::picture::SHOW_1;
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, PARTY, TECH_GROUPS};
use crate::video::picture::Picture;

pub const PANEL_ROWS: usize = 6;
pub const FIRST_PANEL_ROW: usize = 3;
pub const PANELS_ROW: usize = 2;
pub const PANELS_ROWS: usize = PARTY * PANEL_ROWS;
pub const FIRST_FIGURE_LINE: i16 = 56;
pub const PANEL_LINES: i16 = (PANEL_ROWS * 8) as i16;
pub const GLIDE_ROW: usize = 32;
pub const GLIDE_ROWS: usize = PANELS_ROWS + PANEL_ROWS;
pub const LIST_TECH_SCREEN: usize = 20;
pub const LIST_TECH_CHOOSE: usize = 21;
pub const LIST_TECH_MEMBER_PANEL: usize = 22;
pub const LIST_TECH_MARKED: usize = 23;
pub const LIST_TECH_EMPTY_PANEL: usize = 24;
pub const LIST_TECH_CLOSED: usize = 25;
pub const LIST_TECH_CHOOSE_LAYERS: usize = 26;
pub const LIST_TECH_TARGET: usize = 27;
const PANEL_COLUMNS_ENGLISH: usize = 5;
const PANEL_COLUMNS_JAPANESE: usize = 6;
const WEAK_MOVEMENT: u8 = 0x12;

/// The x and y of the figure beside a panel.
pub fn menu_tech_place_figure(state: &mut MenuState, text: &MenuTextState, line: i16) {
    let index = usize::from(text.member_copy.number % CHARACTERS as u8);
    if let Some(figure) = state.figures.get_mut(index) {
        figure.x = if text.jp { 36 } else { 28 };
        figure.y = line;
        figure.hidden = false;
    }
}

fn panel_column(text: &MenuTextState) -> usize {
    if text.jp {
        PANEL_COLUMNS_JAPANESE
    } else {
        PANEL_COLUMNS_ENGLISH
    }
}

fn panel_at(text: &MenuTextState, row: i32) -> u16 {
    menu_at(0, panel_column(text), row.max(0) as usize)
}

/// Draws the panel of the one in the copy: name, points, and text_cost, where
/// there is one. Points that run low are in another colour, and so is a cost
/// that they cannot pay.
pub fn menu_tech_draw_member(
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn TechHost,
    at: u16,
) {
    host.menu_name_and_colour(text);
    text.next_technique_look = if text.member_copy.mp < u16::from(text.text_cost) {
        LOOK_FIRST_PALETTE
    } else {
        0
    };
    text.letter_look = 0;
    state.base = at;
    host.menu_commands_run(state, text, LIST_TECH_MEMBER_PANEL);
}

fn draw_empty(state: &mut MenuState, text: &mut MenuTextState, host: &mut dyn TechHost, at: u16) {
    text.letter_look = 0;
    state.base = at;
    host.menu_commands_run(state, text, LIST_TECH_EMPTY_PANEL);
}

fn place_figures(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn TechHost,
) {
    host.menu_characters_hide(state);
    for n in 0..PARTY {
        let Some(row) = state
            .tech
            .tech_member_scroll
            .checked_add(n as u8)
        else {
            break;
        };
        if row >= text.members_shown_count {
            break;
        }
        text.member_row = row;
        if menu_copy_chosen_member(game, text) {
            menu_tech_place_figure(
                state,
                text,
                FIRST_FIGURE_LINE + n as i16 * PANEL_LINES,
            );
        }
    }
}

/// Draws the panels of the up to three characters that are seen, blanks where
/// there is nobody, and sets up the arrows beside them.
pub fn menu_tech_draw_members(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn TechHost,
) {
    const BAR_LINES: u16 = 0x09AA;
    const BAR_COLUMN: u8 = 0x78;
    const BAR_LINE: u8 = 0x12;
    const POSITIONS: u8 = 12;
    if let Some(figure) = state.figures.get_mut(FIGURE_ALONE) {
        figure.hidden = true;
    }
    place_figures(state, text, game, host);
    text.text_cost = 0;
    let shown = PARTY.min(usize::from(text.members_shown_count));
    let mut drawn = 0usize;
    for n in 0..shown {
        let at = panel_at(text, (FIRST_PANEL_ROW + n * PANEL_ROWS) as i32);
        text.member_row = state.tech.tech_member_scroll.wrapping_add(n as u8);
        if !menu_copy_chosen_member(game, text) {
            break;
        }
        menu_tech_draw_member(state, text, host, at);
        drawn += 1;
    }
    // The original draws as many empty panels as there are members shown,
    // not as many as are missing. With one member it leaves the third panel
    // as it was; with two it writes one below the third.
    if shown != PARTY && shown != 0 {
        for n in 0..shown {
            let panel = drawn + n;
            let at = panel_at(text, (FIRST_PANEL_ROW + panel * PANEL_ROWS) as i32);
            draw_empty(state, text, host, at);
        }
    }
    state.cursor.list_first_cursor = crate::menu::tech_lists::TECH_MEMBER_PLACES as u8;
    menu_list_size(state, PARTY as u8, u16::from(text.members_shown_count), BAR_LINES);
    state.second_hand.scroll_bar_end = state.second_hand.scroll_bar_end.wrapping_mul(POSITIONS);
    state.second_hand.scroll_bar_position = state
        .tech
        .tech_member_scroll
        .wrapping_mul(POSITIONS);
    state.second_hand.scroll_bar_column = BAR_COLUMN;
    state.second_hand.scroll_bar_line = BAR_LINE;
}

fn shift_panels(state: &mut MenuState, scroll: i16) {
    const FIRST: u8 = 3;
    const COLUMNS: u8 = 12;
    menu_shift_columns(state, SHIFTS_SECOND, false, FIRST, COLUMNS, SHOW_1, scroll);
    menu_shift_columns(state, SHIFTS_THIRD, false, FIRST, COLUMNS, SHOW_1, scroll);
}

/// `MenuTechPanelsRest`: what was shown last is shown again.
pub fn menu_tech_panels_rest(state: &mut MenuState) {
    shift_panels(state, crate::menu::SCROLL_TOP);
}

fn menu_tech_members_move(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn TechHost,
    down: bool,
) {
    let old_ones = if down {
        GLIDE_ROW
    } else {
        GLIDE_ROW + PANEL_ROWS
    };
    let new_one = if down {
        GLIDE_ROW + PANELS_ROWS
    } else {
        GLIDE_ROW
    };
    let width = if text.jp { 9 } else { 10 };
    state.lines_on = TECH_LINES_GLIDE;
    menu_fill_box(
        state,
        panel_at(text, GLIDE_ROW as i32),
        width,
        GLIDE_ROWS as u8,
        crate::video::lines::Cell::default(),
    );
    menu_copy(
        state,
        panel_at(text, old_ones as i32),
        panel_at(text, PANELS_ROW as i32),
        width,
        PANELS_ROWS as u8,
    );
    text.member_row = if down {
        state.tech.tech_member_scroll.wrapping_add(PARTY as u8 - 1)
    } else {
        state.tech.tech_member_scroll
    };
    let _ = menu_copy_chosen_member(game, text);
    menu_tech_place_figure(
        state,
        text,
        FIRST_FIGURE_LINE + (if down { PARTY as i16 } else { -1 }) * PANEL_LINES,
    );
    text.text_cost = 0;
    menu_tech_draw_member(
        state,
        text,
        host,
        panel_at(
            text,
            (new_one + FIRST_PANEL_ROW - PANELS_ROW) as i32,
        ),
    );
    crate::menu::menu_show(state, crate::menu::MenuPart::Layer1Lower, text.jp);
}

#[derive(Clone, Copy, Debug, Default)]
struct MembersMoveKeep {
    scroll: i16,
    down: bool,
    frames: u8,
}

/// `MenuTechScrollMembers`: glides the characters on by one when the hand
/// wants to leave the three that are shown.
pub fn menu_tech_scroll_members(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn TechHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const STEP: i16 = 4;
    const FRAMES: u8 = 12;
    const SCROLL_ABOVE: i16 = 0xEF;
    let (mut at, mut keep) = chain.enter::<MembersMoveKeep>();
    let mut stopped = false;
    if at == BEGIN {
        keep.down = state.cursor.pressed_directions & PRESSED_DOWN != 0;
        if (keep.down
            && state.tech.tech_member_scroll + PARTY as u8 >= text.members_shown_count)
            || (!keep.down && state.tech.tech_member_scroll == 0)
        {
            stopped = true;
        } else {
            state.tech.tech_member_scroll = if keep.down {
                state.tech.tech_member_scroll.wrapping_add(1)
            } else {
                state.tech.tech_member_scroll.wrapping_sub(1)
            };
            menu_tech_members_move(state, text, game, host, keep.down);
            keep.scroll = SCROLL_ABOVE + if keep.down { 0 } else { i16::from(FRAMES * 4) };
            keep.frames = FRAMES;
            at = GLIDING;
        }
    }
    let flow = if stopped || at != GLIDING {
        flow_done()
    } else {
        let way = if keep.down { STEP } else { -STEP };
        keep.scroll = keep.scroll.wrapping_add(way);
        if keep.down {
            state.second_hand.scroll_bar_position =
                state.second_hand.scroll_bar_position.wrapping_add(1);
        } else {
            state.second_hand.scroll_bar_position =
                state.second_hand.scroll_bar_position.wrapping_sub(1);
        }
        keep.frames = keep.frames.wrapping_sub(1);
        if keep.frames != 0 {
            shift_panels(state, keep.scroll);
            for n in 0..CHARACTERS {
                if let Some(figure) = state.figures.get_mut(n) {
                    figure.y = figure.y.wrapping_sub(way);
                }
            }
            flow_wait()
        } else {
            let width = if text.jp { 9 } else { 10 };
            menu_copy(
                state,
                panel_at(text, PANELS_ROW as i32),
                panel_at(
                    text,
                    if keep.down {
                        (GLIDE_ROW + PANEL_ROWS) as i32
                    } else {
                        GLIDE_ROW as i32
                    },
                ),
                width,
                PANELS_ROWS as u8,
            );
            menu_tech_panels_rest(state);
            place_figures(state, text, game, host);
            state.lines_on = TECH_LINES_SCREEN;
            state.repeat_afresh = true;
            crate::menu::menu_show(state, crate::menu::MenuPart::Layer1Text, text.jp);
            flow_done()
        }
    };
    chain.leave(at, keep, flow)
}

fn menu_tech_find_partners(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    technique_groups: &[TechniqueGroup],
    host: &mut dyn TechHost,
) {
    let row = state.tech.tech_first_cursor.wrapping_add(state.tech.tech_list_scroll);
    let mut next = 1usize;
    host.menu_characters_hide(state);
    for n in 0..PARTY {
        state.tech.tech_partners[n] = NOBODY;
        state.tech.tech_partner_techs[n] = 0;
    }
    let member_row = usize::from(state.tech.tech_member_row());
    let first = text
        .member_list
        .get(member_row)
        .copied()
        .unwrap_or(NOBODY);
    state.tech.tech_partners[0] = first;
    state.tech.tech_chosen = if usize::from(row) < usize::from(state.tech.techs_listed) {
        state
            .tech
            .tech_list
            .get(usize::from(row))
            .copied()
            .unwrap_or(0)
    } else {
        0
    };
    let group = state
        .tech
        .tech_list_groups
        .get(usize::from(row))
        .copied()
        .unwrap_or(0);
    if state.tech.tech_chosen == 0 || group < GROUPS_DOUBLE {
        return;
    }
    let group_index = usize::from(group - GROUPS_DOUBLE);
    let Some(group_data) = technique_groups.get(group_index) else {
        return;
    };
    for &character in &group_data.characters {
        if character != CHARACTER_NONE && character != first && next < PARTY {
            state.tech.tech_partners[next] = character;
            next += 1;
        }
    }
    let _ = game;
}

fn menu_tech_partner_panels(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_records: &[TechniqueRecord],
    host: &mut dyn TechHost,
    first: usize,
) {
    for n in first..PARTY {
        let at = panel_at(text, (FIRST_PANEL_ROW + n * PANEL_ROWS) as i32);
        let character = state.tech.tech_partners[n];
        if character >= CHARACTERS as u8 {
            draw_empty(state, text, host, at);
            continue;
        }
        menu_copy_member(game, text, character);
        if n != 0 {
            menu_tech_place_figure(
                state,
                text,
                FIRST_FIGURE_LINE + n as i16 * PANEL_LINES,
            );
        }
        let chosen = state.tech.tech_chosen;
        state.tech.tech_partner_techs[n] = menu_tech_part(&*text, &state.tech, chosen);
        menu_tech_cost(text, &state.tech, technique_records);
        menu_tech_draw_member(state, text, host, at);
    }
    crate::menu::menu_show(state, crate::menu::MenuPart::Layer1Text, text.jp);
}

/// `MenuTechShowPartners`: shows what the technique under the hand costs the
/// one in the copy, and the others who take part in it.
pub fn menu_tech_show_partners(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_records: &[TechniqueRecord],
    technique_groups: &[TechniqueGroup],
    host: &mut dyn TechHost,
) {
    const COST_COLUMN: usize = 13;
    const COST_ROW: usize = 6;
    menu_tech_find_partners(state, text, game, technique_groups, host);
    let chosen = state.tech.tech_chosen;
    state.tech.tech_partner_techs[0] = menu_tech_part(&*text, &state.tech, chosen);
    menu_tech_cost(text, &state.tech, technique_records);
    text.letter_look = if text.member_copy.mp < u16::from(text.text_cost) {
        LOOK_FIRST_PALETTE
    } else {
        0
    };
    let at = menu_at(0, COST_COLUMN, COST_ROW);
    let _ = menu_number_write(
        state,
        text,
        at,
        u32::from(text.text_cost),
        crate::menu::NUMBER_ZERO_BLANK | crate::menu::number_digits(2),
    );
    text.letter_look = 0;
    menu_tech_partner_panels(state, text, game, technique_records, host, 1);
}

/// `MenuTechListBar`: sets up the arrows beside the list of techniques when
/// somebody is chosen, and shows who takes part in the one under the hand.
pub fn menu_tech_list_bar(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    technique_records: &[TechniqueRecord],
    technique_groups: &[TechniqueGroup],
    host: &mut dyn TechHost,
) {
    const BAR_LINES: u16 = 0x1500;
    const BAR_COLUMN: u8 = 0xE8;
    const BAR_LINE: u8 = 0x32;
    state.cursor.list_first_cursor = 0;
    menu_list_size(
        state,
        TECH_ROWS_IN_SIGHT as u8,
        u16::from(state.tech.techs_listed),
        BAR_LINES,
    );
    state.second_hand.scroll_bar_end = state
        .second_hand
        .scroll_bar_end
        .wrapping_mul(crate::menu::tech_lists::TECH_BAR_POSITIONS as u8);
    state.second_hand.scroll_bar_position = state
        .tech
        .tech_list_scroll
        .wrapping_mul(crate::menu::tech_lists::TECH_BAR_POSITIONS as u8);
    state.second_hand.scroll_bar_column = BAR_COLUMN;
    state.second_hand.scroll_bar_line = BAR_LINE;
    menu_tech_find_partners(state, text, game, technique_groups, host);
    menu_tech_partner_panels(state, text, game, technique_records, host, 0);
}

const _: () = {
    let _ = (
        menu_shifts_off,
        menu_letter_write,
        TECH_DOUBLE,
        TECH_TRIPLE,
        TECH_GROUPS,
        TECHNIQUES,
        TECHNIQUE_GROUPS,
        PRESSED_UP,
        MENU_ROW,
        FIGURE_PALETTE,
        FIGURES_CHARACTERS,
        WEAK_MOVEMENT,
        Picture::default,
    );
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::items::TechniqueRecord;
    use crate::menu::text_codes::MenuTextState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        helps: usize,
    }
    impl crate::menu::tech_known::TechHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_help_start(
            &mut self,
            _state: &mut MenuState,
            _text_state: &mut MenuTextState,
            _resources: &mut VideoResources,
            _number: u8,
            _column: u8,
            _row: u8,
            _rows: u8,
            _speed: u8,
        ) {
            self.helps += 1;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_name_and_colour(&mut self, _text: &mut MenuTextState) {}
        fn menu_characters_hide(&mut self, _state: &mut MenuState) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game) {}
        fn menu_mark_worn_accessories(&mut self, _state: &MenuState, _game: &mut crate::system::game::Game) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_page_list(&mut self, _state: &mut MenuState) -> bool { false }
    }

    #[test]
    fn members_panels_partners_and_scroll_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            party_count: 1,
            members_count: 1,
            members_shown_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        state.tech.tech_member_cursor = 0;
        state.tech.tech_member_scroll = 0;
        let game = Game::default();
        let mut host = Host {
            commands: Vec::new(),
            helps: 0,
        };
        menu_tech_draw_members(&mut state, &mut text, &game, &mut host);
        assert!(host.commands.contains(&LIST_TECH_MEMBER_PANEL) || host.commands.contains(&LIST_TECH_EMPTY_PANEL));
        assert_eq!(
            host.commands.iter().filter(|&&list| list == LIST_TECH_EMPTY_PANEL).count(),
            1
        );
        assert_eq!(state.cursor.list_first_cursor as usize, crate::menu::tech_lists::TECH_MEMBER_PLACES);
        assert!(!state.figures[0].hidden);

        let mut state = MenuState::new(&mut resources);
        let mut text = MenuTextState {
            party_count: 2,
            members_count: 2,
            members_shown_count: 2,
            member_list: [0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            ..MenuTextState::default()
        };
        let mut host = Host {
            commands: Vec::new(),
            helps: 0,
        };
        menu_tech_draw_members(&mut state, &mut text, &game, &mut host);
        assert_eq!(
            host.commands.iter().filter(|&&list| list == LIST_TECH_EMPTY_PANEL).count(),
            2
        );

        let mut chain = FlowChain::new();
        text.members_shown_count = 4;
        text.party_count = 3;
        state.cursor.pressed_directions = PRESSED_DOWN;
        let flow = menu_tech_scroll_members(&mut chain, &mut state, &mut text, &game, &mut host);
        assert_eq!(flow, Flow::Waits);
        assert_eq!(state.tech.tech_member_scroll, 1);

        state.tech.tech_chosen = 1;
        state.tech.tech_partners = [0; PARTY];
        text.member_copy.number = 0;
        assert_eq!(menu_tech_part(&text, &state.tech, 1), 1);
        text.text_cost = 2;
        menu_tech_show_partners(
            &mut state,
            &mut text,
            &game,
            &[TechniqueRecord::default(); TECHNIQUES],
            &[TechniqueGroup::default(); TECHNIQUE_GROUPS],
            &mut host,
        );
        assert!(!host.commands.is_empty());
        menu_tech_list_bar(
            &mut state,
            &mut text,
            &game,
            &[TechniqueRecord::default(); TECHNIQUES],
            &[TechniqueGroup::default(); TECHNIQUE_GROUPS],
            &mut host,
        );
        menu_tech_panels_rest(&mut state);
    }
}

